//! The pages of rows: home, films, series, a genre, my list, search.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

use contract::account::Profile;
use contract::address;
use contract::command::Command;
use contract::core_msg::{Action, HttpMethod, SessionState, Target};
use contract::screen::{
    BadgeKind, Cursor, ImageRole, More, NavItem, Screen, ScreenName, Section, SectionKind, Tile,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::age::AgeTicket;
use super::door::{Arrival, Logo};
use super::glow::{self, Glow};
use super::peek::{Peek, PeekCard};
use super::search::{Offered, SearchBox};
use super::words::{fill, filled, number};
use super::{
    CARD_ROLES, ChosenCard, display_metrics, empty, focus, grid_tile_css_wide, icons,
    image_for_width, image_with_role, label_text, maybe_text, notifications, on_window, picture_px,
    row_tile_css_wide, says_its_name, title, title_address, txt, watch_address,
};
use crate::host;
use crate::ports::timers::Timeout;
use crate::state::Shared;

/// How much remaining scroll triggers the next part of a list, in viewports of that list.
///
/// Measured on the reference's web page: the DOM is appended in blocks of 7 to 16 titles at about
/// two viewports of remaining scroll (the reference notes of the pstream
/// repository, `00-gaps.md:29`). The citation here read "web README, section 5" until 2026-11-12; that README has
/// nine lines and no sections, so the number had no source anybody could open.
///
/// It is used on both axes, because it is the same rule both times. The phone states the sideways
/// half as a count of tiles - "A row shows 3.29 tiles, so two rows' worth of travel is 6.6 tiles,
/// so seven" (`browse/Paging.kt:43-47`) - and two rows' worth of travel is two viewports of the
/// row, so one constant covers both. The test below shows this rule gives the phone's seven when it
/// is fed the phone's own 3.29.
const AHEAD_VIEWPORTS: f64 = 2.0;

/// The label of the words a search with no matches shows.
const NOTHING_FOUND: &str = "search.empty";

/// Minimum rows mounted on the very first paint before idle/scroll/resize/focus raises the window.
const INITIAL_ROWS: usize = 3;

type LayoutWrite = Box<dyn FnOnce()>;
type LayoutRead = Box<dyn FnOnce() -> Option<LayoutWrite>>;

/// Batches layout reads and DOM writes into one read phase followed by one write phase per
/// animation frame, so rapid scroll or resize events never interleave reads and writes.
#[derive(Default)]
struct LayoutQueue {
    scheduled: bool,
    reads: Vec<LayoutRead>,
}

impl LayoutQueue {
    fn enqueue(&mut self, read: LayoutRead) -> bool {
        self.reads.push(read);
        if self.scheduled {
            false
        } else {
            self.scheduled = true;
            true
        }
    }

    fn take_pending(&mut self) -> Vec<LayoutRead> {
        self.scheduled = false;
        std::mem::take(&mut self.reads)
    }

    /// Run every queued layout read before running any deferred DOM writes.
    fn flush_batch(reads: Vec<LayoutRead>) {
        let mut writes = Vec::with_capacity(reads.len());
        for read in reads {
            if let Some(write) = read() {
                writes.push(write);
            }
        }
        for write in writes {
            write();
        }
    }
}

thread_local! {
    static LAYOUT_QUEUE: std::cell::RefCell<LayoutQueue> =
        std::cell::RefCell::new(LayoutQueue::default());
}

/// Queue a layout read for the next animation frame. All queued reads run back-to-back before any
/// returned write closures so scrolling triggers at most one layout pass per frame.
fn schedule_layout_read(read: impl FnOnce() -> Option<LayoutWrite> + 'static) {
    let needs_frame = LAYOUT_QUEUE.with(|queue| queue.borrow_mut().enqueue(Box::new(read)));
    if needs_frame {
        request_animation_frame(|| {
            let reads = LAYOUT_QUEUE.with(|queue| queue.borrow_mut().take_pending());
            LayoutQueue::flush_batch(reads);
        });
    }
}

/// Compute how many rows should be mounted for a viewport `(viewport_w, viewport_h)` at vertical
/// scroll `scroll_y`, given whether the page begins with a hero billboard.
///
/// Uses a conservative row pitch at `viewport_w` plus a 1-row lookahead so no placeholder ever
/// sits inside the viewport at rest (on tall windows, zoomed-out views, portrait phones, or
/// hero-less pages such as New and genre pages), while keeping far off-screen rows deferred on
/// throttled cold Home loads.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rows_needed(scroll_y: f64, viewport_w: f64, viewport_h: f64, has_hero: bool) -> usize {
    let y = scroll_y.max(0.0);
    let vh = viewport_h.max(0.0);
    let vw = viewport_w.max(160.0);
    let margin = if vw < 600.0 {
        24.0
    } else if vw < 1280.0 {
        36.0
    } else if vw < 1600.0 {
        48.0
    } else {
        60.0
    };
    let across = if vw < 600.0 {
        2.0
    } else if vw < 960.0 {
        3.0
    } else if vw < 1280.0 {
        4.0
    } else if vw < 1600.0 {
        5.0
    } else if vw < 1920.0 {
        6.0
    } else {
        7.0
    };
    let tile_w = ((vw - 2.0 * margin - (across - 1.0) * 8.0) / across).max(80.0);
    let row_pitch = (tile_w * 0.5614 + 56.0).max(120.0);
    let top_offset = if has_hero {
        if vw < 600.0 {
            (vw - 48.0).max(160.0) * 1.4
        } else if vw < 960.0 {
            (vw - 72.0) * 0.65
        } else {
            ((vw - 2.0 * margin) * 741.0 / 1616.0)
                .min(vh * 0.62)
                .max(260.0)
        }
    } else {
        0.0
    };
    let reach = (y + vh - top_offset).max(0.0);
    let visible = (reach / row_pitch).ceil() as usize;
    (visible + 1).max(INITIAL_ROWS)
}

/// An item paired with its logical identity and a generation counter that bumps whenever its
/// value changes, so `<For>` keeps unchanged subtrees alive and redraws only what changed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Keyed<K, V> {
    id: K,
    rev: u64,
    value: V,
}

type RowTileEntry = Keyed<contract::TitleKey, (Option<u32>, bool, bool, Tile)>;
type SectionEntry = Keyed<(String, String), (usize, Section)>;

/// Reconcile `next` against `prev`, keeping the previous revision when `id` and `value` are
/// unchanged and allocating a new revision whenever an item is new or its value changed.
fn reconcile_generations<K, V>(
    prev: &[Keyed<K, V>],
    next_rev: &mut u64,
    next: Vec<(K, V)>,
) -> Vec<Keyed<K, V>>
where
    K: Eq + Hash,
    V: PartialEq,
{
    let old: HashMap<&K, (u64, &V)> = prev
        .iter()
        .map(|entry| (&entry.id, (entry.rev, &entry.value)))
        .collect();
    let mut out = Vec::with_capacity(next.len());
    for (id, value) in next {
        let rev = match old.get(&id) {
            Some(&(prev_rev, prev_val)) if *prev_val == value => prev_rev,
            _ => {
                *next_rev = next_rev.wrapping_add(1);
                *next_rev
            }
        };
        out.push(Keyed { id, rev, value });
    }
    out
}

/// Effective displayed rank for a tile at position `place` in a row.
fn tile_rank(ranked: bool, place: usize, tile: &Tile) -> Option<u32> {
    ranked.then(|| {
        tile.badges
            .iter()
            .find_map(|badge| badge.rank)
            .unwrap_or(place as u32 + 1)
    })
}

/// The rows a page draws. `browse/Rows.kt:73`.
const ROW_KINDS: [SectionKind; 4] = [
    SectionKind::Row,
    SectionKind::Ranked,
    SectionKind::Continue,
    SectionKind::Grid,
];

fn address_of(item: &NavItem) -> String {
    address::of_screen(item.screen, item.genre.as_deref())
}

/// The top-level destinations that belong in the bar. Genre pages come from `/v1/nav` alongside
/// them (thirty or more on a real catalogue) and live on their own pages rather than overflowing
/// the computer bar, matching Vision and TV (`tabsOf`). Films and Series list theirs ([`GenreMenu`]).
fn bar_tabs(nav: &[NavItem]) -> Vec<NavItem> {
    nav.iter()
        .filter(|item| item.screen != ScreenName::Genre)
        .cloned()
        .collect()
}

/// The nav item the viewer is on, which the bar draws filled and at weight 500.
/// Home and the kids' home are a target of their own and carry no screen name, so they are read
/// back here; every other page names its screen.
///
/// A title is the browse page with a modal over it and its address carries no screen, so the
/// marking comes from `behind`: the page still loaded underneath. That page's name carries no
/// genre, so a genre item stays unmarked while its modal is open rather than marking a different
/// genre's item.
fn here(
    target: Target,
    screen: Option<ScreenName>,
    genre: Option<&str>,
    behind: Option<ScreenName>,
    item: &NavItem,
) -> bool {
    let screen = match target {
        Target::Home => Some(ScreenName::Home),
        Target::KidsHome => Some(ScreenName::Kids),
        Target::Title => screen.or(behind),
        _ => screen,
    };
    screen == Some(item.screen) && genre == item.genre.as_deref()
}

/// Two viewports of remaining scroll, the measured trigger for appending to a list. The same
/// function down a page and along a row.
fn near_end(at: f64, seen: f64, total: f64) -> bool {
    total - (at + seen) <= seen * AHEAD_VIEWPORTS
}

/// How many more titles of a row are read before the viewer reaches its end, in titles.
///
/// The phone's `TILES_AHEAD` written as the rule that produced it rather than as its answer: a row
/// shows `visible` tiles and the trigger is `AHEAD_VIEWPORTS` of them, rounded up, because a part
/// of a tile is a tile that has to be there (`browse/Paging.kt:43-47`). The web does not need the
/// count - `near_end` works in pixels - and it is here because it is the one form of this number
/// the phone wrote down, so the two can be held together.
#[must_use]
pub fn tiles_ahead(visible: f64) -> usize {
    (visible * AHEAD_VIEWPORTS).ceil().max(1.0) as usize
}

/// True when a page answered with no titles at all. A notice section carries the server's words and
/// never any tiles (`server-rules/src/answer.rs`), so it is not an empty answer: `draw` shows it
/// instead of these words. Unreachable from a search today, which answers with one grid.
fn nothing_found(screen: &Screen) -> bool {
    screen.sections.iter().all(|section| {
        section.tiles.is_empty() && !matches!(section.kind.drawn_as(), SectionKind::Notice)
    })
}

/// A line of the words a search with no matches shows: a paragraph, or an item of its one list.
/// The server writes them, one line each, an item marked by a leading "- ".
fn lines_of(text: &str, asked: &str) -> (Vec<String>, Vec<String>) {
    let mut paragraphs = Vec::new();
    let mut items = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            continue;
        }
        match line.strip_prefix("- ") {
            Some(item) => items.push(fill(item, "query", asked)),
            None => paragraphs.push(fill(line, "query", asked)),
        }
    }
    (paragraphs, items)
}

/// Where a list's reading is up to: the cursor it would ask for next, and whether it is asking now.
///
/// The two are one value on purpose. Held apart, the end of a read wrote them one after the other,
/// and a draw that fell between the two writes saw "not asking" beside a cursor that had already
/// been spent and asked the server for it a second time. That was watched happening on a device:
/// two requests for `page-...-36` and two for `-48` in one scroll to the bottom
/// (`browse/Paging.kt:50-56`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reading {
    cursor: Option<Cursor>,
    asking: bool,
}

/// What the answer carried followed by every part read since, each thing once.
///
/// Two parts could name one row, or one title, if a page were built again in the middle of a read,
/// and a list with the same key twice throws in the toolkit the phone draws with, so the key
/// decides (`browse/Paging.kt:99-101` and `:122`). The first copy stays, because it is the one the
/// viewer is already looking at.
fn joined<T: Clone, K: Ord>(answer: &[T], parts: &[T], key: impl Fn(&T) -> K) -> Vec<T> {
    let mut all: Vec<T> = answer.iter().chain(parts).cloned().collect();
    let mut seen = BTreeMap::new();
    all.retain(|thing| seen.insert(key(thing), ()).is_none());
    all
}

/// How deep each row of this page has been read.
///
/// The port of `browse/Paging.kt:104-142`. A row arrives with the fifteen titles one answer
/// carries, and the reference's own row runs to seventy while this project's server holds a hundred
/// and twenty; the rest is read through the row's own cursor as the viewer travels along it. Until
/// today this surface read more *rows* through the screen's cursor and never more titles of a row,
/// so every row on the website stopped at fifteen.
#[derive(Clone, Copy)]
struct Depth {
    owner: StoredValue<Option<Owner>>,
    parts: StoredValue<BTreeMap<String, RwSignal<Vec<Tile>>>>,
    reading: StoredValue<BTreeMap<String, Reading>>,
}

impl Depth {
    fn new() -> Self {
        Self {
            owner: StoredValue::new(Owner::current()),
            parts: StoredValue::new(BTreeMap::new()),
            reading: StoredValue::new(BTreeMap::new()),
        }
    }

    /// The per-row tile-addition signal, owned by `Browse` so unmounting a row never disposes
    /// the signal stored in `parts`, and paging one row never invalidates any other row.
    fn row_signal(self, id: &str) -> RwSignal<Vec<Tile>> {
        let existing = self.parts.with_value(|map| map.get(id).copied());
        if let Some(sig) = existing {
            return sig;
        }
        let sig = self.owner.with_value(|owner| match owner {
            Some(owner) => owner.with(|| RwSignal::new(Vec::new())),
            None => RwSignal::new(Vec::new()),
        });
        self.parts.update_value(|map| {
            map.insert(id.to_owned(), sig);
        });
        sig
    }

    /// Every title of this row the viewer can reach.
    fn tiles(self, section: &Section) -> Vec<Tile> {
        let sig = self.row_signal(&section.id);
        sig.try_with(|read| joined(&section.tiles, read, |tile| tile.title))
            .unwrap_or_else(|| section.tiles.clone())
    }

    /// Start every row of this page again, on the answer it arrived with.
    fn start(self) {
        self.parts.with_value(|map| {
            for sig in map.values() {
                if sig.try_with_untracked(|v| !v.is_empty()).unwrap_or(false) {
                    let _ = sig.try_set(Vec::new());
                }
            }
        });
        self.reading.update_value(BTreeMap::clear);
    }

    /// How many titles of this row the viewer can reach, read without being tracked: this is
    /// answered inside the row's own scroll handler, which is not a draw.
    fn held(self, section: &Section) -> usize {
        let read = self
            .parts
            .with_value(|parts| parts.get(&section.id).copied())
            .map_or(0, |sig| sig.with_untracked(Vec::len));
        section.tiles.len() + read
    }

    /// The row says it is near its end; the next part is read unless one is already on its way.
    fn reach(self, section: &Section) {
        let id = section.id.clone();
        let next = self.reading.with_value(|reading| {
            let now = reading.get(&id).cloned().unwrap_or_else(|| Reading {
                cursor: section.cursor.clone(),
                asking: false,
            });
            if now.asking { None } else { now.cursor }
        });
        let Some(next) = next else { return };
        self.reading.update_value(|reading| {
            reading.insert(
                id.clone(),
                Reading {
                    cursor: Some(next.clone()),
                    asking: true,
                },
            );
        });
        let path = format!("/v1/more/{}", next.0);
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            let more = (200..300)
                .contains(&status)
                .then(|| host::read::<More>(&text))
                .flatten();
            if let Some(more) = &more
                && !more.tiles.is_empty()
            {
                let sig = self.row_signal(&id);
                let _ = sig.try_update(|list| list.extend(more.tiles.clone()));
            }
            // As with a page: what did not arrive is not asked for twice.
            let _ = self.reading.try_update_value(|reading| {
                reading.insert(
                    id.clone(),
                    Reading {
                        cursor: more.and_then(|more| more.cursor),
                        asking: false,
                    },
                );
            });
        });
    }
}

