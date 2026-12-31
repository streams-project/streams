//! The card that comes up over a tile when a pointer rests on it: a larger picture, and under it what
//! can be done and what the title is, without leaving the page.
//!
//! Only in a wide window and only for a mouse. The Mac (`MacPeek.swift`) and the desktop window
//! (`peek.rs`) draw the same card from the same numbers, and a test in the second reads this file and
//! the style sheet. There is one card to a page and it belongs to the page and not to its row, which
//! would cut it off.

use contract::Rating;
use contract::TitleKey;
use contract::command::Command;
use contract::core_msg::{Action, HttpMethod};
use contract::screen::{ImageRole, Tile, TitleDetail};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::age::AgeTicket;
use super::sizes::page_edge;
use super::title::{length_of, play_first, play_from};
use super::{
    CARD_ROLES, display_metrics, drawn_px, icons, image_for_width, image_with_role, label_text,
    on_window, title_address, txt, watch_address,
};
use crate::host;
use crate::ports::timers::Timeout;
use crate::state::Shared;

/// How long the pointer rests on a tile before its card comes, and how long the card takes to leave.
const RESTS_MS: i32 = 400;
const LEAVES_MS: i32 = 250;
/// How many times as wide as its tile a card is, what stands under its picture, and the least there
/// is between a card and the window's own edge.
const GROWN: f64 = 1.5;
const UNDER: f64 = 166.0;
const CLEAR: f64 = 8.0;
/// The window this starts at.
const WIDE: f64 = 960.0;

/// Where a card stands in the window, and the point it grows about.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    x: f64,
    y: f64,
    wide: f64,
    about: (f64, f64),
}

/// The card of a tile that starts at `x`, is `wide` and has its foot at `foot`: over its middle, with
/// the foot of its picture on the tile's own, and inside the page's margins and the window. It grows
/// about the one point that has it begin on the tile.
fn place(x: f64, wide: f64, foot: f64, window: (f64, f64)) -> Place {
    let grown = wide * GROWN;
    let art = grown * 9.0 / 16.0;
    let edge = page_edge(window.0);
    let at = (x + (wide - grown) / 2.0)
        .min(window.0 - edge - grown)
        .max(edge);
    let top = (foot - art).min(window.1 - CLEAR - art - UNDER).max(CLEAR);
    // `from` is the card's size when it begins, as a share of its own.
    let from = 1.0 / GROWN;
    Place {
        x: at,
        y: top,
        wide: grown,
        about: (
            (x - at) / (1.0 - from),
            (foot - top - art * from) / (1.0 - from),
        ),
    }
}

#[derive(Clone)]
struct Shown {
    tile: Tile,
    ranked: bool,
    /// Takes a title out of the row of what is being watched. Only that row's cards have it.
    remove: Option<Callback<()>>,
    place: Place,
}

/// The one card of a page, and the tile whose turn is coming.
#[derive(Clone, Copy)]
pub(super) struct Peek {
    /// The tile the pointer rests on, by its number.
    on: StoredValue<Option<u32>>,
    next: StoredValue<u32>,
    timer: StoredValue<Option<Timeout>, LocalStorage>,
    /// Where the pointer was last seen, on the screen. A page moving under a pointer that is still
    /// says "moved" and it is not.
    seen: StoredValue<(i32, i32)>,
    shown: RwSignal<Option<Shown>>,
    leaving: RwSignal<bool>,
}

fn after(ms: i32, then: impl FnOnce() + 'static) -> Option<Timeout> {
    Timeout::set(ms, then)
}

fn stop(timer: StoredValue<Option<Timeout>, LocalStorage>) {
    let _ = timer.try_update_value(Option::take);
}

impl Peek {
    pub(super) fn new() -> Self {
        let peek = Self {
            on: StoredValue::new(None),
            next: StoredValue::new(0),
            timer: StoredValue::new_local(None),
            seen: StoredValue::new((i32::MIN, i32::MIN)),
            shown: RwSignal::new(None),
            leaving: RwSignal::new(false),
        };
        // What moves the page moves the tile from under its card.
        on_window(leptos::ev::scroll, move |_| peek.leave());
        on_window(leptos::ev::wheel, move |_| peek.leave());
        on_window(leptos::ev::resize, move |_| peek.leave());
        on_window(leptos::ev::blur, move |_| peek.leave());
        on_cleanup(move || stop(peek.timer));
        peek
    }

