//! Notifications feed screen (`/notifications`) and top-bar unread bell helpers.
//!
//! Fetches `GET /v1/notifications` with cursor pagination, marks notices read via
//! `POST /v1/notifications/read`, refreshes `GET /v1/notifications/count`, and opens the notice's
//! title detail page.

use contract::address;
use contract::notification::NoticeKind;
use contract::screen::ImageRole;

use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// Localized chip key for a notification kind.
fn kind_label(kind: NoticeKind) -> Option<&'static str> {
    Some(match kind {
        NoticeKind::Coming => "notification.coming",
        NoticeKind::ReminderLive => "notification.reminder_live",
        NoticeKind::NewArrival => "notification.new_arrival",
        NoticeKind::NewSeason => "notification.new_season",
        NoticeKind::NewEpisode => "notification.new_episode",
        _ => return None,
    })
}

/// True for kinds meaning the title is ready to watch now (accented chip).
fn is_now(kind: NoticeKind) -> bool {
    matches!(kind, NoticeKind::ReminderLive | NoticeKind::NewArrival)
}

/// Accessible bell label reporting unread count or plain title when 0.
pub(super) fn bell_says(surface: &Surface) -> String {
    if surface.unread_notifications == 0 {
        return surface.text("notifications.title");
    }
    let count = surface.in_digits(&surface.unread_notifications.to_string());
    surface
        .filled("say.notifications_unread", "n", &count)
        .unwrap_or_else(|| surface.text("notifications.title"))
}

/// Compact unread badge text capped at `9+` in the active locale's digits.
pub(super) fn badge_text(surface: &Surface) -> Option<String> {
    if surface.unread_notifications == 0 {
        return None;
    }
    let plain = if surface.unread_notifications > 9 {
        "9+".to_owned()
    } else {
        surface.unread_notifications.to_string()
    };
    Some(surface.in_digits(&plain))
}

