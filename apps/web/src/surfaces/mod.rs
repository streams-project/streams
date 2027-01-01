//! The screens. The core says which one shows; each draws what `Shared` holds.

mod age;
mod browse;
mod door;
mod empty;
mod focus;
mod glow;
mod help;
mod icons;
mod notifications;
mod ops;
mod peek;
mod privacy;
mod profile;
mod report;
mod search;
mod settings;
pub mod sizes;
mod title;
mod watch;
pub mod words;

use contract::address;
use contract::core_msg::{PlayState, Target};
use contract::screen::{Image, ImageRole, ScreenName};
use contract::{EpisodeRef, TitleKey};
use leptos::prelude::*;

use crate::host;
use crate::ports::address as port_address;
use crate::state::{Shared, says_trouble_itself};

/// Listen to the window for as long as the surface that asks is on the page.
///
/// `window_event_listener` listens until it is told to stop, whoever asked and whether or not they
/// are still there. A listener left behind by a page that has gone reads that page's own signals on
/// the next key or scroll, and reading a signal that has gone stops the whole app.
pub fn on_window<E>(event: E, heard: impl Fn(E::EventType) + 'static)
where
    E: leptos::ev::EventDescriptor + 'static,
    E::EventType: wasm_bindgen::JsCast,
{
    let listening = window_event_listener(event, heard);
    on_cleanup(move || listening.remove());
}

/// The address of a title's page. Film and series ids overlap, so the kind stays in the address
/// (`contract::address::TITLE`). The phone's `streams.shared.titleAddress`.
pub fn title_address(title: TitleKey) -> String {
    format!("{}{}-{}", address::TITLE, title.kind().word(), title.id())
}

/// The address that plays a title, and an episode of it where one is named: an episode has no id of
/// its own, so it is the season and the number (`contract::address::WATCH`).
pub fn watch_address(title: TitleKey, episode: Option<&EpisodeRef>) -> String {
    let (kind, id) = (title.kind().word(), title.id());
    match episode {
        Some(episode) => format!(
            "{}{kind}/{id}/{}/{}",
            address::WATCH,
            episode.season,
            episode.episode
        ),
        None => format!("{}{kind}/{id}", address::WATCH),
    }
}

/// Allow only relative site paths and http(s) URLs without control characters or quote injection.
#[must_use]
pub fn safe_image_url(url: &str) -> Option<&str> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '\'' | '"' | '\\' | '<' | '>'))
    {
        return None;
    }
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return Some(trimmed);
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return Some(trimmed);
    }
    None
}

/// Pick the best safe image URL and matched role for a drawn width in physical pixels
/// (`target_px` = layout CSS width * device pixel ratio).
///
/// Selects the first preferred role that has at least one safe URL. Within that role, returns the
/// narrowest image whose `width >= target_px`; if none is wide enough, returns the widest; if none
/// carries a `width`, returns the first.
#[must_use]
pub fn image_for_width(
    images: &[Image],
    roles: &[ImageRole],
    target_px: u32,
) -> Option<(String, ImageRole)> {
    roles.iter().find_map(|role| {
        let mut first: Option<&str> = None;
        let mut narrowest_enough: Option<(u32, &str)> = None;
        let mut widest: Option<(u32, &str)> = None;
        for image in images.iter().filter(|image| image.role == *role) {
            let Some(url) = safe_image_url(&image.url) else {
                continue;
            };
            if first.is_none() {
                first = Some(url);
            }
            if let Some(w) = image.width.filter(|&w| w > 0) {
                if w >= target_px && narrowest_enough.is_none_or(|(best, _)| w < best) {
                    narrowest_enough = Some((w, url));
                }
                if widest.is_none_or(|(best, _)| w > best) {
                    widest = Some((w, url));
                }
            }
        }
        let chosen = narrowest_enough.or(widest).map(|(_, url)| url).or(first)?;
        Some((chosen.to_owned(), *role))
    })
}

/// The widest safe image URL (or first when widths are absent) and its matched role, in caller
/// preference order. Used for large surfaces (hero, title header, player) that always keep full
/// resolution.
#[must_use]
pub fn image_with_role(images: &[Image], roles: &[ImageRole]) -> Option<(String, ImageRole)> {
    image_for_width(images, roles, u32::MAX)
}

/// The pictures a wide card may show, the best first. None of the wide ones carries the title's
/// name: the card draws its lettering, always in the same place.
pub const CARD_ROLES: [ImageRole; 3] = [ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster];

/// Whether a picture of this role already says which title it is of.
#[must_use]
pub const fn says_its_name(role: ImageRole) -> bool {
    matches!(role, ImageRole::Poster)
}

fn reveal_pair_if_complete(
    pair_ref: NodeRef<leptos::html::Span>,
    backdrop_ref: NodeRef<leptos::html::Img>,
    logo_ref: NodeRef<leptos::html::Img>,
) {
    let Some(pair) = pair_ref.get_untracked() else {
        return;
    };
    let complete = |image: web_sys::HtmlImageElement| image.complete() && image.natural_width() > 0;
    if backdrop_ref.get_untracked().is_some_and(complete)
        && logo_ref.get_untracked().is_some_and(complete)
    {
        // Direct class update so cached pairs paint on the first frame without waiting on
        // a reactive Effect, decode promise, or macrotask load event.
        let _ = pair.set_attribute("class", "card-pair ready");
    }
}

struct SyncRef<E: leptos::html::ElementType> {
    node: NodeRef<E>,
    pair_ref: NodeRef<leptos::html::Span>,
    backdrop_ref: NodeRef<leptos::html::Img>,
    logo_ref: NodeRef<leptos::html::Img>,
    after_microtask: bool,
}

impl<E: leptos::html::ElementType> Clone for SyncRef<E> {
    fn clone(&self) -> Self {
        Self {
            node: self.node,
            pair_ref: self.pair_ref,
            backdrop_ref: self.backdrop_ref,
            logo_ref: self.logo_ref,
            after_microtask: self.after_microtask,
        }
    }
}

