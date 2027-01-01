//! One title: its facts, seasons, and what is like it.
//!
//! Opens as a pop-up window over the page it was opened from, keeping the page behind drawn and
//! still, in a wide window (960 px and up) and in a narrow one. The desktop window and the Mac open
//! a title as a page of its own instead: the owner's choice, so do not bring them together.

use contract::address as route_address;
use contract::command::Command;
use contract::core_msg::{Action, HttpMethod, SessionState, Target};
use contract::screen::{ImageRole, Season, Tile, TitleDetail};
use contract::{TitleKey, TitleKind};
use leptos::html::{Article, Div};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::age::AgeTicket;
use super::peek::{ListDisc, Rate};
use super::report::{self, ReportSubject, Trouble};
use super::words::{counted, filled, number};
use super::{
    CARD_ROLES, ChosenCard, display_metrics, episode_thumb_css_wide, focus, icons, image_for_width,
    image_with_role, label_text, like_tile_css_wide, maybe_text, on_window, panel_css_wide,
    picture_px, says_its_name, title_address, txt, watch_address,
};
use crate::host;
use crate::ports::address;
use crate::ports::timers::Timeout;
use crate::state::{CloseAction, Shared};

/// Duration of the pop-up close animation (scale out + fade out + scrim fade out).
const CLOSE_MS: i32 = 250;

fn perform_close(action: CloseAction) {
    match action {
        CloseAction::Back(steps) => address::back_by(steps),
        CloseAction::Home => host::go(route_address::HOME),
    }
}

/// The label key for a title's makers (`title.created_by` for series, `title.directed_by` for films).
fn makers_label(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Tv => "title.created_by",
        _ => "title.directed_by",
    }
}

/// Split a localized credit template (`"Starring: {names}"`) around `{names}` and join the
/// non-empty trimmed names with `", "`. Returns `None` when no names are present.
fn credit_parts(template: &str, names: &[String]) -> Option<(String, String, String)> {
    let joined = names
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    if joined.is_empty() {
        return None;
    }
    if let Some((prefix, suffix)) = template.split_once("{names}") {
        Some((prefix.to_owned(), joined, suffix.to_owned()))
    } else {
        Some((String::new(), joined, String::new()))
    }
}

/// Where play starts. `Title.kt:83-104`.
///
/// A film plays. A series plays where this profile left off, and a series never started plays the
/// first episode of its first season, which needs the season read first: an episode has no id of
/// its own, so there is nothing to open until the server names one.
pub(super) fn play_from(detail: &TitleDetail) -> Option<String> {
    let title = detail.title;
    if title.kind() != contract::TitleKind::Tv {
        return Some(watch_address(title, None));
    }
    if let Some(episode) = detail
        .resume
        .as_ref()
        .and_then(|resume| resume.episode.as_ref())
    {
        return Some(watch_address(title, Some(episode)));
    }
    None
}

/// Play a series nothing is known about yet: ask for its first season and open its first episode.
/// `Title.kt:95-103`.
pub(super) fn play_first(title: TitleKey, season: u32) {
    let path = format!(
        "/v1/titles/{}/{}/seasons/{season}",
        title.kind().word(),
        title.id()
    );
    host::ask(HttpMethod::Get, &path, None, move |status, text| {
        let first = (200..300)
            .contains(&status)
            .then(|| host::read::<Season>(&text))
            .flatten()
            .and_then(|read| read.episodes.first().map(|episode| episode.number))
            .unwrap_or(1);
        let episode = contract::EpisodeRef {
            season,
            episode: first,
        };
        host::go(&watch_address(title, Some(&episode)));
    });
}

/// Read a title's own facts for a page that shows it as a tile. A tile carries neither age mark
/// nor synopsis, so the billboard reads the title once, as the phone's does. A title that does not
/// answer leaves `into` as it was.
pub(super) fn read_detail(title: TitleKey, into: RwSignal<Option<TitleDetail>>) {
    let path = format!("/v1/titles/{}/{}", title.kind().word(), title.id());
    host::ask(HttpMethod::Get, &path, None, move |status, text| {
        if (200..300).contains(&status) {
            // The page can be gone by the time this arrives.
            let _ = into.try_set(host::read::<TitleDetail>(&text));
        }
    });
}

/// What a title is about, or nothing where the server has no words for it: an empty line would
/// still take a line's room.
pub(super) fn synopsis(detail: &TitleDetail) -> Option<String> {
    detail
        .overview
        .as_deref()
        .map(str::trim)
        .filter(|words| !words.is_empty())
        .map(str::to_owned)
}
/// The words for a length: hours and minutes, or minutes alone. `Title.kt:270-277`, and the TV's
/// `parts/Facts.kt:27-32` for the same two keys.
fn length_words(shared: Shared, minutes: u32) -> Option<String> {
    if minutes >= 60 {
        let text = maybe_text(shared, "title.length.hours")?;
        let text = super::words::fill(&text, "h", &number(shared, minutes / 60));
        Some(super::words::fill(
            &text,
            "m",
            &number(shared, minutes % 60),
        ))
    } else {
        filled(
            shared,
            "title.length.minutes",
            "m",
            &number(shared, minutes),
        )
    }
}

