"""Turns the pull file into `titles.db`. One row per title, keyed by the packed key.

Rows older than the refresh limit are left out, so a stale copy of TMDB text never reaches a build.
"""

from __future__ import annotations

import json
import sqlite3
from pathlib import Path
from typing import Any

from ..context import Context
from ..errors import StageFailed
from ..keys import item_key
from ..pull.details import refresh_cutoff
from ..settings import Bar
from .card_art import CARD_ART_FILE, read_card_art
from .judge import judged, story
from .proof import BROWSE, Facts, Verdict
from .rule import OPEN_BASE

MAX_CAST_STORED = 8

TITLES_SCHEMA = """
CREATE TABLE titles (
  id INTEGER PRIMARY KEY, tmdb_id INTEGER NOT NULL, media_type TEXT NOT NULL,
  title TEXT, release_year TEXT, release_date TEXT, director TEXT, cast_members TEXT, tagline TEXT,
  genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, logo_path TEXT,
  vote_average REAL, vote_count INTEGER, popularity REAL, is_anime INTEGER,
  original_language TEXT, origin_country TEXT, certs TEXT, keywords TEXT, tv_type TEXT,
  runtime INTEGER, adult INTEGER, status TEXT, imdb_id TEXT, networks TEXT, network_logos TEXT,
  production_companies TEXT, company_logos TEXT, creators TEXT, crew TEXT, videos TEXT,
  translations TEXT, other_names TEXT, collection TEXT, seasons INTEGER, episodes INTEGER,
  source TEXT, fetched_at INTEGER, art_path TEXT, card_art TEXT,
  shelf TEXT, stage TEXT, proof REAL, reasons TEXT, item TEXT);
CREATE UNIQUE INDEX idx_titles_key ON titles(media_type, tmdb_id);
CREATE INDEX idx_titles_shelf ON titles(shelf);
CREATE INDEX idx_titles_popularity ON titles(popularity DESC);
CREATE TABLE seasons (
  media_type TEXT, title_id INTEGER, season_number INTEGER, name TEXT, overview TEXT, air_date TEXT,
  poster_path TEXT, episode_count INTEGER, PRIMARY KEY (media_type, title_id, season_number));
CREATE TABLE episodes (
  media_type TEXT, title_id INTEGER, season_number INTEGER, episode_number INTEGER, name TEXT,
  overview TEXT, air_date TEXT, still_path TEXT, runtime INTEGER, vote_average REAL,
  PRIMARY KEY (media_type, title_id, season_number, episode_number));
"""

TITLE_COLUMNS = (
    "id tmdb_id media_type title release_year release_date director cast_members tagline genres "
    "overview poster_path backdrop_path logo_path vote_average vote_count popularity is_anime "
    "original_language origin_country certs keywords tv_type runtime adult status imdb_id "
    "networks network_logos production_companies company_logos creators crew videos translations "
    "other_names collection seasons episodes source fetched_at art_path card_art "
    "shelf stage proof reasons item"
).split()


def json_list(text: str | None) -> list[Any]:
    try:
        value = json.loads(text) if text else []
    except ValueError:
        return []
    return value if isinstance(value, list) else []


def is_anime(genres: str, countries: list[str], language: str | None, keywords: list[str]) -> bool:
    """Animation made in Japan, in Japanese, or tagged anime or manga."""
    if "Animation" not in genres:
        return False
    tagged = any(k.lower() in ("anime", "manga") for k in keywords)
    return "JP" in countries or language == "ja" or tagged


def other_names(title: str | None, original: str | None, translations: str | None) -> str:
    """The original name and translated names that differ from the shown name, for search."""
    try:
        held = json.loads(translations) if translations else {}
    except ValueError:
        held = {}
    found = [original or ""]
    if isinstance(held, dict):
        found.extend(str(t.get("title") or "") for t in held.values() if isinstance(t, dict))
    shown = (title or "").casefold()
    names: list[str] = []
    for name in found:
        name = name.strip()
        if name and name.casefold() != shown and name not in names:
            names.append(name)
    return json.dumps(names, ensure_ascii=False)


def title_row(pulled: sqlite3.Row, bar: Bar | None = None) -> dict[str, Any]:
    """One `titles` row from one pulled row, not judged yet."""
    kind = pulled["media_type"]
    genres = pulled["genres"] or ""
    countries = json_list(pulled["origin_country"])
    keywords = json_list(pulled["keywords"])
    people = json_list(pulled["directors"] if kind == "movie" else pulled["creators"])
    return {
        "id": item_key(kind, pulled["id"]),
        "tmdb_id": pulled["id"],
        "media_type": kind,
        "title": pulled["title"],
        "release_year": (pulled["release_date"] or "")[:4],
        "release_date": pulled["release_date"] or "",
        "director": ", ".join(people),
        "cast_members": ", ".join(json_list(pulled["cast_members"])[:MAX_CAST_STORED]),
        "tagline": (pulled["tagline"] or "").strip(),
        "genres": genres,
        "overview": story(pulled, bar or Bar()),
        "poster_path": pulled["poster_path"],
        "backdrop_path": pulled["backdrop_path"],
        "logo_path": pulled["logo_path"],
        "art_path": pulled["art_path"] if "art_path" in pulled.keys() else None,  # noqa: SIM118
        "vote_average": pulled["vote_average"],
        "vote_count": pulled["vote_count"],
        "popularity": pulled["popularity"],
        "is_anime": int(is_anime(genres, countries, pulled["original_language"], keywords)),
        "original_language": pulled["original_language"],
        "origin_country": pulled["origin_country"],
        "certs": pulled["certs"],
        "keywords": pulled["keywords"],
        "tv_type": pulled["tv_type"],
        "runtime": pulled["runtime"],
        "adult": pulled["adult"],
        "status": pulled["status"],
        "imdb_id": pulled["imdb_id"],
        "networks": pulled["networks"],
        "network_logos": pulled["network_logos"],
        "production_companies": pulled["production_companies"],
        "company_logos": pulled["company_logos"],
        "creators": pulled["creators"],
        "crew": pulled["crew"],
        "videos": pulled["videos"],
        "translations": pulled["translations"],
        "other_names": other_names(
            pulled["title"], pulled["original_title"], pulled["translations"]
        ),
        "collection": pulled["collection"],
        "seasons": pulled["seasons"],
        "episodes": pulled["episodes"],
        "source": pulled["source"] or "tmdb",
        "fetched_at": pulled["fetched_at"],
    }