impl<E> leptos::tachys::html::node_ref::NodeRefContainer<E> for SyncRef<E>
where
    E: leptos::html::ElementType + 'static,
    E::Output: 'static,
    NodeRef<E>: leptos::tachys::html::node_ref::NodeRefContainer<E>,
{
    fn load(self, el: &web_sys::Element) {
        self.node.load(el);
        let (pair_ref, backdrop_ref, logo_ref) = (self.pair_ref, self.backdrop_ref, self.logo_ref);
        reveal_pair_if_complete(pair_ref, backdrop_ref, logo_ref);
        if self.after_microtask {
            wasm_bindgen_futures::spawn_local(async move {
                // HTML "update the image data" populates `complete` and `naturalWidth` from
                // the memory cache in a stable-state microtask after `src` is set; re-checking
                // on the following microtask reveals cached pairs before the first frame paints.
                let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(
                    &wasm_bindgen::JsValue::UNDEFINED,
                ))
                .await;
                reveal_pair_if_complete(pair_ref, backdrop_ref, logo_ref);
            });
        }
    }
}

/// The two files of a chosen card are revealed by the same state change. Both elements occupy
/// their final boxes while loading so the browser can load near rows without shifting layout.
#[component]
pub(super) fn ChosenCard(
    card: contract::screen::CardArt,
    name: String,
    pixels: u32,
    loading: &'static str,
    #[prop(default = "auto")] priority: &'static str,
    #[prop(optional)] fallback_pixels: Option<u32>,
) -> impl IntoView {
    let picks = |pixels| {
        let select = |role, pixels| {
            card.compact_url(role, pixels)
                .filter(|url| safe_image_url(url).is_some())
                .or_else(|| image_for_width(&card.images, &[role], pixels).map(|(url, _)| url))
        };
        let picture = select(ImageRole::Backdrop, pixels)?;
        let lettering_px = (u64::from(pixels) * u64::from(card.wide)).div_ceil(1000);
        let logo = select(
            ImageRole::Logo,
            u32::try_from(lettering_px).unwrap_or(u32::MAX),
        )?;
        Some((picture, logo))
    };
    let chosen = picks(pixels);
    let fallback = fallback_pixels
        .and_then(picks)
        .filter(|urls| Some(urls) != chosen.as_ref());
    let chosen_failed = RwSignal::new(chosen.is_none());
    let fallback_failed = RwSignal::new(fallback.is_none());
    let style = format!(
        "left:{}%;top:{}%;width:{}%;height:{}%",
        f64::from(card.left) / 10.0,
        f64::from(card.top) / 10.0,
        f64::from(card.wide) / 10.0,
        f64::from(card.high) / 10.0
    );
    let white = card.white == Some(true);
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let filter = format!(
        "card-text-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let filter_ref = format!("url(#{filter})");
    view! {
        <span class="chosen-card" aria-hidden="true">
            {white.then(|| view! {
                <svg class="card-mask-def" width="0" height="0">
                    <filter id=filter color-interpolation-filters="sRGB">
                        <feFlood flood-color="var(--text)"></feFlood>
                        <feComposite in2="SourceAlpha" operator="in"></feComposite>
                    </filter>
                </svg>
            })}
            {[(fallback, fallback_failed), (chosen, chosen_failed)].into_iter().filter_map(|(urls, failed)| {
                let (picture, logo) = urls?;
                let pair_ref = NodeRef::<leptos::html::Span>::new();
                let backdrop_ref = NodeRef::<leptos::html::Img>::new();
                let logo_ref = NodeRef::<leptos::html::Img>::new();
                let style = style.clone();
                let filter_style = white.then(|| filter_ref.clone());
                Some(view! {
                    <span class="card-pair" node_ref=SyncRef {
                        node: pair_ref, pair_ref, backdrop_ref, logo_ref, after_microtask: false
                    }>
                        <img class="card-img" alt="" loading=loading fetchpriority=priority decoding="async"
                            on:load=move |_| reveal_pair_if_complete(pair_ref, backdrop_ref, logo_ref)
                            on:error=move |_| failed.set(true) src=picture
                            node_ref=SyncRef {
                                node: backdrop_ref, pair_ref, backdrop_ref, logo_ref, after_microtask: false
                            }/>
                        <img class="card-lettering" alt="" loading=loading fetchpriority=priority decoding="async"
                            style=style style:filter=filter_style
                            on:load=move |_| reveal_pair_if_complete(pair_ref, backdrop_ref, logo_ref)
                            on:error=move |_| failed.set(true) src=logo
                            node_ref=SyncRef {
                                node: logo_ref, pair_ref, backdrop_ref, logo_ref, after_microtask: true
                            }/>
                    </span>
                })
            }).collect_view()}
            {move || (chosen_failed.get() && fallback_failed.get())
                .then(|| view! { <span class="card-name chosen-card-name">{name.clone()}</span> })}
        </span>
    }
}

/// Reactive viewport CSS width and device pixel ratio, updated when the window resizes or moves
/// to another screen density so right-sized images track the display without reloads.
#[derive(Clone, Copy)]
pub struct DisplayMetrics(RwSignal<(f64, f64)>);

fn read_display_metrics() -> (f64, f64) {
    let Some(window) = web_sys::window() else {
        return (1440.0, 2.0);
    };
    let vw = window
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1440.0);
    let dpr = window.device_pixel_ratio();
    let dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    };
    (vw, dpr)
}

impl DisplayMetrics {
    pub fn new() -> Self {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::prelude::Closure;

        let signal = RwSignal::new(read_display_metrics());
        let refresh = move || {
            let next = read_display_metrics();
            if signal.try_get_untracked() != Some(next) {
                let _ = signal.try_set(next);
            }
        };
        on_window(leptos::ev::resize, move |_| refresh());
        // Moving a window between 1x and 2x monitors can change `devicePixelRatio` without
        // firing `resize`; re-arm a `matchMedia` resolution query whenever DPR changes.
        let listener = StoredValue::new_local(
            None::<(web_sys::MediaQueryList, Closure<dyn FnMut(web_sys::Event)>)>,
        );
        Effect::new(move |_| {
            let (_, dpr) = signal.get();
            listener.update_value(|slot| {
                if let Some((mql, cb)) = slot.take() {
                    let _ = mql
                        .remove_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
                }
                if let Some(window) = web_sys::window()
                    && let Ok(Some(mql)) = window.match_media(&format!("(resolution: {dpr}dppx)"))
                {
                    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| refresh());
                    let _ =
                        mql.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
                    *slot = Some((mql, cb));
                }
            });
        });
        on_cleanup(move || {
            let _ = listener.try_update_value(|slot| {
                if let Some((mql, cb)) = slot.take() {
                    let _ = mql
                        .remove_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
                }
            });
        });
        Self(signal)
    }
}

