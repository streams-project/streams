"""The evidence and lists stages: what others say about a title, and what survives a bad day."""

import json
import re
import sqlite3
import urllib.parse
from dataclasses import replace
from datetime import date, timedelta

import pytest

from databuild.errors import FeatureOff, StageFailed
from databuild.net import Reply
from databuild.pull.evidence import (
    editions_of,
    evidence_db,
    pull_evidence,
    read_known,
    read_lists,
)
from databuild.pull.sweep import pull_lists
from databuild.settings import Evidence

from .conftest import API, AS_OF, NOW, FakeTransport

ENDPOINT = "https://facts.fake.test/sparql"


class FakeWikidata:
    """Answers the two questions of the stage from tables. `down` makes every batch fail."""

    def __init__(self, films, series, articles, awards=None, more=None):
        self.ids = {"P4947": films, "P4983": series}
        self.articles, self.awards = articles, awards or {}
        self.more = more or {}
        self.down = False
        self.batches = []

    def __call__(self, request):
        query = urllib.parse.parse_qs(request.body.decode())["query"][0]
        rows = []
        if "VALUES" not in query:
            prop = re.search(r"wdt:(P\d+) \?id", query)[1]
            digit = re.search(r'STRENDS\(\?id, "(\d)"\)', query)[1]
            rows = [
                {"item": f"http://facts.fake.test/entity/{item}", "id": str(title_id)}
                for item, title_id in self.ids[prop]
                if str(title_id).endswith(digit)
            ]
        else:
            items = re.findall(r"wd:(Q\d+)", query)
            self.batches.append(items)
            if self.down:
                return Reply(500)
            for item in items:
                sites = " ".join(f"//{e}.wikipedia.org/" for e in self.articles.get(item, ()))
                row = {"item": f"x/{item}", "sites": sites, "awards": self.awards.get(item, 0)}
                row.update(self.more.get(item, {}))
                rows.append(row)
        found = [{k: {"value": str(v)} for k, v in row.items()} for row in rows]
        return Reply(200, json.dumps({"results": {"bindings": found}}).encode())


def ask(context, fake):
    ctx = context(FakeTransport({"": fake}))
    ctx.settings = replace(
        ctx.settings, evidence=Evidence(wikidata_endpoint=ENDPOINT, user_agent="tests")
    )
    return ctx


def run(ctx):
    pull_evidence(ctx, sleep=lambda _: None)


def test_articles_and_awards_are_kept_by_title(context):
    fake = FakeWikidata([("Q1", 10)], [("Q2", 10)], {"Q1": ["en", "zh-yue"]}, {"Q2": 3})
    ctx = ask(context, fake)
    run(ctx)
    held = read_known(evidence_db(ctx))
    assert held["movie", 10].editions == frozenset({"en", "zh-yue"})
    assert (held["movie", 10].item, held["movie", 10].awards) == ("Q1", 0)
    assert (held["tv", 10].editions, held["tv", 10].awards) == (frozenset(), 3)
    assert editions_of("//en.wikipedia.org/ //en.wikipedia.org/") == "en"


def test_catalogues_and_minutes_come_with_the_same_question(context):
    more = {"Q1": {"catalogues": 21, "minutes": "95.0"}, "Q2": {"minutes": "5400"}}
    ctx = ask(context, FakeWikidata([("Q1", 1)], [("Q2", 2)], {}, more=more))
    run(ctx)
    held = read_known(evidence_db(ctx))
    assert (held["movie", 1].catalogues, held["movie", 1].minutes) == (21, 95)
    assert held["tv", 2].minutes == 0, "seconds written as minutes are left out"


def test_an_id_two_entries_claim_goes_to_the_older_one(context):
    ctx = ask(context, FakeWikidata([("Q20", 10), ("Q3", 10)], [("Q9", 1)], {}))
    run(ctx)
    assert read_known(evidence_db(ctx))["movie", 10].item == "Q3"


def test_a_second_run_asks_only_about_what_is_new_or_old(context):
    fake = FakeWikidata([("Q1", 1)], [("Q2", 2)], {})
    ctx = ask(context, fake)
    run(ctx)
    fake.ids["P4947"] = [("Q1", 1), ("Q5", 5)]
    fake.batches.clear()
    run(ctx)
    assert fake.batches == [["Q5"]]
    ctx.now = lambda: NOW + timedelta(days=31)
    fake.batches.clear()
    run(ctx)
    assert fake.batches == [["Q1", "Q2", "Q5"]]


def test_a_source_that_is_down_loses_nothing_and_fails_the_job(context):
    fake = FakeWikidata([("Q1", 1)], [("Q2", 2)], {"Q1": ["en"]})
    ctx = ask(context, fake)
    run(ctx)
    ctx.now = lambda: NOW + timedelta(days=31)
    fake.down = True
    with pytest.raises(StageFailed, match="what is held stays"):
        run(ctx)
    assert read_known(evidence_db(ctx))["movie", 1].editions == frozenset({"en"})


