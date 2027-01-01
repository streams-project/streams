//! Notifications feed screen (`/notifications`) and top-bar unread bell helpers.
//!
//! Fetches `GET /v1/notifications` with cursor pagination, marks notices read via
//! `POST /v1/notifications/read`, refreshes `GET /v1/notifications/count`, and opens the notice's
//! title detail page.

use contract::address;
use contract::notification::NoticeKind;
use contract::screen::ImageRole;

use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, Touch};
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
        let more = if surface.notifications_error.is_some() {
            120.0
        } else if surface.notifications_has_more && surface.notifications_cursor.is_some() {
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
            24.0,
            700,
        )
        .displayed(),
    );
    y += HEAD;

    if surface.notifications.is_empty() {
        status(surface, scene, col_x, y, col_wide);
        return;
    }

    let high = row_high(wide);
    // The dot has a column of its own at the start of every row, so the pictures of the read and
    // the unread stand in one line.
    let (dot, dot_wide) = (8.0, 34.0);
    let art_w = art_wide(wide);
    let art_h = art_w * 9.0 / 16.0;
    for item in &surface.notifications {
        let row = Rect::new(col_x, y, col_wide, high);
        let art = Rect::new(row.x + dot_wide, row.y + (high - art_h) / 2.0, art_w, art_h);
        let text_x = art.right() + 20.0;
        let text_w = (row.right() - 20.0 - text_x).max(60.0);
        scene.add(
            Part::plate(
                Rect::new(row.x, row.y, row.wide, high - 1.0),
                Ink::Surface,
                Corner::Card,
            )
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
                    Ink::Accent,
                    Corner::Button,
                )
                .saying(surface.text("say.unread")),
            );
        }

        scene.add(Part::plate(art, Ink::Raised, Corner::Card));
        if let Some((url, role)) = super::browse::image_for_width(
            &item.tile.images,
            &[
                ImageRole::Still,
                ImageRole::Backdrop,
                ImageRole::Poster,
                ImageRole::Art,
            ],
            scene.window.picture_px(art.wide),
        ) {
            scene.add(Part::picture(art, Corner::Card, url).fitted(role == ImageRole::Poster));
        }

        let kind = kind_label(item.kind)
            .map(|key| surface.text(key))
            .filter(|said| !said.is_empty());
        let block = 24.0 + 20.0 + if kind.is_some() { 20.0 } else { 0.0 };
        let mut at = row.y + (high - block) / 2.0;
        if let Some(kind) = kind {
            scene.add(Part::words(
                Rect::new(text_x, at, text_w, 20.0),
                if matches!(item.kind, NoticeKind::NewArrival | NoticeKind::ReminderLive) {
                    Ink::Accent
                } else {
                    Ink::Muted
                },
                kind,
                13.0,
                500,
            ));
            at += 20.0;
        }
        scene.add(Part::words(
            Rect::new(text_x, at, text_w, 24.0),
            Ink::Text,
            item.tile.name.clone(),
            17.0,
            if item.unread { 600 } else { 500 },
        ));
        at += 24.0;
        let day = surface.readable_day(item.date.as_str());
        if !day.is_empty() {
            scene.add(
                Part::words(
                    Rect::new(text_x, at, text_w, 20.0),
                    Ink::Muted,
                    day,
                    13.0,
                    400,
                )
                .on_day(item.date.as_str()),
            );
        }
        y += high;
    }

    if surface.notifications_error.is_some() || surface.notifications_asking {
        status(surface, scene, col_x, y, col_wide);
    } else if surface.notifications_has_more
        && let Some(cursor) = &surface.notifications_cursor
    {
        feed_button(
            scene,
            col_x,
            y + 24.0,
            col_wide,
            &surface.text("common.next"),
            Ask::Local(LocalMove::LoadMoreNotifications(cursor.clone())),
        );
    }
}