    /// A number for one tile of this page.
    pub(super) fn numbered(self) -> u32 {
        self.next.update_value(|next| *next += 1);
        self.next.get_value()
    }

    /// The pointer moved over a tile's picture. Its card comes once it has rested there.
    pub(super) fn over(
        self,
        event: &web_sys::PointerEvent,
        me: u32,
        tile: &Tile,
        ranked: bool,
        remove: Option<Callback<()>>,
    ) {
        let at = (event.screen_x(), event.screen_y());
        let moved = self.seen.get_value() != at;
        self.seen.set_value(at);
        if !moved
            || event.pointer_type() != "mouse"
            || event.buttons() != 0
            || self.on.get_value() == Some(me)
            || host::viewport_width() < WIDE
        {
            return;
        }
        let Some(picture) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        self.on.set_value(Some(me));
        stop(self.timer);
        let tile = tile.clone();
        self.timer.set_value(after(RESTS_MS, move || {
            if self.on.try_get_value().flatten() == Some(me) {
                self.open(&picture, tile, ranked, remove);
            }
        }));
    }

    /// The pointer left a tile before its card came, or the card is over it.
    pub(super) fn off(self, me: u32) {
        if self.on.get_value() == Some(me) {
            self.on.set_value(None);
            if self.shown.with_untracked(Option::is_none) {
                stop(self.timer);
            }
        }
    }

    fn open(
        self,
        picture: &web_sys::Element,
        tile: Tile,
        ranked: bool,
        remove: Option<Callback<()>>,
    ) {
        let Some(whole) = picture.closest(".tile").ok().flatten() else {
            return;
        };
        // Under the pointer it is drawn larger, about its middle. Its style has its own size.
        let seen = whole.get_bounding_client_rect();
        let own = |side: &str, drawn: f64| {
            host::window()
                .get_computed_style(&whole)
                .ok()
                .flatten()
                .and_then(|style| style.get_property_value(side).ok())
                .and_then(|size| size.trim_end_matches("px").parse().ok())
                .unwrap_or(drawn)
        };
        let wide = own("width", seen.width());
        let high = own("height", seen.height());
        let x = seen.left() + (seen.width() - wide) / 2.0;
        let foot = seen.top() + f64::midpoint(seen.height(), high);
        let tall = host::window()
            .inner_height()
            .ok()
            .and_then(|high| high.as_f64())
            .unwrap_or(0.0);
        // Less than half of it is in the window: it is the tile the row goes on with.
        let across = host::viewport_width();
        if x + wide / 2.0 > across || x + wide / 2.0 < 0.0 {
            return;
        }
        self.leaving.set(false);
        self.shown.set(Some(Shown {
            tile,
            ranked,
            remove,
            place: place(x, wide, foot, (across, tall)),
        }));
    }

    /// The card goes back to its tile. Nothing where there is none.
    fn leave(self) {
        self.on.set_value(None);
        if self.shown.with_untracked(Option::is_none) {
            stop(self.timer);
            return;
        }
        if self.leaving.get_untracked() {
            return;
        }
        self.leaving.set(true);
        stop(self.timer);
        self.timer.set_value(after(LEAVES_MS, move || {
            if self.leaving.try_get_untracked() == Some(true) {
                self.shown.set(None);
                self.leaving.set(false);
            }
        }));
    }
}

/// The page's card, or nothing. It is drawn by the page and stands over all of it.
#[component]
pub(super) fn PeekCard(peek: Peek) -> impl IntoView {
    move || {
        peek.shown
            .get()
            .map(|shown| view! { <Card peek=peek shown=shown/> })
    }
}