def test_an_answer_that_ends_in_an_error_text_is_asked_for_again(context):
    fake = FakeWikidata([("Q1", 1)], [("Q2", 2)], {"Q1": ["en"]})
    broken = [True]

    def cut(request):
        whole = fake(request)
        if broken:
            broken.clear()
            return Reply(200, whole.body[:-3] + b"java.util.concurrent.TimeoutException")
        return whole

    ctx = ask(context, cut)
    run(ctx)
    assert read_known(evidence_db(ctx))["movie", 1].editions == frozenset({"en"})


def test_a_list_cut_short_is_refused_and_the_old_one_stays(context):
    fake = FakeWikidata([(f"Q{i}", i) for i in range(1, 101)], [("Q900", 2)], {})
    ctx = ask(context, fake)
    run(ctx)
    fake.ids["P4947"] = fake.ids["P4947"][:80]
    with pytest.raises(StageFailed, match="has 80 entries and the last had 100"):
        run(ctx)
    assert sum(kind == "movie" for kind, _ in read_known(evidence_db(ctx))) == 100


def test_the_stage_is_off_without_an_address(context):
    with pytest.raises(FeatureOff, match=r"evidence.wikidata_endpoint"):
        pull_evidence(context())


def discover(kind, titles):
    """TMDB's discover: titles between two days with enough votes, twenty a page."""
    field = {"movie": "primary_release_date", "tv": "first_air_date"}[kind]
    out = {"movie": "release_date", "tv": "first_air_date"}[kind]

    def answer(request):
        p = request.params
        held = [
            {"id": i, "vote_count": votes, out: day}
            for i, votes, day in titles
            if p[f"{field}.gte"] <= day <= p[f"{field}.lte"] and votes >= p.get("vote_count.gte", 0)
        ]
        start = (p["page"] - 1) * 20
        body = {"results": held[start : start + 20], "total_results": len(held)}
        return Reply(200, json.dumps({**body, "total_pages": -(-len(held) // 20)}).encode())

    return answer


NEW = (AS_OF - timedelta(days=30)).isoformat()


def lists(context, key_file, films, series=((1, 5, "2020-01-01"), (99, 0, NEW))):
    routes = {"/discover/movie": discover("movie", films), "/discover/tv": discover("tv", series)}
    return context(FakeTransport(routes), api_base=API, key_file=key_file)


def test_the_lists_hold_what_people_voted_on_and_what_is_new(context, key_file):
    films = [(1, 3, "1950-01-01"), (2, 2, "1950-01-01"), (3, 0, NEW), (4, 0, "2028-01-01")]
    ctx = lists(context, key_file, films)
    pull_lists(ctx)
    held = {(kind, i): votes for kind, i, votes in read_lists(evidence_db(ctx))}
    assert held == {("movie", 1): 3, ("movie", 3): 0, ("tv", 1): 5, ("tv", 99): 0}
    asked = [c.params for c in ctx.transport.calls]
    assert not any("popularity" in str(p) for p in asked), "no list is ordered by popularity"


def test_a_question_too_large_for_one_answer_is_halved(context, key_file, monkeypatch):
    monkeypatch.setattr("databuild.pull.sweep.PAGES", 2)
    first = date(2000, 1, 1)
    films = [(i, 9, (first + timedelta(days=i)).isoformat()) for i in range(130)]
    ctx = lists(context, key_file, films)
    pull_lists(ctx)
    assert sum(kind == "movie" for kind, _, _ in read_lists(evidence_db(ctx))) == 130


def test_a_list_with_no_answer_keeps_the_old_one(context, key_file, monkeypatch):
    ctx = lists(context, key_file, [(1, 3, "1950-01-01")])
    pull_lists(ctx)
    monkeypatch.setattr("databuild.pull.tmdb.ATTEMPTS", 1)
    monkeypatch.setattr("time.sleep", lambda _: None)
    ctx.transport.routes["/discover/tv"] = Reply(500)
    with pytest.raises(StageFailed, match="the tv list"):
        pull_lists(ctx)
    assert len(list(read_lists(evidence_db(ctx)))) == 3


def test_a_title_that_leaves_a_list_leaves_the_file(context, key_file):
    ctx = lists(context, key_file, [(1, 3, "1950-01-01"), (2, 9, "1950-01-01")])
    pull_lists(ctx)
    ctx.transport.routes["/discover/movie"] = discover("movie", [(2, 9, "1950-01-01")])
    ctx.now = lambda: NOW + timedelta(days=7)
    pull_lists(ctx)
    db = sqlite3.connect(evidence_db(ctx))
    assert db.execute("SELECT id FROM listed WHERE media_type = 'movie'").fetchall() == [(2,)]
