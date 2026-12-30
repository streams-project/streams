"""The bar: what vouches for a title, and what does not."""

import random
from dataclasses import replace
from datetime import date, timedelta

import pytest

from databuild.clean.proof import (
    BROWSE,
    OUT,
    SEARCH,
    SOON,
    Facts,
    Norms,
    duplicates,
    hollow_editions,
    judge,
    learn,
    long_enough,
    network_records,
    usual_votes,
)
from databuild.settings import Bar

AS_OF = date(2026, 11, 5)
BAR = Bar()
NORMS = Norms(
    votes={("movie", "en", 2000): 40.0, ("movie", "ml", 2000): 4.0, ("movie", "", 0): 10.0}
    | {("tv", "", 0): 4.0},
    networks={"Channel": (9, 10), "Open Channel": (2, 10)},
)
FILM = Facts(
    kind="movie",
    id=1,
    language="en",
    date="2004-05-01",
    status="Released",
    runtime=95,
    rating=6.8,
    poster=True,
    told=True,
)
SERIES = replace(FILM, kind="tv", id=2, runtime=0, episodes=12, status="Ended")


def shelf(facts, bar=BAR, norms=NORMS):
    return judge(facts, norms, bar, AS_OF).shelf


def articles(*names):
    return frozenset(names)


SHOP = frozenset({"A Shop"})


@pytest.mark.parametrize(
    ("facts", "wanted"),
    [
        (FILM, SEARCH),
        # one proof
        (replace(FILM, editions=articles("en", "fr", "de")), BROWSE),
        (replace(FILM, votes=40), BROWSE),
        (replace(FILM, certificates={"DE": "12", "FR": "TP"}), BROWSE),
        # one sign
        (replace(FILM, editions=articles("en", "fr")), SEARCH),
        (replace(FILM, votes=39), SEARCH),
        (replace(FILM, certificates={"US": "PG"}, shops=SHOP), SEARCH),
        # signs of two groups
        (replace(FILM, editions=articles("fr"), votes=10), BROWSE),
        (replace(FILM, votes=10, certificates={"US": "PG"}, shops=SHOP), BROWSE),
        # a shop and a word that is no certificate say nothing
        (replace(FILM, editions=articles("fr"), shops=SHOP), SEARCH),
        (replace(FILM, editions=articles("fr"), shops=SHOP, certificates={"US": "NR"}), SEARCH),
        (replace(FILM, editions=articles("fr"), certificates={"US": "PG"}), SEARCH),
    ],
)
def test_a_film_needs_one_proof_or_signs_of_two_groups(facts, wanted):
    assert shelf(facts) == wanted


def test_a_series_needs_more_articles_and_more_boards_than_a_film():
    assert shelf(replace(SERIES, editions=articles("en", "fr", "de"))) == SEARCH
    assert shelf(replace(SERIES, editions=articles("en", "fr", "de", "es", "it"))) == BROWSE
    boards = {"US": "TV-14", "DE": "12", "FR": "10"}
    assert shelf(replace(SERIES, certificates=boards)) == SEARCH
    assert shelf(replace(SERIES, certificates={**boards, "NL": "12"})) == BROWSE


def test_an_audience_is_measured_against_titles_of_its_own_language_and_decade():
    assert shelf(replace(FILM, language="ml", votes=10)) == BROWSE
    assert shelf(replace(FILM, language="en", votes=10)) == SEARCH
    # a language too small to have its own middle takes the one of its kind
    assert NORMS.usual_votes(replace(FILM, language="xx")) == 10.0
    # a handful of votes is never a proof, however few its peers have
    assert shelf(replace(FILM, language="ml", votes=4)) == SEARCH


def test_popularity_is_not_a_fact_the_bar_can_see():
    assert "popularity" not in Facts.__dataclass_fields__