fn feed_button(scene: &mut Scene, x: f64, y: f64, wide: f64, text: &str, ask: Ask) {
    let button_w = 180.0_f64.min(wide);
    let rect = Rect::new(x + (wide - button_w) / 2.0, y, button_w, 42.0);
    scene.add(
        Part::plate(rect, Ink::Raised, Corner::Button)
            .touched(Touch::Does(ask))
            .saying(text),
    );
    scene.add(
        Part::words(
            Rect::new(
                rect.x + 12.0,
                rect.y,
                (rect.wide - 24.0).max(0.0),
                rect.high,
            ),
            Ink::Text,
            text,
            15.0,
            500,
        )
        .middle(),
    );
}

fn status(surface: &Surface, scene: &mut Scene, x: f64, y: f64, wide: f64) {
    let key = match surface.notifications_error {
        Some(0) => "problem.offline.help",
        Some(_) => "problem-failed",
        None if surface.notifications_asking
            || (surface.active_profile_is_adult() && !surface.notifications_loaded) =>
        {
            "say.loading"
        }
        None => "notifications.empty",
    };
    scene.add(
        Part::words(
            Rect::new(x, y + 32.0, wide, 20.0),
            Ink::Muted,
            surface.text(key),
            16.0,
            400,
        )
        .middle(),
    );
    if surface.notifications_error.is_some() {
        let movement = surface.notifications_cursor.clone().map_or(
            LocalMove::ReloadNotifications,
            LocalMove::LoadMoreNotifications,
        );
        feed_button(
            scene,
            x,
            y + 64.0,
            wide,
            &surface.text("problem.retry"),
            Ask::Local(movement),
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
                active: None,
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
        assert!(scene.says("27 December 2026"));
        assert!(!scene.says("2026-12-27"));
        assert_eq!(surface.readable_day("2026-13-40"), "");
        assert_eq!(surface.readable_day("not-a-date"), "");
        assert!(scene.parts.iter().any(|part| matches!(
            &part.mark,
            super::super::scene::Mark::Words { day: Some(day), .. } if day == "2026-12-27"
        )));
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
    fn notifications_shows_empty_for_visitors_and_retry_on_initial_failure() {
        let book = english();
        let window = Window::new(960.0, 700.0);
        let mut visitor = Surface::new();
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
            ..View::default()
        });
        assert!(visitor.apply(&route_turn).is_empty());
        let empty = visitor.draw(window);
        assert!(empty.says(&book["notifications.empty"]));
        assert!(!empty.says(&book["say.loading"]));

        let mut member = Surface::new();
        let mut signed_in = route_turn;
        signed_in.views[0].session = Some(contract::core_msg::SessionView {
            state: contract::core_msg::SessionState::SignedIn,
            user_id: Some("u-1".to_owned()),
            email: Some("ada@example.test".to_owned()),
            expires_at_ms: None,
            profile: Some("p-Ada".to_owned()),
            scope: Some("u-1/p-Ada".to_owned()),
            ended: None,
        });
        signed_in.views[0].profiles = Some(contract::account::ProfileList {
            profiles: vec![super::super::tests::a_profile("Ada", false, false)],
            active: None,
        });
        let asks = member.apply(&signed_in);
        let req = asks
            .iter()
            .find_map(|a| match a {
                Ask::Read { id, path } if path == "/v1/notifications" => Some(id.clone()),
                _ => None,
            })
            .expect("initial notifications read");

        let mut fail = Turn::default();
        fail.replies.push(Reply {
            request: req,
            status: 500,
            elapsed_ms: 5,
            body: Vec::new(),
        });
        member.apply(&fail);
        let scene = member.draw(window);
        assert!(scene.says(&book["problem-failed"]));
        assert!(scene.says(&book["problem.retry"]));
        let retry_asks = member.press(window, &book["problem.retry"]);
        assert!(
            retry_asks
                .iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/notifications")),
            "retry must re-request /v1/notifications: {retry_asks:?}"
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
            "problem-failed",
            "problem.offline.help",
            "problem.retry",
            "say.loading",
            "say.notifications_unread",
            "say.unread",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }
}
