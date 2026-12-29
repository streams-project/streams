"""What people outside TMDB say about its titles: encyclopaedia articles and awards, from Wikidata,
which is CC0. Kept in `evidence.db` beside the pull file, so a day without an answer loses nothing.

A list of every entry with a TMDB id comes first, in one query a kind. Articles and awards then come
in batches, the entries never asked about first and the oldest answers after them.
"""

from __future__ import annotations

import sqlite3
import time
from collections.abc import Callable, Iterable, Iterator
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

from ..context import Context
from ..errors import StageFailed
from ..sample.wikidata import FILM_ID, SERIES_ID, Wikidata, item_of
from ..settings import need

EVIDENCE_FILE = "evidence.db"
BATCH = 300
WIKIPEDIA = ".wikipedia.org/"
SCHEMA = """
CREATE TABLE IF NOT EXISTS items (
  media_type TEXT, id INTEGER, item TEXT, PRIMARY KEY (media_type, id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS known (
  item TEXT PRIMARY KEY, editions TEXT NOT NULL, awards INTEGER NOT NULL, asked INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS listed (
  media_type TEXT, id INTEGER, list TEXT, votes INTEGER, day TEXT, seen INTEGER,
  PRIMARY KEY (media_type, id, list)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS runs (name TEXT PRIMARY KEY, day TEXT, rows INTEGER);
"""
ITEMS = "SELECT ?item ?id WHERE {{ ?item wdt:{prop} ?id . }}"
KNOWN = """
SELECT ?item (GROUP_CONCAT(DISTINCT ?site; separator=" ") AS ?sites)
       (COUNT(DISTINCT ?award) AS ?awards) WHERE {{
  VALUES ?item {{ {items} }}
  OPTIONAL {{ ?page schema:about ?item ; schema:isPartOf ?site .
             FILTER(CONTAINS(STR(?site), "{wikipedia}")) }}
  OPTIONAL {{ ?item wdt:P166 ?award . }}
}} GROUP BY ?item
"""


@dataclass(frozen=True)
class Known:
    item: str = ""
    editions: frozenset[str] = frozenset()
    awards: int = 0


def open_evidence(path: Path) -> sqlite3.Connection:
    path.parent.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(path)
    db.executescript(SCHEMA)
    return db


def evidence_db(ctx: Context) -> Path:
    return ctx.work / EVIDENCE_FILE


def editions_of(sites: str) -> str:
    """The addresses of editions as their short names, such as `en fr`."""
    names = (site.split("//")[-1].split(WIKIPEDIA)[0] for site in sites.split() if site)
    return " ".join(sorted({name for name in names if name}))


def note_run(db: sqlite3.Connection, name: str, day: str, rows: int) -> None:
    db.execute("INSERT OR REPLACE INTO runs VALUES (?,?,?)", (name, day, rows))


def replace_items(ctx: Context, db: sqlite3.Connection, kind: str, rows: list[dict]) -> int:
    """The whole list of a kind. A much shorter one than last time is a cut answer, not news."""
    pairs = {
        (kind, int(row["id"]), item_of(row["item"])) for row in rows if row.get("id", "").isdigit()
    }
    # an id two entries claim goes to the older entry, which is the one others link to
    first: dict[int, str] = {}
    for _, title_id, item in sorted(pairs, key=lambda p: (len(p[2]), p[2])):
        first.setdefault(title_id, item)
    had = db.execute("SELECT count(*) FROM items WHERE media_type = ?", (kind,)).fetchone()[0]
    least = had * (1 - ctx.settings.evidence.most_lost)
    if not first or len(first) < least:
        raise StageFailed(
            f"evidence: the {kind} list has {len(first)} entries and the last had {had};"
            " the old one stays"
        )
    db.execute("DELETE FROM items WHERE media_type = ?", (kind,))
    db.executemany(
        "INSERT INTO items VALUES (?,?,?)", [(kind, i, item) for i, item in sorted(first.items())]
    )
    note_run(db, f"items {kind}", ctx.as_of.isoformat(), len(first))
    db.commit()
    return len(first)