#[component]
fn Card(peek: Peek, shown: Shown) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let Shown {
        tile,
        ranked,
        remove,
        place,
    } = shown;
    let title = tile.title;
    let detail = RwSignal::new(None::<TitleDetail>);
    // A series says where it plays from only once its page is read, so a press waits for that.
    let pressed = RwSignal::new(false);
    let play = move || {
        detail.with_untracked(|detail| match detail {
            Some(detail) => match play_from(detail) {
                Some(address) => host::go(&address),
                None => play_first(
                    title,
                    detail.seasons.first().map_or(1, |season| season.number),
                ),
            },
            None if title.kind() == contract::TitleKind::Tv => pressed.set(true),
            None => host::go(&watch_address(title, None)),
        });
    };
    let path = format!("/v1/titles/{}/{}", title.kind().word(), title.id());
    host::ask(HttpMethod::Get, &path, None, move |status, text| {
        let read = (200..300)
            .contains(&status)
            .then(|| host::read::<TitleDetail>(&text))
            .flatten();
        // The card can be gone by the time this arrives.
        let missing = read.is_none();
        if detail.try_set(read).is_none() && pressed.try_get_untracked() == Some(true) {
            if missing {
                play_first(title, 1);
            } else {
                play();
            }
        }
    });
    let rating_open = RwSignal::new(false);
    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            if rating_open.get_untracked() {
                rating_open.set(false);
            } else {
                peek.leave();
            }
        }
    });

    let details = title_address(title);
    let more = details.clone();
    let words = details.clone();
    let (_, dpr) = display_metrics();
    // The URL already decoded on the card underneath, and the wider URL for the grown hover card.
    // Keeping the card image visible until the wider image loads prevents any blank flash.
    let card_picture =
        image_for_width(&tile.images, &CARD_ROLES, drawn_px(place.wide / GROWN, dpr));
    let wide_picture = image_for_width(&tile.images, &CARD_ROLES, drawn_px(place.wide, dpr));
    // The card underneath already wears the name in its picture, and so does this one.
    let named = card_picture
        .as_ref()
        .is_some_and(|(_, role)| *role == ImageRole::Card);
    let base_failed = RwSignal::new(false);
    let hi_ready = RwSignal::new(false);
    let hi_failed = RwSignal::new(false);
    let lettering = image_with_role(&tile.images, &[ImageRole::Logo]).map(|(url, _)| url);
    let lettering_failed = RwSignal::new(false);
    let name = tile.name.clone();
    let says = tile.name.clone();
    let art_says = tile.name.clone();
    let percent = tile.percent.map(|percent| percent.min(100));
    let kind = if title.kind() == contract::TitleKind::Tv {
        "title.kind.series"
    } else {
        "title.kind.film"
    };
    let coming = move || {
        detail.with(|detail| {
            detail
                .as_ref()
                .is_some_and(|detail| detail.available_from.is_some())
        })
    };
    let reminded =
        move || detail.with(|detail| detail.as_ref().is_some_and(|detail| detail.reminder_set));
    let resuming = move || {
        percent.is_some_and(|percent| percent > 0)
            || detail.with(|detail| {
                detail
                    .as_ref()
                    .and_then(|detail| detail.resume.as_ref())
                    .is_some_and(|resume| resume.position_s > 0)
            })
    };
    let main_says = move || {
        label_text(
            shared,
            match (coming(), reminded(), resuming()) {
                (true, true, _) => "remind.set",
                (true, false, _) => "remind.me",
                (false, _, true) => "title.resume",
                (false, _, false) => "common.play",
            },
        )
    };
    let main = move |_| {
        if coming() {
            let on = !reminded();
            detail.update(|detail| {
                if let Some(detail) = detail {
                    detail.reminder_set = on;
                }
            });
            host::act(Action::Command {
                command: Command::Remind { title, on },
            });
        } else {
            play();
        }
    };
    let length = move || detail.with(|detail| detail.as_ref().and_then(|d| length_of(shared, d)));
    let age = move || detail.with(|detail| detail.as_ref().and_then(|detail| detail.age.clone()));
    let tags = tile.tags.clone();
    let kinds = move || {
        let read = detail.with(|detail| detail.as_ref().map(|detail| detail.genres.clone()));
        let mut kinds = read
            .filter(|kinds| !kinds.is_empty())
            .unwrap_or_else(|| tags.clone());
        kinds.truncate(3);
        kinds
    };
    let style = format!(
        "left:{:.2}px;top:{:.2}px;width:{:.2}px;transform-origin:{:.2}px {:.2}px",
        place.x, place.y, place.wide, place.about.0, place.about.1
    );
    view! {
        <div
            class="peek"
            class:leaving=move || peek.leaving.get()
            role="group"
            aria-label=says
            style=style
            on:pointerleave=move |_| peek.leave()
        >
            <button class="peek-art" tabindex="-1" aria-label=art_says on:click=move |_| host::go(&details)>
                {move || {
                    let base = card_picture.clone().filter(|_| !base_failed.get());
                    let wide = wide_picture.clone().filter(|_| !hi_failed.get());
                    match (base, wide) {
                        (Some((base_url, base_role)), Some((wide_url, wide_role)))
                            if base_url != wide_url =>
                        {
                            view! {
                                <img
                                    class:card-img-poster=base_role == ImageRole::Poster
                                    src=base_url
                                    alt=""
                                    decoding="sync"
                                    on:error=move |_| base_failed.set(true)
                                />
                                <img
                                    class="peek-img-hi"
                                    class:ready=move || hi_ready.get()
                                    class:card-img-poster=wide_role == ImageRole::Poster
                                    src=wide_url
                                    alt=""
                                    decoding="async"
                                    on:load=move |_| hi_ready.set(true)
                                    on:error=move |_| hi_failed.set(true)
                                />
                            }
                            .into_any()
                        }
                        (_, Some((url, role))) | (Some((url, role)), None) => view! {
                            <img
                                class:card-img-poster=role == ImageRole::Poster
                                src=url
                                alt=""
                                decoding="async"
                                on:error=move |_| {
                                    hi_failed.set(true);
                                    base_failed.set(true);
                                }
                            />
                        }
                        .into_any(),
                        (None, None) => ().into_any(),
                    }
                }}
                {move || (!named || base_failed.get() && hi_failed.get()).then(|| {
                    let lettering = lettering.clone();
                    let name = name.clone();
                    view! {
                        <span class="peek-name" aria-hidden="true">
                            {move || match lettering.clone().filter(|_| !lettering_failed.get()) {
                                Some(url) => view! {
                                    <img src=url alt="" decoding="async" on:error=move |_| lettering_failed.set(true)/>
                                }.into_any(),
                                None => view! { <span>{name.clone()}</span> }.into_any(),
                            }}
                        </span>
                    }
                })}
                {ranked.then(|| view! {
                    <span class="peek-ten" aria-hidden="true">{txt(shared, "badge.top_10")}</span>
                })}
            </button>
            <div class="peek-does">
                <button class="solid" tabindex="-1" aria-label=main_says on:click=main>
                    {move || icons::icon(match (coming(), reminded()) {
                        (true, true) => icons::CHECK,
                        (true, false) => icons::BELL,
                        _ => icons::PLAY,
                    })}
                </button>
                <ListDisc title=title detail=detail/>
                <Rate title=title detail=detail open=rating_open/>
                {remove.map(|remove| view! {
                    <button
                        class="disc"
                        type="button"
                        tabindex="-1"
                        aria-label=txt(shared, "row.continue.remove")
                        on:click=move |_| {
                            peek.leave();
                            remove.run(());
                        }
                    >
                        {icons::icon(icons::CROSS)}
                        <span class="tip" aria-hidden="true">{txt(shared, "row.continue.remove")}</span>
                    </button>
                })}
                <button
                    class="disc peek-more"
                    type="button"
                    tabindex="-1"
                    aria-label=txt(shared, "common.more_info")
                    on:click=move |_| host::go(&more)
                >
                    {icons::icon(icons::DOWN)}
                    <span class="tip" aria-hidden="true">{txt(shared, "common.more_info")}</span>
                </button>
            </div>
            <button class="peek-words" tabindex="-1" aria-hidden="true" on:click=move |_| host::go(&words)>
                <span class="peek-facts">
                    <span>{move || label_text(shared, kind)}</span>
                    {move || age().map(|mark| view! { <AgeTicket mark=mark/> })}
                    {move || length().map(|words| view! { <span>{words}</span> })}
                </span>
                {match percent.filter(|percent| *percent > 0) {
                    Some(percent) => view! {
                        <span class="peek-kinds">
                            <span class="progress"><span style=format!("width:{percent}%")></span></span>
                        </span>
                    }.into_any(),
                    None => view! {
                        <span class="peek-kinds">
                            {move || kinds().into_iter().map(|kind| view! { <span>{kind}</span> }).collect_view()}
                        </span>
                    }.into_any(),
                }}
            </button>
        </div>
    }
}

