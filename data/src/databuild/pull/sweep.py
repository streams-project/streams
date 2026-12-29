"""Lists of titles asked for by what the bar needs: those people voted on, and those just out.

TMDB answers at most 500 pages of 20 for a question, so a question over dates is halved until each
part fits. No list is ordered or cut by popularity.
"""

from __future__ import annotations

from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from datetime import date, timedelta
from typing import Any

from ..context import Context
from ..errors import StageFailed
from .evidence import evidence_db, keep_list, open_evidence
from .tmdb import Client, make_client

PAGES = 500
PER_PAGE = 20
FIRST_DAY = date(1870, 1, 1)
DATES = {"movie": "primary_release_date", "tv": "first_air_date"}
RELEASED = {"movie": "release_date", "tv": "first_air_date"}

Row = tuple[str, int, int, str]


def _ask(client: Client, kind: str, start: date, end: date, page: int, more: dict) -> dict:
    field = DATES[kind]
    params = {
        **more,
        "include_adult": "false",
        "sort_by": f"{field}.asc",
        f"{field}.gte": start.isoformat(),
        f"{field}.lte": end.isoformat(),
        "page": page,
    }
    reply = client.get(f"/discover/{kind}", **params)
    if reply is None or reply.status != 200:
        raise StageFailed(f"sweep: the {kind} list from {start} to {end} had no answer")
    return reply.json()


def _rows(kind: str, answer: dict[str, Any]) -> Iterator[Row]:
    for r in answer.get("results", []):
        if not r.get("adult"):
            yield kind, int(r["id"]), int(r.get("vote_count") or 0), r.get(RELEASED[kind]) or ""


def sweep(
    client: Client, kind: str, start: date, end: date, workers: int, **more: Any
) -> Iterator[Row]:
    """Every title of a kind between two days that fits the other parameters."""
    spans = [(start, end)]
    seen: set[int] = set()
    with ThreadPoolExecutor(workers) as pool:
        while spans:
            low, high = spans.pop()
            first = _ask(client, kind, low, high, 1, more)
            if int(first.get("total_results", 0)) > PAGES * PER_PAGE and low < high:
                middle = low + (high - low) // 2
                spans += [(middle + timedelta(days=1), high), (low, middle)]
                continue
            pages = min(int(first.get("total_pages", 1)), PAGES)

            def later(page: int, low: date = low, high: date = high) -> dict:
                return _ask(client, kind, low, high, page, more)

            for answer in [first, *pool.map(later, range(2, pages + 1))]:
                for row in _rows(kind, answer):
                    # a title can move between pages while they are read
                    if row[1] not in seen:
                        seen.add(row[1])
                        yield row


def pull_lists(ctx: Context) -> None:
    """The two lists the pull works from, kept whole or not at all."""
    client = make_client(ctx)
    bar, workers = ctx.settings.bar, ctx.settings.tmdb.workers
    db = open_evidence(evidence_db(ctx))
    day, at = ctx.as_of.isoformat(), int(ctx.now().timestamp())
    soon = ctx.as_of + timedelta(days=bar.upcoming_days)
    new = ctx.as_of - timedelta(days=bar.grace_days)
    try:
        for name, start, end, more in (
            ("voted", FIRST_DAY, soon, {"vote_count.gte": bar.votes_sign_least}),
            ("new", new, soon, {}),
        ):
            rows = [r for kind in DATES for r in sweep(client, kind, start, end, workers, **more)]
            if not rows:
                raise StageFailed(f"sweep: the list of {name} titles is empty; the old one stays")
            count = keep_list(db, name, rows, day, at)
            ctx.say(f"sweep: {count} {name} titles")
    finally:
        db.close()