/// The line of facts under a title's name: the year, then how long it is or how many seasons it
/// has. `Title.kt:238-299`, less the "HD" mark, which is an English literal on that surface too and
/// has no key.
fn facts(shared: Shared, detail: &TitleDetail) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(year) = detail.year {
        parts.push(number(shared, year));
    }
    if !detail.seasons.is_empty() {
        let seasons = counted(shared, "title.season", detail.seasons.len() as u32);
        if !seasons.is_empty() {
            parts.push(seasons);
        }
    } else if let Some(minutes) = detail.runtime_min
        && let Some(words) = length_words(shared, minutes)
    {
        parts.push(words);
    }
    parts
}

/// How much of a title there is: its seasons, or how long it runs.
pub(super) fn length_of(shared: Shared, detail: &TitleDetail) -> Option<String> {
    if detail.seasons.is_empty() {
        return length_words(shared, detail.runtime_min?);
    }
    Some(counted(shared, "title.season", detail.seasons.len() as u32))
        .filter(|words| !words.is_empty())
}

/// The line under a billboard's name: its kind, one genre, its year and how much of it there is.
/// Until its page has been read, only what the tile knows. `macHeroFacts` on the Mac and
/// `hero_facts` in the desktop window say the same.
pub(super) fn hero_facts(shared: Shared, tile: &Tile, detail: Option<&TitleDetail>) -> Vec<String> {
    let kind = if tile.title.kind() == contract::TitleKind::Tv {
        "title.kind.series"
    } else {
        "title.kind.film"
    };
    let genre = tile
        .tags
        .first()
        .or_else(|| detail.and_then(|detail| detail.genres.first()))
        .cloned();
    let mut said = vec![label_text(shared, kind)];
    said.extend(genre);
    if let Some(detail) = detail {
        said.extend(facts(shared, detail));
    }
    said.retain(|fact| !fact.is_empty());
    said
}

#[component]
fn Episodes(title: TitleKey, seasons: Vec<u32>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let chosen = RwSignal::new(seasons.first().copied().unwrap_or(1));
    let season = RwSignal::new(None::<Season>);
    let (kind, id) = (title.kind().word(), title.id());
    Effect::new(move |_| {
        let number = chosen.get();
        let path = format!("/v1/titles/{kind}/{id}/seasons/{number}");
        host::ask(HttpMethod::Get, &path, None, move |status, text| {
            if (200..300).contains(&status) {
                let _ = season.try_set(host::read(&text));
            }
        });
    });
    let many = seasons.len() > 1;
    view! {
        <section class="episodes">
            <h2>{txt(shared, "title.episodes_more")}</h2>
            {many.then(|| view! {
                <span class="pick">
                <select
                    aria-label=txt(shared, "say.season_pick")
                    on:change=move |event| {
                        if let Ok(number) = event_target_value(&event).parse() {
                            chosen.set(number);
                        }
                    }
                >
                    {seasons.iter().map(|place| {
                        let place = *place;
                        view! {
                            <option value=place.to_string()>
                                {move || filled(shared, "title.season.number", "n", &number(shared, place))
                                    .unwrap_or_else(|| place.to_string())}
                            </option>
                        }
                    }).collect_view()}
                </select>
                {icons::icon(icons::CARET)}
                </span>
            })}
            {move || season.get().map(|season| {
                let place = season.number;
                season.episodes.into_iter().map(|episode| {
                    let at = contract::EpisodeRef { season: place, episode: episode.number };
                    let address = watch_address(title, Some(&at));
                    let episode_num = number(shared, episode.number);
                    let says = filled(shared, "title.episode", "n", &episode_num)
                        .map_or_else(|| episode.name.clone(), |words| format!("{words}: {}", episode.name));
                    let ep_images = StoredValue::new(episode.images);
                    let still = Memo::new(move |_| {
                        let (vw, dpr) = display_metrics();
                        let target = picture_px(episode_thumb_css_wide(vw), dpr);
                        ep_images.with_value(|images| {
                            image_for_width(
                                images,
                                &[ImageRole::Still, ImageRole::Backdrop, ImageRole::Poster],
                                target,
                            )
                        })
                    });
                    let still_failed = RwSignal::new(None::<String>);
                    let runtime = episode
                        .runtime_min
                        .and_then(|minutes| length_words(shared, minutes));
                    let percent = episode.percent.filter(|&p| p > 0).map(|p| p.min(100));
                    view! {
                        <button class="episode" aria-label=says on:click=move |_| host::go(&address)>
                            // The number is drawn beside the name and is already in the control's
                            // own words, so it is a decoration.
                            <span class="episode-number" aria-hidden="true">{episode_num}</span>
                            {move || still.get().filter(|(url, _)| still_failed.get().as_deref() != Some(url.as_str())).map(|(url, role)| {
                                let fail_for = url.clone();
                                view! {
                                <span class="episode-thumb" aria-hidden="true">
                                    <img
                                        class="episode-thumb-img"
                                        class:card-img-poster=role == ImageRole::Poster
                                        src=url
                                        alt=""
                                        loading="lazy"
                                        decoding="async"
                                        on:error=move |_| still_failed.set(Some(fail_for.clone()))
                                    />
                                    {percent.map(|p| view! {
                                        <span class="progress"><span style=format!("width:{p}%")></span></span>
                                    })}
                                </span>
                                }
                            })}
                            <span class="episode-text">
                                <span class="episode-head">
                                    <strong>{episode.name.clone()}</strong>
                                    {runtime.clone().map(|len| view! {
                                        <span class="episode-runtime">{len}</span>
                                    })}
                                </span>
                                <small>{episode.overview.clone().unwrap_or_default()}</small>
                            </span>
                        </button>
                    }
                }).collect_view()
            })}
        </section>
    }
}

