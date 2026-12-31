"""Title details from TMDB into one resumable SQLite file, keyed by kind and id.

Each title holds the facts the old pull took, plus what clients still asked TMDB for: logos,
trailers, seasons, episode stills and runtimes, network and company logos, created by, crew roles
and translated text per interface language. Clients cannot lose TMDB until these exist.
"""

from __future__ import annotations

import json
import queue
import sqlite3
import threading
import time
from collections.abc import Callable, Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Any

from ..context import Context
from ..errors import StageFailed
from ..net import NetError, Reply, Request, Transport
from ..settings import Secret, need, read_named_secret, read_secret

ATTEMPTS = 6
APPEND = {
    "movie": (
        "credits,keywords,release_dates,external_ids,images,videos,translations,watch/providers"
    ),
    "tv": (
        "credits,keywords,content_ratings,external_ids,images,videos,translations,watch/providers"
    ),
}
# TMDB answers at most this many parts of a title at once, so one call brings this many seasons.
MAX_PARTS = 20
# The ceiling on titles that answered nothing this build could store: status -1, whether the
# answer never came (six attempts, then None) or came in a shape this build cannot read. One odd
# title must not stop a whole set, so a single lost title counts as a failed fetch and the run
# goes on; but a run that lost this share of its work has not pulled a catalogue at all, and must
# fail loudly. Why it has to fail rather than return: no row is stored for a lost title, so
# pull.db keeps yesterday's rows, the export rebuilds yesterday's catalogue with a fresh
# built_at_ms, and `refuse_older` in server-catalog (dataset.rs) accepts that set because the
# build time moved forward. A hang that used to be loud would be a silently frozen catalogue that
# passes every gate. The pair is deliberate: `refuse_older` trusts build time, so the build must
# not lie about having built something. Both reasons are counted together on purpose: a changed
# answer shape and an upstream that stopped answering leave exactly the same frozen set.
LOST_PERCENT = 20
# A run shorter than this must lose every title to fail, so a two title test run and a small
# refresh cannot go red on one odd answer.
LOST_FLOOR = 20

MAX_CAST = 10
MAX_DIRECTORS = 3
MAX_COMPANIES = 5
MAX_VIDEOS = 12
CREW_JOBS = frozenset(
    {"Director", "Writer", "Screenplay", "Story", "Producer", "Executive Producer", "Creator"}
)

SCHEMA = """
CREATE TABLE IF NOT EXISTS titles (
  media_type TEXT, id INTEGER, title TEXT, original_title TEXT, original_language TEXT,
  release_date TEXT, runtime INTEGER, tagline TEXT, overview TEXT, genres TEXT,
  vote_average REAL, vote_count INTEGER, popularity REAL, poster_path TEXT, backdrop_path TEXT,
  logo_path TEXT, directors TEXT, creators TEXT, cast_members TEXT, crew TEXT, keywords TEXT,
  certs TEXT, origin_country TEXT, production_companies TEXT, company_logos TEXT, networks TEXT,
  network_logos TEXT, spoken_languages TEXT, collection TEXT, tv_type TEXT, seasons INTEGER,
  episodes INTEGER, status TEXT, adult INTEGER, imdb_id TEXT, videos TEXT, translations TEXT,
  source TEXT, fetched_at INTEGER, art_path TEXT, shops TEXT, extra INTEGER,
  card_path TEXT,
  PRIMARY KEY (media_type, id));
CREATE TABLE IF NOT EXISTS seasons (
  id INTEGER, season_number INTEGER, name TEXT, overview TEXT, air_date TEXT, poster_path TEXT,
  episode_count INTEGER, PRIMARY KEY (id, season_number));
CREATE TABLE IF NOT EXISTS episodes (
  id INTEGER, season_number INTEGER, episode_number INTEGER, name TEXT, overview TEXT,
  air_date TEXT, still_path TEXT, runtime INTEGER, vote_average REAL,
  PRIMARY KEY (id, season_number, episode_number));
CREATE TABLE IF NOT EXISTS fetch_log (
  media_type TEXT, id INTEGER, status INTEGER, PRIMARY KEY (media_type, id));
CREATE TABLE IF NOT EXISTS season_log (id INTEGER PRIMARY KEY, fetched_at INTEGER);
"""

