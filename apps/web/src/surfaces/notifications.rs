//! The notices page: what has arrived, what is coming, and what a reminder was set for.
//!
//! A page of its own and not a page of rows. It reads `/v1/notifications`, which no screen route
//! builds, so until today a browser opening `/notifications` asked the server for a screen by that
//! name and drew whatever came back, which is nothing.
//!
//! The port of `apps/android/surfaces/phone/src/main/kotlin/streams/phone/notifications/Notifications.kt`,
//! behaviour for behaviour: one page read at a time through the feed's own cursor, the next part
//! read three items from the end (`Notifications.kt:100-115`), a notice marked read when it is
//! opened and the bell's count asked again (`:189-199`), the kind as a chip, an accented chip for
//! the two kinds that mean the title can be watched now (`:273-277`), and a dot for a notice not
//! read yet.

use contract::core_msg::{HttpMethod, SessionState};
use contract::notification::{NoticeItem, NoticeKind, NotificationRead, Notifications};
use contract::screen::ImageRole;
use leptos::prelude::*;

use super::words::{calendar_day, filled, in_digits};
use super::{icons, image_with_role, label_text, maybe_text, on_window, title_address};
use crate::host;
use crate::ports::address;
use crate::state::Shared;

/// How near the end of the feed the next part is read. `Notifications.kt:105`.
const READ_AHEAD: usize = 3;

/// The label for a kind of notice. The two kinds that mean "watch it now" wear the accent, as the
/// phone's do (`Notifications.kt:273-274`).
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

/// True for a kind that means the title can be watched now. `Notifications.kt:274`.
fn is_now(kind: NoticeKind) -> bool {
    matches!(kind, NoticeKind::ReminderLive | NoticeKind::NewArrival)
}

/// Where the feed's reading is up to: the cursor it would ask for next, and whether it is asking.
///
/// One value, not two, for the reason `browse/Paging.kt:50-57` gives: held apart, the end of a read
/// wrote them one after the other and a draw that fell between the two writes asked the server for
/// a cursor that had already been spent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reading {
    cursor: Option<String>,
    asking: bool,
    started: bool,
    failure: Option<u32>,
}

