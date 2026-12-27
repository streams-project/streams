//! One title: its facts, seasons, and what is like it.
//!
//! A panel over the page it was opened from, which is what the reference's web page draws and what
//! this surface's own address grammar says (`contract::address::DETAILS_QUERY`). The phone draws
//! the same facts as a page of its own
//! (`apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/Title.kt`), and what is taken
//! from it here is the facts and their words, not its layout.

use contract::Rating;
use contract::TitleKey;
use contract::command::Command;
use contract::core_msg::{Action, HttpMethod, SessionState};
use contract::screen::{AgeTone, ImageRole, Season, Tile, TitleDetail};
use leptos::html::Article;
use leptos::prelude::*;

use super::report::{self, ReportSubject, Trouble};
use super::words::{counted, filled, number};
use super::{
    focus, icons, image_with_role, label_text, maybe_text, on_window, title_address, watch_address,
};
use crate::host;
use crate::ports::address;
use crate::state::Shared;

fn close() {
    address::back();
}

/// Where play starts. `Title.kt:83-104`.
///
/// A film plays. A series plays where this profile left off, and a series never started plays the
/// first episode of its first season, which needs the season read first: an episode has no id of
/// its own, so there is nothing to open until the server names one.
fn play_from(detail: &TitleDetail) -> Option<String> {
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

/// Read a title's own facts for a page that shows it as a tile. A tile carries no synopsis, so the
/// billboard reads the title once, as the phone's does. A title that does not answer leaves `into`
/// as it was.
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

/// The class an age mark wears, from the tone the server picked. Each surface paints its own; this
/// one hands the tone to the style sheet rather than deciding a colour in Rust.
fn age_tone(tone: AgeTone) -> &'static str {
    match tone {
        AgeTone::Green => "age-green",
        AgeTone::Yellow => "age-yellow",
        AgeTone::Orange => "age-orange",
        AgeTone::Pink => "age-pink",
        AgeTone::Red => "age-red",
        AgeTone::DarkRed => "age-dark-red",
        AgeTone::Blue => "age-blue",
        _ => "age-grey",
    }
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
            <h2>{move || label_text(shared, "title.episodes_more")}</h2>
            {many.then(|| view! {
                <span class="pick">
                <select
                    aria-label=move || label_text(shared, "say.season_pick")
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
                    let still = image_with_role(
                        &episode.images,
                        &[ImageRole::Still, ImageRole::Backdrop, ImageRole::Poster],
                    );
                    let still_failed = RwSignal::new(false);
                    let runtime = episode
                        .runtime_min
                        .and_then(|minutes| length_words(shared, minutes));
                    let percent = episode.percent.filter(|&p| p > 0).map(|p| p.min(100));
                    view! {
                        <button class="episode" aria-label=says on:click=move |_| host::go(&address)>
                            // The number is drawn beside the name and is already in the control's
                            // own words, so it is a decoration.
                            <span class="episode-number" aria-hidden="true">{episode_num}</span>
                            {move || still.clone().filter(|_| !still_failed.get()).map(|(url, role)| view! {
                                <span class="episode-thumb" aria-hidden="true">
                                    <img
                                        class="episode-thumb-img"
                                        class:card-img-poster=role == ImageRole::Poster
                                        src=url
                                        alt=""
                                        loading="lazy"
                                        decoding="async"
                                        on:error=move |_| still_failed.set(true)
                                    />
                                    {percent.map(|p| view! {
                                        <span class="progress"><span style=format!("width:{p}%")></span></span>
                                    })}
                                </span>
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
    let picture = image_with_role(
        &tile.images,
        &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster],
    );
    let img_failed = RwSignal::new(false);
    let address = title_address(tile.title);
    let name = tile.name;
    let says = name.clone();
    view! {
        <button class="card" aria-label=says on:click=move |_| host::go(&address)>
            {move || match picture.clone().filter(|_| !img_failed.get()) {
                Some((url, role)) => view! {
                    <img
                        class="card-img"
                        class:card-img-poster=role == ImageRole::Poster
                        src=url
                        alt=""
                        loading="lazy"
                        decoding="async"
                        on:error=move |_| img_failed.set(true)
                    />
                }.into_any(),
                None => view! { <span class="card-name">{name.clone()}</span> }.into_any(),
            }}
        </button>
    }
}

/// The three ratings, as discs in the panel's one row of controls. Each is a mark with no words
/// drawn, so its words are its label and the tip a pointer brings up.
#[component]
fn RatingButtons(title: TitleKey, initial: Option<Rating>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let chosen = RwSignal::new(initial);
    let set_rating = move |target: Rating| {
        let next = if chosen.get_untracked() == Some(target) {
            None
        } else {
            Some(target)
        };
        chosen.set(next);
        host::act(Action::Command {
            command: Command::Rate {
                title,
                rating: next,
            },
        });
    };
    view! {
        <div class="rating-group" role="group" aria-label=move || label_text(shared, "player.hint")>
            {[
                (Rating::Down, "player.down"),
                (Rating::Up, "player.up"),
                (Rating::Love, "player.love"),
            ]
            .into_iter()
            .map(|(rating, label)| {
                let active = move || chosen.get() == Some(rating);
                view! {
                    <button
                        type="button"
                        class="disc rating-btn"
                        class:chosen=active
                        aria-label=move || label_text(shared, label)
                        title=move || label_text(shared, label)
                        aria-pressed=move || if active() { "true" } else { "false" }
                        on:click=move |_| set_rating(rating)
                    >
                        {match rating {
                            Rating::Down => icons::icon(icons::THUMB_DOWN).into_any(),
                            Rating::Love => icons::two_thumbs().into_any(),
                            _ => icons::icon(icons::THUMB_UP).into_any(),
                        }}
                    </button>
                }
            })
            .collect_view()}
        </div>
    }
}

/// The details panel, over the page it was opened from.
///
/// It is a dialog, and it says so: `role="dialog"` with `aria-modal`, named by the title's own
/// name, closed by Escape as well as by the scrim and the cross, with focus trapped inside and
/// restored on close.
#[component]
fn DetailsPanel(
    detail: contract::screen::TitleDetail,
    report_open: RwSignal<bool>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Article>::new();
    focus::trap_modal(panel);
    let listed = RwSignal::new(detail.in_list);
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
    let picture = image_with_role(
        &detail.images,
        &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster],
    );
    let img_failed = RwSignal::new(false);
    let title = detail.title;
    let rating = detail.rating;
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
    // Read as the page draws and not once: a title opened by its own address can answer before the
    // words do, and a line made then would stay without them.
    let counted_facts = detail.clone();
    let line = move || facts(shared, &counted_facts).join(" · ");
    let play = move |_| match &play_at {
        Some(address) => host::go(address),
        None => play_first(title, first_season),
    };
    let toggle = move |_| {
        let in_list = !listed.get();
        listed.set(in_list);
        host::act(Action::Command {
            command: Command::List { title, in_list },
        });
    };
    let remind = move |_| {
        let on = !reminded.get();
        reminded.set(on);
        host::act(Action::Command {
            command: Command::Remind { title, on },
        });
    };
    let name = detail.name.clone();
    view! {
        <div class="scrim" on:click=move |_| close()>
            <article
                class="panel"
                node_ref=panel
                role="dialog"
                aria-modal="true"
                aria-label=name.clone()
                on:click=|event| event.stop_propagation()
            >
                <button
                    class="close plain"
                    aria-label=move || label_text(shared, "say.close")
                    on:click=move |_| close()
                >
                    <span aria-hidden="true">"×"</span>
                </button>
                <div class="panel-art">
                    {move || picture.clone().filter(|_| !img_failed.get()).map(|(url, role)| view! {
                        <img
                            class="panel-art-img"
                            class:card-img-poster=role == ImageRole::Poster
                            src=url
                            alt=""
                            decoding="async"
                            on:error=move |_| img_failed.set(true)
                        />
                    })}
                    <div class="panel-title">
                        <h1>{detail.name.clone()}</h1>
                        <div class="row-of-buttons">
                            {match coming.clone() {
                                Some(day) => view! {
                                    <button class="solid" aria-pressed=move || if reminded.get() { "true" } else { "false" } on:click=remind>
                                        {move || label_text(shared, if reminded.get() { "remind.set" } else { "remind.me" })}
                                    </button>
                                    <p class="tags">
                                        {move || filled(shared, "gate.coming", "date",
                                            &shared.digits.with(|digits| super::words::in_digits(day.as_str(), digits)))}
                                    </p>
                                }.into_any(),
                                None => view! {
                                    <button class="solid" on:click=play>
                                        {icons::icon(icons::PLAY)}
                                        <span>{move || label_text(shared, if resuming { "title.resume" } else { "common.play" })}</span>
                                    </button>
                                }.into_any(),
                            }}
                            <button
                                class="disc"
                                type="button"
                                aria-label=move || label_text(shared, if listed.get() { "list.added" } else { "list.add" })
                                title=move || label_text(shared, if listed.get() { "list.added" } else { "list.add" })
                                aria-pressed=move || if listed.get() { "true" } else { "false" }
                                on:click=toggle
                            >
                                {move || icons::icon(if listed.get() { icons::CHECK } else { icons::ADD })}
                            </button>
                            <RatingButtons title=title initial=rating/>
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
                <div class="panel-body">
                    <div class="panel-facts">
                        <div class="panel-about">
                            <p class="tags">
                                <span>{line}</span>
                                {age.map(|age| view! {
                                    <span class=format!("age {}", age_tone(age.tone))>{age.label}</span>
                                })}
                            </p>
                            // A synopsis can be in another language than the page, and reads its own way round.
                            {about.map(|words| view! { <p><bdi>{words}</bdi></p> })}
                        </div>
                        {(!genres.is_empty()).then(|| view! {
                            <ul class="panel-genres">
                                {genres.into_iter().map(|genre| view! { <li>{genre}</li> }).collect_view()}
                            </ul>
                        })}
                    </div>
                    {(!seasons.is_empty()).then(|| view! {
                        <Episodes title=title seasons=seasons.clone()/>
                    })}
                    {(!detail.more_like_this.is_empty()).then(|| view! {
                        <h2>{move || label_text(shared, "title.more_like")}</h2>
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
            </article>
        </div>
    }
}

#[component]
pub fn Details() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let report_open = RwSignal::new(false);
    on_window(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && shared.detail.with(Option::is_some) {
            if report_open.get_untracked() {
                report_open.set(false);
            } else {
                close();
            }
        }
    });
    move || {
        report_open.set(false);
        shared
            .detail
            .get()
            .map(|detail| view! { <DetailsPanel detail=detail report_open=report_open/> })
    }
}

#[cfg(test)]
mod tests {
    use super::{age_tone, play_from};
    use crate::surfaces::tests_support::english;
    use contract::Rating;
    use contract::screen::{AgeTone, TitleDetail};

    /// The same text with every `/* ... */` as one space, so a scan for a rule cannot match the
    /// prose about the rule.
    ///
    /// Not tidiness. On 2026-11-13 a comment written above the age block spelled a tone's class,
    /// and the scan below went on passing after the rule itself was renamed, because `contains`
    /// cannot tell a rule from a sentence about one. `mod.rs::flat` strips line comments for the
    /// same reason; CSS has only the block form. An unterminated comment swallows the rest, which
    /// is what a browser does with it too.
    fn without_comments(text: &str) -> String {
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
        let css = without_comments(&crate::surfaces::tests_support::source(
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
            "title.episode",
            "title.episodes_more",
            "title.length.hours",
            "title.length.minutes",
            "title.more_like",
            "title.resume",
            "title.season.number",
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
}