/// Total vertical height of the notifications feed for wheel scrolling.
pub(super) fn page_high(surface: &Surface, _window: super::Window) -> f64 {
    let header_h = 84.0;
    let body_h = if surface.notifications.is_empty() {
        240.0
    } else {
        let more_h = if surface.notifications_has_more && surface.notifications_cursor.is_some() {
            64.0
        } else {
            0.0
        };
        (surface.notifications.len() as f64) * 108.0 + more_h + 32.0
    };
    sizes::BAR_HIGH + header_h + body_h + sizes::ROW_GAP
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(880.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    // Header row: Back button + title.
    let back_rect = Rect::new(col_x, y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .border(Ink::Text, 0.12, 1.0)
            .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
            .saying(surface.text("common.back")),
    );
    scene.add(Part::glyph(
        Rect::new(back_rect.x + 10.0, back_rect.y + 10.0, 20.0, 20.0),
        Ink::Text,
        Glyph::Back,
    ));

    let (head_size, head_high) = sizes::row_title(wide);
    scene.add(
        Part::words(
            Rect::new(
                col_x + 54.0,
                y + (40.0 - head_high) / 2.0,
                (col_wide - 60.0).max(80.0),
                head_high,
            ),
            Ink::Text,
            surface.text("notifications.title"),
            head_size.max(24.0),
            600,
        )
        .displayed(),
    );
    y += 60.0;

    if surface.notifications.is_empty() {
        let card = Rect::new(col_x, y + 12.0, col_wide, 200.0);
        scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.08, 1.0));
        let icon_box = Rect::new(card.x + (card.wide - 52.0) / 2.0, card.y + 44.0, 52.0, 52.0);
        scene.add(Part::plate(icon_box, Ink::Raised, Corner::Button).border(Ink::Text, 0.10, 1.0));
        scene.add(Part::glyph(
            Rect::new(icon_box.x + 14.0, icon_box.y + 14.0, 24.0, 24.0),
            Ink::Muted,
            Glyph::Bell,
        ));
        let msg = if !surface.notifications_loaded || surface.notifications_asking {
            surface.text("say.loading")
        } else {
            surface.text("notifications.empty")
        };
        scene.add(
            Part::words(
                Rect::new(
                    card.x + 24.0,
                    icon_box.bottom() + 18.0,
                    card.wide - 48.0,
                    26.0,
                ),
                Ink::Muted,
                msg,
                16.0,
                500,
            )
            .middle(),
        );
        return;
    }

    for item in &surface.notifications {
        let row_h = 96.0;
        let row = Rect::new(col_x, y, col_wide, row_h);
        let row_ink = if item.unread {
            Ink::Raised
        } else {
            Ink::Surface
        };
        let border_alpha = if item.unread { 0.16 } else { 0.08 };
        let open_ask = Ask::Local(LocalMove::OpenNotification {
            id: item.id.clone(),
            title: item.tile.title,
            unread: item.unread,
        });
        scene.add(
            Part::plate(row, row_ink, Corner::Card)
                .border(Ink::Text, border_alpha, 1.0)
                .touched(Touch::Does(open_ask))
                .saying(item.tile.name.clone()),
        );

        // Thumbnail artwork (16:9 cinema still/backdrop/poster).
        let thumb_w = if wide < 520.0 { 96.0 } else { 132.0 };
        let thumb_h = 74.0;
        let thumb = Rect::new(
            row.x + 12.0,
            row.y + (row_h - thumb_h) / 2.0,
            thumb_w,
            thumb_h,
        );
        scene.add(Part::plate(thumb, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));
        if let Some(url) = [
            ImageRole::Still,
            ImageRole::Backdrop,
            ImageRole::Poster,
            ImageRole::Art,
        ]
        .iter()
        .find_map(|role| {
            item.tile
                .images
                .iter()
                .find(|img| img.role == *role)
                .map(|img| img.url.clone())
        }) {
            scene.add(Part::picture(thumb, Corner::Card, url));
        } else {
            scene.add(Part::scrim(
                thumb,
                Ink::Accent,
                Corner::Card,
                ScrimDir::TopToBottom,
                0.22,
                0.04,
            ));
        }

        let text_x = thumb.right() + 16.0;
        let text_w = (row.right() - text_x - 36.0).max(60.0);

        // Kind badge chip.
        let mut text_y = row.y + 12.0;
        if let Some(label_key) = kind_label(item.kind) {
            let chip_text = surface.text(label_key);
            if !chip_text.is_empty() {
                let chip_w = ((chip_text.chars().count() as f64) * 7.8 + 18.0).clamp(64.0, text_w);
                let chip_rect = Rect::new(text_x, text_y, chip_w, 22.0);
                let (chip_bg, chip_fg) = if is_now(item.kind) {
                    (Ink::Accent, Ink::AccentText)
                } else if item.unread {
                    (Ink::Surface, Ink::Text)
                } else {
                    (Ink::Raised, Ink::Muted)
                };
                let mut chip_plate = Part::plate(chip_rect, chip_bg, Corner::Chip);
                if !is_now(item.kind) {
                    chip_plate = chip_plate.border(Ink::Text, 0.16, 1.0);
                }
                scene.add(chip_plate);
                scene.add(Part::words(chip_rect, chip_fg, chip_text, 11.5, 600).middle());
                text_y += 28.0;
            }
        }

        // Title name.
        scene.add(Part::words(
            Rect::new(text_x, text_y, text_w, 22.0),
            Ink::Text,
            item.tile.name.clone(),
            16.0,
            600,
        ));
        text_y += 24.0;

        // Date.
        let date_str = surface.in_digits(item.date.as_str());
        scene.add(Part::words(
            Rect::new(text_x, text_y, text_w, 18.0),
            Ink::Muted,
            date_str,
            13.0,
            400,
        ));

        // Unread dot indicator.
        if item.unread {
            let dot = Rect::new(row.right() - 22.0, row.y + (row_h - 10.0) / 2.0, 10.0, 10.0);
            scene.add(
                Part::plate(dot, Ink::Join, Corner::Button).saying(surface.text("say.unread")),
            );
        }

        y += row_h + 10.0;
    }

    if surface.notifications_has_more
        && let Some(cursor) = &surface.notifications_cursor
    {
        let next_w = 180.0_f64.min(col_wide);
        let next_rect = Rect::new(col_x + (col_wide - next_w) / 2.0, y + 6.0, next_w, 42.0);
        scene.add(
            Part::plate(next_rect, Ink::Raised, Corner::Button)
                .border(Ink::Text, 0.14, 1.0)
                .touched(Touch::Does(Ask::Local(LocalMove::LoadMoreNotifications(
                    cursor.clone(),
                ))))
                .saying(surface.text("common.next")),
        );
        scene.add(
            Part::words(next_rect, Ink::Text, surface.text("common.next"), 15.0, 500).middle(),
        );
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{HttpMethod, RouteTarget, Target, View};
    use contract::notification::Notifications;
    use contract::screen::ScreenName;

    use super::super::reading::{english, on_the_wire};
    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn};

    #[test]
    fn notifications_screen_fetches_renders_marks_read_and_paginates() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = Surface::new();
        let mut route_turn = Turn::default();
        route_turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Notifications),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            session: Some(contract::core_msg::SessionView {
                state: contract::core_msg::SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-Ada".to_owned()),
                scope: Some("u-1/p-Ada".to_owned()),
                ended: None,
            }),
            profiles: Some(contract::account::ProfileList {
                profiles: vec![super::super::tests::a_profile("Ada", false, false)],
            }),
            ..View::default()
        });
        let asks = surface.apply(&route_turn);
        let feed_req = asks
            .iter()
            .find_map(|a| match a {
                Ask::Read { id, path } if path == "/v1/notifications" => Some(id.clone()),
                _ => None,
            })
            .expect("opening Notifications must fetch /v1/notifications");

        let mut feed_turn = Turn::default();
        feed_turn.replies.push(Reply {
            request: feed_req,
            status: 200,
            elapsed_ms: 5,
            body: on_the_wire::<Notifications>(
                r#"{
                    "items": [
                        {
                            "id": "n-1",
                            "kind": "new_arrival",
                            "tile": {"title": "movie:55", "name": "Solaris Dawn", "images": []},
                            "date": "2026-12-27",
                            "unread": true
                        }
                    ],
                    "cursor": "cur-2",
                    "has_more": true
                }"#,
            ),
        });
        let _ = surface.apply(&feed_turn);
        let scene = surface.draw(window);
        assert!(scene.says(&book["notifications.title"]));
        assert!(scene.says(&book["notification.new_arrival"]));
        assert!(scene.says("Solaris Dawn"));
        assert!(scene.says(&book["common.next"]));
        assert!(scene.outside().is_empty());

        // Pagination button requests next page with cursor.
        let more_asks = surface.press(window, &book["common.next"]);
        assert!(
            more_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/notifications?cursor=cur-2"
            )),
            "Next must fetch next notifications cursor: {more_asks:?}"
        );

        // Clicking an unread notice marks it read and opens its title page.
        let open_asks = surface.press(window, "Solaris Dawn");
        assert!(
            open_asks.iter().any(|a| matches!(
                a,
                Ask::Request {
                    method: HttpMethod::Post,
                    path,
                    ..
                } if path == "/v1/notifications/read"
            )),
            "clicking unread notice must POST /v1/notifications/read: {open_asks:?}"
        );
        assert!(
            open_asks
                .iter()
                .any(|a| matches!(a, Ask::Go(path) if path == "/title/movie-55")),
            "clicking notice must open its title page: {open_asks:?}"
        );
    }

    #[test]
    fn every_label_notifications_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "common.next",
            "notification.coming",
            "notification.new_arrival",
            "notification.new_episode",
            "notification.new_season",
            "notification.reminder_live",
            "notifications.empty",
            "notifications.title",
            "say.loading",
            "say.notifications_unread",
            "say.unread",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }
}