/// The disc that puts a title in the viewer's list or takes it out. It waits for the title's facts:
/// until they are here, which of the two it does is not known.
#[component]
pub(super) fn ListDisc(title: TitleKey, detail: RwSignal<Option<TitleDetail>>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let listed = move || detail.with(|detail| detail.as_ref().is_some_and(|d| d.in_list));
    let word = move || label_text(shared, if listed() { "list.added" } else { "list.add" });
    let toggle = move |_| {
        let in_list = !listed();
        detail.update(|detail| {
            if let Some(detail) = detail {
                detail.in_list = in_list;
            }
        });
        host::act(Action::Command {
            command: Command::List { title, in_list },
        });
    };
    view! {
        <button
            class="disc"
            type="button"
            disabled=move || detail.with(Option::is_none)
            aria-label=word
            aria-pressed=move || if listed() { "true" } else { "false" }
            on:click=toggle
        >
            {move || icons::icon(if listed() { icons::CHECK } else { icons::ADD })}
            <span class="tip" aria-hidden="true">{word}</span>
        </button>
    }
}

/// How long the pointer rests on the thumb before the three come up over it.
const RATE_RESTS_MS: i32 = 300;

/// What a viewer thinks of a title. In a wide window it is one disc, which wears what was said, and the
/// three come up over it when the pointer rests there, on a press and for the keyboard. In a narrow
/// one the three stand in the row and the one disc is not there: the style sheet tells the two apart.
#[component]
pub(super) fn Rate(
    title: TitleKey,
    detail: RwSignal<Option<TitleDetail>>,
    open: RwSignal<bool>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let said = move || detail.with(|detail| detail.as_ref().and_then(|detail| detail.rating));
    let whole = NodeRef::<leptos::html::Div>::new();
    let face = NodeRef::<leptos::html::Button>::new();
    let timer = StoredValue::new_local(None);
    on_cleanup(move || stop(timer));
    let say = move |target: Rating| {
        let rating = (said() != Some(target)).then_some(target);
        detail.update(|detail| {
            if let Some(detail) = detail {
                detail.rating = rating;
            }
        });
        host::act(Action::Command {
            command: Command::Rate { title, rating },
        });
    };
    let within = move |target: Option<web_sys::EventTarget>| {
        let node = target.and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        whole
            .get_untracked()
            .is_some_and(|whole| node.is_some() && whole.contains(node.as_ref()))
    };
    // A finger has no way to leave, so a press anywhere else shuts it.
    on_window(leptos::ev::pointerdown, move |event| {
        if open.get_untracked() && !within(event.target()) {
            open.set(false);
        }
    });
    let word = move || {
        label_text(
            shared,
            match said() {
                Some(Rating::Down) => "player.down",
                Some(Rating::Love) => "player.love",
                _ => "player.up",
            },
        )
    };
    view! {
        <div
            class="rating-group"
            class:open=move || open.get()
            node_ref=whole
            role="group"
            aria-label=txt(shared, "player.hint")
            on:pointerenter=move |event| {
                if event.pointer_type() == "mouse" && detail.with_untracked(Option::is_some) {
                    stop(timer);
                    timer.set_value(after(RATE_RESTS_MS, move || {
                        let _ = open.try_set(true);
                    }));
                }
            }
            on:pointerleave=move |event| {
                if event.pointer_type() == "mouse" {
                    stop(timer);
                    open.set(false);
                }
            }
            on:focusout=move |event| {
                // Nothing takes the focus when the window loses it: that is not leaving.
                if event.related_target().is_some() && !within(event.related_target()) {
                    open.set(false);
                }
            }
        >
            <button
                type="button"
                class="disc rate-face"
                class:chosen=move || said().is_some()
                node_ref=face
                disabled=move || detail.with(Option::is_none)
                aria-label=word
                aria-expanded=move || if open.get() { "true" } else { "false" }
                on:click=move |_| {
                    stop(timer);
                    open.set(true);
                }
            >
                {move || icons::wide(thumb(said().unwrap_or(Rating::Up)))}
            </button>
            <div class="rate-three">
                {[
                    (Rating::Down, "player.down"),
                    (Rating::Up, "player.up"),
                    (Rating::Love, "player.love"),
                ]
                .into_iter()
                .map(|(rating, label)| {
                    let active = move || said() == Some(rating);
                    view! {
                        <button
                            type="button"
                            class="disc rating-btn"
                            class:chosen=active
                            aria-label=move || label_text(shared, label)
                            aria-pressed=move || if active() { "true" } else { "false" }
                            on:click=move |_| say(rating)
                        >
                            {icons::wide(thumb(rating))}
                            <span class="tip" aria-hidden="true">{move || label_text(shared, label)}</span>
                        </button>
                    }
                })
                .collect_view()}
            </div>
        </div>
    }
}

