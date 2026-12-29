"""Why a title is in the catalogue: proof, from people who do not copy one another.

Six groups can vouch for a title: the people who write encyclopaedias, the archives and databases
that catalogue films, the people who retell a title in their own language, the people who watch, the
boards that rate what is released, and the channels that broadcast series. Each group gives a
title nothing, a sign or a proof. A title goes on the shelves with one proof, or with signs from two
groups. Popularity is not a group: it moves by the day and it favours one language, so it neither
lets a title in nor keeps one out.

Everything here is a pure function of the facts, the settings and the build date.
"""

from __future__ import annotations

import math
import re
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass, field, replace
from datetime import date, timedelta

from ..settings import Bar

NOTHING, SIGN, PROOF = 0, 1, 2
BROWSE, SOON, SEARCH, OUT = "browse", "soon", "search", "out"

# TMDB writes some languages another way than the encyclopaedias do.
EDITIONS_OF = {
    "cn": ("zh-yue", "zh"),
    "zh": ("zh", "zh-yue", "zh-classical"),
    "nb": ("no", "nn"),
    "no": ("no", "nn"),
    "tl": ("tl",),
    "sh": ("sh", "sr", "hr", "bs"),
    "sr": ("sr", "sh"),
    "hr": ("hr", "sh"),
    "bs": ("bs", "sh"),
}
# Words that say a title was not rated. They are not certificates.
NOT_RATED = frozenset({"", "NR", "UR", "UNRATED", "EXEMPT", "NOT RATED"})
# Scripts that say in 20 characters what others say in 60.
_DENSE = re.compile(r"[\u0e00-\u0e7f\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]")


@dataclass(frozen=True)
class Facts:
    """What is known about one title. A missing fact is empty and never counts as good news."""

    kind: str
    id: int
    language: str = ""
    date: str = ""
    status: str = ""
    runtime: int = 0
    adult: bool = False
    extra: bool = False
    poster: bool = False
    told: bool = False
    votes: int = 0
    rating: float = 0.0
    editions: frozenset[str] = frozenset()
    awards: int = 0
    catalogues: int = 0
    tongues: int = 0
    certificates: Mapping[str, str] = field(default_factory=dict)
    shops: frozenset[str] = frozenset()
    networks: tuple[str, ...] = ()
    episodes: int = 0
    item: str = ""
    imdb: str = ""

    @property
    def key(self) -> tuple[str, int]:
        return self.kind, self.id

    @property
    def day(self) -> date | None:
        try:
            return date.fromisoformat(self.date)
        except ValueError:
            return None

    @property
    def decade(self) -> int:
        return int(self.date[:3]) * 10 if self.date[:4].isdigit() else 0


@dataclass(frozen=True)
class Norms:
    """What is usual, learned from the titles themselves on every build.

    `votes` holds the votes a known title of one kind, language and decade usually has. `hollow`
    names the encyclopaedia editions whose articles say nothing about a title. `networks` holds how
    many series of a channel are vouched for by others, and how many it has.
    """

    votes: Mapping[tuple[str, str, int], float] = field(default_factory=dict)
    hollow: frozenset[str] = frozenset()
    networks: Mapping[str, tuple[int, int]] = field(default_factory=dict)
    fallback: float = math.inf

    def usual_votes(self, facts: Facts) -> float:
        """The nearest group that is large enough: language and decade, then decade, then kind."""
        for key in (
            (facts.kind, facts.language, facts.decade),
            (facts.kind, "", facts.decade),
            (facts.kind, "", 0),
        ):
            if key in self.votes:
                return self.votes[key]
        return self.fallback


@dataclass(frozen=True)
class Verdict:
    shelf: str
    stage: str
    score: float
    reasons: tuple[str, ...]


def long_enough(text: str, bar: Bar) -> bool:
    """A story one can choose a title by."""
    text = text.strip()
    return len(text) >= (bar.min_story_dense if _DENSE.search(text) else bar.min_story)


def own_article(facts: Facts) -> bool:
    return any(e in facts.editions for e in EDITIONS_OF.get(facts.language, (facts.language,)))


def counted(facts: Facts, norms: Norms, bar: Bar) -> int:
    return len(facts.editions - norms.hollow - frozenset(bar.twin_editions))


