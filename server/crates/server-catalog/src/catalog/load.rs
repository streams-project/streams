//! Reading the catalog from the database: the query, the decoding of a row, the shared pointer.
use super::*;
use rayon::prelude::*;

/// Parse a JSON array of strings. Empty on null or bad input.
pub fn json_list(raw: Option<String>, lower: bool) -> Vec<String> {
    raw.and_then(|r| serde_json::from_str::<Vec<String>>(&r).ok())
        .map(|v| {
            if lower {
                v.into_iter().map(|s| s.to_lowercase()).collect()
            } else {
                v
            }
        })
        .unwrap_or_default()
}

/// One row of the catalog query as an item, of words that were `said` before where they were.
fn row_to_item(
    row: &rusqlite::Row,
    said: &mut Said,
    card_art: Option<Box<server_domain::catalog::CardChoice>>,
) -> rusqlite::Result<CatalogItem> {
    let text = |at: usize| row.get::<_, Option<String>>(at).unwrap_or(None);
    let path = |at: usize| row.get::<_, Option<Box<str>>>(at);

    // genres stored as comma-separated string: "Action, Drama, Sci-Fi"
    let genres = text(4).unwrap_or_default();
    let genres = genres.split(',').map(str::trim).filter(|s| !s.is_empty());

    // is_anime is INTEGER 0/1
    let is_anime: bool = row.get::<_, i64>(10).unwrap_or(0) != 0;

    let media_type = said.word(&text(1).unwrap_or_default());
    let title_id = row.get::<_, i64>(0)? as u32;

    let title = text(2).unwrap_or_default();
    let mut keywords = json_list(text(18), true);
    let tv_type = text(16).filter(|s| !s.is_empty());
    let overview = text(5).unwrap_or_default();
    let (poster_path, backdrop_path) = (path(6)?, path(7)?);
    let certs = text(20);
    let (gb, us) = cert_codes(certs.as_deref());
    let flags = compute_flags(
        &title,
        &keywords,
        tv_type.as_deref(),
        &overview,
        poster_path.as_deref(),
        backdrop_path.as_deref(),
    );
    if age_is_unsure(certs.as_deref()) {
        keywords.push(UNSURE_AGE.to_owned());
    }
    let director: Option<String> = row.get(12)?;
    Ok(CatalogItem {
        id: item_key(&media_type, title_id),
        title_id,
        media_type,
        title: title.into(),
        // release_year stored as TEXT, parsed to i32
        release_year: text(3).and_then(|s| s.parse().ok()),
        genres: said.list(genres),
        overview_chars: u16::try_from(overview.chars().count()).unwrap_or(u16::MAX),
        poster_path,
        backdrop_path,
        logo_path: path(23).unwrap_or(None),
        art_path: path(24).unwrap_or(None).filter(|path| !path.is_empty()),
        card_art,
        vote_average: row.get::<_, f64>(8).unwrap_or(0.0) as f32,
        popularity: row.get::<_, f64>(9).unwrap_or(0.0) as f32,
        is_anime,
        director: director.map(|name| said.word(&name)),
        vote_count: row.get::<_, i64>(13).unwrap_or(0).max(0) as u32,
        adult: row.get::<_, i64>(14).unwrap_or(0) != 0,
        original_language: said.word(&text(15).unwrap_or_default()),
        tv_type: tv_type.map(|kind| said.word(&kind)),
        countries: said.list(json_list(text(17), false)),
        keywords: said.list(keywords),
        runtime: row
            .get::<_, Option<i64>>(19)
            .unwrap_or(None)
            .unwrap_or(0)
            .max(0) as u32,
        networks: said.list(json_list(text(21), false)),
        other_names: json_list(text(22), false)
            .into_iter()
            .map(String::into_boxed_str)
            .collect(),
        cert: limit_rank(certs.as_deref()),
        cert_gb: gb,
        cert_us: us,
        flags,
    })
}

