"""Clean stage and the catalogue rule."""

import json
import sqlite3
from datetime import date

import pytest

from databuild.clean.catalog import clean, insert_titles, is_anime, open_titles, other_names
from databuild.clean.judge import story
from databuild.clean.rule import make_catalog_view, rule_sql
from databuild.errors import StageFailed
from databuild.keys import TV_BIT
from databuild.settings import Bar

from .conftest import API, EXPORTS, NOW
from .test_pull import full_transport, speak_for

COLUMNS = "id tmdb_id media_type adult poster_path overview shelf".split()


def shown(*rows, view="catalog"):
    """Ids of the rows a view shows. A row is adult, poster, story and shelf."""
    db = sqlite3.connect(":memory:")
    db.execute(f"CREATE TABLE titles ({', '.join(COLUMNS)})")
    for i, row in enumerate(rows):
        db.execute("INSERT INTO titles VALUES (?,?,'movie',?,?,?,?)", (i, i, *row))
    make_catalog_view(db)
    return sorted(r[0] for r in db.execute(f"SELECT id FROM {view}"))


GOOD = (0, "/p", "x" * 60)


def test_s133_each_view_shows_its_own_shelves():
    rows = [(*GOOD, shelf) for shelf in ("browse", "soon", "search", "out", None)]
    assert shown(*rows) == [0]
    assert shown(*rows, view="catalog_search") == [1, 2]


@pytest.mark.parametrize(
    "fields", [(1, "/p", "x" * 60), (0, "", "x" * 60), (0, None, "x" * 60), (0, "/p", None)]
)
def test_s133_adult_poster_and_overview_are_refused_first(fields):
    assert shown((*fields, "browse")) == []


def test_s133_an_adult_title_is_not_found_either():
    assert shown((1, "/p", "x" * 60, "search"), view="catalog_search") == []


def test_s133_the_clock_arrives_as_input_so_a_built_view_never_moves(context, key_file):
    ctx = pulled(context, key_file)
    db = sqlite3.connect(ctx.work / "pull.db")
    db.execute("UPDATE titles SET release_date = '2026-10-01', vote_count = 0, certs = '{}'")
    db.commit()
    evidence = sqlite3.connect(ctx.work / "evidence.db")
    evidence.execute("UPDATE listed SET votes = 0")
    evidence.commit()

    def shelves(as_of):
        ctx.as_of = as_of
        clean(ctx)
        held = sqlite3.connect(ctx.work / "titles.db")
        return sorted(held.execute("SELECT shelf, stage FROM titles"))

    # two articles are one sign: enough while a title is new, and not enough afterwards
    assert shelves(date(2026, 12, 31)) == [("browse", "grace"), ("browse", "grace")]
    assert shelves(date(2027, 4, 15)) == [("search", "proof"), ("search", "proof")]
    for word in ("strftime", "now", "date("):
        assert word not in rule_sql()


def test_s133_the_list_clause_is_gone():
    assert "SELECT" not in rule_sql()


def test_a_kept_title_carries_every_reason_it_is_in(context, key_file):
    ctx = pulled(context, key_file)
    clean(ctx)
    db = sqlite3.connect(ctx.work / "titles.db")
    rows = db.execute("SELECT shelf, stage, proof, reasons, item FROM titles ORDER BY media_type")
    film, series = rows.fetchall()
    assert (film[0], film[1], film[4]) == ("browse", "proof", "Q1movie")
    assert json.loads(film[3]) == ["articles:2:own", "audience:300/10"]
    assert 0 < series[2] < film[2] < 1
    learned = json.loads((ctx.work / "bar.json").read_text())
    assert learned["shelves"] == {"movie browse proof": 1, "tv browse proof": 1}


def test_a_story_in_its_own_language_stands_in_for_a_missing_english_one():
    long = "eine lange Geschichte, die gut genug sagt, worum es in diesem Film geht"
    held = {"fr-FR": {"overview": long + " fr" * 40}, "de-DE": {"overview": long}}
    row = {"overview": "Short.", "original_language": "de", "translations": json.dumps(held)}
    assert story(row, Bar()) == long
    assert story({**row, "overview": "x" * 60}, Bar()) == "x" * 60
    assert story({**row, "translations": "{}"}, Bar()) == "Short."


def test_a_build_that_would_empty_the_shelves_stops(context, key_file):
    ctx = pulled(context, key_file)
    db = sqlite3.connect(ctx.out / "catalog.db")
    db.execute("CREATE TABLE catalog (id INTEGER)")
    db.executemany("INSERT INTO catalog VALUES (?)", [(i,) for i in range(3)])
    db.commit()
    with pytest.raises(StageFailed, match="2 titles on the shelves and the last set had 3"):
        clean(ctx)


