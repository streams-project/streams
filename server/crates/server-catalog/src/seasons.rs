//! Seasons and episodes of a series. They stay in the catalogue file, and one series is read at a
//! time, because the full list is far larger than anything a page needs at once.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _, params};

/// A season a title page names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeasonFact {
    pub number: u32,
    pub episodes: u32,
}

/// One episode as the data set holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpisodeFact {
    pub number: u32,
    pub name: String,
    pub overview: Option<String>,
    pub still: Option<String>,
    pub runtime: Option<u32>,
}

/// A season of a series that has not started yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeasonStart {
    pub series: u32,
    pub season: u32,
    /// YYYY-MM-DD
    pub air_date: String,
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

/// The numbered seasons of a series. Season 0 holds specials, which no menu lists. None when the
/// file could not be read for them, as one built without episodes cannot.
#[must_use]
pub fn seasons_of(conn: &Connection, series: u32) -> Option<Vec<SeasonFact>> {
    let read = || -> rusqlite::Result<Vec<SeasonFact>> {
        let mut statement = conn.prepare_cached(
            "SELECT season_number, count(*) FROM episodes
             WHERE media_type = 'tv' AND title_id = ?1 AND season_number > 0
             GROUP BY season_number ORDER BY season_number",
        )?;
        let rows = statement.query_map(params![series], |row| {
            Ok(SeasonFact {
                number: row.get(0)?,
                episodes: row.get(1)?,
            })
        })?;
        rows.collect()
    };
    read().ok()
}

/// Seasons after the first that start after `after` and on or before `until` (both YYYY-MM-DD),
/// earliest first: a series coming back. None when the file could not be read for them.
#[must_use]
pub fn seasons_starting(conn: &Connection, after: &str, until: &str) -> Option<Vec<SeasonStart>> {
    let read = || -> rusqlite::Result<Vec<SeasonStart>> {
        let mut statement = conn.prepare_cached(
            "SELECT title_id, season_number, air_date FROM seasons
             WHERE media_type = 'tv' AND season_number > 1 AND air_date > ?1 AND air_date <= ?2
             ORDER BY air_date, title_id",
        )?;
        let rows = statement.query_map(params![after, until], |row| {
            Ok(SeasonStart {
                series: row.get(0)?,
                season: row.get(1)?,
                air_date: row.get(2)?,
            })
        })?;
        rows.collect()
    };
    read().ok()
}

/// The episode after this one in the set's order, across seasons. Specials sit in season 0 and
/// are left out, the same as in the list a viewer sees.
#[must_use]
pub fn next_episode(db: &Path, series: u32, season: u32, episode: u32) -> Option<(u32, u32)> {
    let conn = crate::sqlite::open_read_only(db).ok()?;
    episode_after(&conn, series, season, episode)?
}

/// The same from an open file: none inside for the last episode, and none when the file could not
/// be read for it.
#[must_use]
#[expect(clippy::option_option, reason = "a fault is not the last episode")]
pub(crate) fn episode_after(
    conn: &Connection,
    series: u32,
    season: u32,
    episode: u32,
) -> Option<Option<(u32, u32)>> {
    conn.prepare_cached(
        "SELECT season_number, episode_number FROM episodes
             WHERE media_type = 'tv' AND title_id = ?1 AND season_number > 0
               AND (season_number > ?2 OR (season_number = ?2 AND episode_number > ?3))
             ORDER BY season_number, episode_number LIMIT 1",
    )
    .and_then(|mut find| {
        find.query_row(params![series, season, episode], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()
    })
    .ok()
}

/// Whether a season has every episode it says it has. One that is missing, says nothing of its
/// length or says it has none may be known only in part. None when the file could not be read.
pub(crate) fn is_whole_season(conn: &Connection, series: u32, season: u32) -> Option<bool> {
    conn.prepare_cached(
        "SELECT count(*), (SELECT episode_count FROM seasons
             WHERE media_type = 'tv' AND title_id = ?1 AND season_number = ?2) FROM episodes
             WHERE media_type = 'tv' AND title_id = ?1 AND season_number = ?2",
    )
    .and_then(|mut find| {
        find.query_row(params![series, season], |row| {
            let (listed, says): (u32, Option<u32>) = (row.get(0)?, row.get(1)?);
            Ok(says.is_some_and(|says| says > 0 && listed >= says))
        })
    })
    .ok()
}

/// One season's name and episodes, or none inside when the set does not have it. None when the file
/// could not be read for it.
#[must_use]
pub fn episodes_of(conn: &Connection, series: u32, season: u32) -> Option<crate::kept::Season> {
    let name = conn
        .prepare_cached(
            "SELECT name FROM seasons WHERE media_type = 'tv' AND title_id = ?1 AND season_number = ?2",
        )
        .and_then(|mut find| {
            find.query_row(params![series, season], |row| {
                row.get::<_, Option<String>>(0)
            })
        })
        .ok()
        .and_then(filled);
    let mut statement = conn
        .prepare_cached(
            "SELECT episode_number, name, overview, still_path, runtime FROM episodes
             WHERE media_type = 'tv' AND title_id = ?1 AND season_number = ?2
             ORDER BY episode_number",
        )
        .ok()?;
    let rows = statement
        .query_map(params![series, season], |row| {
            Ok(EpisodeFact {
                number: row.get(0)?,
                name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                overview: filled(row.get(2)?),
                still: filled(row.get(3)?),
                runtime: row.get(4)?,
            })
        })
        .ok()?;
    let episodes: Vec<EpisodeFact> = rows.collect::<rusqlite::Result<_>>().ok()?;
    Some((!episodes.is_empty()).then_some((name, episodes)))
}
