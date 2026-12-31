#!/usr/bin/env python3
"""Measure this server: requests a second, how long one takes, what each costs in processor time,
and the memory the server holds.

    uv run --project data python platform/tools/bench_server.py data  --from SET --to DIR [--copies N]
    uv run --project data python platform/tools/bench_server.py users --database URL --data DIR
    uv run --project data python platform/tools/bench_server.py run   --database URL --data DIR \\
        --server target/release/server [--label NAME] [--only home,count] [--viewers 100] [--each 2]

`data` copies a built set and signs it with a key made on the spot. It adds episodes when the set
has none, and with `--copies` it repeats every title under new ids, to stand for a larger
catalogue. `users` fills an empty, migrated database with viewers who have lists, ratings and
history. The database must be one made for this: its name has to start with `bench`. `run` leaves it
as it is and works on a new copy each time: the load sends the same operation ids on every run, and
a store that has seen them changes nothing, so a second run on one database would do far less work.

What a request costs the processor decides what a rented server costs. It is shown as time and as
millions of instructions (MI). Time changes with whatever else the machine is doing and the count
hardly does, so two servers are compared by the count. Requests a second says little here: the load
runs on the same machine.
"""

from __future__ import annotations

import argparse
import base64
import contextlib
import ctypes
import hashlib
import json
import os
import random
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import time
import urllib.request
from collections.abc import Iterator
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

HERE = Path(__file__).resolve()
ROOT = HERE.parents[2]
LISTEN = "127.0.0.1:18450"
VIEWERS = 200
TOP_BIT = 1 << 31
ID_STEP = 5_000_000
"""Ids of a copy start this far above the ids of the one before it."""

# One viewer's evening, in order. A line is `name method path [body]`; bench_load.rs says how the marks
# are filled in. The player reports its position every 30 seconds, so a real evening holds many more
# of those lines: an hour of watching is 120 of them.
POSITION = """\
position POST /v1/commands {"ops":[{"op_id":"b{n}","age_ms":0,"command":"position",\
"title":"movie:{hold:%(films)s}","position_s":{pick:%(seconds)s},"duration_s":6000}]}
"""
EVENING = f"""\
profiles GET /v1/profiles
settings GET /v1/profiles/me/settings
nav GET /v1/nav
home GET /v1/screens/home
count GET /v1/notifications/count
changes_all GET /v1/changes
films GET /v1/screens/films
title_film GET /v1/titles/movie/{{pick:%(films)s}}
title_film GET /v1/titles/movie/{{pick:%(films)s}}
series GET /v1/screens/series
title_series GET /v1/titles/tv/{{pick:%(series)s}}
season GET /v1/titles/tv/{{pick:%(series)s}}/seasons/1
list POST /v1/commands {{"ops":[{{"op_id":"b{{n}}","age_ms":0,"command":"list",\
"title":"movie:{{pick:%(films)s}}","in_list":{{pick:true|false}}}}]}}
mine GET /v1/screens/mine
home GET /v1/screens/home
genre GET /v1/screens/genre?genre={{pick:%(genres)s}}
title_series GET /v1/titles/tv/{{pick:%(series)s}}
season GET /v1/titles/tv/{{pick:%(series)s}}/seasons/1
suggest GET /v1/search/suggest?q=
search GET /v1/search?q={{pick:%(words)s}}
search GET /v1/search?q={{pick:%(words)s}}
title_film GET /v1/titles/movie/{{hold:%(films)s}}
{POSITION * 4}\
changes GET /v1/changes?cursor=1000000
home GET /v1/screens/home
count GET /v1/notifications/count
title_film GET /v1/titles/movie/{{hold:%(films)s}}
{POSITION * 4}\
changes GET /v1/changes?cursor=1000000
nav GET /v1/nav
home GET /v1/screens/home
count GET /v1/notifications/count
new GET /v1/screens/new
genre GET /v1/screens/genre?genre={{pick:%(genres)s}}
title_series GET /v1/titles/tv/{{pick:%(series)s}}
title_series GET /v1/titles/tv/{{pick:%(series)s}}
season GET /v1/titles/tv/{{pick:%(series)s}}/seasons/1
suggest GET /v1/search/suggest?q=
search GET /v1/search?q={{pick:%(words)s}}
search GET /v1/search?q={{pick:%(words)s}}
changes GET /v1/changes?cursor=1000000
"""