fn like_this(tile: Tile) -> impl IntoView {
    let tile_images = StoredValue::new(tile.images);
    let card = StoredValue::new(tile.card.map(|card| *card));
    let pixels = Memo::new(move |_| {
        let (vw, dpr) = display_metrics();
        picture_px(like_tile_css_wide(vw), dpr)
    });
    let picture = Memo::new(move |_| {
        tile_images.with_value(|images| image_for_width(images, &CARD_ROLES, pixels.get()))
    });
    let img_failed = RwSignal::new(None::<String>);
    let address = title_address(tile.title);
    let name = tile.name;
    let says = name.clone();
    view! {
        <button class="card" aria-label=says on:click=move |_| host::go(&address)>
            {move || {
                if let Some(card) = card.get_value() {
                    return view! { <ChosenCard card=card name=name.clone() pixels=pixels.get() loading="lazy"/> }.into_any();
                }
                match picture.get().filter(|(url, _)| img_failed.get().as_deref() != Some(url.as_str())) {
                Some((url, role)) => {
                    let fail_for = url.clone();
                    let told = name.clone();
                    view! {
                        <img
                            class="card-img"
                            class:card-img-poster=role == ImageRole::Poster
                            src=url
                            alt=""
                            loading="lazy"
                            decoding="async"
                            on:error=move |_| img_failed.set(Some(fail_for.clone()))
                        />
                        {(!says_its_name(role)).then(|| view! {
                            <span class="card-told" aria-hidden="true"><span>{told}</span></span>
                        })}
                    }.into_any()
                }
                None => view! { <span class="card-name">{name.clone()}</span> }.into_any(),
                }
            }}
        </button>
    }
}