#[component]
pub fn Notices() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let items = RwSignal::new(Vec::<NoticeItem>::new());
    let reading = RwSignal::new(Reading::default());
    let profile = Memo::new(move |_| {
        shared.session.with(|session| {
            session
                .as_ref()
                .filter(|session| session.state == SessionState::SignedIn)
                .and_then(|session| session.profile.clone())
        })
    });

    let read_part = move |cursor: Option<String>, append: bool| {
        let Some(viewer) = profile.get_untracked() else {
            return;
        };
        if reading.get_untracked().asking {
            return;
        }
        reading.update(|reading| {
            reading.asking = true;
            reading.started = true;
            reading.failure = None;
        });
        let path = match &cursor {
            Some(cursor) => format!("/v1/notifications?cursor={cursor}"),
            None => String::from("/v1/notifications"),
        };
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            if profile.try_get_untracked().flatten().as_ref() != Some(&viewer) {
                return;
            }
            let feed = (200..300)
                .contains(&status)
                .then(|| host::read::<Notifications>(&text))
                .flatten();
            let failure = feed.is_none().then_some(status);
            let next = feed
                .as_ref()
                .and_then(|feed| feed.has_more.then(|| feed.cursor.clone()).flatten())
                .filter(|next| !next.is_empty() && Some(next) != cursor.as_ref());
            if let Some(feed) = feed {
                let _ = items.try_update(|held| {
                    if append {
                        for item in feed.items {
                            if !held.iter().any(|existing| existing.id == item.id) {
                                held.push(item);
                            }
                        }
                    } else {
                        *held = feed.items;
                    }
                });
            }
            let _ = reading.try_set(Reading {
                cursor: if failure.is_some() { cursor } else { next },
                asking: false,
                started: true,
                failure,
            });
        });
    };

    Effect::new(move |_| {
        let viewer = profile.get();
        items.set(Vec::new());
        reading.set(Reading::default());
        if viewer.is_some() {
            read_part(None, false);
        }
    });

    // The next part, read as the viewer reaches the last few. The page scrolls the window, so the
    // window's own scroll is what says so, as it does on the browse page.
    on_window(leptos::ev::scroll, move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let seen = window
            .inner_height()
            .ok()
            .and_then(|high| high.as_f64())
            .unwrap_or(0.0);
        let y = window.scroll_y().unwrap_or(0.0);
        let total = window
            .document()
            .and_then(|document| document.document_element())
            .map_or(0.0, |root| f64::from(root.scroll_height()));
        let held = items.with_untracked(Vec::len);
        if held == 0 || total <= 0.0 {
            return;
        }
        // Three items from the end, as a share of the page: the phone counts items because it draws
        // a list it can ask; a page of a document has to ask the document.
        let left = total - (y + seen);
        let item_high = total / held as f64;
        if left <= item_high * READ_AHEAD as f64 {
            let Reading {
                cursor: next,
                failure,
                ..
            } = reading.get_untracked();
            if next.is_some() && failure.is_none() {
                read_part(next, true);
            }
        }
    });

    let open = move |item: &NoticeItem| {
        if item.unread {
            let body = host::write(&NotificationRead {
                up_to: item.id.clone(),
            });
            host::ask(
                HttpMethod::Post,
                "/v1/notifications/read",
                body,
                move |_, _| host::count_notices(shared),
            );
            let id = item.id.clone();
            items.update(|held| {
                if let Some(end) = held.iter().position(|item| item.id == id) {
                    for item in &mut held[..=end] {
                        item.unread = false;
                    }
                }
            });
        }
        host::go(&title_address(item.tile.title));
    };

    view! {
        <super::browse::Top/>
        <main class="sheet notices-page">
            <header class="sheet-top">
                <button
                    class="sheet-back"
                    aria-label=move || label_text(shared, "common.back")
                    on:click=move |_| address::back()
                >
                    {icons::turning(icons::BACK)}
                </button>
                <h1>{move || label_text(shared, "notifications.title")}</h1>
            </header>
            {move || {
                let held = items.get();
                held.into_iter().map(|item| {
                    let poster = image_with_role(
                        &item.tile.images,
                        &[
                            ImageRole::Still,
                            ImageRole::Backdrop,
                            ImageRole::Poster,
                            ImageRole::Art,
                        ],
                    );
                    let kind = kind_label(item.kind).and_then(|label| maybe_text(shared, label));
                    let now = is_now(item.kind);
                    let unread = item.unread;
                    let name = item.tile.name.clone();
                    let day = shared.lang.with(|lang| {
                        shared
                            .digits
                            .with(|digits| calendar_day(item.date.as_str(), lang, digits))
                    });
                    let chosen = item.clone();
                    view! {
                        <button
                            class="notice-row"
                            class:unread=unread
                            aria-describedby=unread.then_some("unread-said")
                            on:click=move |_| open(&chosen)
                        >
                            <span class="notice-dot-slot">
                                {unread.then(|| view! { <span class="dot" aria-hidden="true"></span> })}
                            </span>
                            <span class="notice-art">
                                {poster.map(|(url, role)| view! {
                                    // The title's name is drawn as words beside it, so the poster
                                    // is a decoration (`Notifications.kt:254-258`).
                                    <img
                                        src=url
                                        alt=""
                                        aria-hidden="true"
                                        class:card-img-poster=role == ImageRole::Poster
                                    />
                                })}
                            </span>
                            <span class="notice-text">
                                {kind.map(|kind| view! {
                                    <span class="chip" class:chip-now=now>{kind}</span>
                                })}
                                <strong>{name}</strong>
                                {(!day.is_empty()).then(|| view! { <small>{day}</small> })}
                            </span>
                        </button>
                    }
                }).collect_view().into_any()
            }}
            {move || {
                let current = reading.get();
                let empty = items.with(Vec::is_empty);
                if current.asking || (profile.get().is_some() && !current.started) {
                    return view! { <p class="sheet-empty" role="status">{label_text(shared, "say.loading")}</p> }.into_any();
                }
                if let Some(status) = current.failure {
                    let message = if status == 0 { "problem.offline.help" } else { "problem-failed" };
                    return view! {
                        <div class="notice-status" role="status">
                            <p>{label_text(shared, message)}</p>
                            <button class="notice-btn" on:click=move |_| read_part(current.cursor.clone(), !empty)>
                                {label_text(shared, "problem.retry")}
                            </button>
                        </div>
                    }.into_any();
                }
                if empty {
                    return view! { <p class="sheet-empty" role="status">{label_text(shared, "notifications.empty")}</p> }.into_any();
                }
                current.cursor.map(|cursor| view! {
                    <button class="notice-btn notice-next" on:click=move |_| read_part(Some(cursor.clone()), true)>
                        {label_text(shared, "common.next")}
                    </button>
                }).into_any()
            }}
            // One copy of the words for "not read yet", named by every unread notice above rather
            // than written into each one's label: the dot carries no words of its own, and the
            // phone says the same thing as the control's state (`Notifications.kt:243-245`).
            <span id="unread-said" hidden>{move || label_text(shared, "say.unread")}</span>
        </main>
    }
}

/// The words for the bell on the top bar: how many notices are waiting, or the page's own name when
/// none are. `browse/Header.kt:100-105`.
pub fn bell_says(shared: Shared, unread: u32) -> String {
    if unread == 0 {
        return label_text(shared, "notifications.title");
    }
    filled(
        shared,
        "say.notifications_unread",
        "n",
        &super::words::number(shared, unread),
    )
    .unwrap_or_else(|| label_text(shared, "notifications.title"))
}

