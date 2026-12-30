"""Settings come from one TOML file. A missing setting turns its feature off and says so.

Nothing here holds an address, a key or an owner value. `config/settings.example.toml` lists every
setting with an empty value.
"""

from __future__ import annotations

import tomllib
from dataclasses import dataclass, field, fields
from pathlib import Path
from typing import Any

from .errors import FeatureOff, StageFailed


@dataclass(frozen=True)
class Paths:
    work: str = "build/work"
    out: str = "build/out"


@dataclass(frozen=True)
class Tmdb:
    api_base: str = ""
    exports_base: str = ""
    key_file: str = ""
    # A read token instead of a key, sent as a header, from a file of `NAME=value` lines.
    token_file: str = ""
    token_name: str = ""
    languages: tuple[str, ...] = ("en-US",)
    rps: float = 30.0
    workers: int = 24
    # TMDB lets nobody keep an answer for longer than six months. Titles are asked about again
    # from `refresh_after` days, so none is lost on the day it turns too old.
    refresh_days: int = 180
    refresh_after: int = 150
    # A title that is still new is asked about again this often.
    refresh_new: int = 30


@dataclass(frozen=True)
class Evidence:
    """Wikidata, asked before TMDB: which titles have articles and awards."""

    wikidata_endpoint: str = ""
    user_agent: str = ""
    refresh_days: int = 30
    workers: int = 2
    # The share of a list or of its batches that may go missing before a run counts as failed.
    most_lost: float = 0.1


@dataclass(frozen=True)
class Bar:
    """What it takes to be on the shelves. Reasons and measurements are in `docs/bar.md`."""

    # A story of this many characters, or of this many in Chinese, Japanese, Korean or Thai.
    min_story: int = 60
    min_story_dense: int = 20
    min_runtime: int = 40
    min_episodes: int = 2
    # Encyclopaedia editions that prove a title alone. Fewer are a sign.
    film_articles: int = 3
    series_articles: int = 5
    # Editions known to be filled by machine. The build finds others by itself.
    hollow_editions: tuple[str, ...] = ()
    # Editions that repeat another one of the same language.
    twin_editions: tuple[str, ...] = ("simple",)
    # An edition is machine made when it covers famous titles hardly more readily than lesser ones.
    min_rise: float = 1.5
    edition_titles: int = 100
    lesser_articles: int = 3
    famous_articles: int = 9
    # Film archives and databases that list a title, for a sign.
    catalogues: int = 15
    # Languages with a story, among those `tmdb.languages` keeps. The numbers are for its seventeen.
    tongues_sign: int = 4
    tongues_proof: int = 9
    # Votes, as a share of what a known title of its kind, language and decade usually has.
    audience_proof: float = 1.0
    audience_sign: float = 0.25
    votes_proof_least: int = 10
    votes_sign_least: int = 3
    cell_titles: int = 20
    # The middle vote count until a build holds enough titles to know better.
    usual_votes: float = 10.0
    # A build that shelves this share fewer titles than the set in service stops.
    most_lost: float = 0.2
    # Age boards that prove a title alone. Channels rate their own series, so those need more.
    film_boards: int = 2
    series_boards: int = 4
    network_record: float = 0.6
    network_series: int = 5
    # New titles need one sign and not two for this long.
    grace_days: int = 180
    upcoming_days: int = 180
    # A title this many people rated this badly is left out, unless it is famous for it.
    bad_votes: int = 20
    bad_rating: float = 4.0
    rating_middle: float = 6.0
    rating_weight: float = 10.0
    # What a title in a row is rated at least, once its rating is settled. The server's own number.
    row_rating: float = 5.0
    # The score, 0 to 1: the values at which a group says all it can, and how far one is trusted.
    full_articles: int = 30
    full_catalogues: int = 40
    full_audience: float = 20.0
    full_boards: int = 12
    trust: float = 0.7
    # Awards count as proof. Paid services that count as proof, none until the operator names them,
    # and services a build must not read at all.
    count_awards: bool = True
    services: tuple[str, ...] = ()
    ignored_services: tuple[str, ...] = ()


@dataclass(frozen=True)
class Embed:
    backend: str = "hashing"
    model: str = ""
    dimensions: int = 1024
    endpoint: str = ""
    key_file: str = ""
    device: str = ""
    batch_size: int = 128
    max_length: int = 384


@dataclass(frozen=True)
class Group:
    method: str = "auto"
    seed: int = 7


@dataclass(frozen=True)
class Name:
    endpoint: str = ""
    model: str = ""
    key_file: str = ""