def open_titles(path: Path) -> sqlite3.Connection:
    """A new, empty titles file."""
    path.unlink(missing_ok=True)
    db = sqlite3.connect(path)
    db.executescript(TITLES_SCHEMA)
    return db


def insert_titles(db: sqlite3.Connection, rows: list[dict[str, Any]]) -> None:
    names = ",".join(TITLE_COLUMNS)
    marks = ",".join("?" * len(TITLE_COLUMNS))
    db.executemany(
        f"INSERT INTO titles ({names}) VALUES ({marks})",
        [[r.get(c) for c in TITLE_COLUMNS] for r in rows],
    )


def shelved(facts: Facts, verdict: Verdict) -> dict[str, Any]:
    """The judge's columns. Every reason stays with its title."""
    return {
        "shelf": verdict.shelf,
        "stage": verdict.stage,
        "proof": verdict.score,
        "reasons": json.dumps(verdict.reasons, ensure_ascii=False),
        "item": facts.item,
        "runtime": facts.runtime or None,
    }


def check_drop(ctx: Context, shown: int) -> None:
    """Stops a build that shelves far fewer titles than the set beside it. A source that answered
    with half its rows would otherwise pass every check and empty the shelves."""
    last = ctx.out / "catalog.db"
    if not last.exists():
        return
    db = sqlite3.connect(f"file:{last}?mode=ro", uri=True)
    try:
        had = db.execute("SELECT count(*) FROM catalog").fetchone()[0]
    except sqlite3.Error:
        return
    finally:
        db.close()
    if shown < had * (1 - ctx.settings.bar.most_lost):
        raise StageFailed(
            f"clean: {shown} titles on the shelves and the last set had {had}; look at the evidence"
            " before raising bar.most_lost"
        )


def clean(ctx: Context) -> None:
    source = ctx.work / "pull.db"
    if not source.exists():
        raise StageFailed("clean: no pull file; run the pull stage or the sample builder")
    pull = sqlite3.connect(f"file:{source}?mode=ro", uri=True)
    pull.row_factory = sqlite3.Row
    cutoff = int(refresh_cutoff(ctx).timestamp())
    # open sources hold no votes and no certificates, so the open sample is not judged
    verdicts = {f.key: shelved(f, v) for f, v in judged(ctx, cutoff)} if ctx.votes else None
    out = open_titles(ctx.work / "titles.db")
    kept, stale = 0, 0
    batch: list[dict[str, Any]] = []
    held: set[int] = set()
    chosen, refused = read_card_art(ctx.work / CARD_ART_FILE)
    carded = 0
    for row in pull.execute("SELECT * FROM titles ORDER BY media_type, id"):
        if row["fetched_at"] < cutoff:
            stale += 1
            continue
        title = title_row(row, ctx.settings.bar)
        if verdicts is not None:
            title.update(verdicts[row["media_type"], row["id"]])
        title["card_art"] = chosen.get((row["media_type"], row["id"]))
        carded += title["card_art"] is not None
        batch.append(title)
        kept += 1
        if row["media_type"] == "tv":
            held.add(row["id"])
        if len(batch) >= 50000:
            insert_titles(out, batch)
            batch = []
    insert_titles(out, batch)
    if verdicts is None:
        out.execute(f"UPDATE titles SET shelf = '{BROWSE}', stage = 'open' WHERE {OPEN_BASE}")
    for row in pull.execute("SELECT * FROM seasons"):
        if row["id"] in held:
            out.execute(
                "INSERT INTO seasons VALUES ('tv',?,?,?,?,?,?,?)",
                (
                    row["id"],
                    row["season_number"],
                    row["name"],
                    row["overview"],
                    row["air_date"],
                    row["poster_path"],
                    row["episode_count"],
                ),
            )
    for row in pull.execute("SELECT * FROM episodes"):
        if row["id"] in held:
            out.execute(
                "INSERT INTO episodes VALUES ('tv',?,?,?,?,?,?,?,?,?)",
                (
                    row["id"],
                    row["season_number"],
                    row["episode_number"],
                    row["name"],
                    row["overview"],
                    row["air_date"],
                    row["still_path"],
                    row["runtime"],
                    row["vote_average"],
                ),
            )
    out.commit()
    shelves = dict(out.execute("SELECT shelf, count(*) FROM titles GROUP BY shelf"))
    out.close()
    pull.close()
    ctx.say(f"clean: {kept} titles kept, {stale} older than the refresh limit left out")
    if chosen or refused:
        ctx.say(f"clean: {carded} titles have a chosen card, {refused} choices refused")
    if not kept:
        raise StageFailed("clean: no titles left")
    ctx.say(f"clean: {', '.join(f'{n} {name}' for name, n in shelves.items() if name)}")
    check_drop(ctx, shelves.get(BROWSE, 0))