#[component]
fn Bell() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let said = move || notifications::bell_says(shared, shared.unread.get());
    view! {
        <button class="top-mark bell" aria-label=said on:click=move |_| host::go(address::NOTIFICATIONS)>
            // The bell is a picture with no words in it, so the control above carries them and this
            // is a decoration (`browse/Header.kt:70-71` and `:110` say the same of the phone's).
            {icons::icon(icons::BELL)}
            {move || (shared.unread.get() > 0).then(|| view! {
                <span class="count" aria-hidden="true">
                    {shared.digits.with(|digits| notifications::bell_count(digits, shared.unread.get()))}
                </span>
            })}
        </button>
    }
}

/// One line of the menu under the viewer's picture, under the faces of the other profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuItem {
    Switch,
    Manage,
    Transfer,
    Settings,
    Help,
    SignOut,
}

impl MenuItem {
    /// The lines a viewer has. A visitor has no profiles and nothing to sign out of. A child has the
    /// way to another profile and none to the account.
    const fn shown(signed_in: bool, kids: bool) -> &'static [Self] {
        match (signed_in, kids) {
            (false, _) => &[Self::Settings, Self::Help],
            (true, true) => &[Self::Switch, Self::Help, Self::SignOut],
            (true, false) => &[
                Self::Manage,
                Self::Transfer,
                Self::Settings,
                Self::Help,
                Self::SignOut,
            ],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Switch => "menu.switch",
            Self::Manage => "profiles.manage",
            Self::Transfer => super::privacy::TRANSFER,
            Self::Settings => "menu.settings",
            Self::Help => "menu.help",
            Self::SignOut => "menu.sign_out",
        }
    }

    /// The way out has no picture, as it is no place to go.
    const fn mark(self) -> Option<&'static str> {
        Some(match self {
            Self::Switch => icons::PERSON,
            Self::Manage => icons::EDIT,
            Self::Transfer => icons::TRANSFER,
            Self::Settings => icons::GEAR,
            Self::Help => icons::HELP,
            Self::SignOut => return None,
        })
    }

    fn open(self, sent: RwSignal<Option<Arrival>>) {
        match self {
            Self::Switch => host::go(address::PROFILES),
            Self::Manage => {
                sent.set(Some(Arrival::Manage));
                host::go(address::PROFILES);
            }
            Self::Transfer => {
                sent.set(Some(Arrival::Transfer));
                host::go(address::SETTINGS);
            }
            Self::Settings => host::go(address::SETTINGS),
            Self::Help => host::go(address::HELP),
            Self::SignOut => host::act(Action::SignOut { everywhere: false }),
        }
    }
}

/// The picture of the profile in use, or a plain figure while there is none.
fn face(shared: Shared, held: Option<(usize, Profile)>) -> AnyView {
    let Some((place, profile)) = held else {
        return view! { <span class="top-avatar" aria-hidden="true">{icons::icon(icons::PERSON)}</span> }
            .into_any();
    };
    let avatar = super::door::wears(shared, place, &profile);
    let letter = profile.name.chars().next().unwrap_or('?').to_string();
    let failed = RwSignal::new(false);
    view! {
        <span class="top-avatar" class:kids=profile.kids aria-hidden="true">
            <span class="face-letter">{letter}</span>
            {move || avatar.clone().filter(|_| !failed.get()).map(|url| view! {
                <img
                    class="face-img"
                    src=url
                    alt=""
                    decoding="async"
                    on:error=move |_| failed.set(true)
                />
            })}
        </span>
    }
    .into_any()
}