/// Current reactive `(viewport_css_width, device_pixel_ratio)`.
#[must_use]
pub fn display_metrics() -> (f64, f64) {
    use_context::<DisplayMetrics>()
        .and_then(|m| m.0.try_get())
        .unwrap_or_else(read_display_metrics)
}

/// Physical pixel width a box of `css_wide` CSS pixels occupies at `dpr`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn drawn_px(css_wide: f64, dpr: f64) -> u32 {
    (css_wide.max(1.0) * dpr.max(1.0)).ceil() as u32
}

/// The width a picture should have for a box of `css_wide` at `dpr`: a quarter more than is drawn.
///
/// The picture host makes its smaller files with a strong compression, so a file as wide as its box
/// looks soft. Measured on 12 pictures against their originals: 0.960 alike with no spare pixels,
/// 0.982 with a file half as wide again.
#[must_use]
pub fn picture_px(css_wide: f64, dpr: f64) -> u32 {
    let drawn = drawn_px(css_wide, dpr);
    drawn.saturating_add(drawn.div_ceil(4))
}

fn page_margin(vw: f64) -> f64 {
    if vw < 600.0 {
        24.0
    } else if vw < 1280.0 {
        36.0
    } else if vw < 1600.0 {
        48.0
    } else {
        60.0
    }
}

/// CSS width of a standard browse row tile at viewport width `vw`, matching `style.css`.
#[must_use]
pub fn row_tile_css_wide(vw: f64) -> f64 {
    let margin = page_margin(vw);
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
    ((vw - 2.0 * margin - (across - 1.0) * 8.0) / across).max(80.0)
}

/// CSS width of a search / grid tile at viewport width `vw`, matching `.grid.found` in `style.css`.
#[must_use]
pub fn grid_tile_css_wide(vw: f64) -> f64 {
    let margin = page_margin(vw);
    let across = if vw < 600.0 {
        2.0
    } else if vw < 960.0 {
        3.0
    } else if vw < 1280.0 {
        4.0
    } else if vw < 1920.0 {
        5.0
    } else {
        6.0
    };
    ((vw - 2.0 * margin - (across - 1.0) * 8.0) / across).max(80.0)
}

/// CSS width of the title details pop-up at viewport width `vw`, matching `.panel` in `style.css`.
#[must_use]
pub fn panel_css_wide(vw: f64) -> f64 {
    if vw >= 960.0 {
        (vw - 96.0).min(930.0)
    } else {
        (vw - 32.0).clamp(160.0, 860.0)
    }
}

/// CSS width of a "More Like This" tile inside the details panel at viewport width `vw`.
#[must_use]
pub fn like_tile_css_wide(vw: f64) -> f64 {
    if vw < 600.0 {
        ((vw - 48.0 - 16.0) / 2.0).max(80.0)
    } else if vw < 960.0 {
        ((panel_css_wide(vw) - 64.0 - 16.0) / 3.0).max(120.0)
    } else {
        ((panel_css_wide(vw) - 96.0 - 32.0) / 3.0).max(120.0)
    }
}

/// CSS width of an episode thumbnail inside the details panel at viewport width `vw`.
#[must_use]
pub fn episode_thumb_css_wide(vw: f64) -> f64 {
    if vw < 600.0 {
        112.0
    } else if vw < 960.0 {
        144.0
    } else {
        136.0
    }
}

/// The brand's name, as the server states it.
pub fn brand_name(shared: Shared) -> String {
    shared
        .hello
        .with(|hello| hello.as_ref().map(|hello| hello.brand.name.clone()))
        .unwrap_or_default()
}

/// The label a notice falls back to when the one it names has no words on this server. It is a
/// label and not a sentence: this file held an English sentence until 2026-11-12, which was the one
/// place in the surfaces where the product spoke for itself instead of reading `strings/`.
const FAILED: &str = "problem-failed";

/// The text of a label, as the server states it, or `None` where this server has no such label.
/// A screen whose whole point is the words - the search with no matches - draws nothing rather
/// than invent them.
pub fn maybe_text(shared: Shared, label: &str) -> Option<String> {
    let text = shared.strings.with(|strings| strings.get(label).cloned())?;
    Some(
        shared
            .hello
            .with(|hello| hello.as_ref().map(|hello| hello.brand.fill(&text)))
            .unwrap_or(text),
    )
}

/// The text of a label, as the server states it, or nothing at all.
///
/// Empty rather than English: a control with no words is reached by its own `aria-label`, and a
/// line of text with no words draws nothing, which is what every caller here does with it.
pub fn label_text(shared: Shared, label: &str) -> String {
    maybe_text(shared, label).unwrap_or_default()
}

/// Concrete reactive text closure for a static string key, sharing a single monomorphized type
/// across every surface instead of generating a distinct `tachys` view/attribute specialization
/// per call site.
pub fn txt(shared: Shared, label: &'static str) -> impl Fn() -> String + Copy + Send + Sync {
    move || label_text(shared, label)
}

/// A page the core named but this surface has nothing to draw for: its heading, the line under it,
/// and the way home when recovery is a navigation.
#[component]
fn Message(label: &'static str, #[prop(default = true)] home: bool) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let help = format!("{label}.help");
    view! {
        <div class="message">
            <h1>{move || label_text(shared, label)}</h1>
            <p>{move || label_text(shared, &help)}</p>
            {home.then(|| view! {
                <a
                    class="solid"
                    href=address::HOME
                    on:click=move |event| {
                        event.prevent_default();
                        host::go(address::HOME);
                    }
                >
                    {txt(shared, "nav.home")}
                </a>
            })}
        </div>
    }
}

/// The words of the notice that is up.
fn notice_words(shared: Shared) -> Option<String> {
    let notice = shared.notice.get()?;
    if !notice.text.is_empty() {
        return Some(notice.text);
    }
    maybe_text(shared, &notice.label).or_else(|| maybe_text(shared, FAILED))
}