def due(db: sqlite3.Connection, cutoff: int) -> list[str]:
    """Entries never asked about, then those with the oldest answers."""
    rows = db.execute(
        "SELECT DISTINCT i.item, coalesce(k.asked, 0) AS asked FROM items i"
        " LEFT JOIN known k ON k.item = i.item WHERE coalesce(k.asked, 0) < ?"
        " ORDER BY asked, i.item",
        (cutoff,),
    )
    return [item for item, _ in rows]


def pull_evidence(
    ctx: Context, limit: int = 0, sleep: Callable[[float], None] = time.sleep
) -> None:
    settings = ctx.settings.evidence
    client = Wikidata(
        need(settings.wikidata_endpoint, "evidence.wikidata_endpoint"),
        need(settings.user_agent, "evidence.user_agent"),
        ctx.transport,
        sleep,
    )
    db = open_evidence(evidence_db(ctx))
    for kind, prop in (("movie", FILM_ID), ("tv", SERIES_ID)):
        count = replace_items(ctx, db, kind, client.select(ITEMS.format(prop=prop)))
        ctx.say(f"evidence: {count} entries of kind {kind}")
    now = int(ctx.now().timestamp())
    todo = due(db, now - settings.refresh_days * 86400)
    if limit:
        todo = todo[:limit]
    ctx.say(f"evidence: {len(todo)} entries to ask about")

    def ask(items: list[str]) -> list[tuple[str, str, int, int]] | StageFailed:
        names = " ".join(f"wd:{item}" for item in items)
        try:
            rows = client.select(KNOWN.format(items=names, wikipedia=WIKIPEDIA))
        except StageFailed as lost:
            return lost
        found = {
            item_of(r["item"]): (editions_of(r.get("sites", "")), int(r.get("awards", 0)))
            for r in rows
        }
        return [(item, *found.get(item, ("", 0)), now) for item in items]

    batches = [todo[i : i + BATCH] for i in range(0, len(todo), BATCH)]
    lost = 0
    with ThreadPoolExecutor(settings.workers) as pool:
        for answer in pool.map(ask, batches):
            if isinstance(answer, StageFailed):
                lost += 1
                continue
            db.executemany("INSERT OR REPLACE INTO known VALUES (?,?,?,?)", answer)
            db.commit()
    note_run(db, "known", ctx.as_of.isoformat(), len(todo) - lost * BATCH)
    db.commit()
    db.close()
    if lost > settings.most_lost * len(batches):
        raise StageFailed(
            f"evidence: {lost} of {len(batches)} batches had no answer; what is held stays,"
            " and the next run asks for the rest"
        )
    ctx.say(f"evidence: {len(batches) - lost} batches kept, {lost} left for the next run")


def read_known(path: Path) -> dict[tuple[str, int], Known]:
    """Everything held, by title. Empty when the stage never ran."""
    if not path.exists():
        return {}
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    try:
        rows = db.execute(
            "SELECT i.media_type, i.id, i.item, k.editions, k.awards FROM items i"
            " LEFT JOIN known k ON k.item = i.item"
        )
        # editions repeat across titles, so each set of them is held once
        sets: dict[str, frozenset[str]] = {}
        held = {}
        for kind, title_id, item, editions, awards in rows:
            text = editions or ""
            held[kind, title_id] = Known(
                item, sets.setdefault(text, frozenset(text.split())), awards or 0
            )
        return held
    finally:
        db.close()


def keep_list(
    db: sqlite3.Connection, name: str, rows: Iterable[tuple[str, int, int, str]], day: str, at: int
) -> int:
    """One list of titles: kind, id, votes and date. Titles no longer on it leave it."""
    count = 0
    for kind, title_id, votes, released in rows:
        db.execute(
            "INSERT OR REPLACE INTO listed VALUES (?,?,?,?,?,?)",
            (kind, title_id, name, votes, released, at),
        )
        count += 1
    db.execute("DELETE FROM listed WHERE list = ? AND seen <> ?", (name, at))
    note_run(db, name, day, count)
    db.commit()
    return count


def read_lists(path: Path) -> Iterator[tuple[str, int, int]]:
    """Every listed title with the most votes any list gave it."""
    if not path.exists():
        return
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    try:
        yield from db.execute(
            "SELECT media_type, id, max(votes) FROM listed GROUP BY media_type, id"
        )
    finally:
        db.close()