/// The catalog query: the column list of `catalog` (older files lack some columns, which then take defaults) and the name of the id column.
pub fn catalog_sql(conn: &Connection) -> Result<(String, &'static str)> {
    // `title_id` is the public id when present (the primary key `id` is then the internal key).
    let mut stmt = conn.prepare("PRAGMA table_info(catalog)")?;
    let cols: crate::det::HashSet<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(Result::ok)
        .collect();
    let id_col = if cols.contains("title_id") {
        "title_id"
    } else {
        "id"
    };
    let opt = |name: &str, default: &str| {
        if cols.contains(name) {
            name.to_string()
        } else {
            format!("{default} AS {name}")
        }
    };
    let sql = format!(
        "SELECT {id_col}, media_type, title, release_year, genres,
                overview, poster_path, backdrop_path,
                vote_average, popularity, is_anime, NULL, director,
                {vc}, {ad}, {ol}, {tt}, {oc}, {kw}, {rt}, {ce}, {nw}, {on}, {lg}, {ar}, {ca}
         FROM catalog",
        vc = opt("vote_count", "0"),
        ad = opt("adult", "0"),
        ol = opt("original_language", "''"),
        tt = opt("tv_type", "NULL"),
        oc = opt("origin_country", "NULL"),
        kw = opt("keywords", "NULL"),
        rt = opt("runtime", "0"),
        ce = opt("certs", "NULL"),
        nw = opt("networks", "NULL"),
        on = opt("other_names", "NULL"),
        lg = opt("logo_path", "NULL"),
        ar = opt("art_path", "NULL"),
        ca = opt("card_art", "NULL"),
    );
    Ok((sql, id_col))
}

/// Split the packed movie and TV id spaces into indexed, half-open ranges.
/// Older schemas and unusual ids use a single query so no rows are lost.
pub(super) fn catalog_ranges(
    conn: &Connection,
    id_col: &str,
    parts: usize,
) -> Result<Vec<(i64, i64)>> {
    const TV: i64 = 1 << 31;
    if id_col != "title_id" || parts < 2 {
        return Ok(Vec::new());
    }
    // Bound each half separately. Real IDs cluster near the beginning of
    // each half, so splitting the entire 32-bit space leaves most workers idle.
    // Use separate ordered seeks instead of a combined min/max full scan.
    let integer_key: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('catalog') WHERE name='id' AND type='INTEGER')",
        [], |row| row.get(0),
    )?;
    if !integer_key {
        return Ok(Vec::new());
    }
    let missing_id: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM catalog WHERE id IS NULL)",
        [],
        |row| row.get(0),
    )?;
    if missing_id {
        return Ok(Vec::new());
    }
    let mut ranges = Vec::new();
    let per_type = (parts / 2) as i64;
    for (base, condition) in [(0, "id < ?1"), (TV, "id >= ?1")] {
        let bounds = format!("SELECT min(id) FROM catalog WHERE {condition}");
        let first: Option<i64> = conn.query_row(&bounds, [TV], |row| row.get(0))?;
        let Some(first) = first else { continue };
        let last: i64 = conn.query_row(
            &format!("SELECT max(id) FROM catalog WHERE {condition}"),
            [TV],
            |row| row.get(0),
        )?;
        if first < base || last >= base + TV {
            return Ok(Vec::new());
        }
        let width = last - first + 1;
        let count = per_type.min(width);
        for i in 0..count {
            ranges.push((first + width * i / count, first + width * (i + 1) / count));
        }
    }
    Ok(ranges)
}

pub(super) fn read_catalog(
    conn: &Connection,
    sql: &str,
    range: Option<(i64, i64)>,
) -> Result<Vec<CatalogItem>> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = match range {
        Some((lo, hi)) => stmt.query([lo, hi])?,
        None => stmt.query([])?,
    };
    let (mut items, mut said) = (Vec::new(), Said::default());
    let mut refused = 0;
    while let Some(row) = rows.next()? {
        let value = row.get_ref(25)?;
        let card_art = if value == rusqlite::types::ValueRef::Null {
            None
        } else {
            let choice = value
                .as_str()
                .ok()
                .and_then(|text| {
                    serde_json::from_str::<server_domain::catalog::CardChoice>(text).ok()
                })
                .filter(server_domain::catalog::CardChoice::valid);
            refused += usize::from(choice.is_none());
            choice.map(Box::new)
        };
        items.push(row_to_item(row, &mut said, card_art)?);
    }
    if refused > 0 {
        tracing::warn!(refused, "Invalid card artwork choices ignored");
    }
    Ok(items)
}

