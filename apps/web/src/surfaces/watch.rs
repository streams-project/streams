//! The player page. The core runs the session; this draws its state and passes on the controls.

use std::collections::BTreeMap;

use contract::account::ProfileSettings;
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod, PlayState, PlayView, SessionState};
use contract::play::{TimeWindow, WindowKind};
use leptos::html::Div;
use leptos::prelude::*;
use serde_json::json;

use super::words::{fill, in_digits};
use super::{label_text, maybe_text, watch_address};
use crate::host;
use crate::ports::{address, player};
use crate::state::Shared;

const CONTROLS_STAY_MS: i32 = 3000;

/// How far a key moves the film. The phone's `SEEK_MS` (`watch/Watch.kt:43`), which is the only
/// surface in this project that states one.
const SEEK_MS: u64 = 10_000;

/// A position as a clock, in this language's digits.
fn clock_text(ms: u64, digits: &str) -> String {
    let seconds = ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let plain = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    };
    in_digits(&plain, digits)
}

fn leave() {
    host::act(Action::Stop);
    address::back();
}

/// What a skip control does when pressed: jump ahead in this video, or open the next episode.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SkipTarget {
    Seek(u64),
    Next(String),
}

impl SkipTarget {
    fn run(&self) {
        self.apply(|to_ms| host::act(Action::Seek { to_ms }), host::go);
    }

    fn apply(&self, seek: impl FnOnce(u64), next: impl FnOnce(&str)) {
        match self {
            Self::Seek(to_ms) => seek(*to_ms),
            Self::Next(address) => next(address),
        }
    }
}

/// The skip control offered at a moment of the video: its label key and what pressing it does.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SkipOffer {
    label: &'static str,
    target: SkipTarget,
}

/// The first window of one of `kinds` that covers `at_ms`. `Moments.kt:33-34`, `Moments.swift:8-10`.
fn window_now<'a>(
    windows: &'a [TimeWindow],
    at_ms: u64,
    kinds: &[WindowKind],
) -> Option<&'a TimeWindow> {
    windows.iter().find(|window| {
        kinds.contains(&window.kind) && (window.start_ms..window.end_ms).contains(&at_ms)
    })
}

/// The skip offer for `play` at `at_ms`. `Watch.kt:257-258`, `:373-376`, `:488-494`;
/// `Watch.swift:209-210`, `:277`, `:400-403`.
fn skip_offer(play: &PlayView, at_ms: u64) -> Option<SkipOffer> {
    if play.state == PlayState::Failed {
        return None;
    }
    if let Some(part) = window_now(
        &play.windows,
        at_ms,
        &[WindowKind::Intro, WindowKind::Recap],
    ) {
        let label = match part.kind {
            WindowKind::Intro => "player.skip_intro",
            _ => "player.skip_recap",
        };
        return Some(SkipOffer {
            label,
            target: SkipTarget::Seek(part.seek_to_ms.unwrap_or(part.end_ms)),
        });
    }
    let episode = play.next_episode.as_ref()?;
    window_now(&play.windows, at_ms, &[WindowKind::Credits]).map(|_| SkipOffer {
        label: "player.next",
        target: SkipTarget::Next(watch_address(play.title, Some(episode))),
    })
}

