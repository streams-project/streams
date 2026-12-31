//! The player page. The core runs the session; this draws its state and passes on the controls.

use std::collections::{BTreeMap, BTreeSet};

use contract::account::ProfileSettings;
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod, PlayState, PlayView, SessionState};
use contract::play::{Cue, SubtitleBody, SubtitleLanguage, TimeWindow, WindowKind};
use contract::screen::{AgeMark, AgeTone, TitleDetail};
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::age::AgeTicket;
use super::report::{self, Trouble};
use super::words::{fill, filled, in_digits, number, readable_language};
use super::{focus, icons, label_text, maybe_text, on_window, txt, watch_address};
use crate::host;
use crate::ports::{address, player};
use crate::state::Shared;

const CONTROLS_STAY_MS: i32 = 3200;
const PAUSE_SCREEN_IDLE_MS: i32 = 7500;
const FLASH_STAY_MS: i32 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlashKind {
    Play,
    Pause,
    Back10,
    Forward10,
}

/// Format season and episode from `strings/` (`title.season.number` and `title.episode`) so every
/// locale reads in its own words and digits rather than hardcoded English initials.
fn episode_label(shared: Shared, season: u32, episode: u32) -> Option<String> {
    let parts: Vec<String> = [
        ("title.season.number", season),
        ("title.episode", episode),
    ]
    .into_iter()
    .filter_map(|(key, n)| filled(shared, key, "n", &number(shared, n)))
    .filter(|text| !text.is_empty())
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn title_api_path(title: contract::TitleKey) -> String {
    format!("/v1/titles/{}", title.to_string().replace(':', "/"))
}

/// The maturity ticket shown at the start of play (`WindowKind::AgeCard`).
///
/// Prefers the title's server-decided [`AgeMark`] so the tone is never re-ranked from the label
/// alone, and never borrows a rating from a different title. Falls back to the active age-card
/// window's label with [`AgeTone::Unknown`] before title details arrive.
fn watch_age_mark(
    playing: contract::TitleKey,
    detail: Option<&TitleDetail>,
    window_label: Option<&str>,
) -> Option<AgeMark> {
    let label = window_label
        .map(str::trim)
        .filter(|text| !text.is_empty())?;
    if let Some(mark) = detail
        .filter(|d| d.title == playing)
        .and_then(|d| d.age.as_ref())
        .filter(|mark| !mark.label.trim().is_empty())
    {
        return Some(mark.clone());
    }
    Some(AgeMark {
        label: label.to_owned(),
        tone: AgeTone::Unknown,
    })
}

/// How far a key moves the film. The phone's `SEEK_MS` (`watch/Watch.kt:43`), which is the only
/// surface in this project that states one.
const SEEK_MS: u64 = 10_000;

const RATE_STEPS: [(u16, &str); 6] = [
    (50, "0.5×"),
    (75, "0.75×"),
    (100, "1×"),
    (125, "1.25×"),
    (150, "1.5×"),
    (200, "2×"),
];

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

/// Decide whether a global keydown event on the Watch page should trigger a player shortcut.
/// Keeps native interaction intact on form fields, sliders, buttons, and links.
fn should_handle_player_key(
    tag: &str,
    input_type: &str,
    content_editable: bool,
    key: &str,
    has_modifier: bool,
) -> bool {
    if has_modifier {
        return false;
    }
    if key == "Escape" {
        return true;
    }
    if content_editable {
        return false;
    }
    let upper = tag.to_ascii_uppercase();
    if upper == "TEXTAREA" || upper == "SELECT" {
        return false;
    }
    if upper == "INPUT" {
        if !input_type.eq_ignore_ascii_case("range") {
            return false;
        }
        return !matches!(
            key,
            "ArrowLeft"
                | "ArrowRight"
                | "ArrowUp"
                | "ArrowDown"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
        );
    }
    if (upper == "BUTTON" || upper == "A") && matches!(key, " " | "Enter") {
        return false;
    }
    true
}

fn key_target_allows(event: &web_sys::KeyboardEvent, key: &str) -> bool {
    let has_modifier = event.ctrl_key() || event.meta_key() || event.alt_key();
    let Some(target) = event.target() else {
        return !has_modifier;
    };
    let Ok(element) = target.dyn_into::<web_sys::Element>() else {
        return !has_modifier;
    };
    let tag = element.tag_name();
    let input_type = element
        .dyn_ref::<web_sys::HtmlInputElement>()
        .map(|input| input.type_())
        .unwrap_or_default();
    let editable = element
        .dyn_ref::<web_sys::HtmlElement>()
        .is_some_and(|html| html.is_content_editable());
    should_handle_player_key(&tag, &input_type, editable, key, has_modifier)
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

/// The active sidecar subtitle cue text for `time_ms`, joined across simultaneous lines.
fn active_cue_text(cues: &[Cue], time_ms: u64) -> Option<String> {
    let mut lines = Vec::new();
    for cue in cues {
        if cue.start_ms <= time_ms && time_ms < cue.end_ms && !cue.text.trim().is_empty() {
            lines.push(cue.text.trim());
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Human-readable display name for an embedded audio or subtitle track.
fn track_display_name(label: Option<&str>, lang: Option<&str>, fallback_id: &str) -> String {
    let resolved = readable_language(lang.unwrap_or(""), label.unwrap_or(""));
    if resolved.is_empty() {
        fallback_id.to_owned()
    } else {
        resolved
    }
}

/// Compute `(option_value_file_id, option_label, is_selected)` for a sidecar subtitle language.
///
/// When `active_file` is one of `lang.files` (including after `Action::NextSubtitleFile` cycles
/// past `files[0]`), the menu entry binds its `value` to that active file id so the menu stays
/// synchronized and displays `(k/n)` in the interface's digits when multiple files exist.
fn sidecar_option_state(
    lang: &SubtitleLanguage,
    active_file: Option<&str>,
    digits: &str,
) -> Option<(String, String, bool)> {
    let first = lang.files.first()?;
    let base = readable_language(&lang.lang, &lang.label);
    let base = if base.is_empty() {
        first.id.clone()
    } else {
        base
    };
    if let Some(active) = active_file
        && let Some(idx) = lang.files.iter().position(|f| f.id == active)
    {
        let label = if lang.files.len() > 1 {
            format!(
                "{base} ({}/{})",
                in_digits(&(idx + 1).to_string(), digits),
                in_digits(&lang.files.len().to_string(), digits)
            )
        } else {
            base
        };
        return Some((lang.files[idx].id.clone(), label, true));
    }
    Some((first.id.clone(), base, false))
}

/// True when an unusable sidecar subtitle response (`422 error.subtitle_unusable`) should
/// automatically advance to the next candidate file for the same language.
const fn should_advance_unusable_subtitle(
    status: u32,
    failed_in_lang: usize,
    total_in_lang: usize,
) -> bool {
    status == 422 && total_in_lang > 1 && failed_in_lang < total_in_lang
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

/// One line of the audio and subtitles panel: what choosing it sends, what it is called, and
/// whether it is the one playing now.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TrackRow {
    value: String,
    name: String,
    chosen: bool,
}

/// The audio column: every track the driver listed, the playing one chosen.
fn audio_rows(tracks: &[contract::driver::Track]) -> Vec<TrackRow> {
    tracks
        .iter()
        .map(|track| TrackRow {
            value: track.id.clone(),
            name: track_display_name(track.label.as_deref(), track.lang.as_deref(), &track.id),
            chosen: track.selected,
        })
        .collect()
}

/// The subtitles column: Off first, then the tracks inside the stream, then one line per language
/// of sidecar files. Off is chosen when nothing else is; a sidecar file outranks an embedded track
/// the driver still marks, because the core shows the sidecar one. `off` is Off's own words.
fn subtitle_rows(
    off: &str,
    embedded: &[contract::driver::Track],
    sidecar: &[SubtitleLanguage],
    active_sidecar: Option<&str>,
    digits: &str,
) -> Vec<TrackRow> {
    let mut rows = Vec::with_capacity(1 + embedded.len() + sidecar.len());
    let embedded_on = active_sidecar.is_none() && embedded.iter().any(|track| track.selected);
    rows.push(TrackRow {
        value: String::new(),
        name: off.to_owned(),
        chosen: active_sidecar.is_none() && !embedded_on,
    });
    rows.extend(embedded.iter().map(|track| TrackRow {
        value: track.id.clone(),
        name: track_display_name(track.label.as_deref(), track.lang.as_deref(), &track.id),
        chosen: active_sidecar.is_none() && track.selected,
    }));
    rows.extend(sidecar.iter().filter_map(|lang| {
        let (value, name, chosen) = sidecar_option_state(lang, active_sidecar, digits)?;
        Some(TrackRow {
            value,
            name,
            chosen,
        })
    }));
    rows
}

/// Whether the player offers the panel at all: a choice of audio, or any subtitles.
fn offers_tracks(audio: usize, embedded_text: usize, sidecar: &[SubtitleLanguage]) -> bool {
    audio > 1 || embedded_text > 0 || sidecar.iter().any(|lang| !lang.files.is_empty())
}

/// The label of the panel's button. The reference names it "Audio & Subtitles"; until this server has
/// those words, the two headings the panel already shows name it together.
const AUDIO_SUBTITLES: &str = "player.audio_subtitles";

fn tracks_button_name(shared: Shared) -> String {
    maybe_text(shared, AUDIO_SUBTITLES).unwrap_or_else(|| {
        format!(
            "{} / {}",
            label_text(shared, "player.audio"),
            label_text(shared, "player.subtitles")
        )
    })
}

/// The check beside the chosen line, drawn in the line's start padding as the reference does.
fn check_mark() -> impl IntoView {
    view! {
        <svg class="watch-tracks-check" viewBox="0 0 24 24" width="23" height="23" aria-hidden="true" focusable="false">
            <path fill="currentColor" d="M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41L9 16.17Z"/>
        </svg>
    }
}

/// Audio and subtitles, side by side: the reference's `selector-audio-subtitle` panel
/// (player reference of 2026-10-17): two columns, Audio the wider, headings over
/// lists of lines, a check on the chosen line, the panel scrolling inside itself. Note 126 keeps
/// it as ours in how it opens: a press on its button rather than a hover. Choosing a line keeps
/// the panel open, so a viewer can try a language and hear or read it before closing.
#[component]
fn TracksPanel(
    active_sub_file: Memo<Option<String>>,
    sidecar_has_more: Memo<bool>,
    failed_sub_files: RwSignal<BTreeSet<String>>,
    close: Callback<()>,
    touched: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Div>::new();
    focus::trap_modal(panel);
    let audio = Memo::new(move |_| shared.audio.with(|tracks| audio_rows(tracks)));
    let subtitles = Memo::new(move |_| {
        let off = label_text(shared, "player.subtitles_off");
        let digits = shared.digits.get();
        let active = active_sub_file.get();
        shared.text.with(|embedded| {
            shared.play.with(|play| {
                let sidecar = play
                    .as_ref()
                    .and_then(|p| p.subtitles.as_ref())
                    .map_or(&[][..], |list| list.languages.as_slice());
                subtitle_rows(&off, embedded, sidecar, active.as_deref(), &digits)
            })
        })
    });
    view! {
        <div
            id="watch-tracks"
            node_ref=panel
            class="watch-tracks"
            role="dialog"
            aria-modal="true"
            aria-label=move || tracks_button_name(shared)
        >
            <button
                class="plain close watch-tracks-close"
                type="button"
                aria-label=txt(shared, "say.close")
                on:click=move |_| close.run(())
            >
                <span aria-hidden="true">"×"</span>
            </button>
            {move || (!audio.with(Vec::is_empty)).then(|| view! {
                <section class="watch-tracks-column watch-tracks-audio">
                    <h3 id="watch-tracks-audio-head">{txt(shared, "player.audio")}</h3>
                    <div class="watch-tracks-list" role="radiogroup" aria-labelledby="watch-tracks-audio-head">
                        {move || audio.get().into_iter().map(|row| {
                            let value = row.value.clone();
                            view! {
                                <button
                                    type="button"
                                    role="radio"
                                    class="watch-tracks-item"
                                    class:chosen=row.chosen
                                    aria-checked=if row.chosen { "true" } else { "false" }
                                    on:click=move |_| {
                                        host::act(Action::SelectAudio { track: value.clone() });
                                        touched.run(());
                                    }
                                >
                                    {row.chosen.then(check_mark)}
                                    <span dir="auto">{row.name}</span>
                                </button>
                            }
                        }).collect_view()}
                    </div>
                </section>
            })}
            <section class="watch-tracks-column watch-tracks-subtitles">
                <h3 id="watch-tracks-subtitles-head">{txt(shared, "player.subtitles")}</h3>
                <div class="watch-tracks-list" role="radiogroup" aria-labelledby="watch-tracks-subtitles-head">
                    {move || subtitles.get().into_iter().map(|row| {
                        let value = row.value.clone();
                        view! {
                            <button
                                type="button"
                                role="radio"
                                class="watch-tracks-item"
                                class:chosen=row.chosen
                                aria-checked=if row.chosen { "true" } else { "false" }
                                on:click=move |_| {
                                    let track = (!value.is_empty()).then(|| value.clone());
                                    failed_sub_files.set(BTreeSet::new());
                                    host::act(Action::SelectText { track });
                                    touched.run(());
                                }
                            >
                                {row.chosen.then(check_mark)}
                                <span dir="auto">{row.name}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
                {move || sidecar_has_more.get().then(|| view! {
                    <button
                        class="watch-tracks-more"
                        type="button"
                        on:click=move |_| {
                            host::act(Action::NextSubtitleFile);
                            touched.run(());
                        }
                    >
                        {txt(shared, "player.next_subtitle")}
                    </button>
                })}
            </section>
        </div>
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CaptionSize {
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

    pub(super) const fn css(self) -> &'static str {
        match self {
            Self::Small => "80%",
            Self::Medium => "100%",
            Self::Large => "130%",
        }
    }

    pub(super) const fn label(self) -> &'static str {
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
pub(super) enum CaptionColor {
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

    pub(super) const fn css(self) -> &'static str {
        self.wire()
    }

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::White => "settings.color_white",
            Self::Yellow => "settings.color_yellow",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            // The second is what the Apple apps kept.
            "#ffff00" | "#ffd54f" | "yellow" => Self::Yellow,
            _ => Self::White,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CaptionBg {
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

    pub(super) const fn css(self) -> &'static str {
        match self {
            Self::None => "transparent",
            Self::Black => "rgb(0 0 0 / 90%)",
        }
    }

    pub(super) const fn label(self) -> &'static str {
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
pub(super) struct CaptionStyle {
    pub(super) size: CaptionSize,
    pub(super) color: CaptionColor,
    pub(super) background: CaptionBg,
}

impl CaptionStyle {
    pub(super) fn from_map(map: &BTreeMap<String, String>) -> Self {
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

    pub(super) fn to_setting_json(self) -> String {
        format!(
            r#"{{"size":"{}","color":"{}","background":"{}"}}"#,
            self.size.wire(),
            self.color.wire(),
            self.background.wire()
        )
    }
}

#[component]
fn CaptionsPopover(
    caption_style: RwSignal<CaptionStyle>,
    apply_style: Callback<CaptionStyle>,
    close: Callback<()>,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Div>::new();
    focus::trap_modal(panel);
    view! {
        <div
            id="watch-captions"
            node_ref=panel
            class="watch-popover"
            role="dialog"
            aria-modal="true"
            aria-label=txt(shared, "settings.subtitles")
        >
            <div class="watch-popover-head">
                <h2>{txt(shared, "settings.subtitles")}</h2>
                <button
                    class="plain"
                    aria-label=txt(shared, "say.close")
                    on:click=move |_| close.run(())
                >
                    {txt(shared, "say.close")}
                </button>
            </div>
            <div class="caption-preview">
                <span>{txt(shared, "settings.subtitle_preview")}</span>
            </div>
            <div class="caption-group">
                <span class="caption-label">{txt(shared, "settings.subtitle_size")}</span>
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
                                    apply_style.run(next);
                                }
                            >
                                {move || label_text(shared, size.label())}
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
            <div class="caption-group">
                <span class="caption-label">{txt(shared, "settings.subtitle_color")}</span>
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
                                    apply_style.run(next);
                                }
                            >
                                {move || label_text(shared, color.label())}
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
            <div class="caption-group">
                <span class="caption-label">{txt(shared, "settings.subtitle_background")}</span>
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
                                    apply_style.run(next);
                                }
                            >
                                {move || label_text(shared, background.label())}
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}

#[component]
fn StillWatching() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Div>::new();
    focus::trap_modal(panel);
    let continue_play = move |_| {
        let next_addr = shared.play.with_untracked(|play| {
            play.as_ref().and_then(|p| {
                let ep = p.next_episode.as_ref()?;
                Some(watch_address(p.title, Some(ep)))
            })
        });
        if let Some(addr) = next_addr {
            host::go(&addr);
        } else {
            host::act(Action::Unpause);
        }
    };
    view! {
        <div class="watch-still-scrim">
            <div
                class="watch-dialog watch-still"
                node_ref=panel
                role="dialog"
                aria-modal="true"
                aria-label=txt(shared, "player.still")
            >
                <h2>{txt(shared, "player.still")}</h2>
                <div class="watch-dialog-actions">
                    <button class="watch-btn-secondary" on:click=move |_| leave()>
                        {txt(shared, "player.still.no")}
                    </button>
                    <button class="watch-btn-primary" on:click=continue_play>
                        {txt(shared, "player.still.yes")}
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn SpeedPopover(rate: RwSignal<u16>, close: Callback<()>, touched: Callback<()>) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let panel = NodeRef::<Div>::new();
    focus::trap_modal(panel);
    view! {
        <div
            class="watch-speed-panel"
            id="watch-speed"
            node_ref=panel
            role="dialog"
            aria-label=txt(shared, "player.speed")
        >
            <h3 class="watch-speed-title">{txt(shared, "player.speed")}</h3>
            <div class="watch-speed-track" dir="ltr">
                <div class="watch-speed-line" aria-hidden="true"></div>
                {RATE_STEPS.into_iter().map(|(percent, label)| {
                    let chosen = move || rate.get() == percent;
                    view! {
                        <button
                            type="button"
                            class="watch-speed-stop"
                            class:chosen=chosen
                            aria-pressed=move || if chosen() { "true" } else { "false" }
                            on:click=move |_| {
                                rate.set(percent);
                                host::act(Action::SetRate {
                                    percent: u32::from(percent),
                                });
                                touched.run(());
                                close.run(());
                            }
                        >
                            <span class="watch-speed-dot" aria-hidden="true"></span>
                            <span class="watch-speed-label">
                                {move || in_digits(label, &shared.digits.get())}
                            </span>
                        </button>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}

#[component]
pub fn Watch() -> impl IntoView {
    let shared = expect_context::<Shared>();
    let stage = NodeRef::<Div>::new();
    let silent = RwSignal::new(false);
    let volume = RwSignal::new(100_u8);
    let rate = RwSignal::new(100_u16);
    let shown = RwSignal::new(true);
    let idle = RwSignal::new(0_u32);
    let idle_timer = StoredValue::new_local(None::<crate::ports::timers::Timeout>);
    let pause_screen = RwSignal::new(false);
    let pause_timer = StoredValue::new_local(None::<crate::ports::timers::Timeout>);
    let flash_kind = RwSignal::new(None::<FlashKind>);
    let flash_token = RwSignal::new(0_u32);
    let flash_timer = StoredValue::new_local(None::<crate::ports::timers::Timeout>);
    let hover_frac = RwSignal::new(None::<f64>);
    let fetched_detail = RwSignal::new(None::<TitleDetail>);
    let fetched_key = RwSignal::new(None::<contract::TitleKey>);
    let caption_style = RwSignal::new(CaptionStyle::default());
    let captions_open = RwSignal::new(false);
    let caption_edited = RwSignal::new(false);
    let loaded_profile = RwSignal::new(None::<String>);
    let sidecar_cues = RwSignal::new(Vec::<Cue>::new());
    let loaded_sub_file = RwSignal::new(None::<String>);
    let failed_sub_files = RwSignal::new(BTreeSet::<String>::new());
    let tracked_attempt = RwSignal::new(None::<String>);
    let tracks_open = RwSignal::new(false);
    let speed_open = RwSignal::new(false);
    let report_open = RwSignal::new(false);
    let report_preset = RwSignal::new(Trouble::Playback);

    let clear_idle = move || {
        let _ = idle_timer.try_update_value(Option::take);
    };
    let clear_pause_timer = move || {
        let _ = pause_timer.try_update_value(Option::take);
    };
    let clear_flash_timer = move || {
        let _ = flash_timer.try_update_value(Option::take);
    };

    on_cleanup(move || {
        clear_idle();
        clear_pause_timer();
        clear_flash_timer();
        player::detach();
    });

    stage.on_load(move |element| {
        player::preload();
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
                if !(200..300).contains(&status)
                    || caption_edited.try_get_untracked().unwrap_or(true)
                {
                    return;
                }
                if let Some(settings) = host::read::<ProfileSettings>(&text) {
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
    // Sync playback speed display with Core's PlayView.rate_percent.
    Effect::new(move |_| {
        let current_rate = shared
            .play
            .with(|play| play.as_ref().and_then(|p| p.rate_percent).unwrap_or(100));
        rate.set(u16::try_from(current_rate).unwrap_or(100));
    });
    // Fetch TitleDetail for centered title/episode and pause screen when not already loaded.
    Effect::new(move |_| {
        let Some(key) = shared.play.with(|play| play.as_ref().map(|p| p.title)) else {
            return;
        };
        if shared
            .detail
            .with_untracked(|d| d.as_ref().is_some_and(|d| d.title == key))
        {
            return;
        }
        if fetched_key.get_untracked() == Some(key) {
            return;
        }
        fetched_key.set(Some(key));
        let path = title_api_path(key);
        host::ask(HttpMethod::Get, &path, None, move |status, bytes| {
            if fetched_key.try_get_untracked().flatten() != Some(key) {
                return;
            }
            if (200..300).contains(&status)
                && let Some(detail) = host::read::<TitleDetail>(&bytes)
            {
                let _ = fetched_detail.try_set(Some(detail));
            }
        });
    });
    // Reset per-attempt unusable subtitle tracking when playback starts a new session.
    Effect::new(move |_| {
        let attempt = shared
            .play
            .with(|play| play.as_ref().and_then(|p| p.attempt.clone()));
        if tracked_attempt.get_untracked() != attempt {
            tracked_attempt.set(attempt);
            failed_sub_files.set(BTreeSet::new());
        }
    });
    // Fetch sidecar subtitle cues from `/v1/subtitles/{file}` whenever Core selects a file.
    let active_sub_file = Memo::new(move |_| {
        shared
            .play
            .with(|play| play.as_ref().and_then(|p| p.active_subtitle_file.clone()))
    });
    Effect::new(move |_| {
        let wanted = active_sub_file.get();
        if loaded_sub_file.get_untracked() == wanted {
            return;
        }
        loaded_sub_file.set(wanted.clone());
        sidecar_cues.set(Vec::new());
        let Some(file_id) = wanted else {
            return;
        };
        let encoded: String = js_sys::encode_uri_component(&file_id).into();
        let path = format!("/v1/subtitles/{encoded}");
        let expected = file_id.clone();
        host::ask(HttpMethod::Get, &path, None, move |status, bytes| {
            if loaded_sub_file.try_get_untracked().flatten().as_deref() != Some(expected.as_str()) {
                return;
            }
            if (200..300).contains(&status)
                && let Some(body) = host::read::<SubtitleBody>(&bytes)
            {
                sidecar_cues.set(body.cues);
            } else if status == 422 {
                let Some(mut failed_set) = failed_sub_files.try_get_untracked() else {
                    return;
                };
                failed_set.insert(expected.clone());
                let (failed_in_lang, total_in_lang) = shared.play.with_untracked(|play| {
                    play.as_ref()
                        .and_then(|p| p.subtitles.as_ref())
                        .and_then(|list| {
                            list.languages
                                .iter()
                                .find(|lang| lang.files.iter().any(|f| f.id == expected))
                        })
                        .map_or((0, 0), |lang| {
                            let failed_count = lang
                                .files
                                .iter()
                                .filter(|f| failed_set.contains(&f.id))
                                .count();
                            (failed_count, lang.files.len())
                        })
                });
                failed_sub_files.set(failed_set);
                if should_advance_unusable_subtitle(status, failed_in_lang, total_in_lang) {
                    host::act(Action::NextSubtitleFile);
                }
            }
        });
    });
    let sidecar_has_more = Memo::new(move |_| {
        shared.play.with(|play| {
            let Some(play) = play.as_ref() else {
                return false;
            };
            let Some(active) = play.active_subtitle_file.as_deref() else {
                return false;
            };
            play.subtitles.as_ref().is_some_and(|list| {
                list.languages
                    .iter()
                    .any(|lang| lang.files.len() > 1 && lang.files.iter().any(|f| f.id == active))
            })
        })
    });
    let state = Memo::new(move |_| {
        shared
            .play
            .with(|play| play.as_ref().map(|play| play.state))
    });
    let still_asking = Memo::new(move |_| {
        shared
            .play
            .with(|play| play.as_ref().is_some_and(|play| play.still_asking))
    });
    let playing = move || state.get() == Some(PlayState::Playing);
    let paused = move || state.get() == Some(PlayState::Paused);
    let failed = move || state.get() == Some(PlayState::Failed);
    let is_live = move || shared.clock.get().duration_ms == 0;
    let trigger_flash = move |kind: FlashKind| {
        clear_flash_timer();
        let next = flash_token.get_untracked().wrapping_add(1);
        flash_token.set(next);
        flash_kind.set(Some(kind));
        let handle = crate::ports::timers::Timeout::set(FLASH_STAY_MS, move || {
            let _ = flash_timer.try_update_value(Option::take);
            if flash_token.try_get_untracked() == Some(next) {
                let _ = flash_kind.try_set(None);
            }
        });
        let _ = flash_timer.try_set_value(handle);
    };
    let flip = move || {
        pause_screen.set(false);
        if playing() {
            host::act(Action::Pause);
            trigger_flash(FlashKind::Pause);
        } else {
            host::act(Action::Unpause);
            trigger_flash(FlashKind::Play);
        }
    };
    let toggle_mute = move || {
        if silent.get_untracked() {
            player::unmute();
            silent.set(false);
            if volume.get_untracked() == 0 {
                volume.set(100);
                player::set_volume(100);
            }
        } else {
            player::set_muted(true);
            silent.set(true);
        }
    };
    let set_vol = move |next: u8| {
        let clamped = next.min(100);
        volume.set(clamped);
        player::set_volume(clamped);
        let muted = clamped == 0;
        player::set_muted(muted);
        silent.set(muted);
    };
    let wake = move || {
        pause_screen.set(false);
        shown.set(true);
        let count = idle.get_untracked().wrapping_add(1);
        idle.set(count);
        clear_idle();
        clear_pause_timer();
        let handle = crate::ports::timers::Timeout::set(CONTROLS_STAY_MS, move || {
            let _ = idle_timer.try_update_value(Option::take);
            if idle.try_get_untracked() == Some(count)
                && state.try_get_untracked() == Some(Some(PlayState::Playing))
                && !captions_open.try_get_untracked().unwrap_or(false)
                && !tracks_open.try_get_untracked().unwrap_or(false)
                && !speed_open.try_get_untracked().unwrap_or(false)
                && !report_open.try_get_untracked().unwrap_or(false)
            {
                shown.try_set(false);
            }
        });
        let _ = idle_timer.try_set_value(handle);
        if state.get_untracked() == Some(PlayState::Paused) {
            let ph = crate::ports::timers::Timeout::set(PAUSE_SCREEN_IDLE_MS, move || {
                let _ = pause_timer.try_update_value(Option::take);
                if idle.try_get_untracked() == Some(count)
                    && state.try_get_untracked() == Some(Some(PlayState::Paused))
                    && !captions_open.try_get_untracked().unwrap_or(false)
                    && !tracks_open.try_get_untracked().unwrap_or(false)
                    && !speed_open.try_get_untracked().unwrap_or(false)
                    && !report_open.try_get_untracked().unwrap_or(false)
                {
                    let _ = pause_screen.try_set(true);
                }
            });
            let _ = pause_timer.try_set_value(ph);
        }
    };
    Effect::new(move |_| {
        if state.get() != Some(PlayState::Paused) {
            pause_screen.set(false);
            clear_pause_timer();
        }
    });
    let apply_style = Callback::new(move |next: CaptionStyle| {
        caption_edited.set(true);
        caption_style.set(next);
        wake();
        host::act(Action::Command {
            command: Command::Setting {
                key: SettingKey::SubtitleStyle,
                value: next.to_setting_json(),
            },
        });
    });
    let seek = move |event: leptos::ev::Event| {
        if let Ok(to_ms) = event_target_value(&event).parse() {
            host::act(Action::Seek { to_ms });
        }
    };
    let seek_by = move |delta: i64| {
        let clock = shared.clock.get_untracked();
        if clock.duration_ms == 0 {
            return;
        }
        let next = if delta < 0 {
            clock.time_ms.saturating_sub(delta.unsigned_abs())
        } else {
            clock
                .time_ms
                .saturating_add(delta as u64)
                .min(clock.duration_ms)
        };
        host::act(Action::Seek { to_ms: next });
        trigger_flash(if delta < 0 {
            FlashKind::Back10
        } else {
            FlashKind::Forward10
        });
        wake();
    };
    let retry = move |_| {
        let target = shared
            .play
            .with_untracked(|play| play.as_ref().map(|play| (play.title, play.episode.clone())));
        if let Some((title, episode)) = target {
            host::act(Action::Play { title, episode });
            wake();
        }
    };
    // Scoped player keyboard shortcuts: leave form fields, sliders, buttons, and links to native
    // handling so Space/Enter/Arrow keys never hijack interactive controls.
    on_window(leptos::ev::keydown, move |event| {
        let key = event.key();
        if report_open.get_untracked() {
            if key == "Escape" {
                report_open.set(false);
                event.prevent_default();
                wake();
            }
            return;
        }
        if captions_open.get_untracked() {
            if key == "Escape" {
                captions_open.set(false);
                event.prevent_default();
                wake();
            }
            return;
        }
        if tracks_open.get_untracked() {
            if key == "Escape" {
                tracks_open.set(false);
                event.prevent_default();
                wake();
            }
            return;
        }
        if speed_open.get_untracked() {
            if key == "Escape" {
                speed_open.set(false);
                event.prevent_default();
                wake();
            }
            return;
        }
        if !key_target_allows(&event, &key) {
            return;
        }
        let clock = shared.clock.get_untracked();
        match key.as_str() {
            " " | "k" | "MediaPlayPause" => flip(),
            "ArrowLeft" | "j" => {
                if clock.duration_ms == 0 {
                    return;
                }
                host::act(Action::Seek {
                    to_ms: clock.time_ms.saturating_sub(SEEK_MS),
                });
            }
            "ArrowRight" | "l" => {
                if clock.duration_ms == 0 {
                    return;
                }
                host::act(Action::Seek {
                    to_ms: clock.time_ms.saturating_add(SEEK_MS).min(clock.duration_ms),
                });
            }
            "ArrowUp" => set_vol(volume.get_untracked().saturating_add(10)),
            "ArrowDown" => set_vol(volume.get_untracked().saturating_sub(10)),
            "m" => toggle_mute(),
            "f" => player::fullscreen(),
            "c" => {
                tracks_open.set(false);
                report_open.set(false);
                captions_open.update(|open| *open = !*open);
            }
            "Escape" => leave(),
            _ => return,
        }
        event.prevent_default();
        wake();
    });
    let skip = Memo::new(move |_| active_skip(shared));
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
        if clock.duration_ms == 0 {
            return Some(clock_text(clock.time_ms, &digits));
        }
        let said = maybe_text(shared, "say.position")?;
        let said = fill(&said, "at", &clock_text(clock.time_ms, &digits));
        Some(fill(
            &said,
            "length",
            &clock_text(clock.duration_ms, &digits),
        ))
    };
    let last_pointer = RwSignal::new(String::new());
    let on_stage_tap = move |_event: leptos::ev::MouseEvent| {
        if last_pointer.get_untracked() == "touch" {
            let next_shown = !shown.get_untracked();
            shown.set(next_shown);
            if next_shown {
                wake();
            } else {
                clear_idle();
            }
        } else {
            flip();
            wake();
        }
    };
    let controls_hidden = move || {
        !shown.get()
            && playing()
            && !failed()
            && !captions_open.get()
            && !tracks_open.get()
            && !speed_open.get()
            && !report_open.get()
            && !still_asking.get()
    };
    let active_detail = move || {
        let key = shared.play.with(|play| play.as_ref().map(|p| p.title))?;
        if let Some(d) = shared.detail.get()
            && d.title == key
        {
            return Some(d);
        }
        fetched_detail.get().filter(|d| d.title == key)
    };
    let remaining_clock = move || {
        let clock = shared.clock.get();
        let digits = shared.digits.get();
        let ms = if clock.duration_ms > 0 {
            clock.duration_ms.saturating_sub(clock.time_ms)
        } else {
            clock.time_ms
        };
        clock_text(ms, &digits)
    };
    let age_mark = move || {
        let at_ms = shared.clock.get().time_ms;
        let (playing, label) = shared.play.with(|play| {
            let Some(play) = play.as_ref() else {
                return (None, None);
            };
            let label = window_now(&play.windows, at_ms, &[WindowKind::AgeCard])
                .and_then(|w| w.text.clone())
                .filter(|t| !t.trim().is_empty());
            (Some(play.title), label)
        });
        watch_age_mark(playing?, active_detail().as_ref(), label.as_deref())
    };
    // The reason the server gave, by its words or its label, and the plain sentence without one.
    let failed_message = move || {
        shared
            .notice
            .get()
            .map(|notice| {
                if notice.text.is_empty() {
                    label_text(shared, &notice.label)
                } else {
                    notice.text
                }
            })
            .filter(|said| !said.is_empty())
            .unwrap_or_else(|| label_text(shared, "error.no_source"))
    };
    // The flag draws for a signed-in viewer on a server that has its words: the server keeps
    // reports from members only (`api.rs`, `REPORTS`).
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
    let open_report = move |preset: Trouble| {
        captions_open.set(false);
        tracks_open.set(false);
        report_preset.set(preset);
        report_open.set(true);
    };
    let offers_panel = move || {
        let embedded = shared.text.with(Vec::len);
        let audio = shared.audio.with(Vec::len);
        shared.play.with(|play| {
            let sidecar = play
                .as_ref()
                .and_then(|p| p.subtitles.as_ref())
                .map_or(&[][..], |list| list.languages.as_slice());
            offers_tracks(audio, embedded, sidecar)
        })
    };
    view! {
        <div
            class="watch"
            class:bare=controls_hidden
            style=move || {
                let style = caption_style.get();
                format!(
                    "--cue-size:{};--cue-color:{};--cue-bg:{};",
                    style.size.css(),
                    style.color.css(),
                    style.background.css()
                )
            }
            on:pointermove=move |_| wake()
            on:pointerdown=move |event| {
                last_pointer.set(event.pointer_type());
                wake();
            }
            on:touchstart=move |_| wake()
            on:focusin=move |_| wake()
        >
            <div class="stage" node_ref=stage aria-hidden="true" on:click=on_stage_tap></div>
            {move || flash_kind.get().map(|kind| {
                let pos_class = match kind {
                    FlashKind::Play | FlashKind::Pause => "watch-flash watch-flash-center",
                    FlashKind::Back10 => "watch-flash watch-flash-left",
                    FlashKind::Forward10 => "watch-flash watch-flash-right",
                };
                view! {
                    <div class=pos_class aria-hidden="true">
                        {match kind {
                            FlashKind::Play => icons::icon(icons::PLAY).into_any(),
                            FlashKind::Pause => icons::icon(icons::PAUSE).into_any(),
                            FlashKind::Back10 => icons::back_10().into_any(),
                            FlashKind::Forward10 => icons::forward_10().into_any(),
                        }}
                    </div>
                }
            })}
            {move || (!failed()).then(|| age_mark().map(|mark| view! {
                <div class="watch-age-card" aria-live="polite">
                    <AgeTicket mark=mark/>
                </div>
            }))}
            {move || matches!(state.get(), None | Some(PlayState::Resolving | PlayState::Starting | PlayState::Stalled | PlayState::Switching))
                .then(|| view! {
                    <div class="ring" role="status" aria-label=txt(shared, "say.loading")></div>
                })}
            {move || failed().then(|| view! {
                <div class="watch-dialog watch-fail-box" role="alert">
                    <p class="watch-fail">{failed_message}</p>
                    <div class="watch-dialog-actions">
                        <button class="watch-btn-secondary" on:click=move |_| leave()>
                            {txt(shared, "player.back")}
                        </button>
                        <button class="watch-btn-primary" on:click=retry>
                            {txt(shared, "problem.retry")}
                        </button>
                    </div>
                    {move || can_report().then(|| view! {
                        <button class="plain" type="button" on:click=move |_| open_report(Trouble::Playback)>
                            {move || label_text(shared, report::REPORT)}
                        </button>
                    })}
                </div>
            })}
            {move || (pause_screen.get() && paused() && !failed() && !still_asking.get()).then(|| {
                let detail = active_detail();
                let name = detail.as_ref().map(|d| d.name.clone()).unwrap_or_default();
                let synopsis = detail.as_ref().and_then(|d| d.overview.clone()).unwrap_or_default();
                let ep = shared.play.with(|p| p.as_ref().and_then(|p| p.episode.clone()));
                let ep_lines = ep.map_or_else(Vec::new, |e| {
                    [("title.season.number", e.season), ("title.episode", e.episode)]
                        .map(|(key, n)| {
                            let n = in_digits(&n.to_string(), &shared.digits.get());
                            label_text(shared, key).replace("{n}", &n)
                        })
                        .to_vec()
                });
                view! {
                    <div class="watch-pause-screen" on:click=move |_| wake()>
                        <div class="watch-pause-meta">
                            <p class="watch-pause-eyebrow">{txt(shared, "player.watching")}</p>
                            {(!name.is_empty()).then(|| view! { <h1 class="watch-pause-title">{name}</h1> })}
                            {ep_lines.into_iter().map(|text| view! { <p class="watch-pause-episode">{text}</p> }).collect_view()}
                            {(!synopsis.is_empty()).then(|| view! { <p class="watch-pause-synopsis">{synopsis}</p> })}
                        </div>
                        <span class="watch-pause-badge">{txt(shared, "player.paused")}</span>
                    </div>
                }
            })}
            {move || (!failed() && !still_asking.get() && !pause_screen.get()).then(|| view! {
                <div class="watch-top">
                    <button
                        class="watch-back"
                        type="button"
                        aria-label=txt(shared, "player.back")
                        on:click=move |_| leave()
                    >
                        {icons::turning(icons::BACK)}
                    </button>
                    {move || can_report().then(|| view! {
                        <button
                            class="watch-icon-btn watch-flag"
                            type="button"
                            aria-label=move || label_text(shared, report::REPORT)
                            aria-haspopup="dialog"
                            aria-expanded=move || if report_open.get() { "true" } else { "false" }
                            on:click=move |_| {
                                if report_open.get_untracked() {
                                    report_open.set(false);
                                } else {
                                    speed_open.set(false);
                                    open_report(Trouble::Playback);
                                }
                                wake();
                            }
                        >
                            {icons::icon(icons::FLAG)}
                        </button>
                    })}
                </div>
            })}
            {move || report_open.get().then(|| view! {
                <report::ReportDialog open=report_open preset=report_preset.get_untracked()/>
            })}
            {move || speed_open.get().then(|| view! {
                <SpeedPopover
                    rate=rate
                    close=Callback::new(move |()| {
                        speed_open.set(false);
                        wake();
                    })
                    touched=Callback::new(move |()| wake())
                />
            })}
            {move || tracks_open.get().then(|| view! {
                <TracksPanel
                    active_sub_file=active_sub_file
                    sidecar_has_more=sidecar_has_more
                    failed_sub_files=failed_sub_files
                    close=Callback::new(move |()| {
                        tracks_open.set(false);
                        wake();
                    })
                    touched=Callback::new(move |()| wake())
                />
            })}
            {move || captions_open.get().then(|| view! {
                <CaptionsPopover
                    caption_style=caption_style
                    apply_style=apply_style
                    close=Callback::new(move |()| {
                        captions_open.set(false);
                        wake();
                    })
                />
            })}
            {move || still_asking.get().then(|| view! { <StillWatching/> })}
            {move || (!failed() && !still_asking.get() && !pause_screen.get()).then(|| view! {
                <div class="watch-overlays">
                    {move || {
                        let time_ms = shared.clock.get().time_ms;
                        let style = caption_style.get();
                        sidecar_cues
                            .with(|cues| active_cue_text(cues, time_ms))
                            .map(|text| {
                                let inline = format!(
                                    "font-size:{};color:{};background:{};",
                                    style.size.css(),
                                    style.color.css(),
                                    style.background.css()
                                );
                                view! {
                                    <div class="watch-cue" aria-live="off">
                                        <span class="watch-cue-text" dir="auto" style=inline>{text}</span>
                                    </div>
                                }
                            })
                    }}
                    {move || skip.get().map(|(words, offer)| view! {
                        <button
                            class="watch-btn-primary watch-skip"
                            on:click=move |_| offer.target.run()
                        >
                            {words}
                        </button>
                    })}
                    <div class="watch-bottom">
                        <div class="watch-scrubber-row" dir="ltr">
                            <div
                                class="watch-scrubber"
                                on:pointermove=move |event| {
                                    if let Some(target) = event.current_target()
                                        && let Ok(el) = target.dyn_into::<web_sys::Element>()
                                    {
                                        let rect = el.get_bounding_client_rect();
                                        if rect.width() > 0.0 {
                                            let frac = ((f64::from(event.client_x()) - rect.left()) / rect.width()).clamp(0.0, 1.0);
                                            hover_frac.set(Some(frac));
                                        }
                                    }
                                }
                                on:pointerleave=move |_| hover_frac.set(None)
                            >
                                {move || hover_frac.get().and_then(|frac| {
                                    let dur = shared.clock.get().duration_ms;
                                    (dur > 0).then(|| {
                                        let ms = (dur as f64 * frac).round() as u64;
                                        let pct = (frac * 100.0).clamp(3.0, 97.0);
                                        let label = clock_text(ms, &shared.digits.get());
                                        view! {
                                            <span
                                                class="watch-scrub-pill"
                                                style=format!("left:{pct:.2}%")
                                                aria-hidden="true"
                                            >
                                                {label}
                                            </span>
                                        }
                                    })
                                })}
                                <div class="watch-scrub-track" aria-hidden="true">
                                    <div
                                        class="watch-scrub-fill"
                                        style=move || {
                                            let c = shared.clock.get();
                                            let pct = if c.duration_ms > 0 {
                                                ((c.time_ms as f64 / c.duration_ms as f64) * 100.0).clamp(0.0, 100.0)
                                            } else {
                                                0.0
                                            };
                                            format!("width:{pct:.3}%")
                                        }
                                    ></div>
                                    <div
                                        class="watch-scrub-thumb"
                                        style=move || {
                                            let c = shared.clock.get();
                                            let pct = if c.duration_ms > 0 {
                                                ((c.time_ms as f64 / c.duration_ms as f64) * 100.0).clamp(0.0, 100.0)
                                            } else {
                                                0.0
                                            };
                                            format!("left:{pct:.3}%")
                                        }
                                    ></div>
                                </div>
                                <input
                                    class="watch-scrub-input"
                                    type="range"
                                    dir="ltr"
                                    min="0"
                                    step="1000"
                                    aria-label=txt(shared, "say.position")
                                    aria-valuetext=position_says
                                    aria-disabled=move || if is_live() { "true" } else { "false" }
                                    disabled=is_live
                                    prop:max=move || shared.clock.get().duration_ms.to_string()
                                    prop:value=move || shared.clock.get().time_ms.to_string()
                                    on:change=seek
                                />
                            </div>
                            <span class="watch-clock">{remaining_clock}</span>
                        </div>
                        <div class="watch-row" dir="ltr">
                            <div class="watch-cluster">
                                <button
                                    class="watch-icon-btn watch-icon-play"
                                    type="button"
                                    aria-label=move || label_text(shared, if playing() { "say.pause" } else { "common.play" })
                                    on:click=move |_| {
                                        flip();
                                        wake();
                                    }
                                >
                                    {move || if playing() {
                                        icons::icon(icons::PAUSE).into_any()
                                    } else {
                                        icons::icon(icons::PLAY).into_any()
                                    }}
                                </button>
                                {move || (!is_live()).then(|| view! {
                                    <button
                                        class="watch-icon-btn"
                                        type="button"
                                        aria-label=txt(shared, "player.back_10")
                                        on:click=move |_| seek_by(-(SEEK_MS as i64))
                                    >
                                        {icons::back_10()}
                                    </button>
                                    <button
                                        class="watch-icon-btn"
                                        type="button"
                                        aria-label=txt(shared, "player.forward_10")
                                        on:click=move |_| seek_by(SEEK_MS as i64)
                                    >
                                        {icons::forward_10()}
                                    </button>
                                })}
                                {move || (!is_live() && shared.clock.get().time_ms > 5_000).then(|| view! {
                                    <button
                                        class="watch-icon-btn watch-icon-sm"
                                        type="button"
                                        aria-label=txt(shared, "player.restart")
                                        on:click=move |_| {
                                            host::act(Action::Seek { to_ms: 0 });
                                            wake();
                                        }
                                    >
                                        {icons::icon(icons::RESTART)}
                                    </button>
                                })}
                                <div class="watch-volume" dir="ltr">
                                    <button
                                        class="watch-icon-btn watch-mute"
                                        type="button"
                                        aria-label=move || label_text(shared, if silent.get() { "player.unmute" } else { "player.audio" })
                                        aria-pressed=move || if silent.get() { "true" } else { "false" }
                                        on:click=move |_| {
                                            toggle_mute();
                                            wake();
                                        }
                                    >
                                        {move || if silent.get() || volume.get() == 0 {
                                            icons::icon(icons::MUTED).into_any()
                                        } else {
                                            icons::icon(icons::SPEAKER).into_any()
                                        }}
                                    </button>
                                    <input
                                        type="range"
                                        min="0"
                                        max="100"
                                        step="5"
                                        aria-label=txt(shared, "player.audio")
                                        prop:value=move || if silent.get() { "0".to_owned() } else { volume.get().to_string() }
                                        on:input=move |event| {
                                            if let Ok(next) = event_target_value(&event).parse::<u8>() {
                                                set_vol(next);
                                                wake();
                                            }
                                        }
                                    />
                                </div>
                            </div>
                            <div class="watch-title-center">
                                {move || active_detail().map(|detail| {
                                    let ep = shared.play.with(|p| p.as_ref().and_then(|p| p.episode.clone()));
                                    let ep_text = ep.and_then(|e| episode_label(shared, e.season, e.episode));
                                    view! {
                                        <span class="watch-title-name" dir="auto">{detail.name}</span>
                                        {ep_text.map(|code| view! { <span class="watch-title-ep" dir="auto">{code}</span> })}
                                    }
                                })}
                            </div>
                            <div class="watch-cluster">
                                {move || next().map(|address| view! {
                                    <button
                                        class="watch-icon-btn"
                                        type="button"
                                        aria-label=txt(shared, "player.next")
                                        on:click=move |_| host::go(&address)
                                    >
                                        {icons::icon(icons::NEXT)}
                                    </button>
                                })}
                                {move || (!is_live()).then(|| view! {
                                    <button
                                        class="watch-icon-btn watch-speed-btn"
                                        class:active=move || speed_open.get()
                                        type="button"
                                        aria-label=txt(shared, "player.speed")
                                        aria-haspopup="dialog"
                                        aria-expanded=move || if speed_open.get() { "true" } else { "false" }
                                        aria-controls="watch-speed"
                                        on:click=move |_| {
                                            tracks_open.set(false);
                                            captions_open.set(false);
                                            report_open.set(false);
                                            speed_open.update(|open| *open = !*open);
                                            wake();
                                        }
                                    >
                                        {icons::icon(icons::SPEED)}
                                        {move || {
                                            let r = rate.get();
                                            (r != 100).then(|| {
                                                let plain = RATE_STEPS
                                                    .iter()
                                                    .find(|(p, _)| *p == r)
                                                    .map_or("1×", |(_, l)| *l);
                                                view! {
                                                    <span class="watch-rate-badge">
                                                        {in_digits(plain, &shared.digits.get())}
                                                    </span>
                                                }
                                            })
                                        }}
                                    </button>
                                })}
                                {move || offers_panel().then(|| view! {
                                    <button
                                        class="watch-icon-btn watch-tracks-button"
                                        class:active=move || tracks_open.get()
                                        type="button"
                                        aria-label=move || tracks_button_name(shared)
                                        aria-haspopup="dialog"
                                        aria-expanded=move || if tracks_open.get() { "true" } else { "false" }
                                        aria-controls="watch-tracks"
                                        on:click=move |_| {
                                            speed_open.set(false);
                                            captions_open.set(false);
                                            report_open.set(false);
                                            tracks_open.update(|open| *open = !*open);
                                            wake();
                                        }
                                    >
                                        {icons::icon_256(icons::SUBTITLES_256)}
                                    </button>
                                })}
                                <button
                                    class="watch-icon-btn"
                                    type="button"
                                    aria-label=txt(shared, "player.full_screen")
                                    on:click=move |_| player::fullscreen()
                                >
                                    {icons::icon(icons::FULL_SCREEN)}
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{PlayState, PlayView};
    use contract::play::{Cue, TimeWindow, WindowKind};
    use contract::{EpisodeRef, TitleKey, TitleKind};
    use leptos::prelude::{Owner, Set};

    use super::{
        SEEK_MS, SkipOffer, SkipTarget, active_cue_text, active_skip, clock_text,
        should_handle_player_key, skip_offer,
    };
    use crate::state::{Clock, Shared};
    use crate::surfaces::tests_support::{english, numbers, source};

    #[test]
    fn active_cue_text_selects_and_joins_overlapping_sidecar_cues() {
        let cues = vec![
            Cue {
                start_ms: 1_000,
                end_ms: 3_000,
                text: String::from("Hello world"),
            },
            Cue {
                start_ms: 2_000,
                end_ms: 4_000,
                text: String::from("Second line"),
            },
        ];
        assert_eq!(active_cue_text(&cues, 999), None);
        assert_eq!(
            active_cue_text(&cues, 1_500).as_deref(),
            Some("Hello world")
        );
        assert_eq!(
            active_cue_text(&cues, 2_500).as_deref(),
            Some("Hello world\nSecond line")
        );
        assert_eq!(active_cue_text(&cues, 4_000), None);
    }

    #[test]
    fn player_keyboard_shortcuts_do_not_hijack_interactive_targets() {
        // Plain body/stage accepts shortcuts.
        assert!(should_handle_player_key("DIV", "", false, " ", false));
        assert!(should_handle_player_key(
            "DIV",
            "",
            false,
            "ArrowLeft",
            false
        ));
        assert!(should_handle_player_key("DIV", "", false, "m", false));
        // Modifiers bypass player shortcuts.
        assert!(!should_handle_player_key("DIV", "", false, "f", true));
        assert!(!should_handle_player_key("DIV", "", false, "k", true));
        // Text fields, selects, and contentEditable ignore shortcuts except Escape.
        assert!(!should_handle_player_key(
            "INPUT", "text", false, " ", false
        ));
        assert!(!should_handle_player_key("TEXTAREA", "", false, "k", false));
        assert!(!should_handle_player_key(
            "SELECT",
            "",
            false,
            "ArrowDown",
            false
        ));
        assert!(!should_handle_player_key("DIV", "", true, " ", false));
        assert!(should_handle_player_key(
            "INPUT", "text", false, "Escape", false
        ));
        // Range sliders keep native arrows/Home/End/Page keys.
        assert!(!should_handle_player_key(
            "INPUT",
            "range",
            false,
            "ArrowLeft",
            false
        ));
        assert!(!should_handle_player_key(
            "INPUT",
            "range",
            false,
            "ArrowRight",
            false
        ));
        assert!(!should_handle_player_key(
            "INPUT", "range", false, "ArrowUp", false
        ));
        assert!(!should_handle_player_key(
            "INPUT", "range", false, "Home", false
        ));
        assert!(should_handle_player_key(
            "INPUT", "range", false, " ", false
        ));
        // Buttons and links keep native Space and Enter activation.
        assert!(!should_handle_player_key("BUTTON", "", false, " ", false));
        assert!(!should_handle_player_key(
            "BUTTON", "", false, "Enter", false
        ));
        assert!(!should_handle_player_key("A", "", false, "Enter", false));
        assert!(should_handle_player_key(
            "BUTTON", "", false, "Escape", false
        ));
    }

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
                #[cfg(not(target_arch = "wasm32"))]
                download_play_id: None,
                rate_percent: None,
                subtitles: None,
                active_subtitle_file: None,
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
            "player.back_10",
            "player.forward_10",
            "player.full_screen",
            "player.next",
            "player.next_subtitle",
            "player.paused",
            "player.restart",
            "player.skip_intro",
            "player.skip_recap",
            "player.speed",
            "player.still",
            "player.watching",
            "player.still.no",
            "player.still.yes",
            "player.subtitles",
            "player.subtitles_off",
            "player.unmute",
            "problem.retry",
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
            "title.episode",
            "title.season.number",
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

    #[test]
    fn sidecar_option_state_tracks_cycled_files_and_expands_language_codes() {
        use contract::play::{SubtitleFile, SubtitleLanguage};

        use super::{should_advance_unusable_subtitle, sidecar_option_state, track_display_name};

        let english_subs = SubtitleLanguage {
            lang: String::from("en"),
            label: String::from("en"),
            files: vec![
                SubtitleFile {
                    id: String::from("en-1"),
                    hearing_impaired: false,
                },
                SubtitleFile {
                    id: String::from("en-2"),
                    hearing_impaired: true,
                },
            ],
        };

        // Inactive language binds to its first candidate file and shows human-readable endonym.
        assert_eq!(
            sidecar_option_state(&english_subs, None, "latn"),
            Some((String::from("en-1"), String::from("English"), false))
        );
        // Active first candidate marks selected and numbers the candidate `(1/2)`.
        assert_eq!(
            sidecar_option_state(&english_subs, Some("en-1"), "latn"),
            Some((String::from("en-1"), String::from("English (1/2)"), true))
        );
        // Cycling via `NextSubtitleFile` to `en-2` updates `<option value>` to `en-2` and `(2/2)`.
        assert_eq!(
            sidecar_option_state(&english_subs, Some("en-2"), "arab"),
            Some((String::from("en-2"), String::from("English (٢/٢)"), true))
        );

        assert_eq!(track_display_name(Some("spa"), Some("es"), "t1"), "Español");
        assert_eq!(
            track_display_name(Some("English [CC]"), Some("en"), "t2"),
            "English [CC]"
        );

        // HTTP 422 auto-advances only while untried candidates remain for that language.
        assert!(should_advance_unusable_subtitle(422, 1, 2));
        assert!(!should_advance_unusable_subtitle(422, 2, 2));
        assert!(!should_advance_unusable_subtitle(422, 1, 1));
        assert!(!should_advance_unusable_subtitle(500, 1, 3));
    }

    #[test]
    fn audio_and_subtitle_columns_build_clean_two_column_track_rows() {
        use contract::driver::Track;
        use contract::play::{SubtitleFile, SubtitleLanguage};

        use super::{TrackRow, audio_rows, offers_tracks, subtitle_rows};

        let audio = vec![
            Track {
                id: String::from("a0"),
                label: Some(String::from("eng")),
                lang: Some(String::from("en")),
                selected: true,
            },
            Track {
                id: String::from("a1"),
                label: Some(String::from("spa")),
                lang: Some(String::from("es")),
                selected: false,
            },
        ];
        assert_eq!(
            audio_rows(&audio),
            vec![
                TrackRow {
                    value: String::from("a0"),
                    name: String::from("English"),
                    chosen: true,
                },
                TrackRow {
                    value: String::from("a1"),
                    name: String::from("Español"),
                    chosen: false,
                },
            ]
        );

        let embedded = vec![Track {
            id: String::from("t0"),
            label: Some(String::from("English [CC]")),
            lang: Some(String::from("en")),
            selected: true,
        }];
        let sidecar = vec![SubtitleLanguage {
            lang: String::from("ar"),
            label: String::from("ar"),
            files: vec![
                SubtitleFile {
                    id: String::from("ar-1"),
                    hearing_impaired: false,
                },
                SubtitleFile {
                    id: String::from("ar-2"),
                    hearing_impaired: false,
                },
            ],
        }];

        // With an active sidecar file, Off and embedded tracks are unmarked and the active sidecar
        // file shows its candidate index in localized digits.
        let with_sidecar = subtitle_rows("Off", &embedded, &sidecar, Some("ar-2"), "arab");
        assert_eq!(
            with_sidecar,
            vec![
                TrackRow {
                    value: String::new(),
                    name: String::from("Off"),
                    chosen: false,
                },
                TrackRow {
                    value: String::from("t0"),
                    name: String::from("English [CC]"),
                    chosen: false,
                },
                TrackRow {
                    value: String::from("ar-2"),
                    name: String::from("العربية (٢/٢)"),
                    chosen: true,
                },
            ]
        );

        // With nothing selected, Off is marked chosen.
        let off = subtitle_rows("Off", &[], &sidecar, None, "latn");
        assert!(off[0].chosen);
        assert!(!off[1].chosen);

        assert!(!offers_tracks(1, 0, &[]));
        assert!(offers_tracks(2, 0, &[]));
        assert!(offers_tracks(1, 1, &[]));
        assert!(offers_tracks(1, 0, &sidecar));
    }

    #[test]
    fn watch_age_mark_uses_ticket_preserves_server_tone_and_falls_back_to_window() {
        use contract::screen::{AgeMark, AgeTone, TitleDetail};
        use contract::{TitleKey, TitleKind};

        use super::watch_age_mark;

        let playing = TitleKey::new(TitleKind::Movie, 100).expect("valid title key");
        let other = TitleKey::new(TitleKind::Movie, 999).expect("valid title key");
        let server_detail = TitleDetail {
            title: playing,
            name: String::from("Signal"),
            year: Some(2026),
            overview: None,
            age: Some(AgeMark {
                label: String::from("16+"),
                tone: AgeTone::Pink,
            }),
            genres: Vec::new(),
            cast: Vec::new(),
            made_by: Vec::new(),
            images: Vec::new(),
            seasons: Vec::new(),
            runtime_min: Some(110),
            in_list: false,
            available_from: None,
            reminder_set: false,
            rating: None,
            resume: None,
            more_like_this: Vec::new(),
        };
        let other_detail = TitleDetail {
            title: other,
            age: Some(AgeMark {
                label: String::from("U"),
                tone: AgeTone::Green,
            }),
            ..server_detail.clone()
        };

        // Server tone is preserved when the detail matches what is playing.
        assert_eq!(
            watch_age_mark(playing, Some(&server_detail), Some("16+")),
            Some(AgeMark {
                label: String::from("16+"),
                tone: AgeTone::Pink,
            })
        );
        // A different title's detail is never borrowed; falls back to the window label.
        assert_eq!(
            watch_age_mark(playing, Some(&other_detail), Some("16+")),
            Some(AgeMark {
                label: String::from("16+"),
                tone: AgeTone::Unknown,
            })
        );
        // Before detail arrives, falls back to the window label.
        assert_eq!(
            watch_age_mark(playing, None, Some(" 15 ")),
            Some(AgeMark {
                label: String::from("15"),
                tone: AgeTone::Unknown,
            })
        );
        // Outside the age-card window, nothing is shown.
        assert_eq!(watch_age_mark(playing, Some(&server_detail), None), None);
        assert_eq!(
            watch_age_mark(playing, Some(&server_detail), Some("  ")),
            None
        );

        let css = crate::surfaces::tests_support::flat(&source("apps/web/style.css"));
        assert!(
            !css.contains(".watch-age-bar"),
            "watch age card must draw the cinema ticket, not a red bar"
        );
        assert!(
            css.contains(
                ".watch-age-card { position: absolute; top: 96px; inset-inline-start: 28px;"
            ),
            "watch age ticket position must align with Desktop and Mac (top 96px, leading 28px)"
        );
    }

    #[test]
    fn episode_label_uses_strings_keys_and_locale_digits() {
        use std::collections::BTreeMap;

        use super::episode_label;

        Owner::new().with(|| {
            let shared = Shared::new();
            // Before strings arrive, nothing hardcoded leaks.
            assert_eq!(episode_label(shared, 1, 2), None);

            shared.strings.set(english());
            shared.digits.set(String::from("latn"));
            let en = episode_label(shared, 1, 2).expect("english episode label");
            assert_eq!(
                en.replace(['\u{2068}', '\u{2069}'], ""),
                "Season 1 · Episode 2"
            );

            let arabic: BTreeMap<String, String> =
                serde_json::from_str(&source("strings/ar.json")).expect("strings/ar.json reads");
            shared.strings.set(arabic);
            shared.digits.set(String::from("arab"));
            let ar = episode_label(shared, 1, 2).expect("arabic episode label");
            assert_eq!(
                ar.replace(['\u{2068}', '\u{2069}'], ""),
                "الموسم ١ · الحلقة ٢"
            );
            assert!(!ar.contains('S') && !ar.contains('E'));
        });
    }

    #[test]
    fn player_time_and_transport_stay_left_to_right_while_text_panels_follow_locale() {
        let css = crate::surfaces::tests_support::flat(
            &crate::surfaces::tests_support::without_css_comments(&source("apps/web/style.css")),
        );
        let rs = crate::surfaces::tests_support::flat(
            source("apps/web/src/surfaces/watch.rs")
                .split("#[cfg(test)]")
                .next()
                .expect("watch surface"),
        );
        for selector in [
            ".watch-scrubber-row {",
            ".watch-row {",
            ".watch-speed-track {",
            ".watch-volume {",
        ] {
            let body = css
                .split_once(selector)
                .unwrap_or_else(|| panic!("missing {selector} in style.css"))
                .1
                .split_once('}')
                .expect("closing brace")
                .0;
            assert!(
                body.contains("direction: ltr;"),
                "{selector} must stay LTR in every language; got: {body}"
            );
        }
        assert!(
            css.contains(r#"[dir="rtl"] .watch-title-center { direction: rtl; }"#),
            "centred title text must keep RTL order inside the LTR transport row"
        );
        let pause_badge = css
            .split_once(".watch-pause-badge {")
            .expect("missing .watch-pause-badge")
            .1
            .split_once('}')
            .expect("closing brace")
            .0;
        assert!(
            pause_badge.contains("inset-inline-end: 44px;"),
            ".watch-pause-badge must sit opposite the pause metadata in RTL; got: {pause_badge}"
        );
        for snippet in [
            r#"class="watch-scrubber-row" dir="ltr""#,
            r#"class="watch-scrub-input" type="range" dir="ltr""#,
            r#"class="watch-row" dir="ltr""#,
            r#"class="watch-speed-track" dir="ltr""#,
        ] {
            assert!(
                rs.contains(snippet),
                "watch.rs must mark timeline/transport LTR: missing {snippet}"
            );
        }
    }
}