/// The content of one title inside the pop-up shell. Swapping titles via More Like This or Back
/// replaces only this body while keeping the `.scrim`/`.panel` shell, its open animation, and the
/// original browse opener element intact.
#[component]
fn DetailsBody(
    detail: contract::screen::TitleDetail,
    report_open: RwSignal<bool>,
    rating_open: RwSignal<bool>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    // What the viewer says here is written on this copy, which the list's disc and the thumb read.
    let held = RwSignal::new(Some(detail.clone()));
    let reminded = RwSignal::new(detail.reminder_set);
    let can_report = move || {
        report::WORDS
            .iter()
            .all(|key| maybe_text(shared, key).is_some())
            && shared.session.with(|session| {
                session
                    .as_ref()
                    .is_some_and(|s| s.state == SessionState::SignedIn)
            })
    };
    let detail_images = StoredValue::new(detail.images.clone());
    let picture = Memo::new(move |_| {
        let (vw, dpr) = display_metrics();
        let target = picture_px(panel_css_wide(vw), dpr);
        detail_images.with_value(|images| {
            image_for_width(
                images,
                &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster],
                target,
            )
        })
    });
    let img_failed = RwSignal::new(None::<String>);
    // The title's own lettering where the catalogue has it. A wide window shows it for the name.
    let lettering = image_with_role(&detail.images, &[ImageRole::Logo]).map(|(url, _)| url);
    let letters = lettering.clone();
    let lettering_failed = RwSignal::new(false);
    let title = detail.title;
    let seasons: Vec<u32> = detail.seasons.iter().map(|season| season.number).collect();
    let first_season = seasons.first().copied().unwrap_or(1);
    let play_at = play_from(&detail);
    let resuming = detail
        .resume
        .as_ref()
        .is_some_and(|resume| resume.position_s > 0);
    let coming = detail.available_from.clone();
    let age = detail.age.clone();
    let about = synopsis(&detail);
    let genres = detail.genres.clone();
    let cast = detail.cast.clone();
    let made_by = detail.made_by.clone();
    let maker_key = makers_label(title.kind());
    let has_meta = !genres.is_empty()
        || cast.iter().any(|name| !name.trim().is_empty())
        || made_by.iter().any(|name| !name.trim().is_empty());
    // Read as the page draws and not once: a title opened by its own address can answer before the
    // words do, and a line made then would stay without them.
    let counted_facts = detail.clone();
    let line = move || facts(shared, &counted_facts).join(" · ");
    let play = move |_| match &play_at {
        Some(address) => host::go(address),
        None => play_first(title, first_season),
    };
    let remind = move |_| {
        let on = !reminded.get();
        reminded.set(on);
        host::act(Action::Command {
            command: Command::Remind { title, on },
        });
    };
    view! {
        <div class="panel-art" inert=move || report_open.get()>
            {move || picture.get().filter(|(url, _)| img_failed.get().as_deref() != Some(url.as_str())).map(|(url, role)| {
                let fail_for = url.clone();
                view! {
                    <img
                        class="panel-art-img"
                        class:card-img-poster=role == ImageRole::Poster
                        src=url
                        alt=""
                        decoding="async"
                        on:error=move |_| img_failed.set(Some(fail_for.clone()))
                    />
                }
            })}
            <div class="panel-title">
                <h1 class:lettered=move || lettering.is_some() && !lettering_failed.get()>
                    <span>{detail.name.clone()}</span>
                    {letters.map(|url| view! {
                        <img src=url alt="" decoding="async" on:error=move |_| lettering_failed.set(true)/>
                    })}
                </h1>
                <div class="row-of-buttons">
                    {match coming.clone() {
                        Some(day) => view! {
                            <button class="solid" aria-pressed=move || if reminded.get() { "true" } else { "false" } on:click=remind>
                                {move || label_text(shared, if reminded.get() { "remind.set" } else { "remind.me" })}
                            </button>
                            {move || {
                                let formatted = shared.lang.with(|lang| {
                                    shared.digits.with(|digits| {
                                        super::words::coming_day(day.as_str(), lang, digits)
                                    })
                                });
                                (!formatted.is_empty())
                                    .then(|| filled(shared, "gate.coming", "date", &formatted))
                                    .flatten()
                                    .map(|text| view! { <p class="tags">{text}</p> })
                            }}
                        }.into_any(),
                        None => view! {
                            <button class="solid" on:click=play>
                                {icons::icon(icons::PLAY)}
                                <span>{move || label_text(shared, if resuming { "title.resume" } else { "common.play" })}</span>
                            </button>
                        }.into_any(),
                    }}
                    <ListDisc title=title detail=held/>
                    <Rate title=title detail=held open=rating_open/>
                </div>
            </div>
            {move || can_report().then(|| view! {
                <button
                    class="disc title-report"
                    type="button"
                    aria-label=move || label_text(shared, report::REPORT)
                    title=move || label_text(shared, report::REPORT)
                    aria-haspopup="dialog"
                    aria-expanded=move || if report_open.get() { "true" } else { "false" }
                    on:click=move |_| report_open.update(|open| *open = !*open)
                >
                    {icons::icon(icons::FLAG)}
                </button>
            })}
        </div>
        <div class="panel-body" inert=move || report_open.get()>
            <div class="panel-facts">
                <div class="panel-about">
                    <p class="tags">
                        <span>{line}</span>
                        {age.map(|mark| view! { <AgeTicket mark=mark/> })}
                    </p>
                    // A synopsis can be in another language than the page, and reads its own way round.
                    {about.map(|words| view! { <p><bdi>{words}</bdi></p> })}
                </div>
                {has_meta.then(|| view! {
                    <div class="panel-meta">
                        {(!genres.is_empty()).then(|| view! {
                            <ul class="panel-genres">
                                {genres.into_iter().map(|genre| view! { <li>{genre}</li> }).collect_view()}
                            </ul>
                        })}
                        {move || {
                            let template = label_text(shared, "title.starring");
                            credit_parts(&template, &cast).map(|(prefix, names, suffix)| view! {
                                <p class="panel-credit">
                                    <span class="panel-credit-label">{prefix}</span>
                                    <bdi>{names}</bdi>
                                    {(!suffix.is_empty()).then(|| view! {
                                        <span class="panel-credit-label">{suffix}</span>
                                    })}
                                </p>
                            })
                        }}
                        {move || {
                            let template = label_text(shared, maker_key);
                            credit_parts(&template, &made_by).map(|(prefix, names, suffix)| view! {
                                <p class="panel-credit">
                                    <span class="panel-credit-label">{prefix}</span>
                                    <bdi>{names}</bdi>
                                    {(!suffix.is_empty()).then(|| view! {
                                        <span class="panel-credit-label">{suffix}</span>
                                    })}
                                </p>
                            })
                        }}
                    </div>
                })}
            </div>
            {(!seasons.is_empty()).then(|| view! {
                <Episodes title=title seasons=seasons.clone()/>
            })}
            {(!detail.more_like_this.is_empty()).then(|| view! {
                <h2>{txt(shared, "title.more_like")}</h2>
                <div class="grid">
                    {detail.more_like_this.iter().cloned()
                        .map(like_this).collect_view()}
                </div>
            })}
        </div>
        // Over the panel and not inside its picture, which is cut to the panel's corners
        // and is shorter than this dialog on a phone.
        {move || report_open.get().then(|| view! {
            <div class="title-report-scrim" on:click=move |_| report_open.set(false)>
                <div class="title-report-box" on:click=|event| event.stop_propagation()>
                    <report::ReportDialog
                        open=report_open
                        preset=Trouble::Playback
                        subject=ReportSubject::Title(title)
                        class_name="title-report-dialog"
                    />
                </div>
            </div>
        })}
    }
}