def token_of(viewer: int) -> str:
    return f"bench-viewer-token-{viewer:05d}"


def sha(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def psql(url: str, sql: str) -> str:
    done = subprocess.run(
        [
            os.environ.get("PSQL", "psql"),
            url,
            "-v",
            "ON_ERROR_STOP=1",
            "-qAt",
            "-f",
            "-",
        ],
        input=sql,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode:
        sys.exit(done.stderr)
    return done.stdout


# --- a set to measure on


def repeat_titles(db: sqlite3.Connection, copies: int) -> None:
    names = [row[1] for row in db.execute("PRAGMA table_info(titles)")]
    picked = {
        "id": "id + :step",
        "tmdb_id": "tmdb_id + :step",
        "title": "title || ' ' || :copy",
        "popularity": "popularity * :less",
    }
    into, values = ", ".join(names), ", ".join(picked.get(name, name) for name in names)
    (last,) = db.execute("SELECT max(tmdb_id) FROM titles").fetchone()
    for copy in range(1, copies):
        at = {
            "step": copy * ID_STEP,
            "copy": copy + 1,
            "less": 0.97**copy,
            "last": last,
        }
        db.execute(
            f"INSERT INTO titles ({into}) SELECT {values} FROM titles WHERE tmdb_id <= :last",
            at,
        )
        db.execute(
            "INSERT INTO catalog_fts (id, title, overview, genres, director) "
            f"SELECT id + {copy * ID_STEP}, title || ' {copy + 1}', overview, genres, director "
            f"FROM catalog_fts WHERE (id & {TOP_BIT - 1}) <= {last}"
        )


def add_episodes(db: sqlite3.Connection) -> None:
    db.executescript("""
        CREATE TEMP TABLE count10 AS WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1
          FROM c WHERE n < 10) SELECT n FROM c;
        INSERT INTO seasons SELECT 'tv', tmdb_id, s.n, 'Season ' || s.n, '', '2020-01-0' || s.n,
          NULL, 10 FROM titles, (SELECT 1 AS n UNION SELECT 2) s WHERE media_type = 'tv';
        INSERT INTO episodes SELECT 'tv', tmdb_id, s.n, e.n, 'Episode ' || e.n,
          substr(coalesce(overview, ''), 1, 240), '2020-01-01', '/still.jpg', 45, 7.0
          FROM titles, (SELECT 1 AS n UNION SELECT 2) s, count10 e WHERE media_type = 'tv';
    """)


def repeat_vectors(folder: Path, copies: int, dims: int) -> int:
    keys = (folder / "vectors.keys").read_bytes()
    rows = (folder / "vectors.bin").read_bytes()
    width = dims * 2
    found = [
        (int.from_bytes(keys[at * 4 : at * 4 + 4], "little"), at)
        for at in range(len(keys) // 4)
    ]
    whole = sorted(
        (key + copy * ID_STEP, at) for copy in range(copies) for key, at in found
    )
    with (folder / "vectors.keys").open("wb") as file:
        file.write(b"".join(key.to_bytes(4, "little") for key, _ in whole))
    with (folder / "vectors.bin").open("wb") as file:
        for _, at in whole:
            file.write(rows[at * width : (at + 1) * width])
    return len(whole)


def make_data(args: argparse.Namespace) -> None:
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    source, to = Path(args.source), Path(args.to)
    if to.exists():
        sys.exit(f"{to} exists")
    shutil.copytree(source, to)
    manifest = json.loads((to / "manifest.json").read_text())
    db = sqlite3.connect(to / "catalog.db")
    db.execute("PRAGMA synchronous = OFF")
    if args.copies > 1:
        repeat_titles(db, args.copies)
        manifest["row_count"] = repeat_vectors(to, args.copies, manifest["dimensions"])
    if not db.execute("SELECT 1 FROM episodes LIMIT 1").fetchone():
        add_episodes(db)
    db.commit()
    db.close()
    for part in manifest["files"].values():
        path = to / part["path"]
        part["bytes"], part["sha256"] = path.stat().st_size, sha(path)
    text = json.dumps(manifest, indent=1, sort_keys=True).encode()
    (to / "manifest.json").write_bytes(text)
    key = Ed25519PrivateKey.generate()
    public = key.public_key()
    raw = public.public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    signature = {
        "algorithm": "ed25519",
        "key_id": hashlib.sha256(raw).hexdigest()[:16],
        "signature": base64.b64encode(key.sign(text)).decode(),
    }
    (to / "manifest.sig").write_text(json.dumps(signature))
    (to / "public.pem").write_bytes(
        public.public_bytes(
            serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo
        )
    )


# --- viewers


def titles_of(data: Path, kind: str, most: int) -> list[int]:
    db = sqlite3.connect(f"file:{data / 'catalog.db'}?mode=ro", uri=True)
    rows = db.execute(
        "SELECT tmdb_id FROM catalog WHERE media_type = ? ORDER BY popularity DESC LIMIT ?",
        (kind, most),
    )
    return [row[0] for row in rows]


def bench_name(url: str) -> str:
    name = urlsplit(url).path.lstrip("/")
    if not re.fullmatch(r"bench[a-z0-9_]*", name):
        sys.exit("the name of the database has to start with `bench`")
    return name


def renamed(url: str, name: str) -> str:
    return urlunsplit(urlsplit(url)._replace(path=f"/{name}"))


@contextlib.contextmanager
def fresh_copy(url: str) -> Iterator[str]:
    """The address of a new copy of this database, which is gone afterwards."""
    name = bench_name(url)
    copy, server = f"{name}_run", renamed(url, "postgres")
    drop = f"drop database if exists {copy} with (force);"
    # Each on its own: neither may stand in a transaction with another.
    psql(server, drop)
    psql(server, f"create database {copy} template {name};")
    try:
        yield renamed(url, copy)
    finally:
        psql(server, drop)


def add_viewers(args: argparse.Namespace) -> None:
    bench_name(args.database)
    dice, data = random.Random(7), Path(args.data)
    films, series = titles_of(data, "movie", 1500), titles_of(data, "tv", 800)
    weights = json.dumps({"Drama": 0.9, "Comedy": 0.6, "Thriller": 0.5, "Crime": 0.3})
    sql = ["begin;"]
    for viewer in range(VIEWERS):
        token = hashlib.sha256(token_of(viewer).encode()).hexdigest()
        user, profile, session = (
            f"00000000-0000-4000-800{part}-{viewer:012d}" for part in ("a", "b", "c")
        )
        far = "now() + interval '300 days'"
        sql.append(
            f"insert into auth.users (id, email) values ('{user}', "
            f"'viewer{viewer}@bench.test');"
        )
        sql.append(
            "insert into profiles (id, user_id, name, is_main) values "
            f"('{profile}', '{user}', 'Viewer', true);"
        )
        sql.append(f"insert into profile_limits (profile_id) values ('{profile}');")
        sql.append(
            f"insert into profile_library (profile_id, seq) values ('{profile}', 1000);"
        )
        sql.append(
            "insert into profile_taste (profile_id, genre_weights, taste_version) values "
            f"('{profile}', '{weights}', 3);"
        )
        sql.append(
            "insert into device_sessions (id, user_id, access_hash, access_expires_at, "
            "refresh_current, refresh_next, refresh_salt, active_profile, entered_at, "
            f"consent_personal, last_seen_at, created_at) values ('{session}', '{user}', "
            f"'\\x{token}', {far}, sha256('a{viewer}'), sha256('b{viewer}'), 's', '{profile}', "
            "now(), true, now(), now());"
        )
        for at, title in enumerate(dice.sample(films, 40)):
            rating = ("'up'", "'love'", "null", "null")[at % 4]
            sql.append(
                "insert into title_state (profile_id, kind, title_id, in_list, list_changed_at, "
                f"added_at, rating, rating_changed_at, seq) values ('{profile}', 'movie', {title}, "
                f"{'true' if at < 25 else 'false'}, now(), now() - interval '{at} hours', "
                f"{rating}, now(), {at + 1});"
            )
        watched = [("movie", title, 0, 0) for title in dice.sample(films, 90)]
        watched += [
            ("tv", title, 1, dice.randint(1, 9)) for title in dice.sample(series, 40)
        ]
        dice.shuffle(watched)
        for at, (kind, title, season, episode) in enumerate(watched):
            sql.append(
                "insert into episode_progress (profile_id, kind, title_id, season, episode, "
                f"position_s, duration_s, completed, changed_at, seq) values ('{profile}', "
                f"'{kind}', {title}, {season}, {episode}, {900 + at}, 3000, "
                f"{'false' if at < 12 else 'true'}, now() - interval '{at} hours', {100 + at});"
            )
    sql.append("commit; analyze;")
    psql(args.database, "\n".join(sql))


# --- a run


class Usage(ctypes.Structure):
    """`rusage_info_v4` of macOS, of which only the times and the instructions are read."""

    _fields_ = [
        ("uuid", ctypes.c_uint8 * 16),
        ("user_ns", ctypes.c_uint64),
        ("system_ns", ctypes.c_uint64),
        ("between", ctypes.c_uint64 * 27),
        ("instructions", ctypes.c_uint64),
        ("after", ctypes.c_uint64 * 5),
    ]


Spent = tuple[float, float]


def spent_by(pids: list[int]) -> dict[int, Spent]:
    """Processor seconds, and millions of instructions, each of these processes has spent."""
    spent = {}
    if sys.platform == "darwin":
        library = ctypes.CDLL("/usr/lib/libproc.dylib")
        for pid in pids:
            usage = Usage()
            if library.proc_pid_rusage(pid, 4, ctypes.byref(usage)) == 0:
                seconds = (usage.user_ns + usage.system_ns) / 1e9
                spent[pid] = (seconds, usage.instructions / 1e6)
        return spent
    tick = os.sysconf("SC_CLK_TCK")
    for pid in pids:
        try:
            fields = Path(f"/proc/{pid}/stat").read_text().rpartition(")")[2].split()
        except OSError:
            continue
        spent[pid] = ((int(fields[11]) + int(fields[12])) / tick, 0.0)
    return spent


def spent_since(before: dict[int, Spent], pids: list[int]) -> Spent:
    """What these spent since then. One that was not there yet started from nothing."""
    now = spent_by(pids)
    return tuple(
        sum(spent[at] - before.get(pid, (0.0, 0.0))[at] for pid, spent in now.items())
        for at in (0, 1)
    )


def memory_of(pid: int) -> int:
    shown = subprocess.run(
        ["ps", "-o", "rss=", "-p", str(pid)],
        capture_output=True,
        text=True,
        check=False,
    ).stdout
    return int(shown or 0) // 1024


def store_pids(url: str) -> list[int]:
    name = urlsplit(url).path.lstrip("/")
    found = psql(
        url,
        "select pid from pg_stat_activity "
        f"where datname = '{name}' and pid <> pg_backend_pid();",
    )
    return [int(word) for word in found.split()]


def requests_of(data: Path, only: list[str]) -> list[tuple[str, str]]:
    marks = {
        "genres": "film.action|film.comedies|film.crime|film.anime",
        "films": "|".join(map(str, titles_of(data, "movie", 1500))),
        "series": "|".join(map(str, titles_of(data, "tv", 800))),
        "words": "a|the|star|love|night|man|wom|dar|spi|house|dead+man|amelie|godfather|bre",
        "seconds": "|".join(map(str, range(300, 5000, 30))),
    }
    lines = (EVENING % marks).splitlines()
    return [
        (name, line)
        for line in lines
        if (name := line.split(" ", 1)[0]) and (not only or name in only)
    ]


def wait_until_up(server: subprocess.Popen[bytes]) -> float:
    started = time.monotonic()
    while server.poll() is None:
        try:
            with urllib.request.urlopen(f"http://{LISTEN}/v1/ready", timeout=1):
                return time.monotonic() - started
        except OSError:
            time.sleep(0.05)
    sys.exit("the server stopped before it answered")


def load_program(work: Path) -> Path:
    """bench_load.rs, compiled. It needs nothing but the standard library."""
    source, program = HERE.with_name("bench_load.rs"), work / "load"
    if not program.exists() or program.stat().st_mtime < source.stat().st_mtime:
        subprocess.run(
            ["rustc", "--edition", "2024", "-O", str(source), "-o", str(program)],
            check=True,
        )
    return program


def run(args: argparse.Namespace) -> None:
    with fresh_copy(args.database) as database:
        measure_server(args, database)


def measure_server(args: argparse.Namespace, database: str) -> None:
    data, work = Path(args.data).resolve(), Path(args.work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    load = load_program(work)
    settings = {
        "PATH": os.environ["PATH"],
        "HOME": os.environ["HOME"],
        "SERVER_LISTEN": LISTEN,
        "DATABASE_URL": database,
        "DATA_MANIFEST": str(data / "manifest.json"),
        "DATA_PUBLIC_KEYS": str(data / "public.pem"),
        "INDEX_PATH": str(work / f"{data.name}.index"),
        "STRINGS_DIR": str(ROOT / "strings"),
        "ACCOUNTS_REQUIRED": "true",
        "IMAGE_BASE": "https://images.example.test",
        "BRAND_NAME": "Bench",
        "CLIENT_ADDRESS_HEADER": "x-bench-address",
        "DEV_JSON": "true",
        "TOKIO_WORKER_THREADS": str(args.cores),
        "STREAMS_RAYON_THREADS": str(args.cores),
        **dict(pair.split("=", 1) for pair in args.setting),
    }
    asks = requests_of(data, [name for name in args.only.split(",") if name])
    tokens = work / "tokens"
    tokens.write_text("\n".join(map(token_of, range(args.viewers))))
    with socket.socket() as knock:
        if knock.connect_ex((LISTEN.split(":")[0], int(LISTEN.split(":")[1]))) == 0:
            sys.exit(f"something already answers at {LISTEN}: stop it first")
    log = (work / f"{args.label}.log").open("wb")
    server = subprocess.Popen(
        [args.server, "serve"], env=settings, stdout=log, stderr=log
    )
    shown = []

    rounds_done = 0

    def measure(name: str, lines: list[str], rounds: int = 1, step: int = 0) -> None:
        nonlocal rounds_done
        (work / "requests").write_text("\n".join(lines))
        command = [
            str(load),
            LISTEN,
            str(args.connections),
            str(rounds_done),
            str(rounds),
            str(tokens),
            str(work / "requests"),
            str(step),
        ]
        rounds_done += rounds if step == 0 else 0
        before = spent_by([server.pid, *store_pids(database)])
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        spent = spent_since(before, [server.pid])
        stores_spent = spent_since(before, store_pids(database))
        if done.returncode:
            sys.exit(f"{name}: {done.stderr}")
        parts = [json.loads(line) for line in done.stdout.splitlines()]
        whole = parts[-1] | {"name": name}
        count = max(whole["count"], 1)
        for part, (seconds, instructions) in (
            ("server", spent),
            ("store", stores_spent),
        ):
            whole[f"{part}_us"] = round(seconds / count * 1e6, 1)
            whole[f"{part}_mi"] = round(instructions / count, 3)
        whole["memory_mb"] = memory_of(server.pid)
        shown.append(whole)
        print(
            f"{name:13}{whole['per_second']:>10.0f}{whole['p50_us'] / 1000:>9.2f}"
            f"{whole['p99_us'] / 1000:>9.2f}{whole['server_us'] / 1000:>10.3f}"
            f"{whole['store_us'] / 1000:>10.3f}{whole['server_mi']:>10.2f}"
            f"{whole['store_mi']:>9.2f}{whole['bytes']:>9}{whole['memory_mb']:>8}"
            f"  {whole['failed'] or ''}",
            flush=True,
        )

    try:
        up = wait_until_up(server)
        index = Path(settings["INDEX_PATH"])
        for _ in range(600):
            if index.exists():
                break
            time.sleep(0.1)
        time.sleep(1)
        print(
            f"up in {up:.1f} s, {memory_of(server.pid)} MB, {spent_by([server.pid])[server.pid][0]:.1f} s of work"
        )
        print(
            f"{'':13}{'a second':>10}{'p50 ms':>9}{'p99 ms':>9}{'server ms':>10}{'store ms':>10}"
            f"{'server MI':>10}{'store MI':>9}"
            f"{'bytes':>9}{'MB':>8}"
        )
        # The first evening finds nothing kept. The second is a server that has been up a while.
        whole = [line for _, line in asks]
        measure("evening_cold", whole)
        measure("evening", whole, args.rounds)
        if args.steps:
            # Every viewer goes through one evening together, so each request finds what the one
            # ahead of it left behind, and is measured by itself.
            for step, (name, line) in enumerate(asks, 1):
                measure(name, [line], step=step)
            rounds_done += 1
        if args.each:
            for name, line in dict(asks).items():
                measure(name, [line], args.each)
    finally:
        server.send_signal(signal.SIGINT)
        server.wait(20)
    (work / f"{args.label}.json").write_text(json.dumps(shown, indent=1))


def main() -> None:
    parser = argparse.ArgumentParser(description="Measure the server.")
    kinds = parser.add_subparsers(required=True)
    data = kinds.add_parser("data")
    data.add_argument("--from", dest="source", required=True)
    data.add_argument("--to", required=True)
    data.add_argument("--copies", type=int, default=1)
    data.set_defaults(go=make_data)
    users = kinds.add_parser("users")
    users.set_defaults(go=add_viewers)
    runs = kinds.add_parser("run")
    runs.set_defaults(go=run)
    for part in (users, runs):
        part.add_argument("--database", required=True)
        part.add_argument("--data", required=True)
    runs.add_argument("--server", default=str(ROOT / "target/release/server"))
    runs.add_argument("--work", default=str(ROOT / ".tmp/bench"))
    runs.add_argument("--label", default="now")
    runs.add_argument("--only", default="")
    runs.add_argument("--viewers", type=int, default=100)
    runs.add_argument("--connections", type=int, default=16)
    runs.add_argument("--cores", type=int, default=2)
    runs.add_argument(
        "--rounds", type=int, default=1, help="evenings in a row in the second measure"
    )
    runs.add_argument(
        "--each",
        type=int,
        default=0,
        metavar="ROUNDS",
        help="after the evenings, measure every request alone",
    )
    runs.add_argument(
        "--steps",
        action="store_true",
        help="measure the requests of one evening in turn",
    )
    runs.add_argument("--setting", action="append", default=[], metavar="NAME=VALUE")
    args = parser.parse_args()
    args.go(args)


if __name__ == "__main__":
    main()