@dataclass(frozen=True)
class Reviews:
    vectors: str = ""
    keys: str = ""


@dataclass(frozen=True)
class Open:
    wikidata_endpoint: str = ""
    tvmaze_api_base: str = ""
    tvmaze_rps: float = 1.9
    user_agent: str = ""
    titles: int = 1000
    min_links: int = 2


@dataclass(frozen=True)
class Sign:
    key_file: str = ""
    public_key_file: str = ""


@dataclass(frozen=True)
class Export:
    removed_rows: str = ""
    awards_file: str = ""
    marks_file: str = ""
    reasons_file: str = ""


@dataclass(frozen=True)
class Contract:
    schema_dir: str = ""


@dataclass(frozen=True)
class Age:
    # A set is built every week, and no answer of TMDB may be older than six months when served.
    set_days: int = 15
    title_days: int = 180
    popularity_hours: int = 36
    fresh_hours: int = 12


@dataclass(frozen=True)
class Settings:
    paths: Paths = field(default_factory=Paths)
    tmdb: Tmdb = field(default_factory=Tmdb)
    evidence: Evidence = field(default_factory=Evidence)
    bar: Bar = field(default_factory=Bar)
    embed: Embed = field(default_factory=Embed)
    group: Group = field(default_factory=Group)
    name: Name = field(default_factory=Name)
    reviews: Reviews = field(default_factory=Reviews)
    open: Open = field(default_factory=Open)
    sign: Sign = field(default_factory=Sign)
    export: Export = field(default_factory=Export)
    contract: Contract = field(default_factory=Contract)
    age: Age = field(default_factory=Age)


SECTIONS: dict[str, type] = {
    "paths": Paths,
    "tmdb": Tmdb,
    "evidence": Evidence,
    "bar": Bar,
    "embed": Embed,
    "group": Group,
    "name": Name,
    "reviews": Reviews,
    "open": Open,
    "sign": Sign,
    "export": Export,
    "contract": Contract,
    "age": Age,
}


def _section(cls: type, raw: dict[str, Any], name: str) -> Any:
    known = {f.name: f for f in fields(cls)}
    unknown = sorted(set(raw) - set(known))
    if unknown:
        raise StageFailed(f"settings: unknown key in [{name}]: {', '.join(unknown)}")
    values = {k: tuple(v) if isinstance(v, list) else v for k, v in raw.items()}
    return cls(**values)


def load(path: str | Path | None) -> Settings:
    """Reads the file. No path means every default, so every outside feature is off."""
    if path is None:
        return Settings()
    try:
        with open(path, "rb") as f:
            raw = tomllib.load(f)
    except OSError as e:
        raise StageFailed(f"settings: cannot read {path}: {e.strerror}") from e
    except tomllib.TOMLDecodeError as e:
        raise StageFailed(f"settings: {path} is not valid TOML: {e}") from e
    unknown = sorted(set(raw) - set(SECTIONS))
    if unknown:
        raise StageFailed(f"settings: unknown section: {', '.join(unknown)}")
    return Settings(**{k: _section(SECTIONS[k], v, k) for k, v in raw.items()})


class Secret:
    """A value that never prints. `reveal` is the only way to read it."""

    __slots__ = ("_value",)

    def __init__(self, value: str) -> None:
        self._value = value

    def reveal(self) -> str:
        return self._value

    def __repr__(self) -> str:
        return "<hidden>"

    __str__ = __repr__


def read_secret(path: str, setting: str) -> Secret:
    """Reads a key from its file. Only a step that needs the key calls this."""
    if not path:
        raise FeatureOff(f"{setting} is not set")
    try:
        text = Path(path).expanduser().read_text(encoding="utf-8").strip()
    except OSError as e:
        raise StageFailed(f"{setting}: cannot read the key file: {e.strerror}") from e
    if not text:
        raise StageFailed(f"{setting}: the key file is empty")
    return Secret(text)


def read_named_secret(path: str, name: str, setting: str) -> Secret:
    """One value of a file of `NAME=value` lines, or the whole file when no name is given."""
    text = read_secret(path, setting)
    if not name:
        return text
    for line in text.reveal().splitlines():
        held, _, value = line.strip().removeprefix("export ").partition("=")
        if held.strip() == name and value.strip():
            return Secret(value.strip().strip("\"'"))
    raise StageFailed(f"{setting}: the file holds no value of that name")


def need(value: str, setting: str) -> str:
    """Returns a setting, or turns the feature off when it is empty."""
    if not value:
        raise FeatureOff(f"{setting} is not set")
    return value