def test_the_open_sample_shows_every_title_with_a_picture_and_a_story(context, key_file):
    ctx = pulled(context, key_file)
    ctx.votes = False
    clean(ctx)
    db = sqlite3.connect(ctx.work / "titles.db")
    assert db.execute("SELECT DISTINCT shelf, stage FROM titles").fetchall() == [("browse", "open")]


def test_anime_rule():
    assert is_anime("Animation, Drama", ["JP"], "en", [])
    assert is_anime("Animation", [], "ja", [])
    assert is_anime("Animation", [], "en", ["Anime"])
    assert not is_anime("Drama", ["JP"], "ja", ["anime"])
    assert not is_anime("Animation", ["US"], "en", [])


def pulled(context, key_file):
    from databuild.pull.details import pull_details

    ctx = context(full_transport(), api_base=API, exports_base=EXPORTS, key_file=key_file)
    speak_for(ctx)
    pull_details(ctx)
    return ctx


def test_clean_turns_pulled_rows_into_titles_with_packed_keys(context, key_file):
    ctx = pulled(context, key_file)
    clean(ctx)
    db = sqlite3.connect(ctx.work / "titles.db")
    rows = db.execute(
        "SELECT id, tmdb_id, media_type, release_year, director, cast_members, logo_path, source"
        " FROM titles ORDER BY media_type"
    ).fetchall()
    assert rows[0][:5] == (1, 1, "movie", "2020", "Ann")
    assert rows[0][5] == ", ".join(f"Actor {n}" for n in range(8))
    assert rows[0][6:] == ("/en.png", "tmdb")
    assert rows[1][:5] == (2 | TV_BIT, 2, "tv", "2019", "Dee")
    assert db.execute("SELECT count(*) FROM episodes").fetchone() == (2,)


def test_clean_leaves_out_rows_past_the_refresh_limit(context, key_file):
    ctx = pulled(context, key_file)
    db = sqlite3.connect(ctx.work / "pull.db")
    db.execute(
        "UPDATE titles SET fetched_at = ? WHERE media_type = 'tv'",
        (int(NOW.timestamp()) - 190 * 86400,),
    )
    db.commit()
    clean(ctx)
    out = sqlite3.connect(ctx.work / "titles.db")
    assert out.execute("SELECT media_type FROM titles").fetchall() == [("movie",)]
    assert out.execute("SELECT count(*) FROM episodes").fetchone() == (0,)
    assert any("1 older than the refresh limit" in line for line in ctx.said)


def test_clean_keeps_only_valid_card_choices_for_the_right_titles(context, key_file):
    ctx = pulled(context, key_file)
    (ctx.work / "card_art.jsonl").write_text(
        '{"kind":"movie","id":1,"picture":"/clean.jpg","logo":"/mark.png",'
        '"at":[44,60,300,200],"white":true}\n'
        '{"kind":"tv","id":2,"picture":"/clean.jpg","logo":"/mark.png",'
        '"at":[900,0,200,100]}\n'
    )
    clean(ctx)
    with sqlite3.connect(ctx.work / "titles.db") as db:
        assert db.execute(
            "SELECT media_type, card_art FROM titles ORDER BY media_type"
        ).fetchall() == [
            (
                "movie",
                '{"picture":"/clean.jpg","logo":"/mark.png","at":[44,60,300,200],"white":true}',
            ),
            ("tv", None),
        ]
    assert any("1 titles have a chosen card, 1 choices refused" in line for line in ctx.said)


def test_clean_with_no_pull_says_what_to_do(context):
    with pytest.raises(StageFailed, match="no pull file"):
        clean(context())


def test_an_empty_titles_file_is_new_each_time(tmp_path):
    path = tmp_path / "t.db"
    db = open_titles(path)
    insert_titles(db, [{"id": 1, "tmdb_id": 1, "media_type": "movie"}])
    db.commit()
    db.close()
    db = open_titles(path)
    assert db.execute("SELECT count(*) FROM titles").fetchone() == (0,)


def test_the_view_gives_the_public_id_beside_the_packed_key(tmp_path):
    db = sqlite3.connect(tmp_path / "t.db")
    db.execute(f"CREATE TABLE titles ({', '.join(COLUMNS)})")
    row = (12 | TV_BIT, 12, "tv", *GOOD, "browse")
    db.execute("INSERT INTO titles VALUES (?,?,?,?,?,?,?)", row)
    make_catalog_view(db)
    assert db.execute("SELECT id, title_id FROM catalog").fetchall() == [(12 | TV_BIT, 12)]


def test_other_names_hold_the_original_and_translated_names_once():
    translated = json.dumps({"fr-FR": {"title": "Le Port"}, "de-DE": {"title": "Harbour"}})
    assert json.loads(other_names("Harbour", "Hafen", translated)) == ["Hafen", "Le Port"]
    assert json.loads(other_names("Harbour", None, "not json")) == []