COLUMNS = (
    "media_type id title original_title original_language release_date runtime tagline overview "
    "genres vote_average vote_count popularity poster_path backdrop_path logo_path directors "
    "creators cast_members crew keywords certs origin_country production_companies company_logos "
    "networks network_logos spoken_languages collection tv_type seasons episodes status adult "
    "imdb_id videos translations source fetched_at art_path shops extra "
    "card_path"
).split()
# Columns added after the first pull files were made, with their type. Opening a file adds them.
ADDED_COLUMNS = (
    ("art_path", "TEXT"),
    ("shops", "TEXT"),
    ("extra", "INTEGER"),
    ("card_path", "TEXT"),
)


# A tile's own picture: at least this wide, and wider than it is tall by this much.
CARD_WIDTH = 780
CARD_SHAPE = 1.5


def _j(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False)


def pick_logo(logos: list[dict[str, Any]]) -> str | None:
    """The English logo, else one without text, else any. No app shows a drawing (`.svg`), so one
    is picked only when there is no picture in English or without text."""
    shown = [x for x in logos if not str(x.get("file_path") or "").endswith(".svg")]
    for group in (shown, logos):
        for language in ("en", None):
            pick = next((x for x in group if x.get("iso_639_1") == language), None)
            if pick:
                return pick.get("file_path")
    return logos[0].get("file_path") if logos else None


def pick_art(posters: list[dict[str, Any]]) -> str | None:
    """A poster with no words on it, for a tall screen: the best rated, then the most voted, then
    the largest. None when every poster carries text."""
    plain = [x for x in posters if x.get("iso_639_1") is None and x.get("file_path")]
    return _best(plain) if plain else None


def _best(pictures: list[dict[str, Any]]) -> str:
    """The best rated, then the most voted, then the largest."""
    best = max(
        pictures,
        key=lambda x: (x.get("vote_average") or 0, x.get("vote_count") or 0, x.get("width") or 0),
    )
    return best["file_path"]


def pick_card(backdrops: list[dict[str, Any]]) -> str | None:
    """A wide picture with the title's English name on it, for a tile that says nothing itself.
    None when no wide picture carries the name."""
    named = [
        x
        for x in backdrops
        if x.get("iso_639_1") == "en"
        and x.get("file_path")
        and (x.get("width") or 0) >= CARD_WIDTH
        and (x.get("width") or 0) >= CARD_SHAPE * (x.get("height") or 1)
    ]
    return _best(named) if named else None


def pick_backdrop(first: str | None, backdrops: list[dict[str, Any]]) -> str | None:
    """The source's own choice, unless words are known to stand on it and a wide picture without
    any exists: the name is drawn over this one."""
    worded = {x.get("file_path") for x in backdrops if x.get("iso_639_1") is not None}
    plain = [x for x in backdrops if x.get("iso_639_1") is None and x.get("file_path")]
    return _best(plain) if plain and (not first or first in worded) else first


def _companies(items: list[dict[str, Any]]) -> list[dict[str, Any]]:
    return [
        {"name": c.get("name"), "logo_path": c.get("logo_path")}
        for c in items
        if c.get("name") and c.get("logo_path")
    ]


def _translations(doc: dict[str, Any], languages: Iterable[str]) -> dict[str, dict[str, str]]:
    """Every region of each wanted language (`ar-SA` asks for Arabic from any region). The server
    picks the region its viewers read first and fills a gap from another."""
    wanted = {tag.split("-")[0].lower() for tag in languages}
    out: dict[str, dict[str, str]] = {}
    for t in (doc.get("translations") or {}).get("translations", []):
        tag = f"{t.get('iso_639_1')}-{t.get('iso_3166_1')}"
        if str(t.get("iso_639_1") or "").lower() not in wanted:
            continue
        data = t.get("data") or {}
        text = {
            "title": data.get("title") or data.get("name") or "",
            "overview": data.get("overview") or "",
            "tagline": data.get("tagline") or "",
        }
        if any(text.values()):
            out[tag] = text
    return out


def _videos(doc: dict[str, Any]) -> list[dict[str, Any]]:
    keep = []
    for v in (doc.get("videos") or {}).get("results", [])[:MAX_VIDEOS]:
        keep.append({k: v.get(k) for k in ("site", "key", "type", "name", "official", "size")})
    return keep


def _shops(doc: dict[str, Any]) -> list[str]:
    """Everywhere the title can be watched, in any country, by name. Listings by JustWatch."""
    regions = (doc.get("watch/providers") or {}).get("results") or {}
    return sorted(
        {
            offer["provider_name"]
            for offers in regions.values()
            for held in offers.values()
            if isinstance(held, list)
            for offer in held
            if offer.get("provider_name")
        }
    )


