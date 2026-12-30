"""Details pull, the seasons of what the bar keeps, and the six month refresh."""

from __future__ import annotations

import math
import sqlite3
from datetime import UTC, datetime, time, timedelta

from ..clean.judge import judged
from ..clean.proof import BROWSE, SOON, Facts, hollow_editions
from ..context import Context
from ..errors import StageFailed
from .evidence import evidence_db, read_known, read_lists
from .exports import read_export
from .tmdb import (
    Client,
    make_client,
    oldest_titles,
    open_pull,
    pull_db,
    pull_seasons,
    pull_titles,
    stale_titles,
)

Key = tuple[str, int]
WEEK = 7
# An answer younger than this is not asked for again to spread the work.
RESTED_DAYS = 30


def candidates(ctx: Context) -> list[Key]:
    """Titles somebody has spoken for: an article, an award, votes, or being new. The best spoken
    for come first, so a run that is stopped early has the titles that matter most.

    An export says which ids still exist. Its popularity is not read.
    """
    path = evidence_db(ctx)
    known = read_known(path)
    votes = {(kind, title_id): count for kind, title_id, count in read_lists(path)}
    if not known or not votes:
        raise StageFailed("pull: no evidence; run the evidence and lists stages first")
    hollow = hollow_editions(
        (Facts(kind, i, editions=k.editions) for (kind, i), k in known.items()), ctx.settings.bar
    ) | frozenset(ctx.settings.bar.hollow_editions)
    live = {(kind, i) for kind in ("movie", "tv") for i in read_export(ctx, kind).live_ids()}
    strength: dict[Key, float] = {}
    for key, facts in known.items():
        count = len(facts.editions - hollow)
        if count or facts.awards:
            strength[key] = math.log1p(count) + math.log1p(facts.awards)
    for key, count in votes.items():
        strength[key] = strength.get(key, 0.0) + math.log1p(count)
    wanted = [key for key in strength if key in live]
    wanted.sort(key=lambda key: (-strength[key], key))
    ctx.say(
        f"pull: {len(wanted)} titles somebody speaks for, {len(strength) - len(wanted)} more"
        f" are gone or adult; editions left out: {', '.join(sorted(hollow)) or 'none'}"
    )
    return wanted


def pull_details(ctx: Context, limit: int = 0) -> None:
    """Titles spoken for and not held yet, then the seasons of the series the bar keeps."""
    client = make_client(ctx)
    db = open_pull(pull_db(ctx))
    done = set(db.execute("SELECT media_type, id FROM fetch_log"))
    work = candidates(ctx)
    todo = [key for key in work if key not in done]
    if limit:
        todo = todo[:limit]
    ctx.say(f"pull: {len(work)} wanted, {len(done)} already done, {len(todo)} to do")
    counts = pull_titles(ctx, client, todo, db, ctx.settings.tmdb.workers)
    ctx.say(f"pull: {counts.text()}")
    kept_seasons(ctx, client, db)


def kept_seasons(ctx: Context, client: Client, db: sqlite3.Connection) -> None:
    """Seasons of kept series that have none, or whose details are newer than their seasons."""
    held = {
        title_id: (seasons, fresh)
        for title_id, seasons, fresh in db.execute(
            "SELECT t.id, t.seasons, coalesce(l.fetched_at >= t.fetched_at, 0) FROM titles t"
            " LEFT JOIN season_log l ON l.id = t.id WHERE t.media_type = 'tv'"
        )
    }
    work = [
        (facts.id, held[facts.id][0])
        for facts, verdict in judged(ctx)
        if facts.kind == "tv" and verdict.shelf in (BROWSE, SOON) and not held[facts.id][1]
    ]
    ctx.say(f"seasons: {len(work)} kept series to ask about")
    if work:
        ctx.say(f"seasons: {pull_seasons(ctx, client, work, db)} series stored")


def _cutoff(ctx: Context, days: int) -> datetime:
    return datetime.combine(ctx.as_of - timedelta(days=days), time.min, UTC)


def refresh_cutoff(ctx: Context) -> datetime:
    """Answers older than this may not be used."""
    return _cutoff(ctx, ctx.settings.tmdb.refresh_days)


def pull_refresh(ctx: Context, limit: int = 0) -> None:
    """Fetches again every title that will soon be too old, and new ones sooner. A title TMDB no
    longer has is purged."""
    client = make_client(ctx)
    db = open_pull(pull_db(ctx))
    days = min(ctx.settings.tmdb.refresh_after, ctx.settings.tmdb.refresh_days)
    new = (ctx.as_of - timedelta(days=ctx.settings.bar.grace_days)).isoformat()
    todo = stale_titles(db, _cutoff(ctx, days), new, _cutoff(ctx, ctx.settings.tmdb.refresh_new))
    # A first pull fetches everything in a day or two, and would all fall due together half a year
    # later. A slice of the oldest goes along each week, so the work is spread and none is late.
    held = db.execute("SELECT count(*) FROM titles").fetchone()[0]
    recent = int(_cutoff(ctx, RESTED_DAYS).timestamp())
    rested = db.execute("SELECT count(*) FROM titles WHERE fetched_at < ?", (recent,)).fetchone()[0]
    slice_ = min(math.ceil(held * WEEK / days), rested)
    todo = list(dict.fromkeys([*todo, *oldest_titles(db, slice_)]))
    if limit:
        todo = todo[:limit]
    ctx.say(f"refresh: {len(todo)} titles older than {days} days, or new and changing")
    counts = pull_titles(ctx, client, todo, db, ctx.settings.tmdb.workers)
    ctx.say(f"refresh: {counts.text()}")
