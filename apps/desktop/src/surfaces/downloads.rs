//! Offline Downloads library screen for the active profile.
//!
//! Pure surface layout over `Scene`: reads verified download entries handed in by the shell and
//! emits [`Ask::PlayDownload`] / [`Ask::DeleteDownload`] / [`Ask::RefreshDownloads`] without ever
//! naming an adapter or touching the filesystem directly.

use contract::address;
use contract::{EpisodeRef, TitleKey};

use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// A verified, unexpired offline download entry presented by the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadItem {
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub label: Option<String>,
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

/// Total vertical height of the downloads screen for wheel scrolling.
pub(super) fn page_high(surface: &Surface, _window: super::Window) -> f64 {
    let header_h = 84.0;
    let err_h = if surface.download_error.is_some() {
        64.0
    } else {
        0.0
    };
    let rows_h = if surface.saved_downloads.is_empty() {
        260.0
    } else {
        (surface.saved_downloads.len() as f64) * 88.0 + 48.0
    };
    sizes::BAR_HIGH + header_h + err_h + rows_h + sizes::ROW_GAP
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(880.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    // Header row: Back button + title + count chip.
    let back_rect = Rect::new(col_x, y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .border(Ink::Text, 0.12, 1.0)
            .touched(Touch::Does(Ask::Local(LocalMove::CloseDownloads)))
            .saying(surface.text("common.back")),
    );
    scene.add(Part::glyph(
        Rect::new(back_rect.x + 10.0, back_rect.y + 10.0, 20.0, 20.0),
        Ink::Text,
        Glyph::Back,
    ));

    let title_x = col_x + 54.0;
    let (head_size, head_high) = sizes::row_title(wide);
    scene.add(
        Part::words(
            Rect::new(
                title_x,
                y + (40.0 - head_high) / 2.0,
                (col_wide - 140.0).max(80.0),
                head_high,
            ),
            Ink::Text,
            surface.text("downloads.title"),
            head_size.max(24.0),
            600,
        )
        .displayed(),
    );

    if !surface.saved_downloads.is_empty() {
        let count_text = surface.in_digits(&surface.saved_downloads.len().to_string());
        let badge_w = (count_text.chars().count() as f64 * 10.0 + 20.0).clamp(32.0, 72.0);
        let badge_rect = Rect::new(col_x + col_wide - badge_w, y + 6.0, badge_w, 28.0);
        scene.add(Part::plate(badge_rect, Ink::Raised, Corner::Chip).border(Ink::Text, 0.10, 1.0));
        scene.add(Part::words(badge_rect, Ink::Muted, count_text, 13.0, 600).middle());
    }

    y += 60.0;

    // Error banner when opening a saved download fails (expired or missing file).
    if let Some(err_key) = &surface.download_error {
        let err_text = surface.text(err_key);
        if !err_text.is_empty() {
            let err_rect = Rect::new(col_x, y, col_wide, 48.0);
            scene.add(
                Part::plate(err_rect, Ink::Join, Corner::Field)
                    .opacity(0.22)
                    .border(Ink::Join, 0.55, 1.0),
            );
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
            y += 64.0;
        }
    }

    if surface.saved_downloads.is_empty() {
        let empty_h = 220.0;
        let card = Rect::new(col_x, y + 12.0, col_wide, empty_h);
        scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.08, 1.0));
        let icon_box = Rect::new(card.x + (card.wide - 56.0) / 2.0, card.y + 44.0, 56.0, 56.0);
        scene.add(Part::plate(icon_box, Ink::Raised, Corner::Button).border(Ink::Text, 0.10, 1.0));
        scene.add(Part::glyph(
            Rect::new(icon_box.x + 15.0, icon_box.y + 15.0, 26.0, 26.0),
            Ink::Muted,
            Glyph::Download,
        ));
        scene.add(
            Part::words(
                Rect::new(
                    card.x + 24.0,
                    icon_box.bottom() + 20.0,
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
            icon_box.bottom() + 58.0,
            browse_w,
            40.0,
        );
        scene.add(
            Part::plate(browse_rect, Ink::Raised, Corner::Button)
                .border(Ink::Text, 0.12, 1.0)
                .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
                .saying(surface.text("nav.home")),
        );
        scene
            .add(Part::words(browse_rect, Ink::Text, surface.text("nav.home"), 14.0, 500).middle());
        return;
    }

    let scope = surface.active_download_scope().unwrap_or_default();
    let play_word = surface.text("player.open_download");
    let delete_word = surface.text("player.delete_download");

    for item in &surface.saved_downloads {
        let row_h = 78.0;
        let row = Rect::new(col_x, y, col_wide, row_h);
        scene.add(Part::plate(row, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));

        // Left circular play indicator.
        let icon_rect = Rect::new(row.x + 16.0, row.y + (row_h - 44.0) / 2.0, 44.0, 44.0);
        scene.add(
            Part::plate(icon_rect, Ink::Raised, Corner::Button)
                .border(Ink::Text, 0.12, 1.0)
                .touched(Touch::Does(Ask::PlayDownload {
                    scope: scope.clone(),
                    title: item.title,
                    episode: item.episode.clone(),
                }))
                .saying(play_word.clone()),
        );
        scene.add(Part::glyph(
            Rect::new(icon_rect.x + 13.0, icon_rect.y + 12.0, 20.0, 20.0),
            Ink::Text,
            Glyph::Play,
        ));

        // Delete button at right edge.
        let del_rect = Rect::new(row.right() - 56.0, row.y + (row_h - 40.0) / 2.0, 40.0, 40.0);
        scene.add(
            Part::plate(del_rect, Ink::Raised, Corner::Button)
                .opacity(0.7)
                .border(Ink::Text, 0.10, 1.0)
                .touched(Touch::Does(Ask::DeleteDownload {
                    scope: scope.clone(),
                    title: item.title,
                    episode: item.episode.clone(),
                }))
                .saying(delete_word.clone()),
        );
        scene.add(Part::glyph(
            Rect::new(del_rect.x + 10.0, del_rect.y + 10.0, 20.0, 20.0),
            Ink::Muted,
            Glyph::Trash,
        ));

        // Play download button beside Delete (scales cleanly with localized label length).
        let play_btn_w = if wide < 520.0 {
            0.0
        } else {
            ((play_word.chars().count() as f64) * 7.8 + 46.0)
                .clamp(124.0, (row.wide * 0.36).max(124.0))
        };
        if play_btn_w > 0.0 {
            let play_rect = Rect::new(
                del_rect.x - play_btn_w - 10.0,
                row.y + (row_h - 38.0) / 2.0,
                play_btn_w,
                38.0,
            );
            scene.add(
                Part::plate(play_rect, Ink::Text, Corner::Button)
                    .touched(Touch::Does(Ask::PlayDownload {
                        scope: scope.clone(),
                        title: item.title,
                        episode: item.episode.clone(),
                    }))
                    .saying(play_word.clone()),
            );
            scene.add(Part::glyph(
                Rect::new(play_rect.x + 12.0, play_rect.y + 11.0, 16.0, 16.0),
                Ink::Background,
                Glyph::Play,
            ));
            scene.add(Part::words(
                Rect::new(
                    play_rect.x + 34.0,
                    play_rect.y + 9.0,
                    play_rect.wide - 42.0,
                    20.0,
                ),
                Ink::Background,
                play_word.clone(),
                13.0,
                600,
            ));
        }

        // Title and optional episode label.
        let text_x = icon_rect.right() + 16.0;
        let text_right = if play_btn_w > 0.0 {
            del_rect.x - play_btn_w - 22.0
        } else {
            del_rect.x - 12.0
        };
        let text_w = (text_right - text_x).max(40.0);
        let display_name = item
            .label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| item.title.to_string());

        if let Some(ep) = &item.episode {
            scene.add(Part::words(
                Rect::new(text_x, row.y + 16.0, text_w, 24.0),
                Ink::Text,
                display_name,
                16.0,
                600,
            ));
            let ep_label = format!(
                "S{} · E{}",
                surface.in_digits(&ep.season.to_string()),
                surface.in_digits(&ep.episode.to_string())
            );
            scene.add(Part::words(
                Rect::new(text_x, row.y + 42.0, text_w, 20.0),
                Ink::Muted,
                ep_label,
                13.0,
                400,
            ));
        } else {
            scene.add(Part::words(
                Rect::new(text_x, row.y + (row_h - 24.0) / 2.0, text_w, 24.0),
                Ink::Text,
                display_name,
                16.0,
                600,
            ));
        }

        y += row_h + 10.0;
    }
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
            },
            DownloadItem {
                title: ep_title,
                episode: Some(ep.clone()),
                label: Some("Night Shift".to_owned()),
            },
        ]);
        let _ = surface.open_downloads();
        let scene = surface.draw(window);
        assert!(scene.says("Glass Horizon"));
        assert!(scene.says("Night Shift"));
        assert!(scene.says("S2 · E4"));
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
            "player.delete_download",
            "player.open_download",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }
}