def test_a_channel_vouches_with_its_other_series_and_never_alone():
    on_channel = replace(SERIES, networks=("Channel",))
    assert shelf(on_channel) == SEARCH
    assert shelf(replace(on_channel, editions=articles("ko"))) == BROWSE
    assert shelf(replace(SERIES, networks=("Open Channel",), editions=articles("ko"))) == SEARCH


def test_machine_filled_editions_do_not_count():
    norms = replace(NORMS, hollow=frozenset({"cy"}))
    known = replace(FILM, editions=articles("en", "fr", "cy"))
    assert shelf(known) == BROWSE
    assert shelf(known, norms=norms) == SEARCH
    # the simple edition repeats the English one
    assert shelf(replace(FILM, editions=articles("en", "fr", "simple"))) == SEARCH


def test_an_edition_that_covers_all_titles_alike_is_found_out():
    rng = random.Random(5)
    people = ["en", "fr", "de", "it", "es", "ru", "pt", "nl", "sv", "pl", "ja", "ko", "fi", "he"]
    titles = []
    for i in range(3000):
        fame = rng.random() ** 2
        held = {e for n, e in enumerate(people) if rng.random() < fame * (1.2 - n / 28)}
        if rng.random() < 0.5:
            held.add("bot")
        titles.append(replace(FILM, id=i, language="xx", editions=frozenset(held)))
    assert hollow_editions(titles, BAR) == frozenset({"bot"})


def test_usual_votes_come_from_covered_titles_and_need_a_large_enough_group():
    covered = [replace(FILM, id=i, votes=i, editions=articles("en")) for i in range(21)]
    unknown = [replace(FILM, id=100 + i, votes=0) for i in range(50)]
    held = usual_votes([*covered, *unknown], frozenset(), BAR)
    assert held["movie", "en", 2000] == 10.0
    assert usual_votes(covered[:10], frozenset(), BAR) == {}


def test_a_channels_record_counts_what_others_vouch_for():
    good = replace(SERIES, votes=50, networks=("Channel",))
    titles = [replace(good, id=i) for i in range(3)] + [replace(good, id=9, votes=0)]
    assert network_records(titles, NORMS, BAR) == {"Channel": (3, 4)}
    assert network_records(titles, NORMS, replace(BAR, ignored_services=("Channel",))) == {}


def test_a_new_title_needs_one_sign_for_six_months_and_no_longer():
    def born(days, **more):
        day = (AS_OF - timedelta(days=days)).isoformat()
        return judge(replace(FILM, date=day, **more), NORMS, BAR, AS_OF)

    held = born(180, editions=articles("en"))
    assert (held.shelf, held.stage) == (BROWSE, "grace")
    assert held.reasons == ("articles:1:own", "new")
    assert born(181, editions=articles("en")).shelf == SEARCH
    assert born(10).shelf == SEARCH, "being new is not a reason"
    known = born(10, editions=articles("en", "fr", "de"))
    assert known.stage == "proof", "a title others vouch for owes nothing to its age"


def test_a_title_that_is_not_out_waits_on_its_own_shelf():
    soon = replace(FILM, date="2027-01-10", status="Post Production", editions=articles("en"))
    assert shelf(soon) == SOON
    assert shelf(replace(soon, editions=articles("en", "fr", "de"))) == SOON
    assert shelf(replace(soon, editions=frozenset())) == SEARCH
    assert shelf(replace(soon, date="2028-01-10")) == SEARCH
    assert shelf(replace(soon, date="")) == SEARCH


def test_a_short_needs_more_behind_it_than_a_feature():
    short = replace(FILM, runtime=12)
    assert shelf(replace(short, votes=90)) == SEARCH
    assert shelf(replace(short, votes=90, editions=articles("en"))) == BROWSE
    untimed = replace(FILM, runtime=0, votes=10, editions=articles("en"))
    assert shelf(untimed) == SEARCH
    assert shelf(replace(untimed, votes=90)) == BROWSE
    assert shelf(replace(untimed, item="Q1")) == BROWSE, "it is known as a film, only not timed"