/// The viewer's picture and the menu it opens: everything about the account that is not a page of
/// titles, in one place at every width.
///
/// It is a menu as a reader knows one: opening it puts the keyboard on its first line, the arrows
/// walk it, and Escape or Tab shuts it, Escape going back to the picture.
#[component]
fn AccountMenu(signed_in: Memo<bool>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let open = RwSignal::new(false);
    let whole = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let list = NodeRef::<leptos::html::Div>::new();
    let sent = expect_context::<RwSignal<Option<Arrival>>>();
    let active_profile = Memo::new(move |_| {
        let id = shared
            .session
            .with(|s| s.as_ref().and_then(|session| session.profile.clone()))?;
        shared
            .profiles
            .with(|list| list.iter().cloned().enumerate().find(|(_, p)| p.id == id))
    });
    // A press anywhere else shuts it. The picture is inside `whole`, so its own press is left to
    // its own handler rather than shutting the menu and opening it again.
    on_window(leptos::ev::pointerdown, move |event| {
        if !open.get_untracked() {
            return;
        }
        let pressed = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let inside = whole
            .get_untracked()
            .is_some_and(|whole| whole.contains(pressed.as_ref()));
        if !inside {
            open.set(false);
        }
    });
    Effect::new(move |_| {
        if let Some(list) = list.get() {
            focus::walk(&list, focus::Walk::First);
        }
    });
    let keys = move |event: leptos::ev::KeyboardEvent| {
        let Some(list) = list.get_untracked() else {
            // Shut, and the keyboard on the picture: an arrow opens it, as Enter does.
            if matches!(event.key().as_str(), "ArrowDown" | "ArrowUp") {
                event.prevent_default();
                open.set(true);
            }
            return;
        };
        let walk = match event.key().as_str() {
            "ArrowDown" => focus::Walk::Next,
            "ArrowUp" => focus::Walk::Back,
            "Home" => focus::Walk::First,
            "End" => focus::Walk::Last,
            "Escape" => {
                open.set(false);
                if let Some(trigger) = trigger.get_untracked() {
                    let _ = trigger.focus();
                }
                return;
            }
            "Tab" => {
                open.set(false);
                return;
            }
            _ => return,
        };
        event.prevent_default();
        focus::walk(&list, walk);
    };
    view! {
        <div class="top-me" node_ref=whole on:keydown=keys>
            <button
                class="top-me-btn"
                type="button"
                node_ref=trigger
                aria-label=txt(shared, "say.more_options")
                aria-haspopup="menu"
                aria-expanded=move || if open.get() { "true" } else { "false" }
                on:click=move |_| open.update(|open| *open = !*open)
            >
                {move || face(shared, active_profile.get())}
                {icons::icon(icons::CARET)}
            </button>
            {move || open.get().then(|| view! {
                <div
                    class="top-menu"
                    role="menu"
                    node_ref=list
                    aria-label=txt(shared, "say.more_options")
                >
                    {move || {
                        let now = active_profile.get();
                        let kids = now.as_ref().is_some_and(|(_, profile)| profile.kids);
                        let active = now.map(|(_, profile)| profile.id);
                        let everyone = shared.profiles.get();
                        let may_move = !super::privacy::transferable(&everyone).is_empty();
                        // A child changes profile on the page of faces, as on the website.
                        let others: Vec<_> = everyone
                            .into_iter()
                            .enumerate()
                            .filter(|(_, one)| {
                                signed_in.get() && !kids && active.as_ref().is_some_and(|id| *id != one.id)
                            })
                            .collect();
                        let faces = (!others.is_empty()).then(|| view! {
                            <div class="top-menu-part" role="presentation">
                                {others.into_iter().map(|(place, one)| {
                                    let (id, locked) = (one.id.clone(), one.has_pin);
                                    let name = one.name.clone();
                                    let says = if locked {
                                        filled(shared, "say.profile_locked", "name", &name)
                                            .unwrap_or_else(|| name.clone())
                                    } else {
                                        name.clone()
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            role="menuitem"
                                            aria-label=says
                                            on:click=move |_| {
                                                open.set(false);
                                                if locked {
                                                    sent.set(Some(Arrival::Enter(id.clone())));
                                                    host::go(address::PROFILES);
                                                } else {
                                                    host::act(Action::EnterProfile {
                                                        profile: id.clone(),
                                                        pin: None,
                                                    });
                                                }
                                            }
                                        >
                                            {face(shared, Some((place, one)))}
                                            <bdi>{name}</bdi>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        });
                        let lines = MenuItem::shown(signed_in.get(), kids)
                            .iter()
                            .copied()
                            .filter(|item| may_move || *item != MenuItem::Transfer)
                            .map(|item| view! {
                                <button
                                    class:top-menu-last=item == MenuItem::SignOut
                                    type="button"
                                    role="menuitem"
                                    on:click=move |_| {
                                        open.set(false);
                                        item.open(sent);
                                    }
                                >
                                    {item.mark().map(icons::icon)}
                                    <span>{move || label_text(shared, item.label())}</span>
                                </button>
                            })
                            .collect_view();
                        view! {
                            {faces}
                            <div class="top-menu-part" role="presentation">{lines}</div>
                        }
                    }}
                </div>
            })}
        </div>
    }
}

/// The bar of a page. `bare` is for one with a list of its own down the side: it keeps the way home
/// and the viewer, and leaves the places to go, the search and the bell.
#[component]
pub(super) fn Top(#[prop(optional)] bare: bool) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let scrolled = RwSignal::new(false);
    let scroll_pending = StoredValue::new(false);
    on_window(leptos::ev::scroll, move |_| {
        if scroll_pending.get_value() {
            return;
        }
        scroll_pending.set_value(true);
        schedule_layout_read(move || {
            let _ = scroll_pending.try_set_value(false);
            let y = web_sys::window()
                .and_then(|w| w.scroll_y().ok())
                .unwrap_or(0.0);
            let next = y > 8.0;
            Some(Box::new(move || {
                if scrolled.try_get_untracked().is_some_and(|was| was != next) {
                    let _ = scrolled.try_set(next);
                }
            }))
        });
    });
    let signed_in = Memo::new(move |_| {
        shared.session.with(|session| {
            session
                .as_ref()
                .is_some_and(|s| s.state == SessionState::SignedIn)
        })
    });
    let searching = shared.search.open;
    // The page still under a title's modal: the one the nav marks while the modal is open.
    let behind = Memo::new(move |_| shared.screen.with(|screen| screen.as_ref().map(|s| s.name)));
    let tabs = Memo::new(move |_| shared.nav.with(|nav| bar_tabs(nav)));
    view! {
        <header class="top" class:solid-top=scrolled class:searching=searching>
            <Logo/>
            // The menu is a list of links to pages, which is what a reader is told it is, and the
            // page in view is marked with `aria-current` as well as by its fill.
            {(!bare).then(|| view! {
            <nav aria-label=txt(shared, "nav.home")>
                <For
                    each=move || tabs.get()
                    key=|item| (item.screen, item.genre.clone(), item.label.clone())
                    let:item
                >
                    {
                        let address = address_of(&item);
                        let item_check = item.clone();
                        let on_it = Memo::new(move |_| {
                            let behind = behind.get();
                            shared.route.with(|route| {
                                route.as_ref().is_some_and(|route| {
                                    here(
                                        route.target,
                                        route.screen,
                                        route.genre.as_deref(),
                                        behind,
                                        &item_check,
                                    )
                                })
                            })
                        });
                        view! {
                            <button
                                class="link"
                                class:here=move || on_it.get()
                                aria-current=move || on_it.get().then_some("page")
                                on:click=move |_| host::go(&address)
                            >
                                {item.label}
                            </button>
                        }
                    }
                </For>
            </nav>
            })}
            <div class="top-end">
                {(!bare).then(|| view! {
                <button
                    class="top-mark"
                    aria-label=txt(shared, "nav.search")
                    title=txt(shared, "nav.search")
                    on:click=move |_| host::go(address::SEARCH)
                >
                    {icons::icon(icons::SEARCH)}
                </button>
                })}
                // Signing in is the Door's, which nobody passes signed out where accounts are asked
                // for. Everything else about the viewer is in the menu.
                {move || (!bare && signed_in.get()).then(|| view! { <Bell/> })}
                <AccountMenu signed_in=signed_in/>
            </div>
        </header>
    }
}

/// What one tile says: its name, and the place or the position drawn over it.
///
/// A tile draws a picture and sometimes a mark over it, and no words of its own, so the name is the
/// one thing a reader has to hear and it comes from the answer rather than from a key
/// (`browse/Rows.kt:409-412`). Where a place or a progress bar is drawn, the words for it are read
/// from `strings/`, because neither is words.
fn tile_says(shared: Shared, tile: &Tile, rank: Option<u32>) -> String {
    if let Some(rank) = rank
        && let Some(text) = maybe_text(shared, "say.ranked")
    {
        return fill(
            &fill(&text, "rank", &number(shared, rank)),
            "title",
            &tile.name,
        );
    }
    if let Some(percent) = tile.percent.filter(|&percent| percent > 0)
        && let Some(text) = filled(shared, "say.watched", "title", &tile.name)
    {
        return fill(&text, "percent", &number(shared, percent));
    }
    tile.name.clone()
}

/// How strongly the line round a place in a Top 10 row stands out: `rank_ink` in the desktop window.
const fn rank_ink(rank: u32) -> f64 {
    match rank {
        1 => 0.5,
        2 => 0.45,
        3 => 0.4,
        4 => 0.35,
        _ => 0.3,
    }
}

/// Where that line begins to fade and where it is gone, from where the numeral starts. The pairs are
/// hundredths of the poster's width from the tile's own start (`rank_fade` in the desktop window), and
/// the start is the style sheet's `--at`.
fn rank_fade(rank: u32, from_right: bool) -> (f64, f64) {
    let (from, to) = if rank < 10 {
        (64.0, 103.0)
    } else {
        (15.0, 125.0)
    };
    let at = match rank {
        1 => 32.2,
        ..10 => 9.25,
        _ => -2.9,
    };
    if from_right {
        (at - from, at - to)
    } else {
        (from - at, to - at)
    }
}

/// Whether the page runs from the right. The words' language decides it, so it is read again with them.
fn from_right(shared: Shared) -> bool {
    shared.lang.track();
    host::window()
        .document()
        .and_then(|page| page.document_element())
        .and_then(|root| root.get_attribute("dir"))
        .is_some_and(|dir| dir == "rtl")
}

#[component]
pub(super) fn Card(
    tile: Tile,
    #[prop(default = None)] rank: Option<u32>,
    /// The name stands in the foot of the picture: a grid of titles looked for by name.
    #[prop(default = false)]
    named: bool,
    /// Load above-the-fold posters eagerly so the first row paints before off-screen rows.
    #[prop(default = false)]
    eager: bool,
    #[prop(optional)] ahead: bool,
    /// Takes it out of its row, on a title that is being watched.
    #[prop(default = None)]
    remove: Option<Callback<()>>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let tile_images = StoredValue::new(tile.images.clone());
    let selection = StoredValue::new(tile.card.as_deref().cloned());
    let target = Memo::new(move |_| {
        let (vw, dpr) = display_metrics();
        let css_wide = if named {
            grid_tile_css_wide(vw)
        } else {
            row_tile_css_wide(vw)
        };
        picture_px(css_wide, dpr)
    });
    let chosen = Memo::new(move |_| {
        selection.with_value(Option::is_some) && (rank.is_none() || display_metrics().0 < 960.0)
    });
    let badge_top = Memo::new(move |_| {
        chosen.get()
            && selection.with_value(|card| {
                card.as_ref().is_some_and(|card| {
                    let logo_below_centre = card.top + card.high / 2 >= 500;
                    logo_below_centre == (display_metrics().0 >= 960.0)
                })
            })
    });
    let picture = Memo::new(move |_| {
        tile_images.with_value(|images| image_for_width(images, &CARD_ROLES, target.get()))
    });
    // Where the name stands under every picture, nothing is written over it.
    let bare = Memo::new(move |_| {
        !named
            && picture.with(|picture| {
                picture
                    .as_ref()
                    .is_some_and(|(_, role)| !says_its_name(*role))
            })
    });
    let told = tile.name.clone();
    let failed_url = RwSignal::new(None::<String>);
    let address = title_address(tile.title);
    let percent = tile.percent.filter(|&percent| percent > 0);
    let name = tile.name.clone();
    let caption = named.then(|| tile.name.clone());
    // In a wide window a place in a Top 10 row is a poster with its numeral beside it.
    let poster = Memo::new(move |_| {
        rank?;
        let (vw, dpr) = display_metrics();
        let target = picture_px(row_tile_css_wide(vw) * 0.5, dpr);
        tile_images.with_value(|images| {
            image_for_width(images, &[ImageRole::Poster, ImageRole::Art], target)
                .map(|(url, _)| url)
        })
    });
    let new = tile.badges.iter().any(|badge| badge.kind == BadgeKind::New);
    let says = tile_says(shared, &tile, rank);
    let peek = expect_context::<Peek>();
    let me = peek.numbered();
    let loading = if eager { "eager" } else { "lazy" };
    view! {
        <div class="tile" class:ranked=rank.is_some()>
            <button
                class="card"
                on:click=move |_| host::go(&address)
                on:pointermove=move |event| peek.over(&event, me, &tile, rank.is_some(), remove)
                on:pointerleave=move |_| peek.off(me)
                aria-label=says
            >
                {move || {
                    if chosen.get() && let Some(card) = selection.get_value() {
                        return view! {
                            <ChosenCard card=card name=name.clone() pixels=target.get()
                                loading=if ahead { "eager" } else { loading }
                                priority=if eager { "high" } else if ahead { "low" } else { "auto" }/>
                        }.into_any();
                    }
                    match picture.get().filter(|(url, _)| failed_url.get().as_deref() != Some(url.as_str())) {
                    Some((url, role)) => {
                        let fail_for = url.clone();
                        let poster_url = poster.get();
                        view! {
                            <picture>
                            {poster_url.map(|poster| view! {
                                <source media="(min-width: 960px)" srcset=poster/>
                            })}
                            <img
                                class="card-img"
                                class:card-img-poster=rank.is_none() && role == ImageRole::Poster
                                src=url
                                alt=""
                                loading=loading
                                decoding="async"
                                on:error=move |_| failed_url.set(Some(fail_for.clone()))
                            />
                            </picture>
                        }.into_any()
                    }
                    None => view! { <span class="card-name">{name.clone()}</span> }.into_any(),
                    }
                }}
                {move || {
                    let failed = picture.with(|p| {
                        p.as_ref().is_some_and(|(url, _)| failed_url.get().as_ref() == Some(url))
                    });
                    (bare.get() && !chosen.get() && !failed).then(|| view! {
                        <span class="card-told" aria-hidden="true"><span>{told.clone()}</span></span>
                    })
                }}
                {move || if chosen.get() {
                    None
                } else {
                    caption.clone().map(|name| view! {
                        <span class="card-foot" aria-hidden="true"><span>{name}</span></span>
                    })
                }}
            </button>
            // How far through it is stands under the picture, where no round corner cuts it.
            {percent.map(|percent| view! {
                <span class="progress" aria-hidden="true">
                    <span style=format!("width:{percent}%")></span>
                </span>
            })}
            // Decorative overlays sit beside `<button>` rather than inside it: the rank numeral
            // and the "New" badge are already visual decorations (and rank is already in `says`),
            // and WCAG 2.5.3 / Axe visible-text extraction includes `aria-hidden` descendants.
            {rank.map(|rank| view! {
                <span class="rank" aria-hidden="true">{rank}</span>
                <svg
                    class="rank-place"
                    aria-hidden="true"
                    viewBox="0 0 100 142.926"
                    style=format!("opacity:{}", rank_ink(rank))
                >
                    {move || {
                        let (from, to) = rank_fade(rank, from_right(shared));
                        view! {
                            <linearGradient
                                id=format!("rank-{rank}") gradientUnits="userSpaceOnUse" x1=from.to_string() x2=to.to_string() y1="0" y2="0"
                                // Written whole: the macro puts a group round each stop, and a gradient reads none inside one.
                                inner_html="<stop offset='0'/><stop offset='1' stop-opacity='0'/>"
                            ></linearGradient>
                        }
                    }}
                    <text class:first={rank == 1} class:two={rank > 9} stroke=format!("url(#rank-{rank})")>{rank}</text>
                </svg>
            })}
            {new.then(|| view! {
                <span class="badge" class:badge-moved=badge_top aria-hidden="true">{label_text(shared, "badge.new")}</span>
            })}
        </div>
    }
}

/// A Continue Watching tile: the art with its progress, and the two controls the phone draws under
/// it. `browse/Rows.kt:306-410`.
#[component]
fn ContinueCard(
    tile: Tile,
    eager: bool,
    ahead: bool,
    #[prop(default = None)] on_hide: Option<Callback<()>>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let menu = RwSignal::new(false);
    let gone = RwSignal::new(false);
    let trigger = NodeRef::<leptos::html::Button>::new();
    let list = NodeRef::<leptos::html::Div>::new();
    let keyed = tile.title;
    let details = title_address(keyed);
    let remove = move || {
        let _ = menu.try_set(false);
        let _ = gone.try_set(true);
        if let Some(on_hide) = on_hide {
            on_hide.run(());
        }
        host::act(Action::Command {
            command: Command::Hide { title: keyed },
        });
    };
    // Match AccountMenu and GenreMenu: outside press closes, open moves keyboard in, arrows walk
    // the menu, Tab closes, and Escape closes back to the trigger.
    on_window(leptos::ev::pointerdown, move |event| {
        if !menu.get_untracked() {
            return;
        }
        let pressed = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let on_trigger = trigger
            .get_untracked()
            .is_some_and(|btn| btn.contains(pressed.as_ref()));
        let in_list = list
            .get_untracked()
            .is_some_and(|el| el.contains(pressed.as_ref()));
        if !on_trigger && !in_list {
            menu.set(false);
        }
    });
    Effect::new(move |_| {
        if let Some(list) = list.get() {
            focus::walk(&list, focus::Walk::First);
        }
    });
    let keys = move |event: leptos::ev::KeyboardEvent| {
        let Some(list) = list.get_untracked() else {
            let on_trigger = trigger.get_untracked().is_some_and(|btn| {
                event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
                    .is_some_and(|node| btn.is_same_node(Some(&node)))
            });
            if on_trigger && matches!(event.key().as_str(), "ArrowDown" | "ArrowUp") {
                event.prevent_default();
                menu.set(true);
            }
            return;
        };
        let walk = match event.key().as_str() {
            "ArrowDown" => focus::Walk::Next,
            "ArrowUp" => focus::Walk::Back,
            "Home" => focus::Walk::First,
            "End" => focus::Walk::Last,
            "Escape" => {
                event.prevent_default();
                event.stop_propagation();
                menu.set(false);
                if let Some(trigger) = trigger.get_untracked() {
                    let _ = trigger.focus();
                }
                return;
            }
            "Tab" => {
                menu.set(false);
                return;
            }
            _ => return,
        };
        event.prevent_default();
        focus::walk(&list, walk);
    };
    view! {
        {move || (!gone.get()).then(|| { let tile = tile.clone(); let details = details.clone(); view! {
            <div class="going" on:keydown=keys>
                <Card tile=tile eager=eager ahead=ahead remove=Some(Callback::new(move |()| remove()))/>
                <div class="going-row">
                    <button
                        class="plain"
                        type="button"
                        aria-label=txt(shared, "common.more_info")
                        on:click=move |_| host::go(&details)
                    >
                        {txt(shared, "common.more_info")}
                    </button>
                    <button
                        class="plain"
                        type="button"
                        node_ref=trigger
                        aria-label=txt(shared, "say.more_options")
                        aria-haspopup="menu"
                        aria-expanded=move || if menu.get() { "true" } else { "false" }
                        on:click=move |_| menu.update(|open| *open = !*open)
                    >
                        "⋯"
                    </button>
                </div>
                {move || menu.get().then(|| view! {
                    <div
                        class="going-menu"
                        role="menu"
                        node_ref=list
                        aria-label=txt(shared, "say.more_options")
                    >
                        <button class="plain" type="button" role="menuitem" on:click=move |_| remove()>
                            {label_text(shared, "row.continue.remove")}
                        </button>
                    </div>
                })}
            </div>
        }})}
    }
}

#[component]
fn Hero(section: Section) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let Some(tile) = section.tiles.first().cloned() else {
        return ().into_any();
    };
    let picture = image_with_role(
        &tile.images,
        &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster],
    );
    let img_failed = RwSignal::new(false);
    let cors_anon = RwSignal::new(true);
    let glow_style = RwSignal::new(
        picture
            .as_ref()
            .and_then(|(url, _)| glow::cached(url))
            .unwrap_or_default(),
    );
    let key = tile.title;
    // A tile carries neither age mark nor synopsis, so the billboard reads the title once for both.
    let facts = RwSignal::new(None);
    Effect::new(move |_| title::read_detail(key, facts));
    let age = move || facts.with(|facts| facts.as_ref().and_then(|detail| detail.age.clone()));
    // The title's own lettering where the catalogue has it, and its name in the brand's type where
    // it does not or the picture does not come.
    let lettering = image_with_role(&tile.images, &[ImageRole::Logo]).map(|(url, _)| url);
    let lettering_failed = RwSignal::new(false);
    let name = tile.name.clone();
    let known = tile.clone();
    let said = move || facts.with(|facts| title::hero_facts(shared, &known, facts.as_ref()));
    let about = move || facts.with(|facts| facts.as_ref().and_then(title::synopsis));
    let details = title_address(key);
    let play_hero = move |_| {
        if key.kind() == contract::TitleKind::Tv {
            title::play_first(key, 1);
        } else {
            host::go(&watch_address(key, None));
        }
    };
    view! {
        <Glow style=glow_style/>
        <section class="hero">
            {move || {
                let anon = cors_anon.get();
                picture.clone().filter(|_| !img_failed.get()).map(|(url, role)| view! {
                    <img
                        class="hero-img"
                        class:hero-img-poster=role == ImageRole::Poster
                        src=url
                        alt=""
                        crossorigin=anon.then_some("anonymous")
                        fetchpriority="high"
                        decoding="async"
                        on:load=move |event| {
                            if glow_style.try_with_untracked(String::is_empty).unwrap_or(false)
                                && let Some(img) = event.target().and_then(|t| t.dyn_into::<web_sys::HtmlImageElement>().ok())
                                && let Some(found) = glow::from_image(&img)
                            {
                                let _ = glow_style.try_set(found);
                            }
                        }
                        on:error=move |_| {
                            // If a host refuses anonymous CORS, retry once without crossorigin so
                            // the backdrop still renders while avoiding a duplicate fetch on CORS hosts.
                            if cors_anon.get_untracked() {
                                cors_anon.set(false);
                            } else {
                                img_failed.set(true);
                            }
                        }
                    />
                })
            }}
            <div class="hero-text">
                <h1>
                    {move || match lettering.clone().filter(|_| !lettering_failed.get()) {
                        Some(url) => view! {
                            <img
                                class="hero-logo"
                                src=url
                                alt=name.clone()
                                on:error=move |_| lettering_failed.set(true)
                            />
                        }.into_any(),
                        None => name.clone().into_any(),
                    }}
                </h1>
                <p class="tags">
                    {move || said().into_iter().map(|fact| view! { <span>{fact}</span> }).collect_view()}
                    {move || age().map(|mark| view! { <AgeTicket mark=mark/> })}
                </p>
                {move || about().map(|words| view! { <p class="hero-about"><bdi>{words}</bdi></p> })}
                <div class="row-of-buttons">
                    <button class="solid" on:click=play_hero>
                        {icons::icon(icons::PLAY)}
                        <span>{txt(shared, "common.play")}</span>
                    </button>
                    <button class="glass" on:click=move |_| host::go(&details)>
                        {txt(shared, "common.more_info")}
                    </button>
                </div>
            </div>
        </section>
    }
    .into_any()
}

/// The whole of one row, as a page of its own. `browse/Rows.kt:487-583`.
///
/// Opened from the row's name when the row holds more than it shows, and it reads the rest of the
/// row through the same cursor the row itself uses, so it reaches the whole row and not only the
/// part the page arrived with.
#[component]
fn WholeRow(section: Section, depth: Depth, close: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let sheet = NodeRef::<leptos::html::Div>::new();
    focus::trap_modal(sheet);
    let name = section.title.clone().unwrap_or_default();
    let watched = section.clone();
    let tile_gen = StoredValue::new(0_u64);
    let tiles = Memo::new(move |prev: Option<&Vec<Keyed<contract::TitleKey, Tile>>>| {
        let next = depth
            .tiles(&watched)
            .into_iter()
            .map(|tile| (tile.title, tile))
            .collect();
        let mut rev = tile_gen.get_value();
        let out = reconcile_generations(prev.map_or(&[], Vec::as_slice), &mut rev, next);
        tile_gen.set_value(rev);
        out
    });
    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            close.run(());
        }
    });
    view! {
        <div
            class="sheet whole-row"
            node_ref=sheet
            role="dialog"
            aria-modal="true"
            aria-label=name.clone()
        >
            <header class="sheet-top">
                <button
                    class="sheet-back"
                    aria-label=txt(shared, "common.back")
                    on:click=move |_| close.run(())
                >
                    {icons::turning(icons::BACK)}
                </button>
                <h1>{name.clone()}</h1>
            </header>
            <div class="grid">
                <For
                    each=move || tiles.get()
                    key=|entry| (entry.id, entry.rev)
                    let:entry
                >
                    <Card tile=entry.value/>
                </For>
            </div>
            <button class="whole-row-more plain" on:click=move |_| depth.reach(&section)>
                {txt(shared, "common.next")}
            </button>
        </div>
    }
}

/// How far one press of a row's control moves it: a whole page of tiles.
///
/// The web reference (`WEB_REFERENCE` below) measures the distance at two widths and states the same
/// derivation for both - 1808 px at 1920, which is "one full page of 7 tiles", and 350 at 390,
/// "the content width 342 plus one gutter, and also exactly 2 x the 175 pitch". The second form is
/// the one written here, because this surface already knows both of its numbers: the count across
/// is `empty::tiles_across`, which the style sheet draws the row with, and the pitch is the row's
/// own length over the tiles in it. The first form would need the page margin, which this crate
/// deliberately does not carry at run time (`sizes.rs`).
///
/// The two forms are the same number only because a row's tiles fill its content box exactly,
/// which is the one rule that produces a row; the test below holds this to both of the
/// reference's readings.
fn page_step(across: usize, pitch: f64) -> f64 {
    across as f64 * pitch
}

const ROW_PAGE_MS: f64 = 750.0;

/// Invert the time coordinate of cubic-bezier(0.4, 0, 0.2, 1).
fn paging_progress(time: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 {
        let t = (lo + hi) / 2.0;
        let rest = 1.0 - t;
        let x = (1.2 * rest * rest + 0.6 * rest * t + t * t) * t;
        if x < time {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) / 2.0;
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy)]
struct RowMove {
    from: f64,
    to: f64,
    start: f64,
}

fn page_frame(
    strip: web_sys::Element,
    clock: web_sys::Performance,
    paging: RwSignal<Option<RowMove>>,
    motion: RowMove,
) {
    request_animation_frame(move || {
        if !strip.is_connected()
            || !paging
                .try_get_untracked()
                .flatten()
                .is_some_and(|active| active.start == motion.start)
        {
            return;
        }
        let time = (clock.now() - motion.start) / ROW_PAGE_MS;
        if time >= 1.0 {
            strip.scroll_to_with_x_and_y(motion.to, 0.0);
            paging.set(None);
            let _ = strip.remove_attribute("data-paging");
        } else {
            let offset = motion.from + (motion.to - motion.from) * paging_progress(time);
            strip.scroll_to_with_x_and_y(offset, 0.0);
            page_frame(strip, clock, paging, motion);
        }
    });
}