/// What the core wants said, over whatever page is up.
///
/// `role="status"` with `aria-live="polite"` so a reader is told without being interrupted: the
/// notice arrives on its own, not from anything the viewer just pressed, and a bar that appears
/// silently is a bar a person who cannot see it never learns about.
#[component]
fn NoticeBar() -> impl IntoView {
    let shared = expect_context::<Shared>();
    move || {
        let said_there = shared.route.with(|route| {
            route
                .as_ref()
                .is_some_and(|route| says_trouble_itself(route.target))
        });
        if said_there {
            return None;
        }
        // The player's own card gives the reason a title does not play.
        let on_the_card = shared.route.with(|route| {
            route
                .as_ref()
                .is_some_and(|route| route.target == Target::Watch)
        }) && shared.play.with(|play| {
            play.as_ref()
                .is_some_and(|play| play.state == PlayState::Failed)
        });
        if on_the_card {
            return None;
        }
        let text = notice_words(shared)?;
        let on_watch = shared.route.with(|route| {
            route
                .as_ref()
                .is_some_and(|route| route.target == Target::Watch)
        });
        Some(view! {
            <div class="notice" class:notice-watch=on_watch role="status" aria-live="polite">
                <span>{text}</span>
                <button
                    class="plain"
                    aria-label=txt(shared, "say.close")
                    on:click=move |_| shared.notice.set(None)
                >
                    {txt(shared, "say.close")}
                </button>
            </div>
        })
    }
}

/// What a page draws while it is waiting: the reference's placeholder rows, as the phone draws
/// them. `super::empty` carries the measurements.
#[component]
fn Waiting() -> impl IntoView {
    view! { <main class="page"><empty::WaitingRows/></main> }
}

/// Top-level page shell. Keeping every browse destination and title modal under one `Browse` shell
/// avoids unmounting and recreating the entire browse DOM tree when switching tabs or opening a
/// title dialog over the page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PageShell {
    Waiting,
    Start,
    SignIn,
    Profiles,
    Activate,
    Watch,
    Notifications,
    Settings,
    Help,
    NotFound,
    Upgrade,
    Browse,
}

/// The page.
#[component]
pub fn App() -> impl IntoView {
    let shared = Shared::new();
    provide_context(shared);
    provide_context(DisplayMetrics::new());
    provide_context(door::Way::new());
    provide_context(RwSignal::new(None::<door::Arrival>));
    door::read_faces(shared);
    Effect::new(move |_| host::start(shared));
    let is_ops = Memo::new(move |_| shared.path.with(|path| port_address::is_ops_path(path)));
    let shell = Memo::new(move |_| {
        shared.route.with(|route| match route.as_ref() {
            None => PageShell::Waiting,
            Some(r) => match (r.target, r.screen) {
                (Target::Wait, _) => PageShell::Waiting,
                (Target::Start, _) => PageShell::Start,
                (Target::SignIn, _) => PageShell::SignIn,
                (Target::Profiles, _) => PageShell::Profiles,
                (Target::Activate, _) => PageShell::Activate,
                (Target::Watch, _) => PageShell::Watch,
                // The notices page is a page of its own and not a page of rows: it reads
                // `/v1/notifications`, which no screen route builds. The phone picks it out of
                // `Target.SCREEN` the same way (`apps/android/surfaces/phone/.../app/Root.kt:69-70`).
                (Target::Screen, Some(ScreenName::Notifications)) => PageShell::Notifications,
                (Target::Screen, Some(ScreenName::Settings)) => PageShell::Settings,
                (Target::Screen, Some(ScreenName::Help)) => PageShell::Help,
                (Target::NotFound, _) => PageShell::NotFound,
                (Target::Upgrade, _) => PageShell::Upgrade,
                _ => PageShell::Browse,
            },
        })
    });
    let screen = move || {
        if is_ops.get() {
            return view! { <ops::Ops/> }.into_any();
        }
        match shell.get() {
            PageShell::Waiting => view! { <Waiting/> }.into_any(),
            PageShell::Start => view! { <door::Landing/> }.into_any(),
            PageShell::SignIn => view! { <door::SignIn/> }.into_any(),
            PageShell::Profiles => view! { <door::Profiles/> }.into_any(),
            PageShell::Activate => view! { <door::Activate/> }.into_any(),
            PageShell::Watch => view! { <watch::Watch/> }.into_any(),
            PageShell::Notifications => view! { <notifications::Notices/> }.into_any(),
            PageShell::Settings => view! { <settings::Settings/> }.into_any(),
            PageShell::Help => view! { <help::Help/> }.into_any(),
            PageShell::NotFound => view! { <Message label="problem.not_found"/> }.into_any(),
            PageShell::Upgrade => {
                view! { <Message label="problem.upgrade" home=false/> }.into_any()
            }
            PageShell::Browse => view! { <browse::Browse/> }.into_any(),
        }
    };
    let title_open = RwSignal::new(false);
    // Keep underlying pages unreachable to keyboard, pointer and assistive tech while a modal sits
    // over them.
    let behind_inert = Memo::new(move |_| !is_ops.get() && (shared.gate.get() || title_open.get()));
    view! {
        <NoticeBar/>
        <div class="modal-host" inert=move || behind_inert.get()>{screen}</div>
        {move || (!is_ops.get()).then(|| view! {
            <div class="modal-host" inert=move || shared.gate.get()>
                <title::Details modal_open=title_open/>
            </div>
        })}
        {move || (!is_ops.get() && shared.gate.get()).then(|| view! { <door::Profiles/> })}
    }
}

/// What a test may read off this repository, which is the only place a measured number's own
/// derivation is written down.
///
/// The model is `apps/android/surfaces/phone/src/test/kotlin/streams/phone/Sources.kt`, and it says
/// what this costs: a test coupled to the written form of another family's source. That is the
/// point. A number this surface took from the phone is checked against the phone, so the day one
/// of them moves the other fails, which is the only kind of check worth having on a number copied
/// between two platforms.
#[cfg(test)]
pub mod tests_support {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// The repository, found by walking up: a test's working folder is not promised.
    pub fn repo_root() -> PathBuf {
        let mut here: Option<&Path> = Some(Path::new(env!("CARGO_MANIFEST_DIR")));
        while let Some(folder) = here {
            if folder.join("strings/en.json").is_file() {
                return folder.to_path_buf();
            }
            here = folder.parent();
        }
        panic!("no strings/en.json above {}", env!("CARGO_MANIFEST_DIR"));
    }

