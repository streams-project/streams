//! A wide card that is found while the server runs reaches pages that were made before it.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use contract::client::DeviceClass;
use contract::screen::{ScreenName, SectionKind, Tile};
use server_catalog::DataSet;
use server_catalog::sample::{sample_trust, write_sample};
use server_domain::catalog::{CardChoice, CatalogItem};
use server_pages::{Pages, Personal, ScreenAsk};
use server_rules::answer::{Cards, Cleared as _, Images};
use server_rules::{Tier, Viewer};

/// Finds a card for one title, once it is told to.
#[derive(Debug, Default)]
struct One {
    of: Mutex<Option<u32>>,
    asked: AtomicU32,
}

impl Cards for One {
    fn card(&self, item: &CatalogItem) -> Option<Arc<CardChoice>> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        (*self.of.lock().unwrap() == Some(item.title_id)).then(|| {
            Arc::new(CardChoice {
                picture: "/found.jpg".into(),
                logo: "/name.png".into(),
                at: [50, 600, 400, 200],
                white: false,
            })
        })
    }
}

fn tiles(pages: &Pages, data: &DataSet, language: &str) -> Vec<(SectionKind, Tile)> {
    let ask = ScreenAsk {
        screen: ScreenName::Home,
        genre: None,
        class: DeviceClass::Web,
        now_ms: 1_700_000_100_000,
        owner: String::from("owner"),
        seed: String::from("seed"),
        personal: Personal::default(),
        blocked_rows: Vec::new(),
        language: language.to_owned(),
    };
    let page = pages
        .screen(data, &Viewer::visitor(Tier::Adult), &ask)
        .unwrap();
    let screen = page.cleared_wire().into_owned();
    let of = |section: &contract::screen::Section| {
        let kind = section.kind;
        section
            .tiles
            .iter()
            .map(move |tile| (kind, tile.clone()))
            .collect::<Vec<_>>()
    };
    screen.sections.iter().flat_map(of).collect()
}

#[test]
fn a_kept_tile_is_made_again_when_its_card_is_found_and_the_others_stay() {
    let folder = std::env::temp_dir().join(format!("cards-found-{}", std::process::id()));
    let data = DataSet::load(&write_sample(&folder), &sample_trust()).expect("sample");
    let found = Arc::new(One::default());
    let mut pages = Pages::new(Images::new(Some("https://images.example/t")));
    pages.use_cards(found.clone());
    for language in ["", "fr"] {
        *found.of.lock().unwrap() = None;
        let before = tiles(&pages, &data, language);
        assert!(before.iter().all(|(_, tile)| tile.card.is_none()));
        assert!(
            found.asked.load(Ordering::Relaxed) > 0,
            "a page says what it lacks"
        );
        let (_, lucky) = before
            .iter()
            .find(|(kind, _)| *kind == SectionKind::Row)
            .expect("a row")
            .clone();
        *found.of.lock().unwrap() = Some(lucky.title.id());
        let after = tiles(&pages, &data, language);
        assert_eq!(before.len(), after.len());
        for ((_, was), (_, is)) in before.iter().zip(&after) {
            assert_eq!(was.title, is.title);
            let card = is.card.as_ref().map(|card| card.left);
            if is.title.id() == lucky.title.id() {
                assert_eq!(card, Some(50), "in every row it is in, in {language:?}");
            } else {
                assert_eq!(was, is);
            }
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}
