//! The New and Popular screen. A title the catalogue lacks has no certificate, so it cannot pass
//! the rules and stays off this screen until the data builder holds it.

use server_catalog::DataSet;
use server_catalog::det::HashSet;
use server_catalog::fresh::{FreshItem, parse_days};
use server_catalog::quality::chart_ok;
use server_domain::catalog::CatalogItem;

use crate::page::{Row, RowItem, Tier, eligible, is_childrens_title};

/// Titles in a row of this screen.
const ROW_TITLES: usize = 40;
const MIN_ROW_ITEMS: usize = 6;
/// A row of upcoming titles is shown from three.
pub(crate) const MIN_UPCOMING_ITEMS: usize = 3;
const SCREEN_ROWS: usize = 6;
/// New means released within this many days.
const NEW_DAYS: i64 = 60;

fn items_of<'a>(list: &[&Candidate<'a>]) -> Vec<&'a CatalogItem> {
    list.iter().map(|candidate| candidate.item).collect()
}

struct Candidate<'a> {
    item: &'a CatalogItem,
    /// The day it came out.
    release: Option<i64>,
    /// The day it is due: its own release, or the first episode of a series' next season.
    due: Option<i64>,
}

impl<'a> Candidate<'a> {
    fn read(item: &'a CatalogItem, fresh: &FreshItem, today: i64) -> Self {
        let release = parse_days(&fresh.release_date);
        let season = fresh
            .next_season
            .as_ref()
            .and_then(|season| parse_days(&season.air_date));
        Self {
            item,
            release: release.filter(|day| *day <= today),
            due: release
                .filter(|day| *day > today)
                .or_else(|| season.filter(|day| *day > today)),
        }
    }
}

fn chart<'a>(
    data: &'a DataSet,
    tier: Tier,
    kind: &str,
    year: i32,
    today: &str,
) -> Vec<&'a CatalogItem> {
    let mut items: Vec<&CatalogItem> = data
        .catalog
        .values()
        .filter(|i| i.media_type == kind && chart_ok(i) && eligible(tier, i, &data.profiles))
        .filter(|i| i.release_year.is_none_or(|y| y <= year))
        .filter(|i| !data.fresh.is_upcoming(&i.media_type, i.title_id, today))
        .filter(|i| tier.is_kids() || !is_childrens_title(&data.kids_channels, i))
        .collect();
    items.sort_unstable_by(|a, b| {
        b.popularity
            .total_cmp(&a.popularity)
            .then_with(|| a.id.cmp(&b.id))
    });
    items.truncate(10);
    items
}

fn row(title: String, archetype: &str, kind: &str, items: &[&CatalogItem]) -> Row {
    Row {
        title,
        archetype: archetype.to_owned(),
        kind: kind.to_owned(),
        items: items
            .iter()
            .map(|item| RowItem::from_catalog(item))
            .collect(),
        meta: None,
    }
}

/// Today's Top 10 of one kind (`movie` or `tv`) under a tier, first place first: the chart the
/// New and Popular screen shows.
#[must_use]
pub fn top_today<'a>(
    data: &'a DataSet,
    tier: Tier,
    kind: &str,
    today_days: i64,
) -> Vec<&'a CatalogItem> {
    let today = server_catalog::fresh::ymd(today_days);
    let year: i32 = today[..4].parse().unwrap_or(0);
    chart(data, tier, kind, year, &today)
}

/// Today's most watched titles for a visitor, a series and a film in turn, at most `count`. The
/// landing of a television shows them as cards after its showreel.
#[must_use]
pub fn public_trending(
    data: &DataSet,
    tier: Tier,
    today_days: i64,
    count: usize,
) -> Vec<&CatalogItem> {
    let today = server_catalog::fresh::ymd(today_days);
    let year: i32 = today[..4].parse().unwrap_or(0);
    let series = chart(data, tier, "tv", year, &today);
    let films = chart(data, tier, "movie", year, &today);
    let mut out = Vec::with_capacity(count);
    for at in 0..series.len().max(films.len()) {
        out.extend(series.get(at).copied());
        out.extend(films.get(at).copied());
    }
    out.truncate(count);
    out
}