def test_many_catalogues_are_a_sign_and_never_a_proof():
    listed = replace(FILM, catalogues=60)
    assert shelf(listed) == SEARCH
    assert shelf(replace(listed, editions=articles("de"))) == BROWSE
    assert shelf(replace(FILM, catalogues=14, editions=articles("de"))) == SEARCH


def test_a_title_needs_a_poster_and_a_story():
    known = replace(FILM, votes=90)
    assert shelf(replace(known, poster=False)) == SEARCH
    assert shelf(replace(known, told=False)) == SEARCH
    assert not long_enough("Too short.", BAR)
    assert long_enough("この映画が何についての物語かを十分に伝える文章です。", BAR)


def test_what_is_known_to_be_bad_leaves_search_too_unless_it_is_famous():
    bad = replace(FILM, votes=300, rating=2.0)
    assert shelf(bad) == OUT
    assert shelf(replace(bad, editions=articles("en", "fr", "de"))) == BROWSE
    assert shelf(replace(bad, votes=5)) == SEARCH, "five angry people prove nothing"
    assert shelf(replace(FILM, votes=900, rating=9.0, adult=True)) == OUT


def test_a_story_told_in_many_languages_speaks_for_a_title():
    assert shelf(replace(FILM, tongues=9)) == BROWSE
    assert shelf(replace(FILM, tongues=8)) == SEARCH
    assert shelf(replace(FILM, tongues=4, editions=articles("de"))) == BROWSE
    assert shelf(replace(FILM, tongues=3, editions=articles("de"))) == SEARCH


def test_two_boards_are_a_sign_even_when_nobody_sells_the_series():
    rated = replace(SERIES, editions=articles("ko"), certificates={"KR": "15"})
    assert shelf(rated) == SEARCH
    assert shelf(replace(rated, certificates={"KR": "15", "US": "TV-14"})) == BROWSE


def test_awards_and_services_are_switches():
    prized = replace(FILM, awards=1)
    assert shelf(prized) == BROWSE
    assert shelf(prized, replace(BAR, count_awards=False)) == SEARCH
    sold = replace(FILM, shops=SHOP)
    assert BAR.services == ()
    assert shelf(sold, replace(BAR, services=("A Shop",))) == BROWSE


def test_every_reason_is_kept_and_the_score_grows_with_proof():
    much = replace(FILM, editions=articles("en", "fr", "de"), votes=400, certificates={"DE": "12"})
    found = judge(replace(much, shops=SHOP), NORMS, BAR, AS_OF)
    assert found.reasons == ("articles:3:own", "audience:400/40", "boards:1")
    one = judge(replace(FILM, votes=40), NORMS, BAR, AS_OF)
    none = judge(FILM, NORMS, BAR, AS_OF)
    assert 0 == none.score < one.score < found.score <= 1


def test_one_work_with_two_entries_keeps_the_better_known_one():
    first = replace(FILM, id=1, item="Q1", votes=90)
    copy = replace(FILM, id=2, item="Q1", votes=3)
    series = replace(SERIES, id=3, imdb="tt1", votes=2)
    film = replace(FILM, id=4, imdb="tt1", votes=80)
    namesake = replace(FILM, id=5, votes=1)
    judged = [(f, judge(f, NORMS, BAR, AS_OF)) for f in (first, copy, series, film, namesake)]
    assert duplicates(judged) == {("movie", 2): ("movie", 1), ("tv", 3): ("movie", 4)}


def test_learning_reads_everything_from_the_titles():
    titles = [replace(SERIES, id=i, votes=9, networks=("New",)) for i in range(30)]
    titles += [replace(SERIES, id=99, votes=0, networks=("New",))]
    titles = [replace(t, editions=articles("en")) for t in titles]
    norms = learn(lambda: titles, BAR)
    assert norms.votes["tv", "en", 2000] == 9.0
    assert norms.networks["New"] == (30, 31)