/// The dialog shell for the title pop-up. Mounted once on open and kept alive across More Like This
/// replacements so the open animation does not replay and focus returns to the original browse tile.
#[component]
fn DetailsDialog(
    shown: RwSignal<Option<TitleDetail>>,
    leaving: RwSignal<bool>,
    report_open: RwSignal<bool>,
    rating_open: RwSignal<bool>,
    scrim: NodeRef<Div>,
    close: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Article>::new();
    focus::trap_modal_contained(panel);
    crate::ports::player::preload();
    let current_title = Memo::new(move |_| shown.with(|d| d.as_ref().map(|d| d.title)));
    Effect::new(move |prev: Option<Option<TitleKey>>| {
        let now = current_title.get();
        if let Some(prev) = prev
            && prev != now
        {
            if let Some(el) = scrim.get_untracked() {
                el.set_scroll_top(0);
            }
            // If focus was on a replaced More Like This tile, keep keyboard focus inside the panel.
            if let Some(article) = panel.get_untracked() {
                let inside = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.active_element())
                    .is_some_and(|el| article.contains(Some(el.as_ref())));
                if !inside {
                    focus::walk(article.as_ref(), focus::Walk::First);
                }
            }
        }
        now
    });
    view! {
        <div
            class="scrim"
            class:leaving=move || leaving.get()
            inert=move || leaving.get()
            aria-hidden=move || leaving.get().then_some("true")
            node_ref=scrim
            on:click=move |_| close.run(())
        >
            <article
                class="panel"
                node_ref=panel
                role="dialog"
                aria-modal="true"
                aria-label=move || shown.with(|d| d.as_ref().map(|d| d.name.clone()))
                    .unwrap_or_else(|| label_text(shared, "say.loading"))
                aria-busy=move || if shown.with(Option::is_none) { "true" } else { "false" }
                on:click=|event| event.stop_propagation()
            >
                <button
                    class="close plain"
                    inert=move || report_open.get()
                    aria-label=txt(shared, "say.close")
                    on:click=move |_| close.run(())
                >
                    <span aria-hidden="true">"×"</span>
                    {icons::icon(icons::CROSS)}
                </button>
                {move || match shown.get() {
                    Some(detail) => view! {
                        <DetailsBody
                            detail=detail
                            report_open=report_open
                            rating_open=rating_open
                        />
                    }.into_any(),
                    None => view! {
                        <div class="panel-art">
                            <span class="waiting-said" role="status">{txt(shared, "say.loading")}</span>
                        </div>
                    }.into_any(),
                }}
            </article>
        </div>
    }
}