const fn thumb(rating: Rating) -> &'static str {
    match rating {
        Rating::Down => icons::THUMB_DOWN,
        Rating::Love => icons::LOVE,
        _ => icons::THUMB_UP,
    }
}

#[cfg(test)]
mod tests {
    use super::{CLEAR, GROWN, UNDER, place};

    /// Where the card is drawn when it is two thirds of its size, which is how it begins.
    fn first_frame(x: f64, wide: f64, foot: f64, window: (f64, f64)) -> (f64, f64, f64) {
        let card = place(x, wide, foot, window);
        let from = 1.0 / GROWN;
        let left = card.x + card.about.0 * (1.0 - from);
        let art = card.wide * 9.0 / 16.0;
        (
            left,
            left + card.wide * from,
            card.y + card.about.1 * (1.0 - from) + art * from,
        )
    }

    /// A card begins on its own tile wherever that is: in the middle, at either margin, low in the
    /// window and high in it.
    #[test]
    fn a_card_grows_out_of_its_own_tile() {
        let window = (1440.0, 900.0);
        for x in [48.0, 580.0, 1129.6] {
            for foot in [200.0, 500.0, 860.0] {
                let (left, right, under) = first_frame(x, 262.4, foot, window);
                assert!((left - x).abs() < 0.01, "{left} for {x}");
                assert!((right - x - 262.4).abs() < 0.01);
                assert!((under - foot).abs() < 0.01, "{under} for {foot}");
            }
        }
    }

    #[test]
    fn a_card_stays_inside_the_margins_and_the_window() {
        let window = (1440.0, 900.0);
        for x in [48.0, 318.4, 1129.6, 1390.0] {
            for foot in [60.0, 500.0, 990.0] {
                let card = place(x, 262.4, foot, window);
                assert!(card.x >= 48.0 && card.x + card.wide <= 1392.01);
                let high = card.wide * 9.0 / 16.0 + UNDER;
                assert!(card.y >= CLEAR && card.y + high <= 900.0 - CLEAR + 0.01);
            }
        }
        // Over the middle of its tile, with the feet of the two pictures together.
        let card = place(580.0, 200.0, 500.0, window);
        assert!((card.x - 530.0).abs() < 0.01 && (card.wide - 300.0).abs() < 0.01);
        assert!((card.y + 168.75 - 500.0).abs() < 0.01);
    }
}