/// Which of a row's two controls stand, from where the row is scrolled to: (the one that goes
/// back, the one that goes on).
///
/// The reference states the first half - "the left arrow has zero width on page 1" - and measures
/// no row that runs out, because the rows it measured never do. This surface's do, so the control
/// that goes on stands only while there is somewhere to go: an arrow that moves nothing is a
/// control that lies about the row.
fn controls(scrolled: f64, seen: f64, whole: f64) -> (bool, bool) {
    // A pixel of slack at the far end: a scroller's own arithmetic lands fractionally short of
    // its length, and an arrow left standing on a row with nothing behind it is the defect above.
    (scrolled > 0.0, scrolled + seen < whole - 1.0)
}

/// Arrow visibility for an un-scrolled row (`scroll_left == 0`), computed from tile count and the
/// breakpoint step so mounting or resizing rows performs no DOM layout read and leaves off-screen
/// `content-visibility: auto` rows skipped.
fn initial_controls(tile_count: usize, viewport_w: f64) -> (bool, bool) {
    (false, tile_count > super::empty::tiles_across(viewport_w))
}

#[component]
fn Row(
    section: Section,
    depth: Depth,
    open_whole: Callback<Section>,
    #[prop(default = 0)] row_index: usize,
    #[prop(default = None)] reveal: Option<RwSignal<usize>>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let ranked = section.kind == SectionKind::Ranked;
    let going = section.kind == SectionKind::Continue;
    let more = section.cursor.is_some();
    let name = section.title.clone().unwrap_or_default();
    let read = section.clone();
    let read_stand = section.clone();
    let opened = section.clone();
    let scrolled = section.clone();
    let strip = NodeRef::<leptos::html::Div>::new();
    let paging = RwSignal::new(None::<RowMove>);
    let revealed = Memo::new(move |_| reveal.is_none_or(|r| row_index < r.get()));
    let row_sig = depth.row_signal(&section.id);
    let hidden_count = RwSignal::new(0_usize);
    let stop_paging = move || {
        if paging.get_untracked().is_some()
            && let Some(strip) = strip.get()
        {
            paging.set(None);
            let _ = strip.remove_attribute("data-paging");
        }
    };
    let stand = RwSignal::new(initial_controls(
        section.tiles.len(),
        host::viewport_width(),
    ));
    let measure_pending = StoredValue::new(false);
    let scroll_pending = StoredValue::new(false);
    let schedule_measure = move || {
        if measure_pending.get_value() {
            return;
        }
        measure_pending.set_value(true);
        schedule_layout_read(move || {
            let _ = measure_pending.try_set_value(false);
            let strip = strip.get_untracked()?;
            if !strip.is_connected() {
                return None;
            }
            let next = controls(
                f64::from(strip.scroll_left()).abs(),
                f64::from(strip.client_width()),
                f64::from(strip.scroll_width()),
            );
            Some(Box::new(move || {
                if stand.try_get_untracked().is_some_and(|was| was != next) {
                    let _ = stand.try_set(next);
                }
            }))
        });
    };
    Effect::new(move |_| {
        if !revealed.get() {
            return;
        }
        let (vw, _) = display_metrics();
        row_sig.track();
        let hidden = hidden_count.get();
        stop_paging();
        if !stand.get_untracked().0 {
            let count = depth.held(&read_stand).saturating_sub(hidden);
            let next = initial_controls(count, vw);
            if stand.get_untracked() != next {
                stand.set(next);
            }
        } else {
            // Only rows already scrolled horizontally need a DOM measure after resize or append.
            schedule_measure();
        }
    });
    let page = move |back: bool| {
        let Some(strip) = strip.get() else {
            return;
        };
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(first) = strip.first_element_child() else {
            return;
        };
        let Some(tail) = strip.last_element_child().filter(|tail| tail != &first) else {
            return;
        };
        let last = f64::from((strip.scroll_width() - strip.client_width()).max(0));
        let pitch = if let (Some(first), Some(tail)) = (
            first.dyn_ref::<web_sys::HtmlElement>(),
            tail.dyn_ref::<web_sys::HtmlElement>(),
        ) {
            f64::from((tail.offset_left() - first.offset_left()).abs())
                / f64::from(strip.child_element_count() - 1)
        } else {
            return;
        };
        let across = super::empty::tiles_across(f64::from(strip.client_width()));
        let step = page_step(across, pitch);
        let dir = if strip.matches("[dir=rtl] *").unwrap_or(false) {
            -1.0
        } else {
            1.0
        };
        let from = f64::from(strip.scroll_left());
        let target = paging.get_untracked().map_or(from, |motion| motion.to);
        let to = ((target * dir) + if back { -step } else { step }).clamp(0.0, last) * dir;
        let still = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|query| query.matches());
        if let Some(clock) = window.performance().filter(|_| !still) {
            let motion = RowMove {
                from,
                to,
                start: clock.now(),
            };
            paging.set(Some(motion));
            let _ = strip.set_attribute("data-paging", "");
            page_frame(strip.into(), clock, paging, motion);
        } else {
            stop_paging();
            strip.scroll_to_with_x_and_y(to, 0.0);
        }
    };
    let heading = move || {
        let name = name.clone();
        if !more {
            return view! { <h2>{name}</h2> }.into_any();
        }
        let says = filled(shared, "say.see_all", "row", &name).unwrap_or_else(|| name.clone());
        let opened = opened.clone();
        view! {
            <h2>
                <button class="see-all" aria-label=says on:click=move |_| open_whole.run(opened.clone())>
                    {name.clone()}
                    // The chevron says the name is a control. It is a mark and not words, so it is
                    // a decoration and the words above carry where it goes
                    // (`browse/Rows.kt:146-148`).
                    <span aria-hidden="true">"›"</span>
                </button>
            </h2>
        }
        .into_any()
    };
    let reveal_ahead = move || {
        if let Some(reveal) = reveal {
            let need = row_index + 2;
            if need > reveal.get_untracked() {
                reveal.set(need);
            }
        }
    };
    view! {
        <section
            class="row"
            on:focusin=move |_| reveal_ahead()
            on:focusout=move |_| reveal_ahead()
        >
            {heading}
            {move || if !revealed.get() {
                view! { <div class="strip-page"><div class="strip strip-placeholder"></div></div> }.into_any()
            } else {
                let read = read.clone();
                let scrolled = scrolled.clone();
                let tile_gen = StoredValue::new(0_u64);
                let row_tiles = Memo::new(move |prev: Option<&Vec<RowTileEntry>>| {
                        let next = depth
                            .tiles(&read)
                            .into_iter()
                            .enumerate()
                            .map(|(place, tile)| {
                                let eager = row_index == 0 && place < 6;
                                let ahead = row_index > 0 && place < 6;
                                let rank = tile_rank(ranked, place, &tile);
                                (tile.title, (rank, eager, ahead, tile))
                            })
                            .collect();
                        let mut rev = tile_gen.get_value();
                        let out =
                            reconcile_generations(prev.map_or(&[], Vec::as_slice), &mut rev, next);
                        tile_gen.set_value(rev);
                        out
                    },
                );
                view! {
                    <div class="strip-page">
                    <div
                        class="strip"
                        node_ref=strip
                        on:wheel=move |_| stop_paging()
                        on:pointerdown=move |_| stop_paging()
                        on:focusin=move |_| stop_paging()
                        on:scroll=move |_| {
                            if scroll_pending.get_value() {
                                return;
                            }
                            scroll_pending.set_value(true);
                            let scrolled = scrolled.clone();
                            schedule_layout_read(move || {
                                let _ = scroll_pending.try_set_value(false);
                                let strip = strip.get_untracked()?;
                                if !strip.is_connected() {
                                    return None;
                                }
                                // In tiles, which is the unit the phone states this trigger in:
                                // the row's whole length over how many tiles are in it is one
                                // tile's pitch, and the tiles left to travel are read against
                                // `tiles_ahead` of what is on screen.
                                let held = depth.held(&scrolled) as f64;
                                let whole = f64::from(strip.scroll_width());
                                if held <= 0.0 || whole <= 0.0 {
                                    return None;
                                }
                                let pitch = whole / held;
                                let seen = f64::from(strip.client_width());
                                let at = f64::from(strip.scroll_left()).abs();
                                let next = controls(at, seen, whole);
                                let left = (whole - at - seen) / pitch;
                                let need_more = left <= tiles_ahead(seen / pitch) as f64;
                                Some(Box::new(move || {
                                    if stand.try_get_untracked().is_some_and(|was| was != next) {
                                        let _ = stand.try_set(next);
                                    }
                                    if need_more {
                                        depth.reach(&scrolled);
                                    }
                                }))
                            });
                        }
                    >
                        <For
                            each=move || row_tiles.get()
                            key=|entry| (entry.id, entry.rev)
                            let:entry
                        >
                            {
                                let (rank, eager, ahead, tile) = entry.value;
                                if going {
                                    let on_hide = Callback::new(move |()| {
                                        let _ = hidden_count.try_update(|n| *n += 1);
                                    });
                                    view! { <ContinueCard tile=tile eager=eager ahead=ahead on_hide=Some(on_hide)/> }.into_any()
                                } else {
                                    view! { <Card tile=tile rank=rank eager=eager ahead=ahead/> }.into_any()
                                }
                            }
                        </For>
                    </div>
                    // The two controls stand over the page margin, outside the scroller, so they do not
                    // travel with the tiles. The mark inside each is a decoration: the words that say
                    // where it goes are its own label.
                    {move || stand.get().0.then(|| view! {
                        <button
                            class="strip-step strip-back"
                            aria-label=txt(shared, "common.back")
                            on:click=move |_| page(true)
                        >
                            <span aria-hidden="true">"‹"</span>
                        </button>
                    })}
                    {move || stand.get().1.then(|| view! {
                        <button
                            class="strip-step strip-on"
                            aria-label=txt(shared, "common.next")
                            on:click=move |_| page(false)
                        >
                            <span aria-hidden="true">"›"</span>
                        </button>
                    })}
                    </div>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn Grid(section: Section, depth: Depth) -> impl IntoView {
    let read = section.clone();
    let tile_gen = StoredValue::new(0_u64);
    let tiles = Memo::new(move |prev: Option<&Vec<Keyed<contract::TitleKey, Tile>>>| {
        let next = depth
            .tiles(&read)
            .into_iter()
            .map(|tile| (tile.title, tile))
            .collect();
        let mut rev = tile_gen.get_value();
        let out = reconcile_generations(prev.map_or(&[], Vec::as_slice), &mut rev, next);
        tile_gen.set_value(rev);
        out
    });
    view! {
        <section class="row">
            {section.title.clone().map(|title| view! { <h2>{title}</h2> })}
            <div class="grid">
                <For
                    each=move || tiles.get()
                    key=|entry| (entry.id, entry.rev)
                    let:entry
                >
                    <Card tile=entry.value/>
                </For>
            </div>
        </section>
    }
}

/// True for a section this page draws. A row with no titles is nothing at all, so it is left out
/// rather than drawn as an empty strip (`browse/Rows.kt:122` returns from the row for the same
/// reason, and `browse/Home.kt:71` filters them before that); a notice is words and carries no
/// tiles by design.
fn drawable(section: &Section) -> bool {
    match section.kind.drawn_as() {
        SectionKind::Notice => section.notice.is_some(),
        SectionKind::Hero => !section.tiles.is_empty(),
        kind => ROW_KINDS.contains(&kind) && !section.tiles.is_empty(),
    }
}

fn draw_notice_card(notice: &contract::error::Notice) -> bool {
    notice
        .action_address
        .as_deref()
        .is_some_and(|addr| !addr.is_empty())
}

fn games_screen_open(route: Option<&contract::core_msg::RouteTarget>) -> bool {
    route.is_some_and(|route| route.screen == Some(ScreenName::Games))
}

fn draw(
    section: Section,
    depth: Depth,
    open_whole: Callback<Section>,
    row_index: usize,
    reveal: Option<RwSignal<usize>>,
) -> AnyView {
    match section.kind.drawn_as() {
        SectionKind::Hero => view! { <Hero section=section/> }.into_any(),
        SectionKind::Grid => view! { <Grid section=section depth=depth/> }.into_any(),
        SectionKind::Notice => section
            .notice
            .map(|notice| {
                if draw_notice_card(&notice) {
                    let shared = expect_context::<Shared>();
                    let addr = notice.action_address.unwrap_or_default();
                    let label = notice.action_label.filter(|s| !s.is_empty());
                    view! {
                        <section class="page-notice-card">
                            <h2>{notice.text}</h2>
                            <button
                                class="page-notice-action"
                                type="button"
                                on:click=move |_| host::go(&addr)
                            >
                                {move || label.clone().unwrap_or_else(|| label_text(shared, "common.play"))}
                            </button>
                        </section>
                    }
                    .into_any()
                } else {
                    view! { <p class="page-notice">{notice.text}</p> }.into_any()
                }
            })
            .into_any(),
        _ => view! { <Row section=section depth=depth open_whole=open_whole row_index=row_index reveal=reveal/> }.into_any(),
    }
}

/// How far down a page has been read: the rows the answer carried, plus every part read since.
///
/// The port of `browse/Paging.kt:71-102`. Held here and not written back into `shared.screen`,
/// which is what this surface used to do, and which was a defect with two halves: the answer and
/// the page became the same value, so nothing could tell a page grown by scrolling from a page
/// rebuilt by the server - and every write of a new row reset every row's own tile depth, because
/// the depths are keyed on the answer.
#[derive(Clone, Copy)]
struct Page {
    parts: RwSignal<Vec<Section>>,
    reading: RwSignal<Reading>,
}

impl Page {
    fn new() -> Self {
        Self {
            parts: RwSignal::new(Vec::new()),
            reading: RwSignal::new(Reading::default()),
        }
    }

    /// The rows of this page as the viewer can reach them.
    fn sections(self, screen: &Screen) -> Vec<Section> {
        self.parts
            .with(|parts| joined(&screen.sections, parts, |section| section.id.clone()))
    }

    /// Start this page again on the answer it arrived with.
    fn start(self, cursor: Option<Cursor>) {
        self.parts.set(Vec::new());
        self.reading.set(Reading {
            cursor,
            asking: false,
        });
    }

    /// True when another page of rows can be requested on scroll.
    fn can_load_more(self) -> bool {
        self.reading
            .try_with_untracked(|reading| !reading.asking && reading.cursor.is_some())
            .unwrap_or(false)
    }

    /// Read the next part of this page, unless one is already on its way or there is none.
    fn more(self) {
        let next = self.reading.with_untracked(|reading| {
            if reading.asking {
                None
            } else {
                reading.cursor.clone()
            }
        });
        let Some(next) = next else { return };
        self.reading.set(Reading {
            cursor: Some(next.clone()),
            asking: true,
        });
        let path = format!("/v1/more/{}", next.0);
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            let more = (200..300)
                .contains(&status)
                .then(|| host::read::<More>(&text))
                .flatten();
            if let Some(more) = &more
                && !more.sections.is_empty()
            {
                let _ = self
                    .parts
                    .try_update(|parts| parts.extend(more.sections.clone()));
            }
            // A part that does not arrive stops this page: asking the same cursor again on the next
            // frame would be a loop against a server that has already said no (`Paging.kt:93-95`).
            let _ = self.reading.try_set(Reading {
                cursor: more.and_then(|more| more.cursor),
                asking: false,
            });
        });
    }
}

/// Which answer this page's read parts belong to: the page it is, the cursor that answer carried
/// and how many rows it carried. A page built again gets a new stamp and starts its reading again.
///
/// Both halves of the reading are keyed on it - the page's own parts and each row's depth - because
/// they have to be thrown away together. Keyed apart, a refreshed page kept every row's old cursor
/// while the rows themselves went back to the titles the answer carries, so a row either stopped
/// growing or asked again for tiles it was already showing (`Paging.kt:59-66`).
fn page_stamp(shared: Shared) -> String {
    let here = shared.route.with(|route| {
        route.as_ref().map_or_else(String::new, |route| {
            format!(
                "{:?}|{}",
                route.target,
                route.genre.clone().unwrap_or_default()
            )
        })
    });
    shared
        .screen
        .with(|screen| stamp_of(&here, screen.as_ref()))
}

/// The stamp itself, apart from where its two halves are read, so it can be held to what it is for.
fn stamp_of(here: &str, screen: Option<&Screen>) -> String {
    match screen {
        Some(screen) => format!(
            "{here}|{:?}|{}|{}",
            screen.name,
            screen
                .cursor
                .as_ref()
                .map_or("", |cursor| cursor.0.as_str()),
            screen.sections.len()
        ),
        None => here.to_owned(),
    }
}

/// What a search with no matches shows: six lines of plain text, measured on the
/// reference's web page 2026-11-11 - no illustration, no icon, no heading, no button. The words are the server's, so
/// nothing is drawn until the strings carry `search.empty`, and `strings/en.json` does not: it has
/// only `search.recommended`. So gap 13 of `00-gaps.md` is **not** closed by this - what a viewer
/// gets today is still a blank result area, and the shape is here waiting for the words. The words
/// belong to whoever owns `strings/`; the linter accepts the `{query}` placeholder already
/// (`PLACEHOLDER_RE` in `platform/tools/check_strings.py` is `\{[a-z_]+\}`).
#[component]
fn NothingFound(asked: RwSignal<String>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    move || {
        if let Some(text) = maybe_text(shared, NOTHING_FOUND) {
            let (paragraphs, items) = lines_of(&text, &asked.get());
            return view! {
                <div class="empty" role="status">
                    {paragraphs.into_iter().map(|line| view! { <p>{line}</p> }).collect_view()}
                    {(!items.is_empty()).then(|| view! {
                        <ul>{items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}</ul>
                    })}
                </div>
            }
            .into_any();
        }
        view! {
            <div class="empty" role="status">
                <p>{label_text(shared, "error.not_found")}</p>
            </div>
        }
        .into_any()
    }
}

/// What stands over a page of films, of series or of one genre: its name, and whether the menu of
/// genres is beside it. No other page has one.
fn head_of(
    screen: Option<ScreenName>,
    genre: Option<&str>,
    nav: &[NavItem],
) -> Option<(String, Option<ScreenName>)> {
    let screen = screen?;
    let name = NavItem::over(nav, screen, genre)?.label.clone();
    let menu = nav
        .iter()
        .any(|item| item.is_genre_of(screen))
        .then_some(screen);
    Some((name, menu))
}

/// The name of the page and its genres, as the reference has them over Films and Series.
#[component]
fn PageHead() -> impl IntoView {
    let shared = expect_context::<Shared>();
    // A title opened over the page has an address of its own, so the page keeps the last it had.
    let at = Memo::new(move |last: Option<&(Option<ScreenName>, Option<String>)>| {
        shared.route.with(|route| match route {
            Some(route) if route.target == Target::Title => last.cloned().unwrap_or_default(),
            Some(route) => (route.screen, route.genre.clone()),
            None => (None, None),
        })
    });
    let head = Memo::new(move |_| {
        let (screen, genre) = at.get();
        shared
            .nav
            .with(|nav| head_of(screen, genre.as_deref(), nav))
    });
    move || {
        head.get().map(|(name, menu)| {
            view! {
                <div class="page-head">
                    <h2>{name}</h2>
                    {menu.map(|page| view! { <GenreMenu page=page/> })}
                </div>
            }
        })
    }
}

/// The genres of a page. A menu as [`AccountMenu`] is one, with the same keys.
#[component]
fn GenreMenu(page: ScreenName) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let open = RwSignal::new(false);
    let whole = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let list = NodeRef::<leptos::html::Div>::new();
    on_window(leptos::ev::pointerdown, move |event| {
        if !open.get_untracked() {
            return;
        }
        let pressed = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let inside = whole
            .get_untracked()
            .is_some_and(|whole| whole.contains(pressed.as_ref()));
        if !inside {
            open.set(false);
        }
    });
    Effect::new(move |_| {
        if let Some(list) = list.get() {
            focus::walk(&list, focus::Walk::First);
        }
    });
    let keys = move |event: leptos::ev::KeyboardEvent| {
        let Some(list) = list.get_untracked() else {
            if matches!(event.key().as_str(), "ArrowDown" | "ArrowUp") {
                event.prevent_default();
                open.set(true);
            }
            return;
        };
        let walk = match event.key().as_str() {
            "ArrowDown" => focus::Walk::Next,
            "ArrowUp" => focus::Walk::Back,
            "Home" => focus::Walk::First,
            "End" => focus::Walk::Last,
            "Escape" => {
                open.set(false);
                if let Some(trigger) = trigger.get_untracked() {
                    let _ = trigger.focus();
                }
                return;
            }
            "Tab" => {
                open.set(false);
                return;
            }
            _ => return,
        };
        event.prevent_default();
        focus::walk(&list, walk);
    };
    view! {
        <div class="genres" node_ref=whole on:keydown=keys>
            <button
                class="genres-btn"
                type="button"
                node_ref=trigger
                aria-haspopup="menu"
                aria-expanded=move || if open.get() { "true" } else { "false" }
                on:click=move |_| open.update(|open| *open = !*open)
            >
                <span>{txt(shared, "title.genres")}</span>
                {icons::icon(icons::CARET)}
            </button>
            {move || open.get().then(|| view! {
                <div
                    class="genres-list"
                    role="menu"
                    node_ref=list
                    aria-label=txt(shared, "title.genres")
                >
                    {shared.nav.get().into_iter().filter(|item| item.is_genre_of(page)).map(|item| {
                        let address = address_of(&item);
                        view! {
                            <button
                                type="button"
                                role="menuitem"
                                on:click=move |_| {
                                    open.set(false);
                                    host::go(&address);
                                }
                            >
                                {item.label}
                            </button>
                        }
                    }).collect_view()}
                </div>
            })}
        </div>
    }
}

/// A page of the service.
#[component]
pub fn Browse() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let depth = Depth::new();
    let page = Page::new();
    let peek = Peek::new();
    let whole_row = RwSignal::new(None::<Section>);
    let open_whole = Callback::new(move |section: Section| whole_row.set(Some(section)));
    // Mount Hero + first 3 poster rows on first paint; once idle (and on scroll, resize, or
    // keyboard focus), raise to cover the viewport so no placeholder sits in view at rest.
    let reveal = RwSignal::new(INITIAL_ROWS);
    let idle_reveal = StoredValue::new_local(None::<Timeout>);
    provide_context(peek);
    // Opening a title directly by its own address (`/title/...`) has no browse screen loaded yet:
    // fetch Home (and nav if absent) so Home draws behind the pop-up and is chosen in the bar.
    let backdrop_asked = StoredValue::new(false);
    Effect::new(move |_| {
        let on_title = shared
            .route
            .with(|route| route.as_ref().is_some_and(|r| r.target == Target::Title));
        let signed_in = shared.session.with(|session| {
            session
                .as_ref()
                .is_some_and(|s| s.state == SessionState::SignedIn)
        });
        let missing_screen = shared.screen.with(Option::is_none);
        if on_title && signed_in && missing_screen && !shared.search.open.get() {
            if !backdrop_asked.get_value() {
                backdrop_asked.set_value(true);
                host::ask(
                    HttpMethod::Get,
                    "/v1/screens/home",
                    None,
                    move |status, bytes| {
                        if (200..300).contains(&status)
                            && let Some(screen) = host::read::<Screen>(&bytes)
                            && shared.screen.with_untracked(Option::is_none)
                        {
                            let _ = shared.screen.try_set(Some(screen));
                        }
                    },
                );
                if shared.nav.with_untracked(Vec::is_empty) {
                    host::ask(HttpMethod::Get, "/v1/nav", None, move |status, bytes| {
                        if (200..300).contains(&status)
                            && let Some(nav) = host::read::<contract::screen::Nav>(&bytes)
                            && shared.nav.with_untracked(Vec::is_empty)
                        {
                            let _ = shared.nav.try_set(nav.items);
                        }
                    });
                }
            }
        } else {
            backdrop_asked.set_value(false);
        }
    });
    // One page and one set of depths per answer, both started again on the same stamp.
    // Opening a title modal over the browse page leaves the underlying screen intact, so the
    // stamp stays pinned while `Target::Title` is active and nothing behind the modal resets.
    let stamp = Memo::new(move |prev: Option<&String>| {
        let on_title = shared
            .route
            .with(|route| route.as_ref().is_some_and(|r| r.target == Target::Title));
        let has_screen = shared.screen.with(Option::is_some);
        if on_title
            && let Some(prev) = prev
            && (!has_screen || prev.contains('|') && prev.split('|').count() > 2)
        {
            return prev.clone();
        }
        page_stamp(shared)
    });
    let scroll_pending = StoredValue::new(false);
    let want_more = StoredValue::new(false);
    let schedule_page_check = move |check_more: bool| {
        if check_more {
            want_more.set_value(true);
        }
        if scroll_pending.get_value() {
            return;
        }
        scroll_pending.set_value(true);
        schedule_layout_read(move || {
            let _ = scroll_pending.try_set_value(false);
            let check_more = want_more.try_get_value().unwrap_or(false);
            let _ = want_more.try_set_value(false);
            let window = web_sys::window()?;
            let y = window.scroll_y().unwrap_or(0.0);
            let vw = window
                .inner_width()
                .ok()
                .and_then(|w| w.as_f64())
                .unwrap_or(1440.0);
            let vh = window
                .inner_height()
                .ok()
                .and_then(|h| h.as_f64())
                .unwrap_or(900.0);
            let has_hero = shared.screen.try_with_untracked(|screen| {
                screen.as_ref().map(|screen| {
                    screen
                        .sections
                        .iter()
                        .any(|s| s.kind.drawn_as() == SectionKind::Hero && !s.tiles.is_empty())
                })
            })??;
            // Keep the rows immediately below the viewport in the DOM at low image priority.
            // Previously visited rows stay mounted, so reversing direction reuses those requests.
            let needed = rows_needed(y, vw, vh, has_hero) + if vw >= 960.0 { 3 } else { 1 };
            // Read document height in the read phase before `reveal` mutates the DOM, and skip it
            // altogether when no further page cursor exists.
            let load_more = if check_more && page.can_load_more() {
                let total = window
                    .document()
                    .and_then(|d| d.document_element())
                    .map_or(0.0, |e| f64::from(e.scroll_height()));
                near_end(y, vh, total)
            } else {
                false
            };
            Some(Box::new(move || {
                if needed > reveal.try_get_untracked().unwrap_or(usize::MAX) {
                    let _ = reveal.try_set(needed);
                }
                if load_more {
                    page.more();
                }
            }))
        });
    };
    Effect::new(move |_| {
        stamp.track();
        page.start(
            shared
                .screen
                .with_untracked(|screen| screen.as_ref().and_then(|screen| screen.cursor.clone())),
        );
        depth.start();
        whole_row.set(None);
        reveal.set(INITIAL_ROWS);
        idle_reveal.set_value(Timeout::set(50, move || schedule_page_check(false)));
    });
    on_window(leptos::ev::resize, move |_| schedule_page_check(false));
    on_window(leptos::ev::scroll, move |_| schedule_page_check(true));
    let searching = shared.search.open;
    let has_rows = Memo::new(move |_| {
        shared
            .screen
            .with(|screen| screen.as_ref().is_some_and(|screen| !nothing_found(screen)))
    });
    Effect::new(move |_| {
        if !searching.get() && has_rows.get() {
            crate::ports::player::preload_after_paint();
        }
    });
    let games = RwSignal::new(None::<Result<Screen, ()>>);
    let games_nonce = RwSignal::new(0_u64);
    let on_games = Memo::new(move |_| shared.route.with(|r| games_screen_open(r.as_ref())));
    Effect::new(move |_| {
        let active = on_games.get();
        let _profile = shared
            .session
            .with(|s| s.as_ref().and_then(|s| s.profile.clone()));
        let nonce = games_nonce.get();
        if !active {
            games.set(None);
            return;
        }
        games.set(None);
        host::ask(
            HttpMethod::Get,
            "/v1/screens/games",
            None,
            move |status, bytes| {
                let still_games = shared
                    .route
                    .with_untracked(|r| games_screen_open(r.as_ref()));
                if !still_games || games_nonce.try_get_untracked() != Some(nonce) {
                    return;
                }
                let loaded = (200..300)
                    .contains(&status)
                    .then(|| host::read::<Screen>(&bytes))
                    .flatten();
                let _ = games.try_set(Some(loaded.ok_or(())));
            },
        );
    });
    let browse_mode = Memo::new(move |_| {
        if searching.get() {
            0_u8
        } else if on_games.get() {
            1_u8
        } else {
            shared.screen.with(|screen| match screen {
                None => 2_u8,
                Some(screen)
                    if matches!(screen.name, ScreenName::Mine | ScreenName::MyList)
                        && nothing_found(screen) =>
                {
                    3_u8
                }
                Some(screen) if nothing_found(screen) => 4_u8,
                Some(_) => 5_u8,
            })
        }
    });
    let section_gen = StoredValue::new(0_u64);
    let keyed_sections = Memo::new(move |prev: Option<&Vec<SectionEntry>>| {
        let Some(screen) = shared.screen.get() else {
            return Vec::new();
        };
        let page_key = stamp.get();
        let mut row_idx = 0_usize;
        let next = page
            .sections(&screen)
            .into_iter()
            .filter(drawable)
            .map(|section| {
                let idx = if section.kind.drawn_as() == SectionKind::Hero {
                    0
                } else {
                    let cur = row_idx;
                    row_idx += 1;
                    cur
                };
                ((page_key.clone(), section.id.clone()), (idx, section))
            })
            .collect();
        let mut rev = section_gen.get_value();
        let out = reconcile_generations(prev.map_or(&[], Vec::as_slice), &mut rev, next);
        section_gen.set_value(rev);
        out
    });
    view! {
        <div class="modal-host" inert=move || whole_row.with(Option::is_some)>
        <a class="skip-link" href="#main-content">{txt(shared, "nav.home")}</a>
        <Top/>
        <main id="main-content" class="page" tabindex="-1">
            {move || searching.get().then(|| view! { <SearchBox/> })}
            {move || (!searching.get() && has_rows.get()).then(|| view! { <PageHead/> })}
            {move || match browse_mode.get() {
                1 => match games.get() {
                    None => view! { <empty::WaitingRows/> }.into_any(),
                    Some(Ok(screen)) if !nothing_found(&screen) => screen
                        .sections
                        .into_iter()
                        .filter(drawable)
                        .enumerate()
                        .map(|(i, section)| draw(section, depth, open_whole, i, None))
                        .collect_view()
                        .into_any(),
                    Some(_) => view! {
                        <div class="empty browse-empty" role="status">
                            <p>{txt(shared, "error.page_refused")}</p>
                            <button
                                class="notice-btn"
                                type="button"
                                on:click=move |_| games_nonce.update(|n| *n = n.wrapping_add(1))
                            >
                                {txt(shared, "problem.retry")}
                            </button>
                        </div>
                    }
                    .into_any(),
                },
                0 => match shared.search.found.get() {
                    None => view! { <Offered/> }.into_any(),
                    Some(screen) if nothing_found(&screen) => {
                        view! { <NothingFound asked=shared.search.asked/> }.into_any()
                    }
                    Some(screen) => view! {
                        <div class="grid found">
                            {screen
                                .sections
                                .into_iter()
                                .flat_map(|section| section.tiles)
                                .map(|tile| view! { <Card tile=tile named=true/> })
                                .collect_view()}
                        </div>
                    }
                    .into_any(),
                },
                2 => view! { <empty::WaitingRows/> }.into_any(),
                3 => view! {
                    <div class="empty empty-page" role="status">
                        <p>{txt(shared, "mine.empty")}</p>
                    </div>
                }
                .into_any(),
                4 => view! {
                    <div class="empty browse-empty" role="status">
                        <p>{txt(shared, "error.page_refused")}</p>
                        <button
                            class="notice-btn"
                            type="button"
                            on:click=move |_| {
                                let at = shared.path.get_untracked();
                                host::go(if at.is_empty() { address::HOME } else { &at });
                            }
                        >
                            {txt(shared, "problem.retry")}
                        </button>
                    </div>
                }
                .into_any(),
                _ => view! {
                    <For
                        each=move || keyed_sections.get()
                        key=|entry| (entry.id.clone(), entry.rev)
                        let:entry
                    >
                        {draw(entry.value.1, depth, open_whole, entry.value.0, Some(reveal))}
                    </For>
                }
                .into_any(),
            }}
            <super::ops::OpsEntry/>
        </main>
        <PeekCard peek=peek/>
        </div>
        {move || whole_row.get().map(|section| view! {
            <WholeRow
                section=section
                depth=depth
                close=Callback::new(move |()| whole_row.set(None))
            />
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AHEAD_VIEWPORTS, ROW_KINDS, controls, drawable, here, lines_of, near_end, nothing_found,
        page_step, stamp_of, tiles_ahead,
    };
    use crate::surfaces::tests_support::section as reference_section;
    use crate::surfaces::tests_support::{english, flat, numbers, one_number, source};
    use contract::core_msg::Target;
    use contract::screen::{NavItem, Screen, ScreenName, Section, SectionKind};

    const PHONE_PAGING: &str =
        "apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Paging.kt";

    /// The bar holds the search, the bell and the picture, and the rest is in the picture's menu. A
    /// child has no way to the account there, and a visitor keeps the two that need none.
    #[test]
    fn the_account_s_links_are_in_the_menu_and_not_across_the_bar() {
        use super::MenuItem;
        let labels = |signed_in: bool, kids: bool| -> Vec<&str> {
            MenuItem::shown(signed_in, kids)
                .iter()
                .map(|item| item.label())
                .collect()
        };
        assert_eq!(
            labels(true, false),
            [
                "profiles.manage",
                "settings.transfer",
                "menu.settings",
                "menu.help",
                "menu.sign_out"
            ]
        );
        assert_eq!(
            labels(true, true),
            ["menu.switch", "menu.help", "menu.sign_out"]
        );
        assert_eq!(labels(false, false), ["menu.settings", "menu.help"]);
        let code = source("apps/web/src/surfaces/browse.rs");
        let bar = code
            .split_once("fn Top(")
            .expect("the bar")
            .1
            .split_once("\n}\n")
            .expect("its end")
            .0;
        assert!(bar.contains("<AccountMenu"));
        assert!(
            !bar.contains("\"menu."),
            "an account link is loose in the bar"
        );
    }

    fn item(screen: ScreenName, genre: Option<&str>) -> NavItem {
        NavItem {
            id: String::from("n"),
            label: String::from("Label"),
            screen,
            genre: genre.map(str::to_owned),
        }
    }

    #[test]
    fn layout_queue_runs_all_reads_before_any_writes_and_batches_one_frame() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let mut queue = super::LayoutQueue::default();
        let trace = Rc::new(RefCell::new(Vec::<&'static str>::new()));

        let t1 = Rc::clone(&trace);
        assert!(queue.enqueue(Box::new(move || {
            t1.borrow_mut().push("read-1");
            let t = Rc::clone(&t1);
            Some(Box::new(move || t.borrow_mut().push("write-1")))
        })));
        let t2 = Rc::clone(&trace);
        assert!(!queue.enqueue(Box::new(move || {
            t2.borrow_mut().push("read-2");
            let t = Rc::clone(&t2);
            Some(Box::new(move || t.borrow_mut().push("write-2")))
        })));
        let t3 = Rc::clone(&trace);
        assert!(!queue.enqueue(Box::new(move || {
            t3.borrow_mut().push("read-3");
            None
        })));

        let batch = queue.take_pending();
        super::LayoutQueue::flush_batch(batch);
        assert_eq!(
            *trace.borrow(),
            vec!["read-1", "read-2", "read-3", "write-1", "write-2"]
        );
        // Taking cleared `scheduled`, so the next frame schedules cleanly again.
        assert!(queue.enqueue(Box::new(|| None)));
    }

    #[test]
    fn unscrolled_rows_and_scroll_handlers_skip_offscreen_layout() {
        assert_eq!(super::initial_controls(5, 1440.0), (false, false));
        assert_eq!(super::initial_controls(6, 1440.0), (false, true));
        assert_eq!(super::initial_controls(2, 390.0), (false, false));
        assert_eq!(super::initial_controls(3, 390.0), (false, true));
        assert_eq!(super::initial_controls(7, 1920.0), (false, false));
        assert_eq!(super::initial_controls(8, 1920.0), (false, true));

        let css = flat(&source(SITE));
        let row_rule = css
            .split_once(".row { padding: calc(var(--unit) * 4) 0;")
            .expect(".row rule")
            .1
            .split_once("& h2 {")
            .expect(".row heading")
            .0;
        assert!(
            row_rule.contains("content-visibility: auto;")
                && row_rule.contains("contain-intrinsic-block-size: auto"),
            "rows must opt into content-visibility: auto with intrinsic block sizing"
        );
        let code = source("apps/web/src/surfaces/browse.rs");
        let prod = code.split_once("#[cfg(test)]").expect("tests").0;
        assert!(prod.contains("page.can_load_more()"));
        assert!(prod.contains("schedule_layout_read"));
    }

    #[test]
    fn continue_watching_options_menu_supports_keyboard_escape_and_outside_close() {
        let code = source("apps/web/src/surfaces/browse.rs");
        let card = code
            .split_once("fn ContinueCard(")
            .expect("ContinueCard")
            .1
            .split_once("#[component]\nfn Hero(")
            .expect("Hero follows ContinueCard")
            .0;
        for needed in [
            r#"aria-haspopup="menu""#,
            "focus::walk",
            "leptos::ev::pointerdown",
            r#""ArrowDown""#,
            r#""ArrowUp""#,
            r#""Escape""#,
            r#""Tab""#,
        ] {
            assert!(card.contains(needed), "ContinueCard menu missing {needed}");
        }
    }

    #[test]
    fn the_nav_item_the_viewer_is_on_is_the_one_marked() {
        let home = item(ScreenName::Home, None);
        let drama = item(ScreenName::Genre, Some("drama"));
        let series = item(ScreenName::Series, None);
        // Home is a target of its own and names no screen.
        assert!(here(Target::Home, None, None, None, &home));
        assert!(!here(Target::Home, None, None, None, &series));
        assert!(here(
            Target::Screen,
            Some(ScreenName::Series),
            None,
            None,
            &series
        ));
        assert!(!here(
            Target::Screen,
            Some(ScreenName::Series),
            None,
            None,
            &home
        ));
        assert!(here(
            Target::Screen,
            Some(ScreenName::Genre),
            Some("drama"),
            None,
            &drama
        ));
        // The same screen with another genre is another page.
        assert!(!here(
            Target::Screen,
            Some(ScreenName::Genre),
            Some("comedy"),
            None,
            &drama
        ));
        // A page with no nav item of its own marks nothing.
        assert!(!here(Target::Watch, None, None, None, &home));
    }

    #[test]
    fn a_title_keeps_the_marking_of_the_page_behind_its_modal() {
        let home = item(ScreenName::Home, None);
        let series = item(ScreenName::Series, None);
        let drama = item(ScreenName::Genre, Some("drama"));
        // A title's address carries no screen; the page under it does.
        assert!(here(
            Target::Title,
            None,
            None,
            Some(ScreenName::Series),
            &series
        ));
        assert!(!here(
            Target::Title,
            None,
            None,
            Some(ScreenName::Series),
            &home
        ));
        // A genre page keeps no genre in a title's address, so no genre item is marked.
        assert!(!here(
            Target::Title,
            None,
            None,
            Some(ScreenName::Genre),
            &drama
        ));
        // Nothing loaded behind it marks nothing.
        assert!(!here(Target::Title, None, None, None, &home));
        // The marking still drops on a page that is not browse at all.
        assert!(!here(
            Target::Watch,
            None,
            None,
            Some(ScreenName::Home),
            &home
        ));
    }

    #[test]
    fn bar_tabs_keep_primary_places_and_leave_genre_pages_out() {
        let mut nav = vec![
            item(ScreenName::Home, None),
            item(ScreenName::Series, None),
            item(ScreenName::Films, None),
            item(ScreenName::New, None),
            item(ScreenName::Games, None),
            item(ScreenName::Mine, None),
        ];
        for n in 0..25 {
            nav.push(item(ScreenName::Genre, Some(&format!("film.g{n}"))));
        }
        let shown = super::bar_tabs(&nav);
        assert_eq!(shown.len(), 6);
        assert!(shown.iter().all(|i| i.screen != ScreenName::Genre));
    }

    /// Every genre page has a way to it, and only one: Films and Series each list their own.
    #[test]
    fn films_and_series_carry_the_menu_of_their_own_genres() {
        let mut nav = vec![item(ScreenName::Home, None)];
        for (screen, id, label) in [
            (ScreenName::Films, None, "Films"),
            (ScreenName::Series, None, "Series"),
            (ScreenName::Genre, Some("film.action"), "Action"),
            (ScreenName::Genre, Some("series.action"), "Action"),
            (
                ScreenName::Genre,
                Some("kids.science-arts"),
                "Science & Arts",
            ),
        ] {
            let mut one = item(screen, id);
            one.label = label.to_owned();
            nav.push(one);
        }
        let of = |page| -> Vec<&str> {
            nav.iter()
                .filter(|item| item.is_genre_of(page))
                .filter_map(|item| item.genre.as_deref())
                .collect()
        };
        assert_eq!(of(ScreenName::Films), ["film.action", "kids.science-arts"]);
        assert_eq!(
            of(ScreenName::Series),
            ["series.action", "kids.science-arts"]
        );
        let head = |screen, genre| super::head_of(Some(screen), genre, &nav);
        assert_eq!(
            head(ScreenName::Films, None),
            Some(("Films".to_owned(), Some(ScreenName::Films)))
        );
        assert_eq!(
            head(ScreenName::Genre, Some("series.action")),
            Some(("Action".to_owned(), None))
        );
        assert_eq!(head(ScreenName::Home, None), None);
        assert_eq!(head(ScreenName::Genre, Some("film.gone")), None);
    }

    #[test]
    fn more_is_asked_for_two_viewports_from_the_end() {
        // 955 of document left to scroll, one viewport: inside the trigger.
        assert!(near_end(0.0, 955.0, 1910.0));
        // Three viewports of document with the viewer at the top: outside it.
        assert!(!near_end(0.0, 955.0, 3820.0));
        // The same page, scrolled one viewport down: inside it.
        assert!(near_end(955.0, 955.0, 3820.0));
        // A page shorter than the window is always at its end.
        assert!(near_end(0.0, 955.0, 600.0));
    }

    /// The rule that reads more of a row gives the phone's own answer from the phone's own numbers.
    ///
    /// `browse/Paging.kt:43-47` states the whole derivation in prose - a row shows 3.29 tiles, so
    /// two rows' worth of travel is 6.6 tiles, so seven - and then writes seven down as a constant.
    /// Both numbers are in that file, so the rule here can be held to both: a trigger of one
    /// viewport, or one that rounded down, fails this.
    #[test]
    fn the_rule_that_reads_more_of_a_row_gives_the_phone_s_answer() {
        let paging = source(PHONE_PAGING);
        let said = numbers(
            &[
                "A row shows ",
                " tiles, so two rows' worth of travel is ",
                " tiles, so seven.",
            ],
            &paging,
            "the phone's sideways derivation",
        );
        let (visible, travel) = (said[0], said[1]);
        // The comment's own multiplication, to the one digit it carries. Two rows' worth is
        // `AHEAD_VIEWPORTS` of them, which is what makes one constant serve both axes.
        assert_eq!(
            (visible * AHEAD_VIEWPORTS * 10.0).round() / 10.0,
            travel,
            "{visible} tiles over {AHEAD_VIEWPORTS} viewports is not the {travel} stated"
        );
        assert_eq!(tiles_ahead(visible), travel.ceil() as usize);
        assert_eq!(
            tiles_ahead(visible) as f64,
            numbers(&["TILES_AHEAD = ", "\n"], &paging, "the phone's constant")[0]
        );
        // A row with nothing visible still reads ahead by one, rather than never reading at all.
        assert_eq!(tiles_ahead(0.0), 1);
    }

    /// The rows this page draws are the kinds the phone draws.
    #[test]
    fn the_rows_drawn_are_the_kinds_the_phone_draws() {
        let rows =
            source("apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Rows.kt");
        let named = rows
            .split_once("val RowKinds = setOf(")
            .expect("the phone still names its row kinds")
            .1
            .split_once(')')
            .expect("the set closes")
            .0;
        for kind in ROW_KINDS {
            // The phone reads the schema's Java lite enum, whose cases include the enum prefix.
            let word = serde_json::to_string(&kind).expect("a kind is one word");
            let there = format!(
                "SectionKind.SECTION_KIND_{}",
                word.trim_matches('"').to_uppercase()
            );
            assert!(named.contains(&there), "the phone does not draw {there}");
        }
        assert_eq!(
            named.matches("SectionKind.").count(),
            ROW_KINDS.len(),
            "the phone draws a kind this surface does not: {named}"
        );
    }

    fn section(tiles: usize) -> Section {
        named("s", tiles)
    }

    fn named(id: &str, tiles: usize) -> Section {
        Section {
            id: String::from(id),
            kind: SectionKind::Grid,
            title: None,
            tiles: core::iter::repeat_with(|| {
                serde_json::from_str(r#"{"title":"movie:1","name":"A"}"#).expect("a tile")
            })
            .take(tiles)
            .collect(),
            cursor: None,
            notice: None,
        }
    }

    /// A page grown by scrolling keeps its stamp; a page the server built again does not.
    ///
    /// The defect this separation is against, found while writing it: this surface used to write
    /// every new row back into the one value that holds the answer, so the stamp moved on every
    /// part read and every row's own tile depth was thrown away each time the page grew down.
    #[test]
    fn a_page_grown_by_scrolling_keeps_its_stamp_and_one_built_again_does_not() {
        let answer = screen(vec![named("a", 3), named("b", 3)]);
        let was = stamp_of("Home|", Some(&answer));
        assert_eq!(was, stamp_of("Home|", Some(&answer)), "the same answer");
        // The parts read since are held apart from the answer, so growing the page changes
        // nothing here. If they were written back, this is the line that would fail.
        let grown = page_parts(&answer, vec![named("c", 3)]);
        assert_eq!(
            was,
            stamp_of("Home|", Some(&answer)),
            "{} rows now",
            grown.len()
        );
        assert_eq!(grown.len(), 3);
        // A fresh answer with another row in it is another page.
        let again = screen(vec![named("a", 3), named("b", 3), named("c", 3)]);
        assert_ne!(was, stamp_of("Home|", Some(&again)));
        // So is the same page of another genre, and so is having no answer at all.
        assert_ne!(was, stamp_of("Screen|drama", Some(&answer)));
        assert_ne!(was, stamp_of("Home|", None));
    }

    /// What `Page::sections` does to the answer and the parts, without the signals it holds them in.
    fn page_parts(answer: &Screen, parts: Vec<Section>) -> Vec<Section> {
        super::joined(&answer.sections, &parts, |section| section.id.clone())
    }

    /// The answer and the parts are joined in order, and nothing is in the list twice.
    #[test]
    fn a_thing_the_answer_and_a_part_both_name_is_in_the_list_once() {
        let answer = screen(vec![named("a", 1)]);
        // A part naming a row the answer already carried does not repeat it, and the answer's copy
        // is the one kept: it is the one the viewer is already looking at.
        let joined = page_parts(&answer, vec![named("a", 2), named("b", 1)]);
        assert_eq!(joined.len(), 2);
        assert_eq!(joined[0].tiles.len(), 1, "the answer's copy stays");
        assert_eq!(joined[1].id, "b");
        // Nothing read yet is the answer, unchanged.
        assert_eq!(page_parts(&answer, Vec::new()), answer.sections);
    }

    fn screen(sections: Vec<Section>) -> Screen {
        Screen {
            name: ScreenName::Search,
            sections,
            ttl_s: 60,
            refresh_on: Vec::new(),
            cursor: None,
        }
    }

    #[test]
    fn a_page_with_no_titles_at_all_is_nothing_found() {
        assert!(nothing_found(&screen(Vec::new())));
        assert!(nothing_found(&screen(vec![section(0)])));
        assert!(!nothing_found(&screen(vec![section(0), section(1)])));
    }

    #[test]
    fn a_notice_carries_words_without_tiles_and_is_not_an_empty_answer() {
        let mut notice = section(0);
        notice.kind = SectionKind::Notice;
        assert!(!nothing_found(&screen(vec![notice.clone()])));
        assert!(!nothing_found(&screen(vec![notice, section(0)])));
    }

    #[test]
    fn games_route_detects_games_screen_and_action_notices_draw_cards() {
        use super::{draw_notice_card, games_screen_open};
        use contract::core_msg::RouteTarget;
        use contract::error::Notice;

        let games_route = RouteTarget {
            target: Target::Screen,
            screen: Some(ScreenName::Games),
            genre: None,
            title: None,
            episode: None,
            code: None,
            next: None,
        };
        assert!(games_screen_open(Some(&games_route)));
        assert!(!games_screen_open(None));

        let game_notice = Notice {
            label: "games.paddle".into(),
            text: "Paddle".into(),
            action_label: Some("Play".into()),
            action_address: Some(format!("{}/paddle", contract::address::GAMES)),
        };
        assert!(draw_notice_card(&game_notice));

        let plain_notice = Notice {
            label: "info".into(),
            text: "Plain".into(),
            action_label: None,
            action_address: None,
        };
        assert!(!draw_notice_card(&plain_notice));
    }

    /// A row with no titles is not drawn, and a notice with no words is not drawn either.
    #[test]
    fn a_row_with_no_titles_is_not_drawn_and_a_notice_without_words_is_not() {
        assert!(!drawable(&section(0)));
        assert!(drawable(&section(1)));
        let mut notice = section(0);
        notice.kind = SectionKind::Notice;
        assert!(!drawable(&notice), "a notice with nothing in it is nothing");
        notice.notice = Some(
            serde_json::from_str(r#"{"label":"problem-failed","text":"x"}"#).expect("a notice"),
        );
        assert!(drawable(&notice));
        // A kind this build does not know falls back to a row, so it is drawn when it has titles.
        let mut odd = section(1);
        odd.kind = SectionKind::Unknown;
        assert!(drawable(&odd));
    }

    #[test]
    fn the_words_with_no_matches_echo_the_query_and_keep_their_one_list() {
        let text = "Your search for \"{query}\" did not have any matches.\nSuggestions:\n- Try different keywords\n- Try a genre\n";
        let (paragraphs, items) = lines_of(text, "qzxjvwkplmn");
        // The query is isolated where it is filled in, as every filled value is, so a title or a
        // typed word keeps its own order inside a line of either direction.
        assert_eq!(
            paragraphs,
            vec![
                String::from(
                    "Your search for \"\u{2068}qzxjvwkplmn\u{2069}\" did not have any matches."
                ),
                String::from("Suggestions:"),
            ]
        );
        assert_eq!(
            items,
            vec![
                String::from("Try different keywords"),
                String::from("Try a genre"),
            ]
        );
        // No words, no block.
        assert_eq!(lines_of("", "a"), (Vec::new(), Vec::new()));
    }

    /// Every label this page names is one `strings/en.json` carries.
    #[test]
    fn every_label_this_page_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "badge.new",
            "common.more_info",
            "common.next",
            "common.play",
            "common.back",
            "door.sign_in",
            "menu.help",
            "menu.settings",
            "menu.sign_out",
            "menu.switch",
            "mine.empty",
            "nav.home",
            "nav.search",
            "profiles.manage",
            "row.continue.remove",
            "say.more_options",
            "say.profile_locked",
            "say.ranked",
            "say.see_all",
            "say.watched",
            super::super::privacy::TRANSFER,
            super::NOTHING_FOUND,
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// What this page is drawn to, measured live on 2026-11-13.
    const WEB_REFERENCE: &str = "reference/netflix-on-the-web.md";

    /// The style sheet, which is where every size on this page lives: the browser is what draws
    /// them and nothing in this crate reads one while the page runs.
    const SITE: &str = "apps/web/style.css";

    /// How close a size has to be, as that file sets it for itself.
    fn tolerance(reference: &str) -> f64 {
        one_number(
            &["within **", " px** of the number"],
            reference,
            "the reference's tolerance",
        )
    }

    /// The brand's spacing unit, which is what every gap in the style sheet is written in.
    fn unit() -> f64 {
        one_number(
            &["\"unit\": ", ""],
            &source("brand.json"),
            "the brand's unit",
        )
    }

    /// Every billboard one of the reference's tables states, as (viewport, its width, its
    /// height). Its rows read `| 1920 | 60 | 7 | 250.3 x 140.5 | 258.29 | 1800 x 825.7 |`, and a
    /// row whose last cell is not a width by a height - the phone table's, which states a width
    /// alone - is not one of them.
    fn table_billboards(table: &str) -> Vec<(f64, f64, f64)> {
        let mut read = Vec::new();
        for line in table.lines() {
            let cells: Vec<&str> = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            let Some(last) = cells.last() else { continue };
            let (Ok(wide), Some((billboard, tall))) =
                (cells[0].parse::<f64>(), last.split_once(" x "))
            else {
                continue;
            };
            let (Ok(billboard), Ok(tall)) = (billboard.parse::<f64>(), tall.parse::<f64>()) else {
                continue;
            };
            read.push((wide, billboard, tall));
        }
        assert!(!read.is_empty(), "no table row reads as a billboard");
        read
    }

    /// The three ratios the style sheet draws the billboard at, narrowest band first, each with
    /// the width its band starts at: (from, height over width).
    fn billboard_bands() -> [(f64, f64); 3] {
        let css = source(SITE);
        let narrow = numbers(
            &[
                ".hero { position: relative; display: flex; align-items: flex-end; aspect-ratio: ",
                " / ",
                "; margin: 0 var(--edge);",
            ],
            &css,
            "the billboard's ratio under the first step",
        );
        let middle = numbers(
            &[
                "@media (min-width: ",
                "px) { .hero { aspect-ratio: ",
                " / ",
                "; padding-inline: var(--edge); }",
            ],
            &css,
            "the billboard's ratio from the first step",
        );
        let wide = numbers(
            &[
                "@media (min-width: ",
                "px) { .hero { aspect-ratio: ",
                " / ",
                "; } }",
            ],
            &css,
            "the billboard's ratio from the second step",
        );
        // `aspect-ratio` is written width over height and the reference states height over width.
        [
            (0.0, narrow[1] / narrow[0]),
            (middle[0], middle[2] / middle[1]),
            (wide[0], wide[2] / wide[1]),
        ]
    }

    /// The billboard is a ratio of its own width at every width the reference measured, and this
    /// page's three bands give the height that file read at each of them.
    ///
    /// The correction of 2026-11-13 is what this is for. That file first said the height below
    /// 1024 is set by the content, and this page carried that claim as `aspect-ratio: auto` with a
    /// 76vh floor under 720. It is a ratio there too, in two further bands, and both are
    /// reproduced from two readings each that the file quotes - so every number this test holds is
    /// read out of it rather than restated here.
    ///
    /// Fed the reference's own billboard width, not this page's: the margins differ, so what is
    /// under test is the ratio and not a width this page never draws.
    #[test]
    fn the_billboard_keeps_the_reference_s_ratio_at_every_width_it_measured() {
        let reference = source(WEB_REFERENCE);
        let close = tolerance(&reference);
        let bands = billboard_bands();
        // Every row of the wide table, read as a table rather than width by width, so a width
        // measured into it later is held too and none can be quietly skipped.
        let table = reference_section(&reference, "## The one rule that produces a row");
        let mut read = table_billboards(&table);
        assert_eq!(
            read.len(),
            9,
            "that table has stated nine widths since it was written; a tenth is a new \
             measurement and wants reading before it is held to"
        );
        // And the readings the two narrow bands are each derived from, quoted in that file's own
        // "Hero" section as height over width at a stated viewport.
        let heroes = reference_section(&reference, "### Hero");
        let narrow = numbers(
            &[
                "hero height = ",
                " x hero width** at every width from 160 to 599 (",
                "/",
                " at 390, ",
                "/",
                " at 570, ",
                "/",
                " at 320)",
            ],
            &heroes,
            "the narrow band's own readings",
        );
        let middle = numbers(
            &[
                "hero height = ",
                " x hero width** from 600 to 768 (",
                "/",
                " at 600, ",
                "/",
                " at 768)",
            ],
            &heroes,
            "the middle band's own readings",
        );
        for (at, pair) in [(390.0, 1), (570.0, 3), (320.0, 5)] {
            read.push((at, narrow[pair + 1], narrow[pair]));
        }
        for (at, pair) in [(600.0, 1), (768.0, 3)] {
            read.push((at, middle[pair + 1], middle[pair]));
        }
        for (wide, billboard, tall) in read {
            let ratio = bands
                .iter()
                .filter(|(from, _)| wide >= *from)
                .map(|(_, ratio)| *ratio)
                .next_back()
                .expect("a band for every width");
            let drawn = billboard * ratio;
            assert!(
                (drawn - tall).abs() <= close,
                "at {wide} this page draws a {billboard} x {drawn} billboard against the \
                 measured {billboard} x {tall}"
            );
        }
        // And the ratio each narrow band is stated as is the one this page draws, to the four
        // digits that file carries it to.
        for (said, drawn) in [(narrow[0], bands[0].1), (middle[0], bands[1].1)] {
            assert_eq!((drawn * 10_000.0).round() / 10_000.0, said);
        }
    }

    /// Where the billboard's ratio steps: the first is the width the reference bracketed to 1 px,
    /// and the second is the boundary this page already has, inside the bounds that file leaves
    /// open.
    #[test]
    fn the_billboard_steps_where_something_measured_or_where_this_page_already_steps() {
        let reference = source(WEB_REFERENCE);
        let bands = billboard_bands();
        let first = one_number(
            &["### The first step is at exactly ", " Bracketed"],
            &reference,
            "the reference's first step",
        );
        assert_eq!(bands[1].0, first);
        // The second is unbracketed: 1.2048 is measured at 768 and 0.4587 at 1024, so it may sit
        // anywhere in between. It sits where a row takes its fourth tile.
        let heroes = reference_section(&reference, "### Hero");
        let widest_narrow = one_number(
            &[" x hero width** from 600 to ", " ("],
            &heroes,
            "the widest width measured at the middle ratio",
        );
        let narrowest_wide = one_number(
            &[
                "constant to four decimals at seven widths from ",
                " to 1920",
            ],
            &reference,
            "the narrowest width measured at the wide ratio",
        );
        let step = bands[2].0;
        assert!(
            widest_narrow < step && step <= narrowest_wide,
            "the billboard steps at {step}, outside the {widest_narrow} to {narrowest_wide} the \
             reference leaves open"
        );
        assert_eq!(
            super::super::empty::tiles_across(step - 1.0) + 1,
            super::super::empty::tiles_across(step),
            "{step} is not a boundary this page has"
        );
        // The three bands rise, and each is flatter than the one below it.
        for pair in bands.windows(2) {
            assert!(pair[0].0 < pair[1].0 && pair[0].1 > pair[1].1);
        }
    }

    /// A row's name is the size the reference read at that width, in all three bands.
    ///
    /// Each size is read out of the section it was measured in: that file states a row's rhythm
    /// twice, at 1920 and at 390, in two sections whose sentences differ only in their numbers.
    #[test]
    fn a_row_s_name_is_the_size_the_reference_read_at_that_width() {
        let reference = source(WEB_REFERENCE);
        let css = source(SITE);
        // Each shape stops before the bold that closes the reading rather than naming it: a piece
        // of a shape is flattened the way a line of source is, so a piece that opened with the
        // `*` of that bold would lose it and match nothing. The empty piece at the end is the
        // "and then anything" `numbers` documents.
        let phone = numbers(
            &["Row title y ", "-", " (**", " tall, ", " px / ", ""],
            &reference_section(&reference, "### Vertical rhythm of the rows, at 390"),
            "the row's name at 390",
        );
        let desk = numbers(
            &["Row title y ", "-", " (**", " tall, ", " px / ", ""],
            &reference_section(&reference, "## Vertical rhythm of the rows, at 1920"),
            "the row's name at 1920",
        );
        let stepped = numbers(
            &[
                "At **600** the page margin is ",
                ", the count across is ",
                ", row titles are ",
                " px / ",
                " and the hero",
            ],
            &reference,
            "the row's name at the first step",
        );
        // Under the first step: the size and the box that file measured, and the weight.
        assert_eq!(
            numbers(
                &[
                    "& h2 { padding: 0 var(--edge); margin-bottom: calc(var(--unit) * 1.5); \
                     font-size: ",
                    "px; line-height: ",
                    "px; font-weight: ",
                    "; }",
                ],
                &css,
                "the row's name under the first step",
            ),
            vec![phone[3], phone[2], phone[4]]
        );
        // From the first step: the size that file read at exactly 600, and no box, because it
        // measured none there.
        assert_eq!(
            numbers(
                &[
                    "@media (min-width: ",
                    "px) { .row h2 { font-size: ",
                    "px; line-height: normal; } }",
                ],
                &css,
                "the row's name from the first step",
            ),
            vec![600.0, stepped[2]]
        );
        // From the second step: the size and the box measured at 1920.
        assert_eq!(
            numbers(
                &[
                    "@media (min-width: ",
                    "px) { .row h2 { font-size: ",
                    "px; line-height: ",
                    "px; } }",
                ],
                &css,
                "the row's name from the second step",
            ),
            vec![1280.0, desk[3], desk[2]]
        );
        // One weight at all three widths, which is why it is written once.
        assert_eq!(phone[4], desk[4]);
        assert_eq!(phone[4], stepped[3]);
        // The three sizes rise with the window, and the two the reference brackets to 1 px differ.
        assert!(phone[3] < stepped[2] && stepped[2] < desk[3]);
    }

    /// Mobile billboard controls sit side by side as equal-width brand buttons (`--radius-button`)
    /// inside an inset `--radius-panel` hero card with a subtle hairline border, transitioning to
    /// auto-width pills at the 600 px breakpoint — honoring `brand.json` with zero hardcoded clamps.
    #[test]
    fn the_billboard_s_controls_follow_the_mobile_and_wide_layouts() {
        let reference = source(WEB_REFERENCE);
        let css = flat(&source(SITE));
        let unit = unit();
        let beside = one_number(
            &["with a white pill 108 wide, a ", " px gap, then a grey"],
            &reference,
            "the gap between the controls side by side",
        );
        assert!(
            !css.contains("min(var(--radius-"),
            "style.css must bind directly to brand.json radius tokens without hardcoded min() clamps"
        );
        assert!(
            css.contains(
                ".hero .row-of-buttons { flex-direction: row; gap: calc(var(--unit) * 2.5); }"
            ),
            "mobile hero controls must sit side by side"
        );
        assert!(
            css.contains(
                ".hero .row-of-buttons button { flex: 1 1 0; min-height: 44px; padding: 0 \
                 calc(var(--unit) * 4); border-radius: var(--radius-button);"
            ),
            "mobile hero buttons must be equal-width and directly honor var(--radius-button)"
        );
        let row = one_number(
            &[
                "@media (min-width: 600px) { .hero { aspect-ratio: 1 / 1.2048; padding-inline: \
                 var(--edge); } .hero .row-of-buttons { flex-direction: row; gap: calc(var(--unit) \
                 * ",
                "); }",
            ],
            &css,
            "the side by side controls' gap",
        );
        assert_eq!(row * unit, beside);
        let tall = one_number(
            &["a button row ", " px tall at"],
            &reference,
            "how tall the billboard's buttons are",
        );
        let drawn = one_number(
            &[
                ".hero .row-of-buttons button { flex: 0 0 auto; min-height: ",
                "px;",
            ],
            &css,
            "how tall this page draws them",
        );
        assert_eq!(drawn, tall);
        assert!(
            css.contains(".hero .glass { background: var(--over-picture); backdrop-filter: none;"),
            "the second button is the reference's flat grey"
        );
        assert!(
            css.contains(
                "border-radius: var(--radius-panel); border: 1px solid rgb(255 255 255 / 16%);"
            ),
            "mobile hero card must use var(--radius-panel) with a subtle hairline border"
        );
    }

    /// One press of a row's control moves it the distance the reference measured, at both of the
    /// widths it measured one.
    ///
    /// Both readings are held, and so is the derivation behind them: that file states the 390
    /// distance twice over - as the content width plus a gutter and as the count across times the
    /// pitch - and this surface computes the second, so the test reads the first out of the file
    /// and checks the two agree there before holding this code to either.
    #[test]
    fn a_row_pages_by_the_reference_s_own_distance() {
        let reference = source(WEB_REFERENCE);
        let close = tolerance(&reference);
        // At 390: the distance, the content width, the count across and the pitch, all in one
        // sentence of that file.
        let phone = numbers(
            &[
                "moves the row **",
                " px at 390**, which is the content width ",
                " plus one gutter, and also exactly ",
                " x the ",
                " pitch",
            ],
            &reference,
            "the paging distance at 390",
        );
        let (moved, content, across, pitch) = (phone[0], phone[1], phone[2], phone[3]);
        // The file's own two forms of the same distance: the content box plus one gutter, and a
        // whole page of tiles. The gutter is that file's 8.
        let gutter = one_number(
            &["The gutter is **", " px at every width measured"],
            &reference,
            "the reference's gutter",
        );
        assert_eq!(content + gutter, moved, "the file's two forms disagree");
        assert!((page_step(across as usize, pitch) - moved).abs() <= close);
        // And at 1920, where the file states the page in tiles and the table states the pitch.
        let wide = numbers(
            &["one full page of ", " tiles = ", " px at 1920"],
            &reference,
            "the paging distance at 1920",
        );
        let table = reference_section(&reference, "## The one rule that produces a row");
        let wide_pitch = numbers(
            &["| 1920 | ", " | ", " | ", " x ", " | ", " | "],
            &table,
            "the row at 1920",
        )[4];
        assert!((page_step(wide[0] as usize, wide_pitch) - wide[1]).abs() <= close);
        // The count the file pages by at each width is the count this page draws there, which is
        // what makes `tiles_across` the right number to move by.
        assert_eq!(super::super::empty::tiles_across(390.0) as f64, across);
        assert_eq!(super::super::empty::tiles_across(1920.0) as f64, wide[0]);
        // A row with nothing in it moves nothing, rather than dividing by it.
        assert_eq!(page_step(0, 175.0), 0.0);
    }

    /// The band a row's control stands in is the page margin wide, which is the rule the
    /// reference states, and the arrow in it is the size that file measured.
    #[test]
    fn a_row_s_control_stands_in_a_band_the_page_margin_wide() {
        let reference = source(WEB_REFERENCE);
        let css = source(SITE);
        // The rule, and the two readings it was drawn from.
        let scrims = numbers(
            &[
                "scrim width equals the page margin** at both widths measured (",
                " at 1920, ",
                " at 390)",
            ],
            &reference,
            "the scrim at both widths",
        );
        let margins = reference_section(&reference, "## The one rule that produces a row");
        // Each is that width's own page margin in the table, which is what makes it a rule and
        // not two numbers.
        for (wide, scrim) in [(1920.0, scrims[0]), (390.0, scrims[1])] {
            let table = if wide > 599.0 {
                &margins
            } else {
                &reference_section(&reference, "### The one rule still holds")
            };
            let margin = numbers(
                &[&format!("| {wide} | "), " | "],
                table,
                "the page margin at this width",
            )[0];
            assert_eq!(scrim, margin, "the scrim at {wide} is not the page margin");
        }
        // So this page draws it from the one place its own margin lives.
        assert!(
            flat(&css).contains("width: var(--edge); display: grid; place-items: center;"),
            "the band is not the page margin wide"
        );
        // The arrow: 28 x 56 at both widths that file measured one.
        let arrow = numbers(
            &["The control is an arrow **", " x ", ""],
            &reference,
            "the arrow at 390",
        );
        let wide_arrow = numbers(
            &["The control is an arrow ", " x ", " inside a **"],
            &reference,
            "the arrow at 1920",
        );
        assert_eq!(arrow, wide_arrow, "the arrow is one size at both widths");
        assert_eq!(
            numbers(
                &[
                    "font-size: ",
                    "px; line-height: ",
                    "px; color: var(--text);"
                ],
                &css,
                "the arrow this page draws",
            ),
            arrow
        );
    }

    #[test]
    fn row_paging_curve_matches_material_standard_750ms() {
        assert_eq!(super::ROW_PAGE_MS, 750.0);
        assert!(super::paging_progress(0.0).abs() < 1e-4);
        assert!((super::paging_progress(1.0) - 1.0).abs() < 1e-4);
        // cubic-bezier(0.4, 0, 0.2, 1) passes through ~0.80 at t = 0.5 (fast start, gentle settle).
        let mid = super::paging_progress(0.5);
        assert!(
            mid > 0.75 && mid < 0.85,
            "expected ~0.80 at midpoint, got {mid}"
        );
    }

    /// Which of a row's controls stand, and when.
    #[test]
    fn a_row_offers_no_control_that_would_move_nothing() {
        // Page 1: nothing behind, a page ahead. The reference states the first half of this.
        assert_eq!(controls(0.0, 390.0, 1200.0), (false, true));
        // Part way along: both.
        assert_eq!(controls(350.0, 390.0, 1200.0), (true, true));
        // At the end: nothing ahead.
        assert_eq!(controls(810.0, 390.0, 1200.0), (true, false));
        // A scroller that lands a fraction short of its own length is at the end.
        assert_eq!(controls(809.5, 390.0, 1200.0), (true, false));
        // A row shorter than the window has neither.
        assert_eq!(controls(0.0, 390.0, 300.0), (false, false));
    }

    /// The billboard's content sits the reference's own inset inside the card, which is not the
    /// page margin: that file measures 16 inside a 24 px margin at 390 and 40 inside a 60 px one
    /// at 1920.
    ///
    /// The wide half is `--hero-in`, which is a number of its own: the page's margin there is 60.
    #[test]
    fn the_billboard_s_content_sits_the_reference_s_inset_inside_it() {
        let reference = source(WEB_REFERENCE);
        let css = source(SITE);
        let phone = one_number(
            &["Content sits **", " px** inside the card (x 40), against "],
            &reference_section(&reference, "### Hero"),
            "the inset at 390",
        );
        let desk = one_number(
            &["Content sits ", " px inside the card (x 100)"],
            &reference,
            "the inset at 1920",
        );
        let drawn = one_number(
            &[
                "border-radius: var(--radius-panel); padding: 0 calc(var(--unit) * ",
                ") calc(var(--unit) * 16);",
            ],
            &css,
            "the billboard's own inset",
        );
        assert_eq!(drawn * unit(), phone);
        // From the first step the inset is the page margin, until the billboard takes its wide shape.
        assert!(
            flat(&css).contains(".hero { aspect-ratio: 1 / 1.2048; padding-inline: var(--edge); }"),
            "the billboard's inset stops being the page margin above the first step"
        );
        let widest = one_number(
            &[
                "@media (min-width: 1600px) { :root { --hero-foot: 32px; --hero-in: ",
                "px; } }",
            ],
            &css,
            "the billboard's inset on a wide window",
        );
        assert_eq!(widest, desk);
        assert!(phone < desk, "the inset grows with the window");
    }

    /// Decorative rank and badge spans live outside `<button class="card">` so Axe's visible-text
    /// extraction for WCAG 2.5.3 never prepends the rank numeral or appends the badge to the
    /// button's visible label.
    #[test]
    fn card_button_keeps_decorative_overlays_outside_the_button() {
        let code = source("apps/web/src/surfaces/browse.rs");
        let prod = code.split_once("#[cfg(test)]").expect("tests").0;
        let card = prod.split_once("fn Card(").expect("Card component").1;
        let button = card
            .split_once("class=\"card\"")
            .expect("card button")
            .1
            .split_once("</button>")
            .expect("closing button")
            .0;
        assert!(
            !button.contains("class=\"rank\"") && !button.contains("class=\"badge\""),
            "decorative overlays must stay outside <button class=\"card\">: {button}"
        );
        let wrapper = card.split_once("</button>").expect("after button").1;
        assert!(
            wrapper.contains("class=\"rank\"") && wrapper.contains("class=\"badge\""),
            "expected .rank and .badge inside .tile beside <button>"
        );
        let css = flat(&source(SITE));
        assert!(css.contains(".tile {") && css.contains("pointer-events: none;"));
    }

    #[test]
    fn hero_age_ticket_matches_desktop_and_mac_size() {
        let css = flat(&source(SITE));
        let hero_tags = css
            .split_once(".hero .tags {")
            .expect(".hero .tags rule")
            .1
            .split_once(".hero-glow")
            .expect("rule following .hero .tags")
            .0;
        assert!(
            hero_tags.contains("& > .age { margin: 0; font-size: 14px; }"),
            "hero age ticket must be 14px to match Desktop and Mac: {hero_tags}"
        );
    }

    #[test]
    fn reconcile_generations_redraws_only_changed_sections_and_tiles() {
        use super::{reconcile_generations, tile_rank};
        use contract::screen::{Badge, BadgeKind, Tile};
        use contract::{TitleKey, TitleKind};

        let make_tile = |id: u32, name: &str, percent: Option<u32>, rank: Option<u32>| Tile {
            title: TitleKey::new(TitleKind::Movie, id).expect("valid title key"),
            name: name.to_owned(),
            images: Vec::new(),
            episode: None,
            percent,
            card: None,
            badges: rank
                .map(|r| Badge {
                    kind: BadgeKind::Ranked,
                    rank: Some(r),
                })
                .into_iter()
                .collect(),
            tags: Vec::new(),
        };
        let make_section = |id: &str, tiles: Vec<Tile>| Section {
            id: id.to_owned(),
            title: Some(id.to_owned()),
            kind: SectionKind::Row,
            tiles,
            cursor: None,
            notice: None,
        };

        // 1. Section reconciliation: removing a tile from My List / updating Continue Watching
        //    under the same page stamp bumps ONLY that section's generation while untouched rows
        //    keep their exact generation (even when the page stamp is pinned behind a title modal).
        let mut s_gen = 0_u64;
        let t1 = make_tile(1, "Alpha", Some(40), None);
        let t2 = make_tile(2, "Beta", None, None);
        let t3 = make_tile(3, "Gamma", None, None);
        let initial = reconcile_generations(
            &[],
            &mut s_gen,
            vec![
                (
                    ("stamp".to_owned(), "continue".to_owned()),
                    (0_usize, make_section("continue", vec![t1.clone()])),
                ),
                (
                    ("stamp".to_owned(), "mylist".to_owned()),
                    (
                        1_usize,
                        make_section("mylist", vec![t2.clone(), t3.clone()]),
                    ),
                ),
                (
                    ("stamp".to_owned(), "popular".to_owned()),
                    (2_usize, make_section("popular", vec![t3.clone()])),
                ),
            ],
        );
        let t1_progressed = make_tile(1, "Alpha", Some(75), None);
        let updated = reconcile_generations(
            &initial,
            &mut s_gen,
            vec![
                (
                    ("stamp".to_owned(), "continue".to_owned()),
                    (0_usize, make_section("continue", vec![t1_progressed])),
                ),
                (
                    ("stamp".to_owned(), "mylist".to_owned()),
                    (1_usize, make_section("mylist", vec![t3.clone()])),
                ),
                (
                    ("stamp".to_owned(), "popular".to_owned()),
                    (2_usize, make_section("popular", vec![t3.clone()])),
                ),
            ],
        );
        assert_ne!(
            updated[0].rev, initial[0].rev,
            "Continue Watching progress change must bump generation"
        );
        assert_ne!(
            updated[1].rev, initial[1].rev,
            "My List removal must bump generation"
        );
        assert_eq!(
            updated[2].rev, initial[2].rev,
            "Unchanged Popular row must keep its generation and DOM"
        );

        // 2. Tile reconciliation inside a Ranked row: reordering changes implicit rank -> bumps
        //    only tiles whose rank or content changed; unchanged tiles keep their generation.
        let mut t_gen = 0_u64;
        let a = make_tile(10, "One", None, None);
        let b = make_tile(20, "Two", None, None);
        let c = make_tile(30, "Three", None, None);
        let ranked_before = reconcile_generations(
            &[],
            &mut t_gen,
            vec![a.clone(), b.clone(), c.clone()]
                .into_iter()
                .enumerate()
                .map(|(i, t)| (t.title, (tile_rank(true, i, &t), false, t)))
                .collect(),
        );
        // Swap #1 and #2 while #3 stays at rank 3 untouched
        let ranked_after = reconcile_generations(
            &ranked_before,
            &mut t_gen,
            vec![b, a, c]
                .into_iter()
                .enumerate()
                .map(|(i, t)| (t.title, (tile_rank(true, i, &t), false, t)))
                .collect(),
        );
        assert_ne!(
            ranked_after[0].rev, ranked_before[1].rev,
            "Tile moving from rank 2 to rank 1 must redraw"
        );
        assert_ne!(
            ranked_after[1].rev, ranked_before[0].rev,
            "Tile moving from rank 1 to rank 2 must redraw"
        );
        assert_eq!(
            ranked_after[2].rev, ranked_before[2].rev,
            "Tile staying at rank 3 with identical content must keep its element"
        );
    }

    #[test]
    fn rows_needed_covers_tall_zoomed_phone_and_heroless_viewports_at_rest() {
        use super::{INITIAL_ROWS, rows_needed};

        // Home at 1440x900 with hero stays lean (3 rows) on initial load.
        assert_eq!(rows_needed(0.0, 1440.0, 900.0, true), INITIAL_ROWS);
        // Hero-less pages (New, genre) at 1440x900 need more than 3 rows to fill the viewport.
        assert!(rows_needed(0.0, 1440.0, 900.0, false) >= 5);
        // Tall desktop monitor (2560x1440) without hero.
        assert!(rows_needed(0.0, 2560.0, 1440.0, false) >= 6);
        // Portrait phone (390x844) without hero (~150px row pitch fits >5 rows).
        assert!(rows_needed(0.0, 390.0, 844.0, false) >= 6);
        // 1440x900 at 50% browser zoom (2880x1800 CSS viewport) without hero.
        assert!(rows_needed(0.0, 2880.0, 1800.0, false) >= 7);
        // Scrolling down increases revealed rows monotonically.
        assert!(rows_needed(1200.0, 1440.0, 900.0, true) > rows_needed(0.0, 1440.0, 900.0, true));
    }
}