    /// One file of this repository, as text.
    pub fn source(relative: &str) -> String {
        let path = repo_root().join(relative);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} is not readable", path.display()))
    }

    /// The same text with every `/* ... */` as one space, so a scan for a rule cannot match the
    /// prose about the rule.
    ///
    /// Not tidiness. On 2026-11-13 a comment written above the age block spelled a tone's class,
    /// and the scan below went on passing after the rule itself was renamed, because `contains`
    /// cannot tell a rule from a sentence about one. `mod.rs::flat` strips line comments for the
    /// same reason; CSS has only the block form. An unterminated comment swallows the rest, which
    /// is what a browser does with it too.
    pub fn without_css_comments(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("/*") {
            out.push_str(&rest[..at]);
            out.push(' ');
            match rest[at + 2..].find("*/") {
                Some(end) => rest = &rest[at + 2 + end + 2..],
                None => return out,
            }
        }
        out.push_str(rest);
        out
    }

    /// Every word the English strings file has.
    pub fn english() -> BTreeMap<String, String> {
        serde_json::from_str(&source("strings/en.json")).expect("strings/en.json reads")
    }

    /// The same text with every run of whitespace, and every `*` a doc comment puts at the start of
    /// a line, as one space.
    ///
    /// So a shape may be written as one line here and matched against a sentence that another
    /// file's doc comment wrapped over three. `Sources.kt:withoutComments` exists for the same
    /// reason on the phone: a scan that does not do this reads half a chain and reports the rest
    /// missing, which it did, on fourteen of them.
    /// A gap at the start or the end counts, and stays one space: the pieces of a shape are
    /// flattened by this same function, and a piece that ended in a space and lost it would stop
    /// matching the text it was written against.
    ///
    /// The marker a comment repeats at the start of each of its lines goes too - `//` for a run of
    /// line comments and `*` for a block - so a derivation written as prose over three lines is one
    /// sentence here. Only at the start of a line, so the `*` of a CSS multiplication stays where
    /// it is and a shape may name it.
    #[must_use]
    pub fn flat(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut gap = text.starts_with(char::is_whitespace);
        for line in text.lines() {
            let bare = line.trim_start();
            let body = bare
                .strip_prefix("//")
                .or_else(|| bare.strip_prefix('*'))
                .unwrap_or(bare);
            for mark in body.chars() {
                if mark.is_whitespace() {
                    gap = true;
                    continue;
                }
                if gap {
                    out.push(' ');
                }
                gap = false;
                out.push(mark);
            }
            gap = true;
        }
        // An empty piece stays empty, so a shape may end with one and mean "and then anything".
        if !text.is_empty() && text.ends_with(char::is_whitespace) {
            out.push(' ');
        }
        out
    }

    /// The numbers a shape names: `parts` are its literal pieces, in order, with one number between
    /// each neighbouring pair, so `n` numbers need `n + 1` parts. Both sides are flattened first.
    ///
    /// The shape must occur exactly once. Every number these tests hold is written once, so a shape
    /// that matches twice means it has been copied, which is the drift the test is for: finding two
    /// is a failure and not a choice of which to read. The model, and the reason for the shape
    /// rather than a bare marker, is `Sources.kt:theOne` and the patterns in `NumbersTest.kt`,
    /// which carry the text between two numbers for exactly this.
    pub fn numbers(parts: &[&str], text: &str, what: &str) -> Vec<f64> {
        assert!(
            parts.len() >= 2,
            "{what}: a shape needs a piece on each side"
        );
        let flat_text = flat(text);
        let pieces: Vec<String> = parts.iter().map(|part| flat(part)).collect();
        let mut found: Vec<Vec<f64>> = Vec::new();
        let marks: Vec<char> = flat_text.chars().collect();
        for start in 0..marks.len() {
            if let Some(read) = read_shape(&pieces, &marks, start) {
                found.push(read);
            }
        }
        assert_eq!(
            found.len(),
            1,
            "{what}: expected one {pieces:?}, found {}",
            found.len()
        );
        found.into_iter().next().expect("one match")
    }

    fn read_shape(pieces: &[String], marks: &[char], start: usize) -> Option<Vec<f64>> {
        let mut at = start;
        let mut read = Vec::new();
        for (place, piece) in pieces.iter().enumerate() {
            let wanted: Vec<char> = piece.chars().collect();
            if marks.len() < at + wanted.len() || marks[at..at + wanted.len()] != wanted[..] {
                return None;
            }
            at += wanted.len();
            if place + 1 == pieces.len() {
                break;
            }
            // A number is a run of digits with at most one dot inside it, and an underscore
            // between digits is a separator both Kotlin and Rust allow: `10_000L` is one number.
            let from = at;
            let mut dotted = false;
            while at < marks.len() {
                let mark = marks[at];
                let joins = (mark == '.' && !dotted) || mark == '_';
                if mark.is_ascii_digit() {
                    at += 1;
                    continue;
                }
                if joins && at > from && marks.get(at + 1).is_some_and(char::is_ascii_digit) {
                    dotted |= mark == '.';
                    at += 1;
                    continue;
                }
                break;
            }
            if at == from {
                return None;
            }
            read.push(
                marks[from..at]
                    .iter()
                    .filter(|mark| **mark != '_')
                    .collect::<String>()
                    .parse()
                    .expect("digits parse"),
            );
        }
        Some(read)
    }

    /// The one number a shape names.
    pub fn one_number(parts: &[&str], text: &str, what: &str) -> f64 {
        numbers(parts, text, what)[0]
    }

    /// One section of a reference: from its heading to the next heading of the same depth.
    ///
    /// A shape has to match exactly once, and the web reference states the same
    /// kind of row twice over - once for the wide widths and once for the phone ones, under
    /// headings that differ only in the width they name. A row title's size, a tile at 570, a
    /// paging distance: each is read out of the section it is being asked about rather than out of
    /// the whole file, or the two readings collide and `numbers` refuses both.
    pub fn section(reference: &str, heading: &str) -> String {
        let at = reference
            .find(heading)
            .unwrap_or_else(|| panic!("{heading} has gone from the reference"));
        let rest = &reference[at + heading.len()..];
        let depth = heading
            .split(' ')
            .next()
            .expect("a heading opens with its hashes");
        let end = rest.find(&format!("\n{depth} ")).unwrap_or(rest.len());
        rest[..end].to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::{english, numbers, one_number, repo_root, source};

    /// Every field and every menu on every screen of this surface has words.
    ///
    /// The web half of what `apps/apple/Tests/Heard/Heard.swift` does on Apple and what
    /// `phone/src/test/kotlin/streams/phone/SpokenTest.kt` does on Android: a control a person
    /// cannot hear is a defect whatever else ships. There is nothing in `./check` that notices one
    /// on this surface, so this reads the source.
    ///
    /// A field is labelled when it carries `aria-label`, or `aria-labelledby`, or an `id` some
    /// `label for=` in the same file names. A `placeholder` is none of those and is not accepted: it
    /// is gone the moment anything is typed, no browser is obliged to expose it, and before
    /// 2026-11-12 it was the only thing eight of the nine fields on this surface had.
    #[test]
    fn every_field_and_menu_on_this_surface_has_words() {
        let mut unnamed: Vec<String> = Vec::new();
        for path in super::words::tests::rust_files(&repo_root().join("apps/web/src/surfaces")) {
            let text = std::fs::read_to_string(&path).expect("a surface reads");
            let name = path
                .file_name()
                .expect("a file name")
                .to_string_lossy()
                .to_string();
            for (tag, body) in tags(&text) {
                if !matches!(tag.as_str(), "input" | "select" | "img") {
                    continue;
                }
                let said = body.contains("aria-label")
                    || body.contains("aria-labelledby")
                    // A picture with an empty `alt` is a picture marked as a decoration, which is
                    // what the art inside a tile that already says the title's name is.
                    || (tag == "img" && body.contains("alt="))
                    || id_of(&body).is_some_and(|id| named_by(&text, &id));
                if !said {
                    unnamed.push(format!("{name}: <{tag} {}>", body.trim()));
                }
            }
        }
        assert_eq!(unnamed, Vec::<String>::new());
    }

    /// Every opening tag in a piece of this surface's source, as (its name, the rest of it).
    ///
    /// `view!` is HTML inside a macro, so a tag ends at the `>` that is not inside a brace: an
    /// attribute may carry a whole closure, `aria-label=move || label_text(shared, "x")`, and a
    /// scan that stopped at the first `>` would cut `||` in half.
    fn tags(text: &str) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let marks: Vec<char> = text.chars().collect();
        let mut at = 0;
        while at < marks.len() {
            if marks[at] != '<' || !marks.get(at + 1).is_some_and(char::is_ascii_lowercase) {
                at += 1;
                continue;
            }
            let from = at + 1;
            let mut end = from;
            while end < marks.len() && (marks[end].is_ascii_alphanumeric() || marks[end] == '-') {
                end += 1;
            }
            let tag: String = marks[from..end].iter().collect();
            let mut depth = 0_i32;
            let mut shut = end;
            while shut < marks.len() {
                match marks[shut] {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    '>' if depth == 0 => break,
                    _ => {}
                }
                shut += 1;
            }
            found.push((tag, marks[end..shut.min(marks.len())].iter().collect()));
            at = shut;
        }
        found
    }

    /// The `id` an opening tag carries, as written, so it can be looked for in a `for=`.
    fn id_of(body: &str) -> Option<String> {
        let at = body.find("id=")?;
        let rest = &body[at + 3..];
        let end = rest
            .find(|mark: char| mark.is_whitespace() || mark == '>' || mark == '/')
            .unwrap_or(rest.len());
        Some(rest[..end].to_owned())
    }

    /// True when some `for=` in this file names this id.
    ///
    /// The `for` has to be an attribute of its own, not the end of another word: a plain substring
    /// read accepted `data-for="search-field"`, and this test went on passing with the one label on
    /// the search page turned into a `div`. Found by breaking it on purpose on 2026-11-12.
    fn named_by(text: &str, id: &str) -> bool {
        let wanted = format!("for={id}");
        text.match_indices(&wanted).any(|(at, _)| {
            at == 0
                || text[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|mark| mark.is_whitespace() || mark == '<')
        })
    }

    #[test]
    fn the_tag_reader_keeps_a_closure_inside_the_tag_it_belongs_to() {
        let text = "<input id=\"a\" aria-label=move || words(1 > 0)/>\n<p>x</p>";
        let read = tags(text);
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].0, "input");
        assert!(read[0].1.contains("aria-label"), "{:?}", read[0].1);
        assert_eq!(read[1].0, "p");
        // The id comes back as written, quotes and all, which is how a `for=` writes it too.
        assert_eq!(id_of(&read[0].1).as_deref(), Some("\"a\""));
        assert_eq!(id_of("type=\"search\""), None);
        // A `for` is an attribute of its own and not the end of another word.
        assert!(named_by("<label for=\"a\">x</label>", "\"a\""));
        assert!(named_by("for=\"a\"", "\"a\""));
        assert!(!named_by("<div data-for=\"a\">x</div>", "\"a\""));
        assert!(!named_by("<label for=\"b\">x</label>", "\"a\""));
    }

    /// Every screen of this surface is reachable without a mouse: the two that cover the page
    /// answer Escape, and the player answers the keys the phone's player answers.
    #[test]
    fn what_covers_the_page_can_be_closed_from_a_keyboard() {
        for (file, what) in [
            ("title.rs", "the details panel"),
            ("browse.rs", "a row opened whole"),
            ("watch.rs", "the player"),
        ] {
            let text = source(&format!("apps/web/src/surfaces/{file}"));
            assert!(
                text.contains("leptos::ev::keydown") && text.contains("\"Escape\""),
                "{what} does not answer Escape"
            );
        }
    }

    #[test]
    fn the_reader_takes_the_numbers_a_shape_of_source_states() {
        let text = "private val BarHigh = 30.8.dp\nprivate const val WAITING_ROWS = 4\n";
        // A number ending on a full stop keeps its digits and loses the stop, which is what
        // `30.8.dp` is: a decimal and then a member.
        assert_eq!(one_number(&["BarHigh = ", ".dp"], text, "the bar"), 30.8);
        assert_eq!(
            one_number(&["WAITING_ROWS = ", "\n"], text, "the rows"),
            4.0
        );
        // A separator between the thousands is part of the number, not the end of it.
        assert_eq!(
            one_number(
                &["SEEK_MS = ", "L"],
                "const val SEEK_MS = 10_000L",
                "a step"
            ),
            10_000.0
        );
        // A sentence of a doc comment, wrapped over two lines with its asterisk between them.
        let wrapped = "the bar runs y 1543-1621, which is 79 px,\n * and x 31-1048";
        assert_eq!(
            numbers(
                &["runs y ", "-", ", which is ", " px, and x ", "-", ""],
                wrapped,
                "the bar's box"
            ),
            vec![1543.0, 1621.0, 79.0, 31.0, 1048.0]
        );
    }

    #[test]
    #[should_panic(expected = "expected one")]
    fn a_number_written_twice_is_a_failure_and_not_a_choice_of_which_to_read() {
        one_number(&["= ", "\n"], "a = 1\nb = 2\n", "two of them");
    }

    /// The pieces between the numbers are what make a shape one thing. Two numbers joined by
    /// something else are not the shape, so a derivation re-worded cannot go on passing.
    #[test]
    #[should_panic(expected = "found 0")]
    fn two_numbers_joined_by_something_else_are_not_the_shape() {
        numbers(
            &["y ", " + ", ""],
            "the bar runs y 1543-1621",
            "a wrong join",
        );
    }

    /// The labels this file names are labels the strings file has. The hole
    /// `phone/src/test/.../WordsTest.kt:12-16` was written against: nothing checked `en.json`
    /// against the code, so a label wired to a key no language carries drew nothing and passed
    /// every check.
    #[test]
    fn every_label_this_surface_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            super::FAILED,
            "nav.home",
            "say.close",
            "problem.not_found",
            "problem.not_found.help",
            "problem.upgrade",
            "problem.upgrade.help",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn safe_image_url_allows_only_safe_relative_and_http_urls() {
        assert_eq!(
            super::safe_image_url("/img/poster.jpg"),
            Some("/img/poster.jpg")
        );
        assert_eq!(
            super::safe_image_url("https://cdn.example/a.webp"),
            Some("https://cdn.example/a.webp")
        );
        assert_eq!(
            super::safe_image_url("http://127.0.0.1:8080/a.png"),
            Some("http://127.0.0.1:8080/a.png")
        );
        assert_eq!(super::safe_image_url("javascript:alert(1)"), None);
        assert_eq!(super::safe_image_url("data:image/svg+xml,<svg/>"), None);
        assert_eq!(super::safe_image_url("//evil.example/a.jpg"), None);
        assert_eq!(
            super::safe_image_url("https://a.example/x');color:red"),
            None
        );
        assert_eq!(super::safe_image_url("   "), None);
    }

    #[test]
    fn image_with_role_reports_the_matched_role_in_preference_order() {
        use contract::screen::{Image, ImageRole};

        let poster_only = vec![Image {
            role: ImageRole::Poster,
            url: String::from("/img/poster.jpg"),
            width: None,
        }];
        assert_eq!(
            super::image_with_role(
                &poster_only,
                &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster]
            ),
            Some((String::from("/img/poster.jpg"), ImageRole::Poster))
        );

        let both = vec![
            Image {
                role: ImageRole::Poster,
                url: String::from("/img/poster.jpg"),
                width: None,
            },
            Image {
                role: ImageRole::Backdrop,
                url: String::from("/img/backdrop.jpg"),
                width: None,
            },
        ];
        assert_eq!(
            super::image_with_role(
                &both,
                &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster]
            ),
            Some((String::from("/img/backdrop.jpg"), ImageRole::Backdrop))
        );
    }

    #[test]
    fn a_card_takes_the_clean_wide_picture_and_is_told_unless_a_poster_stands_in() {
        use contract::screen::{Image, ImageRole};

        let img = |role: ImageRole, url: &str, width: Option<u32>| Image {
            role,
            url: url.to_owned(),
            width,
        };
        let bare = vec![
            img(ImageRole::Poster, "/w342/p.jpg", None),
            img(ImageRole::Backdrop, "/w780/b.jpg", Some(780)),
            img(ImageRole::Backdrop, "/w500/b.jpg", Some(500)),
        ];
        let of = |images: &[Image], wide| {
            super::image_for_width(images, &super::CARD_ROLES, wide)
                .map(|(url, role)| (url, super::says_its_name(role)))
        };
        assert_eq!(of(&bare, 684), Some((String::from("/w780/b.jpg"), false)));
        assert_eq!(of(&bare, 342), Some((String::from("/w500/b.jpg"), false)));
        assert_eq!(
            of(&bare[..1], 684),
            Some((String::from("/w342/p.jpg"), true))
        );
    }

    #[test]
    fn image_for_width_picks_narrowest_covering_target_else_widest_else_first() {
        use contract::screen::{Image, ImageRole};

        let img = |role: ImageRole, url: &str, width: Option<u32>| Image {
            role,
            url: url.to_owned(),
            width,
        };
        let multi = vec![
            img(ImageRole::Backdrop, "/w1280/b.jpg", Some(1280)),
            img(ImageRole::Backdrop, "/w500/b.jpg", Some(500)),
            img(ImageRole::Backdrop, "/w780/b.jpg", Some(780)),
            img(ImageRole::Poster, "/w342/p.jpg", Some(342)),
        ];
        let roles = [ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster];

        // Narrowest >= target_px (order-independent)
        assert_eq!(
            super::image_for_width(&multi, &roles, 263),
            Some((String::from("/w500/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            super::image_for_width(&multi, &roles, 500),
            Some((String::from("/w500/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            super::image_for_width(&multi, &roles, 501),
            Some((String::from("/w780/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            super::image_for_width(&multi, &roles, 780),
            Some((String::from("/w780/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            super::image_for_width(&multi, &roles, 781),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // None wide enough -> widest
        assert_eq!(
            super::image_for_width(&multi, &roles, 2560),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // Large surfaces (`image_with_role`) always keep the widest
        assert_eq!(
            super::image_with_role(&multi, &roles),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // None has a width -> first safe image
        let no_width = vec![
            img(ImageRole::Backdrop, "javascript:alert(1)", None),
            img(ImageRole::Backdrop, "/first.jpg", None),
            img(ImageRole::Backdrop, "/second.jpg", None),
        ];
        assert_eq!(
            super::image_for_width(&no_width, &roles, 300),
            Some((String::from("/first.jpg"), ImageRole::Backdrop))
        );
        // Unsafe URL with ideal width is skipped
        let mixed_safety = vec![
            img(ImageRole::Backdrop, "javascript:evil", Some(500)),
            img(ImageRole::Backdrop, "/w780/safe.jpg", Some(780)),
        ];
        assert_eq!(
            super::image_for_width(&mixed_safety, &roles, 400),
            Some((String::from("/w780/safe.jpg"), ImageRole::Backdrop))
        );
        // 1440px row tile at 1x -> 263px (picks 500); at 2x -> 525px (picks 780)
        assert_eq!(super::drawn_px(super::row_tile_css_wide(1440.0), 1.0), 263);
        assert_eq!(super::drawn_px(super::row_tile_css_wide(1440.0), 2.0), 525);

        // A card of 480 drawn pixels takes the 780 file, not the 500 one that only just covers it.
        let card = |vw, dpr| {
            let wide = super::picture_px(super::row_tile_css_wide(vw), dpr);
            super::image_for_width(&multi, &roles, wide).map(|(url, _)| url)
        };
        assert_eq!(card(1600.0, 2.0), card(1440.0, 2.0));
        assert_ne!(card(1600.0, 2.0), card(1600.0, 1.0));
    }

    #[test]
    fn no_surface_builds_raw_css_background_image_urls() {
        let mut offenders = Vec::new();
        for path in super::words::tests::rust_files(&repo_root().join("apps/web/src/surfaces")) {
            let text = std::fs::read_to_string(&path).expect("a surface reads");
            let prod = text
                .split_once("#[cfg(test)]")
                .map_or(text.as_str(), |p| p.0);
            if prod.contains("background-image:url(") || prod.contains("background-image: url(") {
                offenders.push(path.display().to_string());
            }
        }
        assert_eq!(offenders, Vec::<String>::new());
    }

    /// Every corner this surface draws is one of the brand's: `brand.json` states them and the
    /// server hands them to the page, so a number written here would not follow a rebrand.
    ///
    /// The one exception is `.age-ticket`'s own 2px cinema-ticket mark corner (`age.rs`), which
    /// stays fixed across brands so a maturity ticket reads identically in every app.
    #[test]
    fn every_corner_is_one_of_the_brand_s() {
        let css = source("apps/web/style.css");
        let mut loose = Vec::new();
        for (at, _) in css.match_indices("radius:") {
            let said = css[at + "radius:".len()..]
                .split([';', '}'])
                .next()
                .unwrap_or_default()
                .trim();
            let selector = css[..at]
                .rsplit('{')
                .nth(1)
                .and_then(|head| head.rsplit('}').next())
                .unwrap_or_default()
                .trim();
            if selector.ends_with(".age-ticket") && said == "2px" {
                continue;
            }
            let brand = said.starts_with("var(--radius-")
                && said.ends_with(')')
                && said.matches('(').count() == 1;
            if !brand && said != "0" && said != "inherit" {
                loose.push(said.to_owned());
            }
        }
        assert_eq!(loose, Vec::<String>::new());
    }

    /// A reply can arrive after its page has gone. Reading a page's own signal then, or running a
    /// callback the page was handed, stops the whole app; the `try_` forms do nothing instead.
    ///
    /// `shared` outlives every page and is left out.
    #[test]
    fn no_reply_reads_or_calls_a_page_that_may_have_gone() {
        let mut found = Vec::new();
        for path in super::words::tests::rust_files(&repo_root().join("apps/web/src/surfaces")) {
            let text = std::fs::read_to_string(&path).expect("a surface reads");
            let body = text.split_once("#[cfg(test)]").map_or(&*text, |cut| cut.0);
            let name = path.file_name().expect("a name").to_string_lossy();
            for reply in replies(body) {
                for line in reply.lines().map(str::trim) {
                    if line.starts_with("//") || line.contains("shared") {
                        continue;
                    }
                    let writes = matches!(&*name, "report.rs" | "privacy.rs");
                    if line.contains(".get_untracked()") && !line.contains(".try_get_untracked()")
                        || line.contains(".get()")
                        || line.contains(".run(")
                        || writes && line.contains(".set(")
                    {
                        found.push(format!("{name}: {line}"));
                    }
                }
            }
        }
        assert_eq!(found, Vec::<String>::new());
    }

    /// A listener on the window goes when its page does, so every one is asked for by `on_window`.
    #[test]
    fn nothing_listens_to_the_window_after_its_page_has_gone() {
        let raw = concat!("window_event_", "listener(");
        let mut found = Vec::new();
        for path in super::words::tests::rust_files(&repo_root().join("apps/web/src")) {
            let text = std::fs::read_to_string(&path).expect("a source reads");
            for _ in text.matches(raw) {
                found.push(path.file_name().expect("a name").to_owned());
            }
        }
        assert_eq!(found, ["mod.rs"]);
    }

    /// What each `host::ask(...)` in a piece of source is given, up to the bracket that closes it.
    fn replies(text: &str) -> Vec<&str> {
        let mut found = Vec::new();
        for (at, call) in text.match_indices("host::ask(") {
            let rest = &text[at + call.len()..];
            let mut depth = 1_i32;
            for (place, mark) in rest.char_indices() {
                match mark {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    found.push(&rest[..place]);
                    break;
                }
            }
        }
        found
    }

    #[test]
    fn a_reply_is_read_to_the_bracket_that_closes_it() {
        assert_eq!(replies("host::ask(a, b(c), d); x.get()"), ["a, b(c), d"]);
    }
}