/// The active skip offer for the current playback state and clock, with its localized words.
fn active_skip(shared: Shared) -> Option<(String, SkipOffer)> {
    let at_ms = shared.clock.get().time_ms;
    let offer = shared
        .play
        .with(|play| play.as_ref().and_then(|play| skip_offer(play, at_ms)))?;
    let words = maybe_text(shared, offer.label)?;
    Some((words, offer))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CaptionSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CaptionSize {
    const fn wire(self) -> &'static str {
        match self {
            Self::Small => "0",
            Self::Medium => "1",
            Self::Large => "2",
        }
    }

    const fn css(self) -> &'static str {
        match self {
            Self::Small => "80%",
            Self::Medium => "100%",
            Self::Large => "130%",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Small => "settings.size_small",
            Self::Medium => "settings.size_medium",
            Self::Large => "settings.size_large",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "0" | "small" => Self::Small,
            "2" | "large" => Self::Large,
            _ => Self::Medium,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CaptionColor {
    #[default]
    White,
    Yellow,
}

impl CaptionColor {
    const fn wire(self) -> &'static str {
        match self {
            Self::White => "#ffffff",
            Self::Yellow => "#ffff00",
        }
    }

    const fn css(self) -> &'static str {
        self.wire()
    }

    const fn label(self) -> &'static str {
        match self {
            Self::White => "settings.color_white",
            Self::Yellow => "settings.color_yellow",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "#ffff00" | "yellow" => Self::Yellow,
            _ => Self::White,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CaptionBg {
    #[default]
    None,
    Black,
}

impl CaptionBg {
    const fn wire(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Black => "black",
        }
    }

    const fn css(self) -> &'static str {
        match self {
            Self::None => "transparent",
            Self::Black => "rgb(0 0 0 / 90%)",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::None => "settings.bg_none",
            Self::Black => "settings.bg_black",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "black" | "#000000" | "#000" => Self::Black,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CaptionStyle {
    size: CaptionSize,
    color: CaptionColor,
    background: CaptionBg,
}

impl CaptionStyle {
    fn from_map(map: &BTreeMap<String, String>) -> Self {
        Self {
            size: map
                .get("size")
                .map_or(CaptionSize::Medium, |v| CaptionSize::parse(v)),
            color: map
                .get("color")
                .map_or(CaptionColor::White, |v| CaptionColor::parse(v)),
            background: map
                .get("background")
                .map_or(CaptionBg::None, |v| CaptionBg::parse(v)),
        }
    }

    fn to_setting_json(self) -> String {
        json!({
            "size": self.size.wire(),
            "color": self.color.wire(),
            "background": self.background.wire(),
        })
        .to_string()
    }
}

#[component]
pub fn Watch() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let stage = NodeRef::<Div>::new();
    let silent = RwSignal::new(false);
    let shown = RwSignal::new(true);
    let idle = RwSignal::new(0_u32);
    let caption_style = RwSignal::new(CaptionStyle::default());
    let captions_open = RwSignal::new(false);
    let caption_edited = RwSignal::new(false);
    let loaded_profile = RwSignal::new(None::<String>);
    stage.on_load(move |element| {
        player::attach(&element, shared);
        let style = caption_style.get_untracked();
        player::caption_style(
            style.size.wire(),
            style.color.wire(),
            style.background.wire(),
        );
    });
    Effect::new(move |_| {
        shared.clock.track();
        silent.set(player::muted());
    });
    let active_profile = Memo::new(move |_| {
        shared.session.with(|session| {
            session
                .as_ref()
                .filter(|s| s.state == SessionState::SignedIn)
                .and_then(|s| s.profile.clone())
        })
    });
    Effect::new(move |_| {
        let Some(profile) = active_profile.get() else {
            return;
        };
        if loaded_profile.get_untracked().as_deref() == Some(profile.as_str()) {
            return;
        }
        loaded_profile.set(Some(profile));
        host::ask(
            HttpMethod::Get,
            "/v1/profiles/me/settings",
            None,
            move |status, text| {
                if !(200..300).contains(&status) || caption_edited.get_untracked() {
                    return;
                }
                if let Ok(settings) = serde_json::from_str::<ProfileSettings>(&text) {
                    caption_style.set(CaptionStyle::from_map(&settings.subtitle_style));
                }
            },
        );
    });
    Effect::new(move |_| {
        let style = caption_style.get();
        player::caption_style(
            style.size.wire(),
            style.color.wire(),
            style.background.wire(),
        );
    });
    let state = Memo::new(move |_| {
        shared
            .play
            .with(|play| play.as_ref().map(|play| play.state))
    });
    let playing = move || state.get() == Some(PlayState::Playing);
    let flip = move || {
        if playing() {
            host::act(Action::Pause);
        } else {
            host::act(Action::Unpause);
        }
    };
    let wake = move || {
        shown.set(true);
        let count = idle.get_untracked() + 1;
        idle.set(count);
        set_timeout(
            move || {
                if idle.get_untracked() == count && playing() && !captions_open.get_untracked() {
                    shown.set(false);
                }
            },
            std::time::Duration::from_millis(CONTROLS_STAY_MS as u64),
        );
    };
    let apply_style = move |next: CaptionStyle| {
        caption_edited.set(true);
        caption_style.set(next);
        wake();
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::SubtitleStyle,
                value: next.to_setting_json(),
            },
        });
    };
    let seek = move |event: leptos::ev::Event| {
        if let Ok(to_ms) = event_target_value(&event).parse() {
            host::act(Action::Seek { to_ms });
        }
    };
    // The keys the phone's player answers (`watch/Watch.kt:69-79`): play and pause, and ten seconds
    // either way. A page that answered a tap and no key at all was a player a keyboard could start
    // and never pause, which is what this was: the whole surface was one `div` with a click
    // handler, reachable by no key and announced to no reader.
    let _keys = window_event_listener(leptos::ev::keydown, move |event| {
        if captions_open.get_untracked() {
            if event.key() == "Escape" {
                captions_open.set(false);
                event.prevent_default();
                wake();
            }
            return;
        }
        let at = shared.clock.get_untracked().time_ms;
        match event.key().as_str() {
            " " | "Enter" | "MediaPlayPause" | "k" => flip(),
            "ArrowLeft" => host::act(Action::Seek {
                to_ms: at.saturating_sub(SEEK_MS),
            }),
            "ArrowRight" => host::act(Action::Seek {
                to_ms: at.saturating_add(SEEK_MS),
            }),
            "Escape" => leave(),
            _ => return,
        }
        event.prevent_default();
        wake();
    });
    let next = move || {
        shared.play.with(|play| {
            play.as_ref().and_then(|play| {
                let episode = play.next_episode.as_ref()?;
                Some(watch_address(play.title, Some(episode)))
            })
        })
    };
    let position_says = move || {
        let clock = shared.clock.get();
        let digits = shared.digits.get();
        let said = maybe_text(shared, "say.position")?;
        let said = fill(&said, "at", &clock_text(clock.time_ms, &digits));
        Some(fill(
            &said,
            "length",
            &clock_text(clock.duration_ms, &digits),
        ))
    };
    view! {
        <div
            class="watch"
            class:bare=move || !shown.get() && !captions_open.get()
            style=move || {
                let style = caption_style.get();
                format!(
                    "--cue-size:{};--cue-color:{};--cue-bg:{};",
                    style.size.css(),
                    style.color.css(),
                    style.background.css()
                )
            }
            on:mousemove=move |_| wake()
        >
            // The picture is the film, and the film is not words. The controls below are what a
            // reader reaches, so the stage is marked rather than left as a silent stop.
            <div class="stage" node_ref=stage aria-hidden="true"></div>
            {move || matches!(state.get(), None | Some(PlayState::Resolving | PlayState::Starting | PlayState::Stalled | PlayState::Switching))
                .then(|| view! {
                    <div class="ring" role="status" aria-label=move || label_text(shared, "say.loading")></div>
                })}
            {move || (state.get() == Some(PlayState::Failed)).then(|| view! {
                <p class="watch-fail" role="alert">{label_text(shared, "error.no_source")}</p>
            })}
            <div class="watch-top">
                <button
                    class="plain"
                    aria-label=move || label_text(shared, "player.back")
                    on:click=move |_| leave()
                >
                    {move || label_text(shared, "player.back")}
                </button>
            </div>
            {move || active_skip(shared).map(|(words, offer)| view! {
                <button
                    class="solid watch-skip"
                    on:click=move |_| offer.target.run()
                >
                    {words}
                </button>
            })}
            {move || captions_open.get().then(|| view! {
                <div
                    id="watch-captions"
                    class="watch-popover"
                    role="dialog"
                    aria-label=move || label_text(shared, "settings.subtitles")
                >
                    <div class="watch-popover-head">
                        <h2>{move || label_text(shared, "settings.subtitles")}</h2>
                        <button
                            class="plain"
                            aria-label=move || label_text(shared, "say.close")
                            on:click=move |_| {
                                captions_open.set(false);
                                wake();
                            }
                        >
                            {move || label_text(shared, "say.close")}
                        </button>
                    </div>
                    <div class="caption-preview">
                        <span>{move || label_text(shared, "settings.subtitle_preview")}</span>
                    </div>
                    <div class="caption-group">
                        <span class="caption-label">{move || label_text(shared, "settings.subtitle_size")}</span>
                        <div class="caption-options">
                            {[CaptionSize::Small, CaptionSize::Medium, CaptionSize::Large].into_iter().map(|size| {
                                let selected = move || caption_style.get().size == size;
                                view! {
                                    <button
                                        type="button"
                                        class="caption-option"
                                        class:chosen=selected
                                        aria-pressed=move || if selected() { "true" } else { "false" }
                                        on:click=move |_| {
                                            let mut next = caption_style.get_untracked();
                                            next.size = size;
                                            apply_style(next);
                                        }
                                    >
                                        {move || label_text(shared, size.label())}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div class="caption-group">
                        <span class="caption-label">{move || label_text(shared, "settings.subtitle_color")}</span>
                        <div class="caption-options">
                            {[CaptionColor::White, CaptionColor::Yellow].into_iter().map(|color| {
                                let selected = move || caption_style.get().color == color;
                                view! {
                                    <button
                                        type="button"
                                        class="caption-option"
                                        class:chosen=selected
                                        aria-pressed=move || if selected() { "true" } else { "false" }
                                        on:click=move |_| {
                                            let mut next = caption_style.get_untracked();
                                            next.color = color;
                                            apply_style(next);
                                        }
                                    >
                                        {move || label_text(shared, color.label())}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div class="caption-group">
                        <span class="caption-label">{move || label_text(shared, "settings.subtitle_background")}</span>
                        <div class="caption-options">
                            {[CaptionBg::None, CaptionBg::Black].into_iter().map(|background| {
                                let selected = move || caption_style.get().background == background;
                                view! {
                                    <button
                                        type="button"
                                        class="caption-option"
                                        class:chosen=selected
                                        aria-pressed=move || if selected() { "true" } else { "false" }
                                        on:click=move |_| {
                                            let mut next = caption_style.get_untracked();
                                            next.background = background;
                                            apply_style(next);
                                        }
                                    >
                                        {move || label_text(shared, background.label())}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                </div>
            })}
            <div class="watch-bottom">
                // The bar is a slider, and a slider has to say where it is: a reader hears a bare
                // number from a range otherwise, with no idea what of.
                <input type="range" min="0" step="1000"
                    aria-label=move || label_text(shared, "say.position")
                    aria-valuetext=position_says
                    prop:max=move || shared.clock.get().duration_ms.to_string()
                    prop:value=move || shared.clock.get().time_ms.to_string()
                    on:change=seek/>
                <div class="watch-row">
                    <button
                        class="plain"
                        aria-label=move || label_text(shared, if playing() { "say.pause" } else { "common.play" })
                        on:click=move |_| flip()
                    >
                        {move || label_text(shared, if playing() { "say.pause" } else { "common.play" })}
                    </button>
                    <span>{position_says}</span>
                    <span class="grow"></span>
                    {move || silent.get().then(|| view! {
                        <button
                            class="plain"
                            aria-label=move || label_text(shared, "player.unmute")
                            on:click=move |_| {
                                player::unmute();
                                silent.set(false);
                            }
                        >
                            {move || label_text(shared, "player.unmute")}
                        </button>
                    })}
                    {move || (shared.audio.with(Vec::len) > 1).then(|| view! {
                        <select aria-label=move || label_text(shared, "player.audio") on:change=move |event| {
                            host::act(Action::SelectAudio { track: event_target_value(&event) });
                        }>
                            {shared.audio.get().into_iter().map(|track| {
                                let name = track.label.or(track.lang).unwrap_or_else(|| track.id.clone());
                                view! { <option value=track.id>{name}</option> }
                            }).collect_view()}
                        </select>
                    })}
                    {move || (!shared.text.with(Vec::is_empty)).then(|| view! {
                        <select aria-label=move || label_text(shared, "player.subtitles") on:change=move |event| {
                            let track = event_target_value(&event);
                            let track = (!track.is_empty()).then_some(track);
                            host::act(Action::SelectText { track });
                        }>
                            <option value="">{move || label_text(shared, "player.subtitles_off")}</option>
                            {shared.text.get().into_iter().map(|track| {
                                let name = track.label.or(track.lang).unwrap_or_else(|| track.id.clone());
                                view! { <option value=track.id>{name}</option> }
                            }).collect_view()}
                        </select>
                    })}
                    <button
                        class="plain"
                        aria-label=move || label_text(shared, "settings.subtitles")
                        aria-expanded=move || if captions_open.get() { "true" } else { "false" }
                        aria-controls="watch-captions"
                        on:click=move |_| {
                            captions_open.update(|open| *open = !*open);
                            wake();
                        }
                    >
                        {move || label_text(shared, "settings.subtitles")}
                    </button>
                    {move || next().map(|address| view! {
                        <button class="plain" on:click=move |_| host::go(&address)>
                            {move || label_text(shared, "player.next")}
                        </button>
                    })}
                    <button
                        class="plain"
                        aria-label=move || label_text(shared, "player.full_screen")
                        on:click=move |_| player::fullscreen()
                    >
                        <span aria-hidden="true">"⛶"</span>
                    </button>
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{PlayState, PlayView};
    use contract::play::{TimeWindow, WindowKind};
    use contract::{EpisodeRef, TitleKey, TitleKind};
    use leptos::prelude::{Owner, Set};

    use super::{SEEK_MS, SkipOffer, SkipTarget, active_skip, clock_text, skip_offer};
    use crate::state::{Clock, Shared};
    use crate::surfaces::tests_support::{english, numbers, source};

    #[test]
    fn a_position_reads_as_a_clock_in_the_language_s_own_digits() {
        assert_eq!(clock_text(0, "latn"), "0:00");
        assert_eq!(clock_text(65_000, "latn"), "1:05");
        // An hour in, so the hours appear; and the minutes and seconds keep their two places.
        assert_eq!(clock_text(3_605_000, "latn"), "1:00:05");
        assert_eq!(clock_text(7_384_000, "latn"), "2:03:04");
        // Arabic writes its own digits, and the colon stays where it is.
        assert_eq!(clock_text(65_000, "arab"), "١:٠٥");
        assert_eq!(clock_text(3_605_000, "arabext"), "۱:۰۰:۰۵");
    }

    /// A key moves the film as far as it moves it on the phone.
    #[test]
    fn a_key_moves_the_film_the_phone_s_distance() {
        let phone =
            source("apps/android/surfaces/phone/src/main/kotlin/streams/phone/watch/Watch.kt");
        // The phone writes it with an underscore between the thousands, which is part of the
        // number and not the end of it.
        let said = numbers(&["SEEK_MS = ", "L"], &phone, "the phone's seek step")[0];
        assert_eq!(said, SEEK_MS as f64);
    }

    #[test]
    fn a_time_window_offers_the_right_skip_label_and_runs_its_action() {
        Owner::new().with(|| {
            let shared = Shared::new();
            shared.strings.set(english());
            let play = PlayView {
                state: PlayState::Playing,
                title: TitleKey::new(TitleKind::Tv, 42).expect("a valid title key"),
                episode: Some(EpisodeRef {
                    season: 1,
                    episode: 2,
                }),
                attempt: Some(String::from("a1")),
                windows: vec![
                    TimeWindow {
                        kind: WindowKind::Recap,
                        start_ms: 5_000,
                        end_ms: 25_000,
                        seek_to_ms: None,
                        text: None,
                    },
                    TimeWindow {
                        kind: WindowKind::Intro,
                        start_ms: 30_000,
                        end_ms: 90_000,
                        seek_to_ms: Some(92_000),
                        text: None,
                    },
                    TimeWindow {
                        kind: WindowKind::Credits,
                        start_ms: 1_200_000,
                        end_ms: 1_260_000,
                        seek_to_ms: None,
                        text: None,
                    },
                ],
                next_episode: Some(EpisodeRef {
                    season: 1,
                    episode: 3,
                }),
                still_asking: false,
                download_play_id: None,
            };
            shared.play.set(Some(play.clone()));

            // Before any window starts, no skip control is shown.
            shared.clock.set(Clock {
                time_ms: 4_999,
                duration_ms: 1_260_000,
            });
            assert_eq!(active_skip(shared), None);

            // Inside the recap window, the control shows "Skip Recap" and seeks to `end_ms` when
            // `seek_to_ms` is absent.
            shared.clock.set(Clock {
                time_ms: 5_000,
                duration_ms: 1_260_000,
            });
            let (words, offer) = active_skip(shared).expect("recap skip offer");
            assert_eq!(words, "Skip Recap");
            assert_eq!(
                offer,
                SkipOffer {
                    label: "player.skip_recap",
                    target: SkipTarget::Seek(25_000),
                }
            );
            let mut sought = None;
            let mut opened = None;
            offer.target.apply(
                |to_ms| sought = Some(to_ms),
                |addr| opened = Some(addr.to_owned()),
            );
            assert_eq!(sought, Some(25_000));
            assert_eq!(opened, None);

            // The end boundary is exclusive.
            shared.clock.set(Clock {
                time_ms: 25_000,
                duration_ms: 1_260_000,
            });
            assert_eq!(active_skip(shared), None);

            // Inside the intro window, the control shows "Skip Intro" and seeks to `seek_to_ms`.
            shared.clock.set(Clock {
                time_ms: 45_000,
                duration_ms: 1_260_000,
            });
            let (words, offer) = active_skip(shared).expect("intro skip offer");
            assert_eq!(words, "Skip Intro");
            assert_eq!(
                offer,
                SkipOffer {
                    label: "player.skip_intro",
                    target: SkipTarget::Seek(92_000),
                }
            );
            let mut sought = None;
            offer.target.apply(|to_ms| sought = Some(to_ms), |_| {});
            assert_eq!(sought, Some(92_000));

            // Inside the credits window with a next episode available, the control shows
            // "Next Episode" and navigates to that episode's watch address.
            shared.clock.set(Clock {
                time_ms: 1_210_000,
                duration_ms: 1_260_000,
            });
            let (words, offer) = active_skip(shared).expect("credits next offer");
            assert_eq!(words, "Next Episode");
            assert_eq!(
                offer,
                SkipOffer {
                    label: "player.next",
                    target: SkipTarget::Next(String::from("/watch/tv/42/1/3")),
                }
            );
            let mut opened = None;
            offer
                .target
                .apply(|_| {}, |addr| opened = Some(addr.to_owned()));
            assert_eq!(opened.as_deref(), Some("/watch/tv/42/1/3"));

            // Credits without a next episode offer nothing, and a failed play offers nothing.
            let mut finale = play.clone();
            finale.next_episode = None;
            assert_eq!(skip_offer(&finale, 1_210_000), None);

            let mut failed = play;
            failed.state = PlayState::Failed;
            assert_eq!(skip_offer(&failed, 45_000), None);
        });
    }

    #[test]
    fn every_label_this_player_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.play",
            "error.no_source",
            "player.audio",
            "player.back",
            "player.full_screen",
            "player.next",
            "player.skip_intro",
            "player.skip_recap",
            "player.subtitles",
            "player.subtitles_off",
            "player.unmute",
            "say.close",
            "say.loading",
            "say.pause",
            "say.position",
            "settings.bg_black",
            "settings.bg_none",
            "settings.color_white",
            "settings.color_yellow",
            "settings.size_large",
            "settings.size_medium",
            "settings.size_small",
            "settings.subtitle_background",
            "settings.subtitle_color",
            "settings.subtitle_preview",
            "settings.subtitle_size",
            "settings.subtitles",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn caption_style_parses_wire_and_word_values_and_serializes_canonical_json() {
        use std::collections::BTreeMap;

        use super::{CaptionBg, CaptionColor, CaptionSize, CaptionStyle};

        assert_eq!(
            CaptionStyle::from_map(&BTreeMap::new()),
            CaptionStyle {
                size: CaptionSize::Medium,
                color: CaptionColor::White,
                background: CaptionBg::None,
            }
        );

        let words = BTreeMap::from([
            (String::from("size"), String::from("large")),
            (String::from("color"), String::from("yellow")),
            (String::from("background"), String::from("black")),
        ]);
        let parsed = CaptionStyle::from_map(&words);
        assert_eq!(
            parsed,
            CaptionStyle {
                size: CaptionSize::Large,
                color: CaptionColor::Yellow,
                background: CaptionBg::Black,
            }
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&parsed.to_setting_json()).unwrap(),
            serde_json::json!({
                "size": "2",
                "color": "#ffff00",
                "background": "black"
            })
        );

        let small = BTreeMap::from([
            (String::from("size"), String::from("0")),
            (String::from("color"), String::from("#FFFFFF")),
            (String::from("background"), String::from("none")),
        ]);
        assert_eq!(
            CaptionStyle::from_map(&small),
            CaptionStyle {
                size: CaptionSize::Small,
                color: CaptionColor::White,
                background: CaptionBg::None,
            }
        );
    }

    #[test]
    fn stylesheet_wires_video_cue_styles_to_caption_variables() {
        let css = source("apps/web/style.css");
        let flat_css = crate::surfaces::tests_support::flat(&css);
        assert!(
            flat_css.contains(
                "video::cue { font-size: var(--cue-size); color: var(--cue-color); background-color: var(--cue-bg);"
            ),
            "apps/web/style.css must style video::cue with --cue-size, --cue-color, and --cue-bg"
        );
    }
}
