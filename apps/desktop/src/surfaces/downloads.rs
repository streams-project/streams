//! Offline Downloads library screen for the active profile.
//!
//! Pure surface layout over `Scene`: reads verified download entries handed in by the shell and
//! emits [`Ask::PlayDownload`] / [`Ask::DeleteDownload`] / [`Ask::RefreshDownloads`] without ever
//! naming an adapter or touching the filesystem directly.

use contract::address;
use contract::{EpisodeRef, TitleKey};

use contract::screen::ImageRole;

use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Ticket, Touch};
use super::{Ask, LocalMove, Surface, sizes};
use super::{browse, cards};

/// A verified, unexpired offline download entry presented by the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadItem {
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub label: Option<String>,
    /// How much of the disk it takes, or nothing where that is not known.
    pub bytes: u64,
}

/// Lifecycle state of the current Watch screen's download action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DownloadStatus {
    #[default]
    Idle,
    Downloading,
    Downloaded,
    Failed,
}

/// How tall one saved title is, and its picture, which is 16:9.
fn row_high(wide: f64) -> f64 {
    if wide < NARROW { 88.0 } else { 112.0 }
}

fn art_wide(wide: f64) -> f64 {
    if wide < NARROW { 104.0 } else { 144.0 }
}

/// The width under which a row has no room for a button with words beside its picture.
const NARROW: f64 = 600.0;

/// The head of the page, and the banner under it when a saved file could not be opened.
const HEAD: f64 = 68.0;
const BANNER: f64 = 64.0;

/// Total vertical height of the downloads screen for wheel scrolling.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let banner = if surface.download_error.is_some() {
        BANNER
    } else {
        0.0
    };
    let rows = if surface.saved_downloads.is_empty() {
        260.0
    } else {
        surface.saved_downloads.len() as f64 * row_high(window.wide)
    };
    sizes::BAR_HIGH + 28.0 + HEAD + banner + rows + 2.0 * sizes::ROW_GAP
}

/// A size on disk the way a file manager says it, in the viewer's own digits.
fn disk_size(surface: &Surface, bytes: u64) -> Option<String> {
    const UNIT: f64 = 1000.0;
    if bytes == 0 {
        return None;
    }
    let mut left = bytes as f64;
    let mut name = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if left < UNIT {
            break;
        }
        left /= UNIT;
        name = next;
    }
    let said = if left < 10.0 && name != "B" {
        format!("{left:.1}")
    } else {
        format!("{left:.0}")
    };
    let digits = surface.in_digits(&said);
    let key = match name {
        "MB" => Some("size.mb"),
        "GB" => Some("size.gb"),
        _ => None,
    };
    if let Some(template) = key.and_then(|k| surface.maybe_text(k)) {
        return Some(template.replace("{n}", &digits));
    }
    Some(format!("{digits} {name}"))
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(960.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    let back_rect = Rect::new(col_x, y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .touched(Touch::Does(Ask::Local(LocalMove::CloseDownloads)))
            .saying(surface.text("common.back")),
    );
    scene.add(Part::glyph(
        Rect::new(back_rect.x + 10.0, back_rect.y + 10.0, 20.0, 20.0),
        Ink::Text,
        Glyph::Back,
    ));
    scene.add(
        Part::words(
            Rect::new(col_x + 56.0, y, (col_wide - 56.0).max(80.0), 40.0),
            Ink::Text,
            surface.text("downloads.title"),
            30.0,
            700,
        )
        .displayed(),
    );
    y += HEAD;

    // Error banner when opening a saved download fails (expired or missing file).
    if let Some(err_key) = &surface.download_error {
        let err_text = surface.text(err_key);
        if !err_text.is_empty() {
            let err_rect = Rect::new(col_x, y, col_wide, 48.0);
            scene.add(Part::plate(err_rect, Ink::Join, Corner::Field).opacity(0.22));
            scene.add(Part::words(
                Rect::new(
                    err_rect.x + 16.0,
                    err_rect.y + 13.0,
                    err_rect.wide - 32.0,
                    22.0,
                ),
                Ink::Text,
                err_text,
                14.0,
                500,
            ));
            y += BANNER;
        }
    }

    if surface.saved_downloads.is_empty() {
        let card = Rect::new(col_x, y, col_wide, 244.0);
        cards::list(scene, card);
        let icon_box = Rect::new(card.x + (card.wide - 56.0) / 2.0, card.y + 44.0, 56.0, 56.0);
        scene.add(Part::plate(icon_box, Ink::Raised, Corner::Button));
        scene.add(Part::glyph(
            Rect::new(icon_box.x + 15.0, icon_box.y + 15.0, 26.0, 26.0),
            Ink::Muted,
            Glyph::Download,
        ));
        scene.add(
            Part::words(
                Rect::new(
                    card.x + 24.0,
                    icon_box.bottom() + 18.0,
                    card.wide - 48.0,
                    26.0,
                ),
                Ink::Text,
                surface.text("downloads.empty"),
                17.0,
                500,
            )
            .middle(),
        );
        let browse_w = 164.0_f64.min(card.wide - 48.0);
        let browse_rect = Rect::new(
            card.x + (card.wide - browse_w) / 2.0,
            icon_box.bottom() + 60.0,
            browse_w,
            40.0,
        );
        scene.add(
            Part::plate(browse_rect, Ink::Raised, Corner::Button)
                .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
                .saying(surface.text("nav.home")),
        );
        scene
            .add(Part::words(browse_rect, Ink::Text, surface.text("nav.home"), 14.0, 500).middle());
        return;
    }

    let high = row_high(wide);
    let count = surface.saved_downloads.len() as f64;
    cards::list(scene, Rect::new(col_x, y, col_wide, count * high));
    for (place, item) in surface.saved_downloads.iter().enumerate() {
        saved(
            surface,
            scene,
            Rect::new(col_x, y, col_wide, high),
            item,
            place > 0,
        );
        y += high;
    }
}