def parse_title(
    kind: str, doc: dict[str, Any], languages: Iterable[str], at: int
) -> dict[str, Any]:
    """One row of `titles` from a details answer."""
    credits = doc.get("credits") or {}
    crew = credits.get("crew") or []
    cast = [c["name"] for c in (credits.get("cast") or [])[:MAX_CAST]]
    if kind == "movie":
        directors = [c["name"] for c in crew if c.get("job") == "Director"][:MAX_DIRECTORS]
        keywords = [k["name"] for k in (doc.get("keywords") or {}).get("keywords", [])]
        certs: dict[str, str] = {}
        for region in (doc.get("release_dates") or {}).get("results", []):
            for release in region.get("release_dates", []):
                if release.get("certification"):
                    certs.setdefault(region["iso_3166_1"], release["certification"])
                    break
        row = {
            "title": doc.get("title"),
            "original_title": doc.get("original_title"),
            "release_date": doc.get("release_date"),
            "runtime": doc.get("runtime"),
            "directors": _j(directors),
            "creators": "[]",
            "networks": "[]",
            "network_logos": "[]",
            "origin_country": _j([c["iso_3166_1"] for c in doc.get("production_countries", [])]),
            "collection": (doc.get("belongs_to_collection") or {}).get("name"),
            "tv_type": None,
            "seasons": None,
            "episodes": None,
        }
    else:
        keywords = [k["name"] for k in (doc.get("keywords") or {}).get("results", [])]
        certs = {
            r["iso_3166_1"]: r["rating"]
            for r in (doc.get("content_ratings") or {}).get("results", [])
            if r.get("rating")
        }
        runs = sorted(doc.get("episode_run_time") or [])
        row = {
            "title": doc.get("name"),
            "original_title": doc.get("original_name"),
            "release_date": doc.get("first_air_date"),
            "runtime": runs[len(runs) // 2] if runs else None,
            "directors": "[]",
            "creators": _j([c["name"] for c in doc.get("created_by", [])]),
            "networks": _j([n["name"] for n in doc.get("networks", [])]),
            "network_logos": _j(_companies(doc.get("networks", []))),
            "origin_country": _j(doc.get("origin_country") or []),
            "collection": None,
            "tv_type": doc.get("type"),
            "seasons": doc.get("number_of_seasons"),
            "episodes": doc.get("number_of_episodes"),
        }
    companies = doc.get("production_companies", [])
    backdrops = (doc.get("images") or {}).get("backdrops", [])
    row.update(
        media_type=kind,
        id=doc["id"],
        original_language=doc.get("original_language"),
        tagline=doc.get("tagline"),
        overview=doc.get("overview"),
        genres=", ".join(g["name"] for g in doc.get("genres", [])),
        vote_average=doc.get("vote_average"),
        vote_count=doc.get("vote_count"),
        popularity=doc.get("popularity"),
        poster_path=doc.get("poster_path"),
        backdrop_path=pick_backdrop(doc.get("backdrop_path"), backdrops),
        logo_path=pick_logo((doc.get("images") or {}).get("logos", [])),
        art_path=pick_art((doc.get("images") or {}).get("posters", [])),
        card_path=pick_card(backdrops),
        cast_members=_j(cast),
        crew=_j(
            [
                {"name": c.get("name"), "job": c.get("job")}
                for c in crew
                if c.get("job") in CREW_JOBS
            ]
        ),
        keywords=_j(keywords),
        certs=_j(certs),
        production_companies=_j([c["name"] for c in companies][:MAX_COMPANIES]),
        company_logos=_j(_companies(companies)[:MAX_COMPANIES]),
        spoken_languages=_j([x["iso_639_1"] for x in doc.get("spoken_languages", [])]),
        status=doc.get("status"),
        adult=int(bool(doc.get("adult"))),
        imdb_id=doc.get("imdb_id") or (doc.get("external_ids") or {}).get("imdb_id"),
        videos=_j(_videos(doc)),
        translations=_j(_translations(doc, languages)),
        shops=_j(_shops(doc)),
        extra=int(bool(doc.get("video"))),
        source="tmdb",
        fetched_at=at,
    )
    return row


def parse_season(title_id: int, doc: dict[str, Any]) -> tuple[tuple, list[tuple]]:
    """A row of `seasons` and the rows of `episodes` from a season answer."""
    number = doc.get("season_number")
    episodes = doc.get("episodes") or []
    season = (
        title_id,
        number,
        doc.get("name"),
        doc.get("overview"),
        doc.get("air_date"),
        doc.get("poster_path"),
        len(episodes),
    )
    rows = [
        (
            title_id,
            number,
            e.get("episode_number"),
            e.get("name"),
            e.get("overview"),
            e.get("air_date"),
            e.get("still_path"),
            e.get("runtime"),
            e.get("vote_average"),
        )
        for e in episodes
    ]
    return season, rows


class Limiter:
    """Evenly spaced calls. Slows by a quarter on a 429, recovers by 1 percent per good answer."""

    FLOOR = 8.0

    def __init__(
        self,
        rps: float,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        self.rate = rps
        self.target = rps
        self.clock = clock
        self.sleep = sleep
        self.lock = threading.Lock()
        self.next = clock()

    def wait(self) -> None:
        with self.lock:
            now = self.clock()
            at = max(self.next, now)
            self.next = at + 1.0 / self.rate
        if at > now:
            self.sleep(at - now)

    def slow(self) -> None:
        self.rate = max(min(self.FLOOR, self.target), self.rate * 0.75)

    def fast(self) -> None:
        self.rate = min(self.target, self.rate * 1.01)


@dataclass
class Counts:
    ok: int = 0
    gone: int = 0
    failed: int = 0
    limited: int = 0
    purged: int = 0
    extra: dict[str, int] = field(default_factory=dict)

    def text(self) -> str:
        return (
            f"{self.ok} ok, {self.gone} gone, {self.failed} failed, "
            f"{self.limited} rate limited, {self.purged} purged"
        )


class Client:
    """Calls with the old pull's retry rules. A wrong key stops the whole run."""

    def __init__(
        self,
        api_base: str,
        key: Secret,
        transport: Transport,
        limiter: Limiter,
        sleep: Callable[[float], None] = time.sleep,
        bearer: bool = False,
    ) -> None:
        self.bearer = bearer
        self.api_base = api_base
        self.key = key
        self.transport = transport
        self.limiter = limiter
        self.sleep = sleep
        self.counts = Counts()

    def signed(self, params: dict[str, Any]) -> tuple[dict[str, Any], dict[str, str]]:
        """The parameters and headers of a call, with the key where TMDB expects it."""
        if self.bearer:
            return params, {"Authorization": f"Bearer {self.key.reveal()}"}
        return {"api_key": self.key.reveal(), **params}, {}

    def get(self, path: str, **params: Any) -> Reply | None:
        """The answer, or None when every attempt failed. A 404 comes back as a reply."""
        query, headers = self.signed({"language": "en-US", **params})
        for attempt in range(ATTEMPTS):
            self.limiter.wait()
            try:
                reply = self.transport.fetch(Request(self.api_base, path, query, headers))
            except NetError:
                self.sleep(1 + attempt)
                continue
            if reply.status in (200, 404):
                self.limiter.fast()
                return reply
            if reply.status == 429:
                self.counts.limited += 1
                self.limiter.slow()
                self.sleep(float(reply.headers.get("retry-after", 2)))
                continue
            if reply.status in (401, 403):
                raise StageFailed(f"tmdb: the key was refused (status {reply.status})")
            self.sleep(1 + attempt)
        return None


def fetch_title(
    client: Client, kind: str, title_id: int, languages: tuple[str, ...], at: int
) -> tuple[int, dict[str, Any] | None]:
    """Status and title row. Status -1 means try again in a later run. Seasons come later, and only
    for the series the bar keeps."""
    params = {"append_to_response": APPEND[kind], "include_image_language": "en,null"}
    reply = client.get(f"/{kind}/{title_id}", **params)
    if reply is None:
        return -1, None
    if reply.status == 404:
        return 404, None
    doc = reply.json()
    return 200, parse_title(kind, doc, languages, at)


def fetch_seasons(
    client: Client, title_id: int, numbers: Iterable[int]
) -> tuple[int, list[tuple], list[tuple]]:
    """Every season of a series, twenty a call. Status as in `fetch_title`."""
    wanted = sorted(set(numbers))
    seasons: list[tuple] = []
    episodes: list[tuple] = []
    for start in range(0, len(wanted), MAX_PARTS):
        parts = [f"season/{n}" for n in wanted[start : start + MAX_PARTS]]
        reply = client.get(f"/tv/{title_id}", append_to_response=",".join(parts))
        if reply is None:
            return -1, [], []
        if reply.status == 404:
            return 404, [], []
        doc = reply.json()
        for part in parts:
            if doc.get(part):
                season, rows = parse_season(title_id, doc[part])
                seasons.append(season)
                episodes.extend(rows)
    return 200, seasons, episodes


def open_pull(path: Path) -> sqlite3.Connection:
    path.parent.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(path, check_same_thread=False)
    db.executescript(SCHEMA)
    have = {row[1] for row in db.execute("PRAGMA table_info(titles)")}
    for name, kind in ADDED_COLUMNS:
        if name not in have:
            db.execute(f"ALTER TABLE titles ADD COLUMN {name} {kind}")
    db.execute("PRAGMA journal_mode=WAL")
    return db


def _store(
    db: sqlite3.Connection,
    kind: str,
    title_id: int,
    status: int,
    row: dict[str, Any] | None,
    counts: Counts,
) -> None:
    if status == 200 and row is not None:
        counts.ok += 1
        marks = ",".join("?" * len(COLUMNS))
        names = ",".join(COLUMNS)
        db.execute(
            f"INSERT OR REPLACE INTO titles ({names}) VALUES ({marks})",
            [row[c] for c in COLUMNS],
        )
    elif status == 404:
        counts.gone += 1
        had = db.execute(
            "DELETE FROM titles WHERE media_type = ? AND id = ?", (kind, title_id)
        ).rowcount
        counts.purged += had
        if kind == "tv":
            db.execute("DELETE FROM seasons WHERE id = ?", (title_id,))
            db.execute("DELETE FROM episodes WHERE id = ?", (title_id,))
            db.execute("DELETE FROM season_log WHERE id = ?", (title_id,))
    else:
        counts.failed += 1
    if status in (200, 404):
        db.execute("INSERT OR REPLACE INTO fetch_log VALUES (?,?,?)", (kind, title_id, status))


def lost_is_systemic(lost: int, total: int) -> bool:
    """True when this run stored too little to be a pull. The one place the ceiling is decided."""
    if total <= 0:
        return False
    floor = min(LOST_FLOOR, total)
    return lost >= floor and lost * 100 >= LOST_PERCENT * total


def pull_titles(
    ctx: Context,
    client: Client,
    work: Iterable[tuple[str, int]],
    db: sqlite3.Connection,
    workers: int,
) -> Counts:
    """Fetches each title on worker threads and writes on this one."""
    todo = list(work)
    tasks: queue.Queue[tuple[str, int] | None] = queue.Queue(maxsize=2000)
    results: queue.Queue[Any] = queue.Queue()
    at = int(ctx.now().timestamp())
    languages = ctx.settings.tmdb.languages

    def worker() -> None:
        while (task := tasks.get()) is not None:
            try:
                results.put((task, *fetch_title(client, *task, languages, at)))
            except StageFailed as e:
                results.put((task, e))
            except Exception as e:
                # An unexpected answer shape raises here. Every task must leave a result, or the
                # collector waits for one that never comes and the job hangs instead of ending.
                results.put((task, e))

    threads = [threading.Thread(target=worker, daemon=True) for _ in range(workers)]
    for t in threads:
        t.start()

    def feeder() -> None:
        for task in todo:
            tasks.put(task)
        for _ in threads:
            tasks.put(None)

    threading.Thread(target=feeder, daemon=True).start()
    counts = client.counts
    unreadable = 0
    lost = 0
    for done in range(1, len(todo) + 1):
        task, *rest = results.get()
        if isinstance(rest[0], StageFailed):
            db.commit()
            raise rest[0]
        if isinstance(rest[0], Exception):
            # An answer this build cannot read counts as a failed fetch, the way an answer that
            # never came does: no fetch log row is written, so a later run asks again and one odd
            # shape cannot stop a whole set. The first is named and the count is said at the end.
            unreadable += 1
            if unreadable == 1:
                kind, title_id = task
                reason = f"{type(rest[0]).__name__}: {rest[0]}"
                ctx.say(f"pull: {kind} {title_id} answered what this build cannot read: {reason}")
            rest = [-1, None]
        if rest[0] == -1:
            # Checked on every lost title, so the build stops at the earliest moment it is clear
            # this run is not storing a catalogue, instead of at the end of the work list. The
            # ceiling only ever grows with `lost`, so this also covers the state the whole run
            # would have ended in.
            lost += 1
            if lost_is_systemic(lost, len(todo)):
                db.commit()
                unanswered = lost - unreadable
                raise StageFailed(
                    f"pull: {lost} of {len(todo)} titles answered nothing this build could store"
                    f" ({unreadable} unreadable, {unanswered} unanswered);"
                    f" {LOST_PERCENT}% is the ceiling, and a run that stored almost nothing must"
                    " not be exported as a new set over yesterday's rows"
                )
        _store(db, *task, *rest, counts)
        if done % 500 == 0:
            db.commit()
            ctx.say(f"pull: {done} of {len(todo)}: {counts.text()}")
    db.commit()
    if unreadable:
        ctx.say(f"pull: {unreadable} answers could not be read and count as failed fetches")
    if lost:
        ctx.say(f"pull: {lost} of {len(todo)} titles stored nothing, under the ceiling")
    return counts


def make_client(ctx: Context) -> Client:
    tmdb = ctx.settings.tmdb
    base = need(tmdb.api_base, "tmdb.api_base")
    if tmdb.token_file:
        token = read_named_secret(tmdb.token_file, tmdb.token_name, "tmdb.token_file")
        return Client(base, token, ctx.transport, Limiter(tmdb.rps), bearer=True)
    key = read_secret(tmdb.key_file, "tmdb.key_file")
    return Client(base, key, ctx.transport, Limiter(tmdb.rps))


def pull_db(ctx: Context) -> Path:
    return ctx.work / "pull.db"


def stale_titles(
    db: sqlite3.Connection,
    cutoff: datetime,
    new_since: str = "",
    new_cutoff: datetime | None = None,
) -> list[tuple[str, int]]:
    """Titles fetched before the cut off, oldest first. Titles that came out since `new_since` have
    a later cut off of their own."""
    rows = db.execute(
        "SELECT media_type, id FROM titles WHERE fetched_at < ?"
        " OR (? <> '' AND release_date >= ? AND fetched_at < ?)"
        " ORDER BY fetched_at, media_type, id",
        (
            int(cutoff.timestamp()),
            new_since,
            new_since,
            int((new_cutoff or cutoff).timestamp()),
        ),
    )
    return [(kind, title_id) for kind, title_id in rows]


def oldest_titles(db: sqlite3.Connection, count: int) -> list[tuple[str, int]]:
    """The titles asked about longest ago."""
    rows = db.execute(
        "SELECT media_type, id FROM titles ORDER BY fetched_at, media_type, id LIMIT ?", (count,)
    )
    return [(kind, title_id) for kind, title_id in rows]


def season_numbers(seasons: int | None) -> range:
    """Specials and every numbered season. One TMDB does not have is left out of its answer."""
    return range(0, max(1, seasons or 1) + 1)


def pull_seasons(
    ctx: Context, client: Client, work: list[tuple[int, int | None]], db: sqlite3.Connection
) -> int:
    """Seasons and episodes of these series, each with its season count. Returns how many kept."""
    at = int(ctx.now().timestamp())
    kept = 0

    def one(series: tuple[int, int | None]) -> tuple[int, int, list[tuple], list[tuple]]:
        title_id, seasons = series
        try:
            return title_id, *fetch_seasons(client, title_id, season_numbers(seasons))
        except StageFailed:
            raise
        except Exception:
            # an answer of another shape counts as no answer, and a later run asks again
            return title_id, -1, [], []

    lost = 0
    with ThreadPoolExecutor(ctx.settings.tmdb.workers) as pool:
        for done, (title_id, status, seasons, episodes) in enumerate(pool.map(one, work), 1):
            if status == 200:
                db.execute("DELETE FROM seasons WHERE id = ?", (title_id,))
                db.execute("DELETE FROM episodes WHERE id = ?", (title_id,))
                db.executemany("INSERT OR REPLACE INTO seasons VALUES (?,?,?,?,?,?,?)", seasons)
                marks = ",".join("?" * 9)
                db.executemany(f"INSERT OR REPLACE INTO episodes VALUES ({marks})", episodes)
                db.execute("INSERT OR REPLACE INTO season_log VALUES (?,?)", (title_id, at))
                kept += 1
            elif status == -1:
                lost += 1
            if done % 500 == 0:
                db.commit()
                ctx.say(f"seasons: {done} of {len(work)}")
    db.commit()
    if lost_is_systemic(lost, len(work)):
        raise StageFailed(
            f"seasons: {lost} of {len(work)} series had no answer this build can read"
        )
    return kept