/// The rows of the screen. Kids get their own order, and an adult's rows hold no children's titles.
#[must_use]
pub fn new_popular_rows(data: &DataSet, tier: Tier, today_days: i64) -> Vec<Row> {
    let today = server_catalog::fresh::ymd(today_days);
    let year: i32 = today[..4].parse().unwrap_or(0);
    let kids = tier.is_kids();
    let pool: Vec<Candidate<'_>> = data
        .fresh
        .items
        .iter()
        .filter_map(|fresh| {
            let key = server_catalog::catalog::item_key(&fresh.media_type, fresh.id);
            let item = data.catalog.get(&key)?;
            (data.catalog.new_or_coming(key)
                && eligible(tier, item, &data.profiles)
                && item.has_poster()
                && (kids || !is_childrens_title(&data.kids_channels, item)))
            .then(|| Candidate::read(item, fresh, today_days))
        })
        .collect();
    let by_popularity = |list: &mut Vec<&Candidate<'_>>, wanted: usize| {
        list.sort_by(|a, b| {
            b.item
                .popularity
                .total_cmp(&a.item.popularity)
                .then_with(|| a.item.id.cmp(&b.item.id))
        });
        list.truncate(wanted);
    };
    let mut new_on: Vec<&Candidate<'_>> = pool
        .iter()
        .filter(|c| {
            c.item.has_backdrop() && c.release.is_some_and(|day| today_days - day <= NEW_DAYS)
        })
        .collect();
    by_popularity(&mut new_on, ROW_TITLES);
    new_on.sort_by_key(|candidate| std::cmp::Reverse(candidate.release));
    let soon = |low: i64, high: i64| {
        let mut list: Vec<&Candidate<'_>> = pool
            .iter()
            .filter(|c| {
                c.due
                    .is_some_and(|day| (low..=high).contains(&(day - today_days)))
            })
            .collect();
        by_popularity(&mut list, ROW_TITLES);
        list.sort_by_key(|candidate| candidate.due);
        list
    };
    let (this_week, next_week, later) = (soon(1, 7), soon(8, 14), soon(15, 365));
    let films = chart(data, tier, "movie", year, &today);
    let series = chart(data, tier, "tv", year, &today);
    let (film_name, series_name) = if kids {
        ("Top 10 Kids' Films Today", "Top 10 Kids' Series Today")
    } else {
        ("Top 10 Films Today", "Top 10 Series Today")
    };
    let new_row = row(String::from("New Here"), "new", "new", &items_of(&new_on));
    let film_row = row(film_name.to_owned(), "trending", "", &films);
    let series_row = row(series_name.to_owned(), "trending", "", &series);
    let week = row(
        String::from("Coming This Week"),
        "soon",
        "soon",
        &items_of(&this_week),
    );
    let next = row(
        String::from("Coming Next Week"),
        "soon",
        "soon",
        &items_of(&next_week),
    );
    let wait = row(
        String::from("Worth the Wait"),
        "soon",
        "soon",
        &items_of(&later),
    );
    let order = if kids {
        vec![new_row, series_row, week, wait, film_row, next]
    } else {
        vec![new_row, film_row, series_row, week, next, wait]
    };
    keep_rows(order)
}