/// One saved title: its picture, what it is, and the two things a viewer does with it.
fn saved(surface: &Surface, scene: &mut Scene, row: Rect, item: &DownloadItem, ruled: bool) {
    let wide = scene.window.wide;
    let pad = if wide < NARROW { 12.0 } else { 16.0 };
    let scope = surface.active_download_scope().unwrap_or_default();
    let play = Ask::PlayDownload {
        scope: scope.clone(),
        title: item.title,
        episode: item.episode.clone(),
    };
    let play_says = surface.text("player.open_download");
    let name = item
        .label
        .as_deref()
        .filter(|said| !said.trim().is_empty())
        .map_or_else(|| item.title.to_string(), str::to_owned);
    // The server's own page for the title, when it is in reach. The file plays without it.
    let facts = surface.facts_of(item.title);

    let art_w = art_wide(wide);
    let art_h = art_w * 9.0 / 16.0;
    let art = Rect::new(row.x + pad, row.y + (row.high - art_h) / 2.0, art_w, art_h);
    let text_x = art.right() + 20.0;
    if ruled {
        cards::hairline(scene, text_x, row.y, row.right() - pad - text_x);
    }
    scene.add(
        Part::plate(art, Ink::Raised, Corner::CompactCard)
            .touched(Touch::Does(play.clone()))
            .saying(play_says.clone()),
    );
    let picture = [
        ImageRole::Backdrop,
        ImageRole::Still,
        ImageRole::Art,
        ImageRole::Poster,
    ]
    .iter()
    .find_map(|role| {
        let images = facts.map_or(&[][..], |detail| detail.images.as_slice());
        images.iter().find(|image| image.role == *role)
    });
    if let Some(image) = picture {
        scene.add(Part::picture(art, Corner::CompactCard, image.url.clone()));
    } else {
        scene.add(Part::scrim(
            art,
            Ink::Accent,
            Corner::CompactCard,
            ScrimDir::TopToBottom,
            0.30,
            0.06,
        ));
    }
    let disc = Rect::new(
        art.x + (art.wide - 32.0) / 2.0,
        art.y + (art.high - 32.0) / 2.0,
        32.0,
        32.0,
    );
    scene.add(Part::plate(disc, Ink::Background, Corner::Button).opacity(0.58));
    scene.add(Part::glyph(
        Rect::new(disc.x + 9.5, disc.y + 9.0, 14.0, 14.0),
        Ink::Text,
        Glyph::Play,
    ));

    let bin = Rect::new(
        row.right() - pad - 40.0,
        row.y + (row.high - 40.0) / 2.0,
        40.0,
        40.0,
    );
    let mut text_right = bin.x - 12.0;
    if wide >= NARROW {
        let word = surface.text("common.play");
        let button_w = (word.chars().count() as f64 * 8.4 + 56.0).clamp(92.0, 180.0);
        let button = Rect::new(
            bin.x - 8.0 - button_w,
            row.y + (row.high - 38.0) / 2.0,
            button_w,
            38.0,
        );
        scene.add(
            Part::plate(button, Ink::Text, Corner::Button)
                .touched(Touch::Does(play))
                .saying(play_says),
        );
        let from = browse::beside_glyph(&word, 14.0, 20.0, button_w);
        scene.add(Part::glyph(
            Rect::new(button.x + from, button.y + 12.0, 14.0, 14.0),
            Ink::Background,
            Glyph::Play,
        ));
        scene.add(Part::words(
            Rect::new(
                button.x + from + 20.0,
                button.y + 9.0,
                button_w - from - 26.0,
                20.0,
            ),
            Ink::Background,
            word,
            14.0,
            600,
        ));
        text_right = button.x - 20.0;
    }
    scene.add(
        Part::plate(bin, Ink::Raised, Corner::Button)
            .opacity(0.01)
            .touched(Touch::Does(Ask::DeleteDownload {
                scope,
                title: item.title,
                episode: item.episode.clone(),
            }))
            .saying(surface.text("player.delete_download")),
    );
    scene.add(Part::glyph(
        Rect::new(bin.x + 10.0, bin.y + 10.0, 20.0, 20.0),
        Ink::Muted,
        Glyph::Trash,
    ));

    // Which episode it is, or for a film its year and length, and then how it sits on the disk.
    let which = if let Some(ep) = &item.episode {
        format!(
            "S{} · E{}",
            surface.in_digits(&ep.season.to_string()),
            surface.in_digits(&ep.episode.to_string())
        )
    } else {
        let year = facts
            .and_then(|detail| detail.year)
            .map(|year| surface.in_digits(&year.to_string()));
        let length = facts
            .and_then(|detail| detail.runtime_min)
            .map(|min| browse::length(surface, min));
        let said: Vec<String> = [year, length].into_iter().flatten().collect();
        said.join("  ·  ")
    };
    let age = facts
        .and_then(|detail| detail.age.as_ref())
        .map(|mark| Ticket::new(mark, 12.0));
    let mut status = surface.text("player.downloaded");
    if let Some(size) = disk_size(surface, item.bytes) {
        status.push_str("  ·  ");
        status.push_str(&size);
    }
    let text_w = (text_right - text_x).max(40.0);
    let has_which = !which.is_empty() || age.is_some();
    let block = 24.0 + if has_which { 24.0 } else { 0.0 } + 22.0;
    let mut at = row.y + (row.high - block) / 2.0;
    scene.add(Part::words(
        Rect::new(text_x, at, text_w, 24.0),
        Ink::Text,
        name,
        17.0,
        600,
    ));
    at += 24.0;
    if has_which {
        scene.add(
            Part::words(
                Rect::new(text_x, at, text_w, 24.0),
                Ink::Text,
                which,
                13.5,
                500,
            )
            .opacity(0.86)
            .then_ticket(age),
        );
        at += 24.0;
    }
    scene.add(Part::glyph(
        Rect::new(text_x, at + 5.0, 12.0, 12.0),
        Ink::Muted,
        Glyph::Check,
    ));
    scene.add(Part::words(
        Rect::new(text_x + 18.0, at, (text_w - 18.0).max(20.0), 22.0),
        Ink::Muted,
        status,
        13.0,
        400,
    ));
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{SessionState, SessionView, Target, View};
    use contract::{EpisodeRef, TitleKey};

    use super::super::reading::english;
    use super::super::tests::route;
    use super::super::{Ask, DownloadItem, Surface, Window};
    use crate::host::Turn;

    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    fn signed_in_surface(profile: &str) -> Surface {
        let mut surface = Surface::new();
        surface.set_download_scope_prefix("https://srv.example");
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some(profile.to_owned()),
                scope: Some(profile.to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = surface.apply(&turn);
        surface
    }

    #[test]
    fn empty_downloads_screen_renders_cleanly_at_all_widths() {
        let book = english();
        let mut surface = signed_in_surface("p-1");
        let asks = surface.open_downloads();
        assert_eq!(
            asks,
            vec![Ask::RefreshDownloads {
                scope: "https://srv.example/p-1".to_owned(),
            }]
        );
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert!(scene.says(&book["downloads.title"]), "at {wide}");
            assert!(scene.says(&book["downloads.empty"]), "at {wide}");
            assert!(scene.outside().is_empty(), "outside at {wide}");
        }
    }

    #[test]
    fn saved_downloads_emit_play_and_delete_asks_and_isolate_on_profile_switch() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in_surface("p-a");
        let movie = TitleKey::parse("movie:101").expect("movie");
        let ep_title = TitleKey::parse("tv:202").expect("tv");
        let ep = EpisodeRef {
            season: 2,
            episode: 4,
        };
        surface.set_downloads(vec![
            DownloadItem {
                title: movie,
                episode: None,
                label: Some("Glass Horizon".to_owned()),
                bytes: 1_240_000_000,
            },
            DownloadItem {
                title: ep_title,
                episode: Some(ep.clone()),
                label: Some("Night Shift".to_owned()),
                bytes: 318_400_000,
            },
        ]);
        let _ = surface.open_downloads();
        let scene = surface.draw(window);
        assert!(scene.says("Glass Horizon"));
        assert!(scene.says("Night Shift"));
        assert!(scene.says("S2 · E4"));
        let downloaded = &book["player.downloaded"];
        assert!(scene.says(&format!("{downloaded}  ·  1.2 GB")));
        assert!(scene.says(&format!("{downloaded}  ·  318 MB")));
        assert!(scene.outside().is_empty());

        let play_asks = surface.press(window, &book["player.open_download"]);
        assert_eq!(
            play_asks,
            vec![Ask::PlayDownload {
                scope: "https://srv.example/p-a".to_owned(),
                title: ep_title,
                episode: Some(ep.clone()),
            }]
        );
        let del_asks = surface.press(window, &book["player.delete_download"]);
        assert_eq!(
            del_asks,
            vec![Ask::DeleteDownload {
                scope: "https://srv.example/p-a".to_owned(),
                title: ep_title,
                episode: Some(ep),
            }]
        );

        // Switching to Profile B immediately clears Profile A's downloads and refreshes Profile B.
        let mut switch = Turn::default();
        switch.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-b".to_owned()),
                scope: Some("p-b".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let follow = surface.apply(&switch);
        assert!(
            follow.iter().any(|a| matches!(
                a,
                Ask::RefreshDownloads { scope } if scope == "https://srv.example/p-b"
            )),
            "switching profiles must refresh downloads for new scope: {follow:?}"
        );
        let after = surface.draw(window);
        assert!(!after.says("Glass Horizon"));
        assert!(after.says(&book["downloads.empty"]));
    }

    #[test]
    fn every_label_downloads_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "downloads.empty",
            "downloads.open_error",
            "downloads.title",
            "nav.home",
            "common.play",
            "player.delete_download",
            "player.downloaded",
            "player.open_download",
            "size.gb",
            "size.mb",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }

    #[test]
    fn download_sizes_use_localized_mb_and_gb_strings() {
        let ar_book: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&crate::surfaces::reading::source("strings/ar.json")).expect("ar");
        let en_book = english();
        let strip_isolates = |s: String| s.replace(['\u{2068}', '\u{2069}'], "");

        let mut surface = Surface::new();
        surface.lang = String::from("ar");
        surface.rtl = true;
        surface.digits = String::from("arab");
        surface.words = ar_book;
        assert_eq!(
            super::disk_size(&surface, 1_200_000_000)
                .map(&strip_isolates)
                .as_deref(),
            Some("١.٢ غ.ب")
        );
        assert_eq!(
            super::disk_size(&surface, 318_000_000)
                .map(&strip_isolates)
                .as_deref(),
            Some("٣١٨ م.ب")
        );

        surface.lang = String::from("en");
        surface.rtl = false;
        surface.digits = String::from("latn");
        surface.words = en_book;
        assert_eq!(
            super::disk_size(&surface, 1_200_000_000)
                .map(&strip_isolates)
                .as_deref(),
            Some("1.2 GB")
        );
        assert_eq!(
            super::disk_size(&surface, 318_000_000)
                .map(&strip_isolates)
                .as_deref(),
            Some("318 MB")
        );
    }
}