def boards(facts: Facts) -> int:
    return sum(1 for word in facts.certificates.values() if word.strip().upper() not in NOT_RATED)


def shops(facts: Facts, bar: Bar) -> int:
    return len(facts.shops - frozenset(bar.ignored_services))


def articles_level(facts: Facts, norms: Norms, bar: Bar) -> tuple[int, str]:
    count = counted(facts, norms, bar)
    own = own_article(facts)
    if not count:
        return NOTHING, ""
    words = f"articles:{count}" + (":own" if own else "")
    if count >= (bar.film_articles if facts.kind == "movie" else bar.series_articles):
        return PROOF, words
    return SIGN, words


def catalogue_level(facts: Facts, bar: Bar) -> tuple[int, str]:
    """Film archives and databases that list the title. Each country has its own, so this speaks
    for films few write about in English. Machines copy such lists too, so it takes many to be a
    sign and no number is a proof."""
    if facts.catalogues >= bar.catalogues:
        return SIGN, f"catalogues:{facts.catalogues}"
    return NOTHING, ""


def translation_level(facts: Facts, bar: Bar) -> tuple[int, str]:
    """Languages in which somebody wrote down the story. Nobody translates what nobody looks up."""
    if facts.tongues >= bar.tongues_sign:
        level = PROOF if facts.tongues >= bar.tongues_proof else SIGN
        return level, f"languages:{facts.tongues}"
    return NOTHING, ""


def audience_level(facts: Facts, norms: Norms, bar: Bar) -> tuple[int, str]:
    usual = norms.usual_votes(facts)
    if facts.votes >= max(bar.votes_proof_least, bar.audience_proof * usual):
        return PROOF, f"audience:{facts.votes}/{usual:.0f}"
    if facts.votes >= max(bar.votes_sign_least, bar.audience_sign * usual):
        return SIGN, f"audience:{facts.votes}/{usual:.0f}"
    return NOTHING, ""


def release_level(facts: Facts, bar: Bar) -> tuple[int, str]:
    """Age boards of several countries are a proof. Two are a sign, and one is when the title can
    also be watched somewhere. A shop alone says nothing: anybody can sell their own film."""
    rated = boards(facts)
    if rated >= (bar.film_boards if facts.kind == "movie" else bar.series_boards):
        return PROOF, f"boards:{rated}"
    if rated >= 2 or (rated and shops(facts, bar)):
        return SIGN, f"boards:{rated}"
    return NOTHING, ""


def broadcast_level(facts: Facts, norms: Norms, bar: Bar, itself: bool = False) -> tuple[int, str]:
    """A channel counts when most of its other series are vouched for by somebody else. It is only
    ever a sign, because it speaks about the channel and not about this series. `itself` says that
    this series is one of those counted, so it does not vouch for itself."""
    if facts.kind != "tv" or facts.episodes < bar.min_episodes:
        return NOTHING, ""
    best, name = 0.0, ""
    for network in facts.networks:
        good, held = norms.networks.get(network, (0, 0))
        good, held = good - itself, held - 1
        if held >= bar.network_series and good / held > best:
            best, name = good / held, network
    if best >= bar.network_record:
        return SIGN, f"channel:{name}"
    return NOTHING, ""


Level = tuple[int, str]


def about_itself(facts: Facts, norms: Norms, bar: Bar) -> dict[str, Level]:
    """The groups that speak about the title and not about who showed it."""
    return {
        "articles": articles_level(facts, norms, bar),
        "catalogues": catalogue_level(facts, bar),
        "translation": translation_level(facts, bar),
        "audience": audience_level(facts, norms, bar),
        "release": release_level(facts, bar),
    }


def levels(facts: Facts, norms: Norms, bar: Bar) -> dict[str, Level]:
    found = about_itself(facts, norms, bar)
    found["broadcast"] = broadcast_level(facts, norms, bar, vouched(found))
    if bar.count_awards and facts.awards:
        found["award"] = (PROOF, f"award:{facts.awards}")
    if bar.services and facts.shops & frozenset(bar.services):
        found["service"] = (PROOF, "service")
    return found


def vouched(found: Mapping[str, Level]) -> bool:
    strengths = [level for level, _ in found.values()]
    return PROOF in strengths or sum(1 for s in strengths if s) >= 2


