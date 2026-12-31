use super::*;
use crate::manifest::{DataFiles, role};
use std::path::Path;

fn only_catalog(path: &str) -> DataFiles {
    DataFiles::from_pairs(&[(role::CATALOG, Path::new(path))])
}

fn temp_db(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("catalog_test_{}_{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("c.db").to_string_lossy().to_string()
}

#[test]
fn s144_a_film_and_a_series_keep_the_same_id_apart() {
    let path = temp_db("v2");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, title_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
           genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
           is_anime INTEGER, tagline TEXT, director TEXT, vote_count INTEGER, adult INTEGER, original_language TEXT, tv_type TEXT);
         INSERT INTO catalog VALUES (1396, 1396, 'movie', 'Stillness', '1975', 'Drama', 'o', '/p', NULL, 7.9, 4.2, 0, '', 'A Director', 3000, 0, 'ru', NULL);
         INSERT INTO catalog VALUES (2147485044, 1396, 'tv', 'Long Night', '2008', 'Drama, Crime', 'o', '/p', '/b', 8.9, 300.0, 0, 'Tagline.', 'B Director', 15000, 0, 'en', 'Scripted');",
    ).unwrap();
    drop(c);
    let map = load_catalog(&only_catalog(&path)).unwrap();
    assert_eq!(map.len(), 2);
    let movie = &map[&item_key("movie", 1396)];
    let tv = &map[&item_key("tv", 1396)];
    assert_eq!((movie.title.as_str(), movie.title_id), ("Stillness", 1396));
    assert_eq!((tv.title.as_str(), tv.title_id), ("Long Night", 1396));
    assert_eq!(tv.id, 1396 | TV_BIT);
    assert_eq!(
        (
            tv.vote_count,
            tv.tv_type.as_deref(),
            tv.original_language.as_str()
        ),
        (15000, Some("Scripted"), "en")
    );
    assert_eq!(resolve_key(&map, 1396, Some("tv")), Some(1396 | TV_BIT));
    assert_eq!(resolve_key(&map, 1396, Some("movie")), Some(1396));
    assert_eq!(
        resolve_key(&map, 1396, None),
        Some(1396),
        "movie first without a media type"
    );
    assert_eq!(resolve_key(&map, 999, None), None);
}

#[test]
fn s146_popularity_overlay_replaces_stored_popularity() {
    let path = temp_db("overlay");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, title_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
           genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
           is_anime INTEGER, tagline TEXT, director TEXT);
         INSERT INTO catalog VALUES (550, 550, 'movie', 'Some Film', '1999', 'Drama', 'o', '/p', '/b', 8.4, 5.0, 0, '', '');
         INSERT INTO catalog VALUES (2147484198, 550, 'tv', 'Some Show', '2020', 'Drama', 'o', '/p', '/b', 7.0, 5.0, 0, '', '');",
    ).unwrap();
    drop(c);
    let dir = std::path::Path::new(&path).parent().unwrap();
    let o = Connection::open(dir.join("popularity_refresh.db")).unwrap();
    o.execute_batch(
        "CREATE TABLE pop (media_type TEXT, id INTEGER, popularity REAL, PRIMARY KEY (media_type, id));
         CREATE TABLE meta (k TEXT PRIMARY KEY, v TEXT);
         INSERT INTO pop VALUES ('movie', 550, 77.5);
         INSERT INTO meta VALUES ('asof', '2026-10-04');",
    ).unwrap();
    drop(o);
    let overlay = dir.join("popularity_refresh.db");
    let map = load_catalog(&DataFiles::from_pairs(&[
        (role::CATALOG, Path::new(&path)),
        (role::POPULARITY, overlay.as_path()),
    ]))
    .unwrap();
    assert_eq!(map[&550].popularity, 77.5, "movie overlaid");
    assert_eq!(
        map[&(550 | TV_BIT)].popularity,
        5.0,
        "the series with the same id is not touched"
    );
    assert_eq!(POPULARITY_ASOF.load(Ordering::Relaxed), 20261004);
}

