//! Notifications feed screen (`/notifications`) and top-bar unread bell helpers.
//!
//! Fetches `GET /v1/notifications` with cursor pagination, marks notices read via
//! `POST /v1/notifications/read`, refreshes `GET /v1/notifications/count`, and opens the notice's
//! title detail page.

use contract::address;
use contract::notification::NoticeKind;
use contract::screen::ImageRole;

use super::cards;
use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// The words for a kind of notice. Every kind is said the same way, in the same quiet type.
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

/// How tall one notice is, and how wide its 16:9 picture.
fn row_high(wide: f64) -> f64 {
    if wide < 600.0 { 92.0 } else { 108.0 }
}

fn art_wide(wide: f64) -> f64 {
    if wide < 600.0 { 104.0 } else { 136.0 }
}

const HEAD: f64 = 68.0;

/// Total vertical height of the notifications feed for wheel scrolling.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let body = if surface.notifications.is_empty() {
        240.0
    } else {
        let more = if surface.notifications_has_more && surface.notifications_cursor.is_some() {
            66.0
        } else {
            0.0
        };
        surface.notifications.len() as f64 * row_high(window.wide) + more
    };
    sizes::BAR_HIGH + 28.0 + HEAD + body + 2.0 * sizes::ROW_GAP
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(880.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    let back_rect = Rect::new(col_x, y, 40.0, 40.0);
    scene.add(
        Part::plate(back_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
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
            surface.text("notifications.title"),
            30.0,
            700,
        )
        .displayed(),
    );
    y += HEAD;

    if surface.notifications.is_empty() {
        let card = Rect::new(col_x, y, col_wide, 200.0);
        cards::list(scene, card);
        let icon_box = Rect::new(card.x + (card.wide - 52.0) / 2.0, card.y + 44.0, 52.0, 52.0);
        scene.add(Part::plate(icon_box, Ink::Raised, Corner::Button));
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

    let high = row_high(wide);
    let count = surface.notifications.len() as f64;
    cards::list(scene, Rect::new(col_x, y, col_wide, count * high));
    // The dot has a column of its own at the start of every row, so the pictures of the read and
    // the unread stand in one line.
    let (dot, dot_wide) = (8.0, 34.0);
    let art_w = art_wide(wide);
    let art_h = art_w * 9.0 / 16.0;
    for (place, item) in surface.notifications.iter().enumerate() {
        let row = Rect::new(col_x, y, col_wide, high);
        let art = Rect::new(row.x + dot_wide, row.y + (high - art_h) / 2.0, art_w, art_h);
        let text_x = art.right() + 20.0;
        let text_w = (row.right() - 20.0 - text_x).max(60.0);
        if place > 0 {
            cards::hairline(scene, text_x, row.y, text_w);
        }
        scene.add(
            Part::plate(
                Rect::new(row.x + 6.0, row.y + 6.0, row.wide - 12.0, high - 12.0),
                Ink::Raised,
                Corner::CompactCard,
            )
            .opacity(0.01)
            .touched(Touch::Does(Ask::Local(LocalMove::OpenNotification {
                id: item.id.clone(),
                title: item.tile.title,
                unread: item.unread,
            })))
            .saying(item.tile.name.clone()),
        );
        if item.unread {
            scene.add(
                Part::plate(
                    Rect::new(
                        row.x + (dot_wide - dot) / 2.0 + 1.0,
                        row.y + (high - dot) / 2.0,
                        dot,
                        dot,
                    ),
                    Ink::Join,
                    Corner::Button,
                )
                .saying(surface.text("say.unread")),
            );
        }

        scene.add(Part::plate(art, Ink::Raised, Corner::CompactCard));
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
            scene.add(Part::picture(art, Corner::CompactCard, url));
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

        let kind = kind_label(item.kind)
            .map(|key| surface.text(key))
            .filter(|said| !said.is_empty());
        let block = 24.0 + 20.0 + if kind.is_some() { 20.0 } else { 0.0 };
        let mut at = row.y + (high - block) / 2.0;
        if let Some(kind) = kind {
            scene.add(Part::words(
                Rect::new(text_x, at, text_w, 20.0),
                Ink::Muted,
                kind,
                13.0,
                500,
            ));
            at += 20.0;
        }
        scene.add(
            Part::words(
                Rect::new(text_x, at, text_w, 24.0),
                Ink::Text,
                item.tile.name.clone(),
                17.0,
                if item.unread { 600 } else { 500 },
            )
            .opacity(if item.unread { 1.0 } else { 0.82 }),
        );
        at += 24.0;
        scene.add(
            Part::words(
                Rect::new(text_x, at, text_w, 20.0),
                Ink::Muted,
                surface.in_digits(item.date.as_str()),
                13.0,
                400,
            )
            .on_day(item.date.as_str()),
        );
        y += high;
    }

    if surface.notifications_has_more
        && let Some(cursor) = &surface.notifications_cursor
    {
        let next_w = 180.0_f64.min(col_wide);
        let next_rect = Rect::new(col_x + (col_wide - next_w) / 2.0, y + 24.0, next_w, 42.0);
        scene.add(
            Part::plate(next_rect, Ink::Raised, Corner::Button)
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