def score_of(facts: Facts, norms: Norms, bar: Bar) -> float:
    """How strongly the proof speaks, 0 to 1. Each group closes part of the doubt that is left, so
    two kinds of proof beat more of one kind. Every scale is a logarithm: the tenth article says
    less than the second."""

    def part(value: float, full: float) -> float:
        return min(1.0, math.log1p(max(0.0, value)) / math.log1p(full))

    against_peers = facts.votes / max(norms.usual_votes(facts), float(bar.votes_sign_least))
    parts = [
        part(counted(facts, norms, bar), bar.full_articles),
        part(max(0, facts.catalogues - bar.catalogues // 2), bar.full_catalogues),
        part(against_peers, bar.full_audience),
        part(boards(facts) + min(1, shops(facts, bar)), bar.full_boards),
    ]
    if bar.count_awards:
        parts.append(part(facts.awards, 4))
    doubt = 1.0
    for value in parts:
        doubt *= 1.0 - bar.trust * value
    return round((1.0 - doubt) / (1.0 - (1.0 - bar.trust) ** len(parts)), 4)


def settled_rating(facts: Facts, bar: Bar) -> float:
    """The rating pulled to the middle while few have voted."""
    weight = bar.rating_weight
    return (facts.votes * facts.rating + weight * bar.rating_middle) / (facts.votes + weight)


def judge(facts: Facts, norms: Norms, bar: Bar, as_of: date) -> Verdict:
    """Where one title goes, and every reason for it."""
    found = levels(facts, norms, bar)
    reasons = tuple(words for level, words in found.values() if level)
    score = score_of(facts, norms, bar)

    def to(shelf: str, stage: str, *more: str) -> Verdict:
        return Verdict(shelf, stage, score, (*reasons, *more))

    if facts.adult:
        return to(OUT, "adult", "adult")
    strengths = [level for level, _ in found.values()]
    best = max(strengths)
    signs = sum(1 for s in strengths if s)
    judged = facts.votes >= bar.bad_votes and facts.rating > 0
    known_bad = judged and settled_rating(facts, bar) < bar.bad_rating
    if known_bad and found["articles"][0] < PROOF:
        return to(OUT, "bad", "bad")
    if not facts.poster:
        return to(SEARCH, "bare", "no poster")
    if not facts.told:
        return to(SEARCH, "bare", "no story")

    day = facts.day
    if day and day > as_of:
        if day <= as_of + timedelta(days=bar.upcoming_days) and signs:
            return to(SOON, "upcoming", "upcoming")
        return to(SEARCH, "upcoming", "too early")
    if facts.kind == "movie" and facts.status and facts.status != "Released" and not day:
        return to(SEARCH, "unreleased", "not released")

    if facts.extra and best < PROOF:
        return to(SEARCH, "extra", "an extra")
    if facts.kind == "movie" and 0 < facts.runtime < bar.min_runtime:
        # a short needs more behind it than a feature
        if best == PROOF and signs >= 2:
            return to(BROWSE, "proof")
        return to(SEARCH, "form", "short")
    if facts.kind == "movie" and not facts.runtime and not facts.item and best < PROOF:
        # a film nobody timed and no encyclopaedia knows of is most often a short
        return to(SEARCH, "form", "no running time")

    if vouched(found):
        return to(BROWSE, "proof")
    new = day is not None and day >= as_of - timedelta(days=bar.grace_days)
    if new and signs:
        return to(BROWSE, "grace", "new")
    return to(SEARCH, "proof", "one sign" if signs else "no proof")


# What is usual, learned from the titles.


def _median(values: list[int]) -> float:
    ordered = sorted(values)
    middle = len(ordered) // 2
    return (ordered[middle] + ordered[~middle]) / 2


def usual_votes(titles: Iterable[Facts], hollow: frozenset[str], bar: Bar) -> dict:
    """The middle vote count of titles an encyclopaedia covers, per kind, language and decade.

    Votes never decide who is in these groups, so a language with few voters gets a low bar by
    fact and not by favour.
    """
    groups: dict[tuple[str, str, int], list[int]] = {}
    plain = Norms(hollow=hollow)
    for facts in titles:
        if not articles_level(facts, plain, bar)[0]:
            continue
        for key in {
            (facts.kind, facts.language, facts.decade),
            (facts.kind, "", facts.decade),
            (facts.kind, "", 0),
        }:
            groups.setdefault(key, []).append(facts.votes)
    return {key: _median(held) for key, held in groups.items() if len(held) >= bar.cell_titles}


def edition_rise(titles: Iterable[Facts], bar: Bar) -> dict[str, tuple[float, int]]:
    """How much more readily an edition covers a famous title than a lesser one, as an odds ratio,
    and how many titles it covers.

    People write about what they know, so every edition written by people covers a title with many
    other articles far more often than one with a few. An edition a machine filled in from a list
    covers both alike, about 1, and its article says nothing about the title. Titles in the
    edition's own language are left out: there it covers the lesser ones too, and rightly.
    """
    totals: dict[int, int] = {}
    own_titles: dict[tuple[str, int], int] = {}
    covered: dict[str, dict[int, int]] = {}
    for facts in titles:
        size = len(facts.editions)
        if not size:
            continue
        totals[size] = totals.get(size, 0) + 1
        own = frozenset(EDITIONS_OF.get(facts.language, (facts.language,)))
        for edition in own:
            own_titles[edition, size] = own_titles.get((edition, size), 0) + 1
        for edition in facts.editions - own:
            by_size = covered.setdefault(edition, {})
            by_size[size] = by_size.get(size, 0) + 1
    low, high = bar.lesser_articles, bar.famous_articles
    out = {}
    for edition, by_size in covered.items():
        odds = []
        for least, most in ((high, math.inf), (low, high)):
            # with the edition itself among its articles a title has one more than its others
            has = sum(n for size, n in by_size.items() if least <= size - 1 < most)
            lacks = sum(
                n - own_titles.get((edition, size), 0) - by_size.get(size, 0)
                for size, n in totals.items()
                if least <= size < most
            )
            odds.append((has + 0.5) / (lacks + 0.5))
        out[edition] = (odds[0] / odds[1], sum(by_size.values()))
    return out


def hollow_editions(titles: Iterable[Facts], bar: Bar) -> frozenset[str]:
    return frozenset(
        edition
        for edition, (rise, count) in edition_rise(titles, bar).items()
        if count >= bar.edition_titles and rise < bar.min_rise
    )


def network_records(titles: Iterable[Facts], norms: Norms, bar: Bar) -> dict[str, tuple[int, int]]:
    """Per channel, how many of its series others vouch for. Channels named as ignored services
    are left out."""
    found: dict[str, list[int]] = {}
    for facts in titles:
        if facts.kind != "tv":
            continue
        good = vouched(about_itself(facts, norms, bar))
        for network in set(facts.networks) - set(bar.ignored_services):
            tally = found.setdefault(network, [0, 0])
            tally[0] += good
            tally[1] += 1
    return {name: (good, held) for name, (good, held) in found.items()}


def learn(titles: Callable[[], Iterable[Facts]], bar: Bar) -> Norms:
    """Reads the titles a few times and returns what is usual among them."""
    hollow = hollow_editions(titles(), bar) | frozenset(bar.hollow_editions)
    norms = Norms(usual_votes(titles(), hollow, bar), hollow, {}, bar.usual_votes)
    return replace(norms, networks=network_records(titles(), norms, bar))


# One title, two entries.


def duplicates(titles: Iterable[tuple[Facts, Verdict]]) -> dict[tuple[str, int], tuple[str, int]]:
    """Entries that are the same work as a better known one: the same encyclopaedia item or the
    same film database id. A shared name proves nothing and is never used."""
    groups: dict[str, list[tuple[Facts, Verdict]]] = {}
    for facts, verdict in titles:
        for name in (facts.item, facts.imdb):
            if name:
                groups.setdefault(name, []).append((facts, verdict))
    lost: dict[tuple[str, int], tuple[str, int]] = {}
    for held in groups.values():
        if len(held) < 2:
            continue
        held.sort(key=lambda t: (t[1].shelf != BROWSE, -t[0].votes, -t[1].score, t[0].key))
        best = held[0][0].key
        for facts, _ in held[1:]:
            if facts.key != best:
                lost.setdefault(facts.key, best)
    return {key: best for key, best in lost.items() if best not in lost}