/// The most notices the bell writes out on computers. Past it the count reads as "9+", matching
/// Desktop (`apps/desktop/src/surfaces/notifications.rs`) and Mac (`MacBar.swift`).
const MOST_SHOWN: u32 = 9;

/// What the bell draws over itself: the count, in this language's digits, held to one digit.
#[must_use]
pub fn bell_count(digits: &str, unread: u32) -> String {
    let shown = unread.min(MOST_SHOWN);
    let plus = if unread > MOST_SHOWN { "+" } else { "" };
    format!("{}{plus}", in_digits(&shown.to_string(), digits))
}

#[cfg(test)]
mod tests {
    use super::{MOST_SHOWN, READ_AHEAD, bell_count, is_now, kind_label};
    use crate::surfaces::tests_support::{english, numbers, source};
    use contract::notification::NoticeKind;

    const PHONE: &str =
        "apps/android/surfaces/phone/src/main/kotlin/streams/phone/notifications/Notifications.kt";

    /// Every kind of notice the contract has carries a label, and every label is in the strings
    /// file. A kind with no words is a row of a date and a title and nothing saying why it is there.
    #[test]
    fn every_kind_of_notice_has_words_the_strings_file_carries() {
        let book = english();
        for kind in [
            NoticeKind::Coming,
            NoticeKind::ReminderLive,
            NoticeKind::NewArrival,
            NoticeKind::NewSeason,
            NoticeKind::NewEpisode,
        ] {
            let label = kind_label(kind).unwrap_or_else(|| panic!("{kind:?} has no label"));
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
        // A kind this build does not know draws no chip rather than an empty one.
        assert!(kind_label(NoticeKind::Unknown).is_none());
    }

    /// The same two kinds wear the accent here and on the phone.
    #[test]
    fn the_kinds_that_mean_watch_it_now_are_the_phone_s_two() {
        assert!(is_now(NoticeKind::ReminderLive));
        assert!(is_now(NoticeKind::NewArrival));
        assert!(!is_now(NoticeKind::Coming));
        assert!(!is_now(NoticeKind::NewSeason));
        assert!(!is_now(NoticeKind::NewEpisode));
        let phone = source(PHONE);
        assert!(
            phone.contains(concat!(
                "item.kind == NoticeKind.NOTICE_KIND_REMINDER_LIVE",
                " || item.kind == NoticeKind.NOTICE_KIND_NEW_ARRIVAL",
            )),
            "the phone no longer accents those two kinds"
        );
    }

    /// The feed is read the same distance from its end as the phone reads it.
    #[test]
    fn the_next_part_is_read_the_phone_s_distance_from_the_end() {
        let phone = source(PHONE);
        let said = numbers(
            &["lastVisible >= items.size - ", "\n"],
            &phone,
            "the phone's read-ahead",
        )[0];
        assert_eq!(said, READ_AHEAD as f64);
    }

    /// The count on the bell stops at the same ceiling across Web, Desktop, and Mac.
    #[test]
    fn the_count_on_the_bell_stops_where_its_computer_sisters_do() {
        let desktop = source("apps/desktop/src/surfaces/notifications.rs");
        let desktop_ceiling = numbers(
            &["surface.unread_notifications > ", " {\n        \"", "+\""],
            &desktop,
            "Desktop's ceiling on the bell",
        );
        assert_eq!(
            desktop_ceiling[0], desktop_ceiling[1],
            "Desktop's ceiling and the text it draws past it disagree"
        );
        assert_eq!(desktop_ceiling[0], f64::from(MOST_SHOWN));

        let mac = source("apps/apple/Sources/SurfacesMac/MacBar.swift");
        let mac_ceiling = numbers(
            &["count > ", " ? \"", "+\""],
            &mac,
            "Mac's ceiling on the bell",
        );
        assert_eq!(
            mac_ceiling[0], mac_ceiling[1],
            "Mac's ceiling and the text it draws past it disagree"
        );
        assert_eq!(mac_ceiling[0], f64::from(MOST_SHOWN));

        assert_eq!(bell_count("latn", 0), "0");
        assert_eq!(bell_count("latn", 9), "9");
        assert_eq!(bell_count("latn", 10), "9+");
        assert_eq!(bell_count("latn", 400), "9+");
        // And in a language that writes its own digits, the count is written in them.
        assert_eq!(bell_count("arab", 3), "٣");
        assert_eq!(bell_count("arab", 10), "٩+");
    }

    #[test]
    fn every_label_this_screen_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.back",
            "common.next",
            "notifications.title",
            "notifications.empty",
            "problem-failed",
            "problem.offline.help",
            "problem.retry",
            "say.loading",
            "say.unread",
            "say.notifications_unread",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }
}