#[test]
fn s144_older_column_sets_still_load() {
    let path = temp_db("legacy");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, media_type TEXT, title TEXT, release_year TEXT, director TEXT,
           cast_members TEXT, tagline TEXT, genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT,
           vote_average REAL, popularity REAL, is_anime INTEGER);
         INSERT INTO catalog VALUES (1399, 'tv', 'Some Saga', '2011', '', '', '', 'Drama', 'o', '/p', '/b', 8.4, 215.0, 0);
         INSERT INTO catalog VALUES (550, 'movie', 'Some Film', '1999', '', '', '', 'Drama', 'o', '/p', '/b', 8.4, 39.0, 0);",
    ).unwrap();
    drop(c);
    let map = load_catalog(&only_catalog(&path)).unwrap();
    assert_eq!(map.len(), 2);
    let got = &map[&(1399 | TV_BIT)];
    assert_eq!(
        (
            got.title_id,
            got.media_type.as_str(),
            got.vote_count,
            got.adult
        ),
        (1399, "tv", 0, false)
    );
    assert!(map.contains_key(&550));
}

#[cfg(test)]
mod cert_tests {
    use super::cert_rank;

    #[test]
    fn s69_british_certificate_wins_over_the_us_one() {
        assert_eq!(cert_rank(Some(r#"{"GB":"15","US":"PG"}"#)), 4);
        assert_eq!(cert_rank(Some(r#"{"GB":"12A"}"#)), 3);
        assert_eq!(cert_rank(Some(r#"{"GB":"U","US":"R"}"#)), 1);
    }

    #[test]
    fn s69_the_us_certificate_is_mapped_when_there_is_no_british_one() {
        assert_eq!(cert_rank(Some(r#"{"US":"TV-Y7"}"#)), 2);
        assert_eq!(cert_rank(Some(r#"{"US":"PG-13"}"#)), 3);
        assert_eq!(cert_rank(Some(r#"{"US":"TV-MA"}"#)), 5);
    }

    #[test]
    fn s69_both_real_certificates_are_kept() {
        use super::cert_codes;
        use server_domain::catalog::us_label;
        assert_eq!(cert_codes(Some(r#"{"GB":"15","US":"TV-14"}"#)), (4, 10));
        assert_eq!(cert_codes(Some(r#"{"US":"PG-13"}"#)), (0, 3));
        assert_eq!(cert_codes(Some(r#"{"GB":"12A"}"#)), (3, 0));
        assert_eq!(cert_codes(Some(r#"{"US":"NR"}"#)), (0, 0));
        assert_eq!(
            (us_label(10), us_label(4), us_label(0)),
            (Some("TV-14"), Some("R"), None)
        );
    }

    #[test]
    fn s69_missing_or_unrated_is_unknown() {
        assert_eq!(cert_rank(None), 0);
        assert_eq!(cert_rank(Some(r#"{"US":"NR"}"#)), 0);
        assert_eq!(cert_rank(Some("not json")), 0);
        assert_eq!(cert_rank(Some(r#"{"GB":"X","US":"NR"}"#)), 0);
    }
}

#[test]
fn packed_ranges_match_full_view_and_use_primary_key() {
    let path = temp_db("ranges_view");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE titles (id INTEGER PRIMARY KEY, public_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
         genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
         is_anime INTEGER, tagline TEXT, director TEXT, visible INTEGER);
         INSERT INTO titles VALUES (0, 0, 'movie', 'zero', '', '', '', NULL, NULL, 0, 0, 0, '', '', 1);
         INSERT INTO titles VALUES (2147483647, 2147483647, 'movie', 'last movie', '', '', '', NULL, NULL, 0, 0, 0, '', '', 1);
         INSERT INTO titles VALUES (2147483648, 0, 'tv', 'first tv', '', '', '', NULL, NULL, 0, 0, 0, '', '', 1);
         INSERT INTO titles VALUES (4294967295, 2147483647, 'tv', 'last tv', '', '', '', NULL, NULL, 0, 0, 0, '', '', 1);
         INSERT INTO titles VALUES (100, 100, 'movie', 'hidden', '', '', '', NULL, NULL, 0, 0, 0, '', '', 0);
         CREATE VIEW catalog AS SELECT *, public_id AS title_id FROM titles WHERE visible = 1;",
    ).unwrap();
    let (sql, id_col) = super::load::catalog_sql(&c).unwrap();
    let ranges = super::load::catalog_ranges(&c, id_col, 8).unwrap();
    assert_eq!(ranges.len(), 8);
    let all = super::load::read_catalog(&c, &sql, None).unwrap();
    let range_sql = format!("{sql} WHERE id >= ?1 AND id < ?2");
    let mut partitioned: Vec<_> = ranges
        .into_iter()
        .flat_map(|range| super::load::read_catalog(&c, &range_sql, Some(range)).unwrap())
        .map(|item| (item.id, item.title))
        .collect();
    let mut expected: Vec<_> = all.into_iter().map(|item| (item.id, item.title)).collect();
    partitioned.sort();
    expected.sort();
    assert_eq!(partitioned, expected);
    assert_eq!(expected.len(), 4);
    let plan: String = c
        .query_row(
            &format!("EXPLAIN QUERY PLAN {range_sql}"),
            [0i64, 100i64],
            |r| r.get(3),
        )
        .unwrap();
    assert!(
        plan.contains("SEARCH") && plan.contains("INTEGER PRIMARY KEY"),
        "{plan}"
    );
    drop(c);
    assert_eq!(load_catalog(&only_catalog(&path)).unwrap().len(), 4);
}

#[test]
fn old_catalogues_and_invalid_card_choices_keep_the_title() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, media_type TEXT, title TEXT, release_year TEXT,
            genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL,
            popularity REAL, is_anime INTEGER, director TEXT);
         INSERT INTO catalog VALUES (1, 'movie', 'Pilot', '', '', '', NULL, NULL, 0, 0, 0, '');",
    ).unwrap();
    let read = || {
        let (sql, _) = super::load::catalog_sql(&c).unwrap();
        super::load::read_catalog(&c, &sql, None)
            .unwrap()
            .pop()
            .unwrap()
    };
    assert!(read().card_art.is_none());
    c.execute_batch("ALTER TABLE catalog ADD COLUMN card_art TEXT")
        .unwrap();
    let put = |value| {
        c.execute("UPDATE catalog SET card_art = ?1", [value])
            .unwrap()
    };
    put(r#"{"picture":"/clean.jpg","logo":"/logo.png","at":[900,0,300,150]}"#);
    assert!(read().card_art.is_none());
    put(r#"{"picture":"//elsewhere/clean.jpg","logo":"/logo.png","at":[0,0,300,150]}"#);
    assert!(read().card_art.is_none());
    put(r#"{"picture":"/clean.jpg","logo":"/logo.png","at":[400,50,300,150],"white":true}"#);
    let choice = read().card_art.unwrap();
    assert_eq!(choice.at, [400, 50, 300, 150]);
    assert!(choice.white);
    put(r#"{"picture":"/clean.jpg","logo":"/logo.png","at":[705,298,320,242]}"#);
    assert_eq!(read().card_art.unwrap().at, [705, 298, 320, 242]);
}

#[test]
fn unusual_packed_ids_fall_back_to_full_query() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE catalog (id INTEGER PRIMARY KEY, title_id INTEGER); INSERT INTO catalog VALUES (-1, 1);").unwrap();
    assert!(
        super::load::catalog_ranges(&c, "title_id", 8)
            .unwrap()
            .is_empty()
    );
    assert!(super::load::catalog_ranges(&c, "id", 8).unwrap().is_empty());
}

#[test]
fn read_only_sqlite_applies_query_only_and_mmap_size_and_benchmarks_reads() {
    let path = temp_db("mmap_bench");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, title_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
           genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
           is_anime INTEGER, tagline TEXT, director TEXT, vote_count INTEGER, adult INTEGER, original_language TEXT, tv_type TEXT);
         CREATE TABLE seasons (media_type TEXT, title_id INTEGER, season_number INTEGER, name TEXT,
           overview TEXT, air_date TEXT, poster_path TEXT, episode_count INTEGER);
         CREATE TABLE episodes (media_type TEXT, title_id INTEGER, season_number INTEGER,
           episode_number INTEGER, name TEXT, overview TEXT, air_date TEXT, still_path TEXT,
           runtime INTEGER, vote_average REAL);",
    )
    .unwrap();
    {
        let mut stmt = c
            .prepare("INSERT INTO episodes VALUES ('tv', 100, 1, ?1, ?2, 'overview', '2026-01-01', '/s.jpg', 45, 8.0)")
            .unwrap();
        for ep in 1..=200i64 {
            stmt.execute(rusqlite::params![ep, format!("Episode {ep}")])
                .unwrap();
        }
    }
    drop(c);

    // Default mmap_size (256 MiB) + query_only = 1
    let ro_mmap = crate::sqlite::open_read_only(Path::new(&path)).unwrap();
    let query_only: i64 = ro_mmap
        .pragma_query_value(None, "query_only", |r| r.get(0))
        .unwrap();
    let mmap_size: i64 = ro_mmap
        .pragma_query_value(None, "mmap_size", |r| r.get(0))
        .unwrap();
    assert_eq!(query_only, 1);
    assert!(
        mmap_size > 0,
        "expected PRAGMA mmap_size > 0 on read-only SQLite open, got {mmap_size}"
    );
    assert!(
        ro_mmap
            .execute("CREATE TABLE forbidden (x INT)", [])
            .is_err()
    );

    // Disabled mmap_size = 0 comparison
    let ro_nommap =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    crate::sqlite::configure_read_only(&ro_nommap, 0).unwrap();
    let disabled_mmap: i64 = ro_nommap
        .pragma_query_value(None, "mmap_size", |r| r.get(0))
        .unwrap();
    assert_eq!(disabled_mmap, 0);

    let iters = 200usize;
    let t_nommap = std::time::Instant::now();
    for _ in 0..iters {
        let mut s = ro_nommap
            .prepare_cached("SELECT episode_number, name FROM episodes WHERE media_type='tv' AND title_id=100 ORDER BY episode_number")
            .unwrap();
        let n: usize = s.query_map([], |r| r.get::<_, i64>(0)).unwrap().count();
        assert_eq!(n, 200);
    }
    let nommap_us = t_nommap.elapsed().as_micros() / iters as u128;

    let t_mmap = std::time::Instant::now();
    for _ in 0..iters {
        let mut s = ro_mmap
            .prepare_cached("SELECT episode_number, name FROM episodes WHERE media_type='tv' AND title_id=100 ORDER BY episode_number")
            .unwrap();
        let n: usize = s.query_map([], |r| r.get::<_, i64>(0)).unwrap().count();
        assert_eq!(n, 200);
    }
    let mmap_us = t_mmap.elapsed().as_micros() / iters as u128;
    eprintln!("BENCH sqlite_episodes_read iters={iters} mmap_us={mmap_us} nommap_us={nommap_us}");
}

/// A set as the data builder writes it: one table with a shelf and a proof, and two views.
fn shelved(name: &str) -> CatalogMap {
    let path = temp_db(name);
    let c = Connection::open(&path).unwrap();
    let story = "a".repeat(70);
    c.execute_batch(
        "CREATE TABLE titles (id INTEGER PRIMARY KEY, source_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
         genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
         is_anime INTEGER, tagline TEXT, director TEXT, vote_count INTEGER, adult INTEGER, shelf TEXT, proof REAL);
         CREATE VIEW catalog AS SELECT *, source_id AS title_id FROM titles WHERE shelf = 'browse';
         CREATE VIEW catalog_search AS SELECT *, source_id AS title_id FROM titles WHERE shelf IN ('soon', 'search');",
    )
    .unwrap();
    // id, rating, popularity, votes, adult, shelf, proof
    for (id, rating, popularity, votes, adult, shelf, proof) in [
        (1, 6.4, 0.1, 40, 0, "browse", 0.9),
        (2, 6.4, 90.0, 40, 0, "browse", 0.2),
        (3, 3.0, 50.0, 900, 0, "browse", 0.9),
        (4, 0.0, 0.0, 0, 0, "browse", 0.5),
        (5, 7.0, 9.0, 40, 0, "search", 0.1),
        (6, 0.0, 9.0, 0, 0, "soon", 0.3),
        (7, 7.0, 9.0, 40, 1, "search", 0.1),
    ] {
        c.execute(
            "INSERT INTO titles VALUES (?1,?1,'movie','t','2000','Drama',?2,'/p','/b',?3,?4,0,'','',?5,?6,?7,?8)",
            rusqlite::params![id, story, rating, popularity, votes, adult, shelf, proof],
        )
        .unwrap();
    }
    drop(c);
    load_catalog(&only_catalog(&path)).unwrap()
}

#[test]
fn a_row_sees_the_shelves_and_a_name_finds_the_rest() {
    let map = shelved("shelves");
    let mut shown: Vec<u32> = map.values().map(|i| i.id).collect();
    shown.sort_unstable();
    assert_eq!((shown, map.len()), (vec![1, 2, 3, 4], 4));
    assert!(map.get(&5).is_some() && map.contains_key(&6));
    assert!(map.get(&7).is_none(), "an adult title is not found by name");
    assert_eq!(map.findable().count(), 6);
    assert!(map.on_shelf(1) && !map.on_shelf(5) && !map.on_shelf(6));
    assert!(map.new_or_coming(6) && !map.new_or_coming(5));
    assert_eq!(resolve_key(&map, 5, None), Some(5));
}

#[test]
fn a_row_takes_vouched_titles_whatever_their_popularity_and_no_poor_ones() {
    let map = shelved("row_gate");
    assert!(map.is_vouched());
    let fits = |id| map.row_member(&map[&id], false);
    assert!(fits(1), "popularity 0.1 keeps nothing out");
    assert!(fits(4), "nobody voted yet, so nobody said it is poor");
    assert!(!fits(3), "900 people say it is poor");
    let mut plain = map[&1].clone();
    plain.flags &= !server_domain::catalog::FLAG_BACKDROP;
    assert!(map.row_member(&plain, false), "a poster is enough");
    assert!(
        map.quality(&plain) < map.quality(&map[&1]),
        "and stands after a wide picture"
    );
}

#[test]
fn a_well_known_title_leads_a_title_that_is_only_popular_today() {
    let map = shelved("order");
    let mut items: Vec<&CatalogItem> = map.values().collect();
    map.sort_by_quality(&mut items);
    let order: Vec<u32> = items.iter().map(|i| i.id).collect();
    assert_eq!(order[0], 1);
    assert!(order.iter().position(|id| *id == 2) > order.iter().position(|id| *id == 1));
}

#[test]
fn a_set_that_was_not_judged_keeps_its_old_gate() {
    let path = temp_db("unjudged");
    let c = Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE catalog (id INTEGER PRIMARY KEY, title_id INTEGER, media_type TEXT, title TEXT, release_year TEXT,
           genres TEXT, overview TEXT, poster_path TEXT, backdrop_path TEXT, vote_average REAL, popularity REAL,
           is_anime INTEGER, tagline TEXT, director TEXT);
         INSERT INTO catalog VALUES (1, 1, 'movie', 'A', '1999', 'Drama', 'o', '/p', '/b', 8.4, 0.1, 0, '', '');",
    )
    .unwrap();
    drop(c);
    let map = load_catalog(&only_catalog(&path)).unwrap();
    assert!(!map.is_vouched());
    assert_eq!(map.findable().count(), 1);
    assert!(!map.row_member(&map[&1], false));
}

#[test]
fn a_settled_rating_needs_people_behind_it() {
    use crate::quality::settled_rating;
    let map = shelved("settled");
    let mut item = map[&1].clone();
    let mut rated = |votes, average| {
        (item.vote_count, item.vote_average) = (votes, average);
        settled_rating(&item)
    };
    assert!((rated(0, 0.0) - 6.0).abs() < 0.01);
    assert!(rated(1, 10.0) < 6.5);
    assert!(rated(2000, 8.0) > 7.9);
}
