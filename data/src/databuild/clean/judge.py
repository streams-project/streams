"""Reads the facts of pulled titles, judges them, and keeps what was learned beside the build."""

from __future__ import annotations

import collections
import json
import sqlite3
from collections.abc import Iterator
from dataclasses import replace
from pathlib import Path
from typing import Any

from ..context import Context
from ..errors import StageFailed
from ..pull.evidence import Known, evidence_db, read_known, read_lists
from ..settings import Bar
from .proof import (
    BROWSE,
    OUT,
    Facts,
    Norms,
    Verdict,
    duplicates,
    judge,
    learn,
    long_enough,
)

NORMS_FILE = "bar.json"


def _json(text: str | None, empty: Any) -> Any:
    try:
        value = json.loads(text) if text else empty
    except ValueError:
        return empty
    return value if isinstance(value, type(empty)) else empty


def story(row: Any, bar: Bar) -> str:
    """The English story when it is long enough, else the one in the title's own language, else the
    longest held. A good story in Turkish is worth more than an English line that says nothing."""
    english = (row["overview"] or "").strip()
    if long_enough(english, bar):
        return english
    held = _json(row["translations"], {})
    texts = [
        (tag.split("-")[0] != row["original_language"], -len(text), tag, text)
        for tag, t in held.items()
        if isinstance(t, dict) and long_enough(text := str(t.get("overview") or "").strip(), bar)
    ]
    return min(texts)[3] if texts else english


def tongues(row: Any) -> int:
    """In how many languages the title's story is told."""
    held = _json(row["translations"], {})
    told = {
        tag.split("-")[0]
        for tag, t in held.items()
        if isinstance(t, dict) and str(t.get("overview") or "").strip()
    }
    return len(told | ({"en"} if (row["overview"] or "").strip() else set()))


def facts_of(row: Any, known: Known, bar: Bar) -> Facts:
    """What a pulled row and the evidence say about one title."""
    return Facts(
        kind=row["media_type"],
        id=row["id"],
        language=row["original_language"] or "",
        date=row["release_date"] or "",
        status=row["status"] or "",
        runtime=row["runtime"] or known.minutes,
        adult=bool(row["adult"]),
        extra=bool(row["extra"]),
        poster=bool(row["poster_path"]),
        told=long_enough(story(row, bar), bar),
        votes=row["vote_count"] or 0,
        rating=row["vote_average"] or 0.0,
        editions=known.editions,
        awards=known.awards,
        catalogues=known.catalogues,
        tongues=tongues(row),
        certificates=_json(row["certs"], {}),
        shops=frozenset(_json(row["shops"], [])),
        networks=tuple(_json(row["networks"], [])),
        episodes=row["episodes"] or 0,
        item=known.item,
        imdb=row["imdb_id"] or "",
    )


COLUMNS = (
    "media_type, id, original_language, release_date, status, runtime, adult, extra, poster_path,"
    " overview, translations, vote_count, vote_average, certs, shops, networks, episodes,"
    " imdb_id"
)


def read_facts(ctx: Context, path: Path, since: int = 0) -> Iterator[Facts]:
    known = read_known(evidence_db(ctx))
    if not known:
        raise StageFailed("no evidence file; run the evidence stage")
    # the weekly lists hold newer vote counts than details that are asked for twice a year
    votes = {(kind, title_id): count for kind, title_id, count in read_lists(evidence_db(ctx))}
    nothing, bar = Known(), ctx.settings.bar
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    db.row_factory = sqlite3.Row
    try:
        for row in db.execute(
            f"SELECT {COLUMNS} FROM titles WHERE fetched_at >= ? ORDER BY media_type, id", (since,)
        ):
            key = row["media_type"], row["id"]
            facts = facts_of(row, known.get(key, nothing), bar)
            yield replace(facts, votes=max(facts.votes, votes.get(key, 0)))
    finally:
        db.close()


def judged(ctx: Context, since: int = 0) -> list[tuple[Facts, Verdict]]:
    """Every pulled title with its shelf. A second entry of one work goes out, and says of which."""
    path = ctx.work / "pull.db"
    titles = list(read_facts(ctx, path, since))
    bar = ctx.settings.bar
    norms = learn(lambda: titles, bar)
    found = [(facts, judge(facts, norms, bar, ctx.as_of)) for facts in titles]
    copies = duplicates(found)
    out = []
    for facts, verdict in found:
        best = copies.get(facts.key)
        if best and verdict.shelf != OUT:
            words = (*verdict.reasons, f"same as {best[0]}:{best[1]}")
            verdict = Verdict(OUT, "copy", verdict.score, words)
        out.append((facts, verdict))
    write_norms(ctx, norms, out)
    return out


def write_norms(ctx: Context, norms: Norms, found: list[tuple[Facts, Verdict]]) -> None:
    """What this build learned and how many titles each clause kept, to compare builds by."""
    alone = collections.Counter()
    for facts, verdict in found:
        if verdict.shelf == BROWSE:
            words = [r.split(":")[0] for r in verdict.reasons]
            alone[f"{facts.kind} {' + '.join(words)}"] += 1
    document = {
        "as_of": ctx.as_of.isoformat(),
        "hollow_editions": sorted(norms.hollow),
        "usual_votes": {
            " ".join(str(p) for p in key if p): value for key, value in sorted(norms.votes.items())
        },
        "channels": len(norms.networks),
        "shelves": dict(
            sorted(collections.Counter(f"{f.kind} {v.shelf} {v.stage}" for f, v in found).items())
        ),
        "kept_by": dict(alone.most_common()),
    }
    text = json.dumps(document, indent=1, ensure_ascii=False) + "\n"
    (ctx.work / NORMS_FILE).write_text(text, encoding="utf-8")