/// Load the entire catalog from SQLite keyed by `item_key` (type aware).
/// Every partition reads the filtered catalogue view, including its visibility rules.
pub fn load_catalog(files: &crate::manifest::DataFiles) -> Result<CatalogMap> {
    let db_path = files
        .get(crate::manifest::role::CATALOG)
        .ok_or_else(|| anyhow::anyhow!("no catalogue file"))?;
    let conn = crate::sqlite::open_read_only(db_path)?;
    let (sql, id_col) = catalog_sql(&conn)?;
    let parts = rayon::current_num_threads().clamp(1, 8);
    let ranges = catalog_ranges(&conn, id_col, parts)?;
    let results: Vec<Result<Vec<CatalogItem>>> = if ranges.is_empty() {
        vec![read_catalog(&conn, &sql, None)]
    } else {
        let range_sql = format!("{sql} WHERE id >= ?1 AND id < ?2");
        ranges
            .into_par_iter()
            .map(|range| {
                let conn = crate::sqlite::open_read_only(db_path)?;
                read_catalog(&conn, &range_sql, Some(range))
            })
            .collect()
    };
    let mut map = Items::with_capacity(results.iter().flatten().map(Vec::len).sum());
    for part in results {
        for item in part? {
            map.insert(item);
        }
    }

    let mut shelves = load_shelves(&conn, id_col)?;
    apply_popularity_overlay(&mut map, files);
    apply_popularity_overlay(&mut shelves.aside, files);
    apply_awards(&mut map, files);
    let judged = apply_categories(&mut map, files);
    let mut catalog = Catalog::with_shelves(map, shelves);
    catalog.judged = judged;
    info!(
        "Catalog loaded: {} items, {} more for search, {} on the chart list",
        catalog.len(),
        catalog.findable().count() - catalog.len(),
        catalog.chart_keys.len()
    );
    Ok(catalog)
}

/// What the builder decided: who vouches how strongly for a title, and what stands aside from the
/// rows. A set without those columns or that view loads as before, with nothing aside.
fn load_shelves(conn: &Connection, id_col: &str) -> Result<Shelves> {
    let has = |sql: &str| conn.query_row(sql, [], |_| Ok(())).is_ok();
    let mut shelves = Shelves::default();
    if !has("SELECT 1 FROM pragma_table_info('catalog') WHERE name = 'proof'") {
        return Ok(shelves);
    }
    let views: &[&str] = if has("SELECT 1 FROM sqlite_master WHERE name = 'catalog_search'") {
        &["catalog", "catalog_search"]
    } else {
        &["catalog"]
    };
    for view in views {
        let mut stmt = conn.prepare(&format!(
            "SELECT media_type, {id_col}, proof, shelf = 'soon' FROM {view} WHERE proof IS NOT NULL"
        ))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let key = item_key(row.get_ref(0)?.as_str()?, row.get::<_, i64>(1)? as u32);
            shelves.proof.insert(key, row.get::<_, f64>(2)? as f32);
            if row.get::<_, Option<bool>>(3)?.unwrap_or(false) {
                shelves.soon.insert(key);
            }
        }
    }
    if views.len() == 2 {
        let (sql, _) = catalog_sql(conn)?;
        let sql = sql.replace("FROM catalog", "FROM catalog_search");
        for item in read_catalog(conn, &sql, None)? {
            // nothing adult is found by name either, whatever a set says
            if !item.adult {
                shelves.aside.insert(item);
            }
        }
    }
    Ok(shelves)
}

/// Create a shared, atomically-swappable catalog pointer.
pub fn make_shared_catalog(files: &crate::manifest::DataFiles) -> Result<SharedCatalog> {
    let map = load_catalog(files)?;
    Ok(Arc::new(ArcSwap::from_pointee(map)))
}