/// A title shows once, in the first row that has it, and charts keep all of theirs. A row needs
/// six titles, or three when upcoming.
fn keep_rows(order: Vec<Row>) -> Vec<Row> {
    let mut seen: HashSet<u32> = HashSet::default();
    let mut out = Vec::new();
    for mut row in order {
        let ranked = row.archetype == "trending";
        if !ranked {
            row.items.retain(|item| seen.insert(item.id));
        }
        let min = if row.kind == "soon" {
            MIN_UPCOMING_ITEMS
        } else {
            MIN_ROW_ITEMS
        };
        if !row.items.is_empty() && (ranked || row.items.len() >= min) {
            out.push(row);
        }
        if out.len() >= SCREEN_ROWS {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use server_catalog::fresh::FreshStore;
    use server_catalog::sample::{sample_trust, write_sample};

    const TODAY: &str = "2023-11-14";

    fn set(name: &str, fresh: &serde_json::Value) -> DataSet {
        let dir = std::env::temp_dir().join(format!("new-popular-{name}-{}", std::process::id()));
        let mut data = DataSet::load(&write_sample(&dir), &sample_trust()).expect("the sample");
        data.fresh = FreshStore::from_json(&fresh.to_string()).expect("a list");
        data
    }

    fn ids(rows: &[Row], title: &str) -> Vec<u32> {
        rows.iter()
            .find(|row| row.title == title)
            .map(|row| row.items.iter().map(|item| item.id & !(1 << 31)).collect())
            .unwrap_or_default()
    }

    /// Films 100 and 103 and series 102, 105 of the sample are all suitable for an adult.
    #[test]
    fn a_series_with_a_dated_new_season_is_coming_on_the_day_it_returns() {
        let film = |id: u32, day: &str| serde_json::json!({ "media_type": "movie", "id": id, "release_date": day });
        let data = set(
            "season",
            &serde_json::json!({ "items": [
                film(100, "2023-11-20"),
                film(103, "2023-11-16"),
                { "media_type": "tv", "id": 102, "release_date": "2019-01-01",
                  "next_season": { "number": 3, "air_date": "2023-11-18" } },
                { "media_type": "tv", "id": 105, "release_date": "2019-01-01",
                  "next_season": { "number": 2, "air_date": TODAY } },
            ]}),
        );
        let rows = new_popular_rows(&data, Tier::Adult, parse_days(TODAY).unwrap());
        // In date order, and a season that starts today is no longer coming.
        assert_eq!(ids(&rows, "Coming This Week"), [103, 102, 100]);
    }

    /// The loader writes the word, the age rule reads it, and a reality show on a PG opens by it.
    #[test]
    fn a_reality_show_of_a_childrens_channel_opens_to_a_child() {
        use server_catalog::catalog::{CHILDRENS_CHANNEL, Catalog, item_key};
        use server_domain::catalog::KidsChannels;
        assert_eq!(CHILDRENS_CHANNEL, server_rules::CHILDRENS_CHANNEL);
        let data = set("channel", &serde_json::json!({ "items": [] }));
        let key = item_key("tv", server_catalog::sample::special::KIDS_REALITY);
        let mut items = (*data.catalog).clone();
        let show = items.get_mut(&key).expect("the reality show");
        (show.cert, show.cert_gb, show.cert_us) = (2, 2, 9);
        show.networks = vec!["A Channel".into()];
        let mut catalog = Catalog::new(items);
        let opens = |c: &Catalog| eligible(Tier::OlderKids, &c[&key], &data.profiles);
        assert!(!opens(&catalog));
        catalog.mark_childrens_channels(&KidsChannels::from_names(["A Channel"]));
        assert!(opens(&catalog));
    }

    /// A title nobody vouches for is found by name alone, even on the day it comes out. One that
    /// was judged to be coming keeps its place in the lists of what is new.
    #[test]
    fn a_new_title_nobody_vouches_for_stays_off_this_screen() {
        use server_catalog::catalog::{Catalog, Shelves, item_key};
        let film = |id: u32| serde_json::json!({ "media_type": "movie", "id": id, "release_date": "2023-11-16" });
        let mut data = set(
            "shelves",
            &serde_json::json!({ "items": [film(100), film(103), film(106), film(109)] }),
        );
        let mut items = (*data.catalog).clone();
        let mut shelves = Shelves::default();
        for id in [103, 106] {
            let key = item_key("movie", id);
            let item = items.remove(&key).expect("a title of the sample");
            shelves.aside.insert(key, item);
        }
        shelves.soon.insert(item_key("movie", 106));
        shelves.proof.insert(item_key("movie", 100), 0.8);
        data.catalog = Catalog::with_shelves(items, shelves);
        let rows = new_popular_rows(&data, Tier::Adult, parse_days(TODAY).unwrap());
        assert_eq!(ids(&rows, "Coming This Week"), [100, 106, 109]);
        let index = crate::search::TitleIndex::build(&data);
        let name = data
            .catalog
            .get(&item_key("movie", 103))
            .unwrap()
            .title
            .clone();
        let found = crate::search::search_keys(&data, &index, &[], Tier::Adult, &name, 10);
        assert!(found.contains(&item_key("movie", 103)), "a search finds it");
    }
}