#[component]
pub fn Details(modal_open: RwSignal<bool>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let report_open = RwSignal::new(false);
    let rating_open = RwSignal::new(false);
    let shown = RwSignal::new(None::<TitleDetail>);
    let open = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let close_timer = StoredValue::new_local(None::<Timeout>);
    let scrim = NodeRef::<Div>::new();
    let opener = StoredValue::new_local(None::<web_sys::HtmlElement>);

    let restore_opener = move || {
        if let Some(el) = opener.try_update_value(Option::take).flatten() {
            focus::restore(el);
        }
    };

    Effect::new(move |_| {
        let route = shared.route.get();
        let detail = shared.detail.get();
        let Some(route) = route else {
            return;
        };
        if route.target == Target::Title {
            let detail = detail.filter(|detail| Some(detail.title) == route.title);
            if open.get_untracked() || detail.is_some() {
                let _ = close_timer.try_update_value(Option::take);
                leaving.set(false);
                if !open.get_untracked() {
                    let active = web_sys::window()
                        .and_then(|w| w.document())
                        .and_then(|d| d.active_element())
                        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
                    opener.set_value(active);
                    open.set(true);
                }
                modal_open.set(true);
                if shown.with_untracked(|prev| prev.as_ref().map(|d| d.title))
                    != detail.as_ref().map(|d| d.title)
                {
                    report_open.set(false);
                    rating_open.set(false);
                }
                shown.set(detail);
            }
        } else if open.get_untracked() {
            report_open.set(false);
            rating_open.set(false);
            modal_open.set(false);
            let immediate = matches!(
                route.target,
                Target::Watch | Target::Start | Target::SignIn | Target::Profiles
            );
            if immediate {
                let _ = close_timer.try_update_value(Option::take);
                leaving.set(false);
                open.set(false);
                shown.set(None);
                let _ = opener.try_update_value(Option::take);
            } else if !leaving.get_untracked() {
                leaving.set(true);
                restore_opener();
                close_timer.set_value(Timeout::set(CLOSE_MS, move || {
                    if leaving.try_get_untracked() == Some(true) {
                        let _ = open.try_set(false);
                        let _ = shown.try_set(None);
                        let _ = leaving.try_set(false);
                    }
                }));
            }
        }
    });

    on_cleanup(move || {
        let _ = modal_open.try_set(false);
        let _ = close_timer.try_update_value(Option::take);
    });

    let close = Callback::new(move |()| {
        if leaving.get_untracked() {
            return;
        }
        perform_close(host::title_close_action());
    });

    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && open.get_untracked() && !leaving.get_untracked() {
            if report_open.get_untracked() {
                report_open.set(false);
            } else if rating_open.get_untracked() {
                rating_open.set(false);
            } else {
                close.run(());
            }
        }
    });

    move || {
        open.get().then(|| {
            view! {
                <DetailsDialog
                    shown=shown
                    leaving=leaving
                    report_open=report_open
                    rating_open=rating_open
                    scrim=scrim
                    close=close
                />
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::play_from;
    use crate::surfaces::age::age_tone;
    use crate::surfaces::tests_support::{english, without_css_comments};
    use contract::Rating;
    use contract::core_msg::Target;
    use contract::screen::{AgeTone, TitleDetail};

    /// Every rating the contract has, so a build cannot quietly stop offering one.
    const RATINGS: [Rating; 3] = [Rating::Down, Rating::Up, Rating::Love];

    fn detail(json: &str) -> TitleDetail {
        serde_json::from_str(json).expect("a title detail")
    }

    #[test]
    fn a_title_with_no_words_about_it_takes_no_line_for_them() {
        use super::synopsis;
        let said = detail(r#"{"title":"movie:1","name":"A","overview":"  A story. "}"#);
        assert_eq!(synopsis(&said).as_deref(), Some("A story."));
        let blank = detail(r#"{"title":"movie:1","name":"A","overview":"  "}"#);
        assert_eq!(synopsis(&blank), None);
        assert_eq!(synopsis(&detail(r#"{"title":"movie:1","name":"A"}"#)), None);
    }

    #[test]
    fn a_film_plays_and_a_series_plays_where_the_viewer_left_off() {
        // A film has one thing to play.
        let film = detail(r#"{"title":"movie:1","name":"A"}"#);
        assert_eq!(play_from(&film).as_deref(), Some("/watch/movie/1"));
        // A series the viewer is part way through plays that episode.
        let going = detail(
            r#"{"title":"tv:2","name":"B","resume":{"episode":{"season":3,"episode":4},"position_s":90}}"#,
        );
        assert_eq!(play_from(&going).as_deref(), Some("/watch/tv/2/3/4"));
        // A series with nothing to go back to has no address until a season is read, because an
        // episode has no id of its own.
        let fresh =
            detail(r#"{"title":"tv:2","name":"B","seasons":[{"number":1,"episode_count":8}]}"#);
        assert_eq!(play_from(&fresh), None);
        // A position with no episode is a series whose season is still unknown.
        let odd = detail(r#"{"title":"tv:2","name":"B","resume":{"position_s":5}}"#);
        assert_eq!(play_from(&odd), None);
    }

    /// Every tone the contract has gets a class of its own, so no two age marks paint alike.
    #[test]
    fn every_age_tone_has_its_own_class() {
        let tones = [
            AgeTone::Green,
            AgeTone::Yellow,
            AgeTone::Orange,
            AgeTone::Pink,
            AgeTone::Red,
            AgeTone::DarkRed,
            AgeTone::Blue,
            AgeTone::Grey,
        ];
        let mut classes: Vec<&str> = tones.iter().map(|tone| age_tone(*tone)).collect();
        classes.sort_unstable();
        let held = classes.len();
        classes.dedup();
        assert_eq!(classes.len(), held, "two tones share a class");
        // A tone this build does not know falls on the plainest of them rather than on nothing.
        assert_eq!(age_tone(AgeTone::Unknown), age_tone(AgeTone::Grey));
        // And the style sheet draws every one of them, in a rule and not in a comment.
        let css = without_css_comments(&crate::surfaces::tests_support::source(
            "apps/web/style.css",
        ));
        for tone in tones {
            let class = age_tone(tone);
            assert!(
                css.contains(&format!(".{class}")),
                "the style sheet has no .{class}"
            );
        }
    }

    /// Every label this panel names is in the strings file, including both forms of the two
    /// controls that stand one of two ways and both plural families it counts with.
    #[test]
    fn every_label_this_panel_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.play",
            "gate.coming",
            "list.add",
            "list.added",
            "remind.me",
            "remind.set",
            "say.close",
            "say.season_pick",
            "title.created_by",
            "title.directed_by",
            "title.episode",
            "title.episodes_more",
            "title.length.hours",
            "title.length.minutes",
            "title.more_like",
            "title.resume",
            "title.season.number",
            "title.starring",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
        // A counted family is asked for by its base, so at least one form has to be there.
        assert!(
            book.keys().any(|key| key.starts_with("title.season.")),
            "strings/en.json has no form of title.season"
        );
        // The ratings the contract carries have words, for whoever wires the control: the phone
        // draws all three (`title/Title.kt:544-568`) and this panel draws none yet.
        for label in ["player.down", "player.up", "player.love"] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
        assert_eq!(RATINGS.len(), 3);
    }

    #[test]
    fn cast_and_makers_format_for_films_series_and_localized_templates() {
        use super::{credit_parts, makers_label};
        use contract::TitleKind;

        assert_eq!(makers_label(TitleKind::Movie), "title.directed_by");
        assert_eq!(makers_label(TitleKind::Tv), "title.created_by");

        let names = vec![
            String::from("Player 0"),
            String::from("  "),
            String::from("Player 5"),
        ];
        assert_eq!(
            credit_parts("Starring: {names}", &names),
            Some((
                String::from("Starring: "),
                String::from("Player 0, Player 5"),
                String::new(),
            ))
        );
        assert_eq!(
            credit_parts("主演：{names}", &[String::from("A")]),
            Some((String::from("主演："), String::from("A"), String::new()))
        );
        assert_eq!(
            credit_parts("بطولة: {names}", &[String::from("A")]),
            Some((String::from("بطولة: "), String::from("A"), String::new()))
        );
        assert_eq!(credit_parts("Starring: {names}", &[]), None);
        assert_eq!(
            credit_parts("Starring: {names}", &[String::from("   ")]),
            None
        );
    }

    /// Simulates the browser history stack (`pushState` + `popstate`) driving [`TitleTrail`].
    struct SimulatedHistory {
        entries: Vec<(Target, String, Option<u32>)>,
        index: usize,
        trail: crate::state::TitleTrail,
    }

    impl SimulatedHistory {
        fn open(target: Target, url: &str) -> Self {
            let mut trail = crate::state::TitleTrail::default();
            trail.restore(None, target == Target::Title);
            let _ = trail.enter(target, false);
            Self {
                entries: vec![(target, url.to_owned(), None)],
                index: 0,
                trail,
            }
        }

        fn navigate(&mut self, target: Target, url: &str) {
            let pushed = self.entries[self.index].1 != url;
            let depth = self.trail.enter(target, pushed);
            if pushed {
                self.entries.truncate(self.index + 1);
                self.entries.push((target, url.to_owned(), depth));
                self.index += 1;
            }
        }

        fn go_delta(&mut self, delta: isize) {
            let next =
                (self.index as isize + delta).clamp(0, (self.entries.len() - 1) as isize) as usize;
            self.index = next;
            let (target, _, depth) = self.entries[self.index];
            self.trail.restore(depth, target == Target::Title);
            let _ = self.trail.enter(target, false);
        }

        fn url(&self) -> &str {
            &self.entries[self.index].1
        }
    }

    #[test]
    fn title_trail_closes_to_page_behind_and_steps_back_through_more_like_this() {
        use crate::state::CloseAction;
        use contract::address;

        // Opened directly by its own address: closing navigates Home.
        let mut direct = SimulatedHistory::open(Target::Title, "/title/movie-101");
        assert_eq!(direct.trail.close_action(), CloseAction::Home);
        // Following More Like This then pressing Back keeps direct-entry close going Home.
        direct.navigate(Target::Title, "/title/movie-202");
        assert_eq!(direct.trail.close_action(), CloseAction::Home);
        direct.go_delta(-1);
        assert_eq!(direct.url(), "/title/movie-101");
        assert_eq!(direct.trail.close_action(), CloseAction::Home);

        // Direct entry redirected through SignIn still closes to Home, not back to SignIn.
        let mut after_sign_in = SimulatedHistory::open(Target::SignIn, address::SIGN_IN);
        after_sign_in.navigate(Target::Title, "/title/movie-101");
        assert_eq!(after_sign_in.trail.close_action(), CloseAction::Home);

        // Opened from Browse: closing steps back to Browse; More Like This stacks depth, Back restores.
        let mut from_browse = SimulatedHistory::open(Target::Home, address::HOME);
        from_browse.navigate(Target::Title, "/title/movie-101");
        assert_eq!(from_browse.trail.close_action(), CloseAction::Back(1));
        from_browse.navigate(Target::Title, "/title/movie-202");
        assert_eq!(from_browse.trail.close_action(), CloseAction::Back(2));
        // Duplicate navigation to the same address does not push or grow depth.
        from_browse.navigate(Target::Title, "/title/movie-202");
        assert_eq!(from_browse.trail.close_action(), CloseAction::Back(2));
        // Browser Back returns from B to A and restores depth 1.
        from_browse.go_delta(-1);
        assert_eq!(from_browse.url(), "/title/movie-101");
        assert_eq!(from_browse.trail.close_action(), CloseAction::Back(1));
        // Returning to Browse clears the title depth.
        from_browse.go_delta(-1);
        assert_eq!(from_browse.url(), address::HOME);
        assert_eq!(from_browse.trail.close_action(), CloseAction::Home);
    }

    #[test]
    fn title_popup_close_returns_to_browse_after_clicking_an_earlier_title() {
        use crate::state::CloseAction;
        use contract::address;

        // Home -> A -> B -> A via More Like This pushes three title entries.
        let mut history = SimulatedHistory::open(Target::Home, address::HOME);
        history.navigate(Target::Title, "/title/movie-101");
        history.navigate(Target::Title, "/title/movie-202");
        history.navigate(Target::Title, "/title/movie-101");
        assert_eq!(history.trail.close_action(), CloseAction::Back(3));

        // Browser Back to B restores depth 2; Forward to A restores depth 3.
        history.go_delta(-1);
        assert_eq!(history.url(), "/title/movie-202");
        assert_eq!(history.trail.close_action(), CloseAction::Back(2));
        history.go_delta(1);
        assert_eq!(history.url(), "/title/movie-101");
        assert_eq!(history.trail.close_action(), CloseAction::Back(3));

        // Playing from A then returning via Back restores depth 3.
        history.navigate(Target::Watch, "/watch/movie/101");
        history.go_delta(-1);
        assert_eq!(history.url(), "/title/movie-101");
        assert_eq!(history.trail.close_action(), CloseAction::Back(3));

        // Executing the close action returns directly to Browse, not to B.
        let CloseAction::Back(steps) = history.trail.close_action() else {
            panic!("expected Back(3)");
        };
        history.go_delta(-(steps as isize));
        assert_eq!(history.url(), address::HOME);
    }

    #[test]
    fn wide_title_popup_sheet_declares_modal_geometry_motion_and_reduced_motion() {
        use crate::surfaces::panel_css_wide;

        assert_eq!(panel_css_wide(960.0), 864.0);
        assert_eq!(panel_css_wide(1280.0), 930.0);
        assert_eq!(panel_css_wide(1440.0), 930.0);
        assert_eq!(panel_css_wide(1652.0), 930.0);
        assert_eq!(panel_css_wide(1920.0), 930.0);

        let css = without_css_comments(&crate::surfaces::tests_support::source(
            "apps/web/style.css",
        ));
        for needle in [
            "html:has(.scrim:not(.leaving)) { overflow: hidden; }",
            "width: min(930px, 100%);",
            "padding: 0 48px;",
            "margin: 32px auto;",
            "background: rgb(0 0 0 / 70%);",
            "border-radius: var(--radius-panel);",
            "aspect-ratio: 16 / 9;",
            "grid-template-columns: repeat(3, 1fr);",
            "300ms cubic-bezier(0.21, 0, 0.07, 1)",
            "117ms linear",
            "300ms cubic-bezier(0.25, 0.1, 0.35, 1)",
            "250ms cubic-bezier(0.21, 0, 0.07, 1)",
            "modal-in-fade 117ms linear backwards",
            "modal-out-fade 250ms linear forwards",
        ] {
            assert!(
                css.contains(needle),
                "style.css missing modal rule: {needle}"
            );
        }
    }
}
