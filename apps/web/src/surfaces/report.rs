//! Report a problem with what is playing: `POST /v1/reports`.
//!
//! The reference's web player keeps a report flag at the top right of the picture, 44 px, across from
//! the back button (player reference of 2026-10-17: `control-flag` at x1584 y30 on a
//! 1666 wide page). Here the same flag opens a short list of what went wrong, and the player's
//! failure box offers it too, already pointed at playback.
//!
//! The report carries the build, a code naming the kind of trouble, and what the player knows
//! about the moment: the title, the episode, the position and the state. It names no profile and
//! no account, and the server stores it without either (`routes/play.rs::report`,
//! `0110_play.sql:19`), so it is a record of a fault and not of a person's viewing.

use contract::TitleKey;
use contract::core_msg::{HttpMethod, PlayView};
use contract::play::Report;
use leptos::prelude::*;

use super::{focus, icons, label_text};
use crate::host;
use crate::state::Shared;

/// The heading of the dialog and the name of the flag.
pub const REPORT: &str = "report.problem";
/// What the dialog says once the server has the report.
pub const SENT: &str = "report.sent";
/// The words the flag waits for before it draws.
pub const WORDS: &[&str] = &[REPORT, SENT];

/// What went wrong, as the viewer says it. Each kind is named with words the player already
/// carries, so only the heading and the thanks are new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Playback,
    Sound,
    Subtitles,
    Other,
}

impl Trouble {
    pub const ALL: [Self; 4] = [Self::Playback, Self::Sound, Self::Subtitles, Self::Other];

    /// The label of the words for this kind.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Playback => "settings.playback",
            Self::Sound => "player.audio",
            Self::Subtitles => "player.subtitles",
            Self::Other => "player.other",
        }
    }

    /// The code the server keeps, at most 80 characters (`client_reports.code`).
    pub const fn code(self) -> &'static str {
        match self {
            Self::Playback => "viewer_playback",
            Self::Sound => "viewer_audio",
            Self::Subtitles => "viewer_subtitles",
            Self::Other => "viewer_other",
        }
    }
}

/// The build this report comes from, at most 80 characters (`client_reports.build`).
pub fn build() -> String {
    format!("web {}", env!("CARGO_PKG_VERSION"))
}

/// The report for one kind of trouble at one moment of one play. With nothing playing it still
/// says what kind of trouble it was.
pub fn report(trouble: Trouble, play: Option<&PlayView>, at_ms: u64) -> Report {
    let detail = play.map(|play| {
        let state = serde_json::to_value(play.state)
            .ok()
            .and_then(|word| word.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut line = format!("title={}", play.title);
        if let Some(episode) = &play.episode {
            line.push_str(&format!(" episode={}x{}", episode.season, episode.episode));
        }
        line.push_str(&format!(" at_ms={at_ms} state={state}"));
        line
    });
    Report {
        code: trouble.code().to_owned(),
        build: build(),
        detail,
    }
}

/// What the report is about: the active player session or a title's details panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReportSubject {
    #[default]
    Watch,
    Title(TitleKey),
}

/// The report for a title's details panel (no playback session, no profile or account id).
pub fn report_for_title(trouble: Trouble, title: TitleKey) -> Report {
    Report {
        code: trouble.code().to_owned(),
        build: build(),
        detail: Some(format!("title={title} surface=title")),
    }
}

/// The report dialog over the player or details panel. `open` closes it; `preset` is the kind
/// chosen when it opens.
#[component]
pub fn ReportDialog(
    open: RwSignal<bool>,
    preset: Trouble,
    #[prop(default = ReportSubject::Watch)] subject: ReportSubject,
    #[prop(default = "watch-popover watch-report")] class_name: &'static str,
) -> impl IntoView {
    let shared = expect_context::<Shared>();
    let chosen = RwSignal::new(preset);
    let sending = RwSignal::new(false);
    let sent = RwSignal::new(false);
    let trouble = RwSignal::new(false);
    let dialog = NodeRef::<leptos::html::Div>::new();
    focus::trap_modal(dialog);

    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if sending.get_untracked() {
            return;
        }
        sending.set(true);
        trouble.set(false);
        let kind = chosen.get_untracked();
        let payload = match subject {
            ReportSubject::Watch => {
                let at_ms = shared.clock.get_untracked().time_ms;
                shared
                    .play
                    .with_untracked(|play| report(kind, play.as_ref(), at_ms))
            }
            ReportSubject::Title(title) => report_for_title(kind, title),
        };
        let body = host::write(&payload);
        host::ask(HttpMethod::Post, "/v1/reports", body, move |status, _| {
            // The dialog can be closed before the server answers.
            let _ = sending.try_set(false);
            if (200..300).contains(&status) {
                let _ = sent.try_set(true);
            } else {
                let _ = trouble.try_set(true);
            }
        });
    };

    view! {
        <div
            class=class_name
            node_ref=dialog
            role="dialog"
            aria-modal="true"
            aria-labelledby="watch-report-head"
        >
            <div class="watch-popover-head">
                <h2 id="watch-report-head">{move || label_text(shared, REPORT)}</h2>
                <button
                    class="plain close"
                    type="button"
                    aria-label=move || label_text(shared, "say.close")
                    on:click=move |_| open.set(false)
                >
                    <span aria-hidden="true">"×"</span>
                </button>
            </div>
            {move || if sent.get() {
                view! {
                    <p class="report-sent" role="status">{label_text(shared, SENT)}</p>
                    <div class="row-of-buttons">
                        <button class="solid" type="button" on:click=move |_| open.set(false)>
                            {label_text(shared, "common.done")}
                        </button>
                    </div>
                }.into_any()
            } else {
                view! {
                    <form class="report-form" on:submit=send>
                        <div class="settings-card" role="radiogroup" aria-labelledby="watch-report-head">
                            {Trouble::ALL.into_iter().map(|kind| view! {
                                <button
                                    type="button"
                                    role="radio"
                                    class="settings-row settings-press settings-pick"
                                    aria-checked=move || if chosen.get() == kind { "true" } else { "false" }
                                    on:click=move |_| chosen.set(kind)
                                >
                                    <span class="settings-row-text">
                                        <span class="settings-name">{move || label_text(shared, kind.label())}</span>
                                    </span>
                                    {move || (chosen.get() == kind).then(|| view! {
                                        <span class="settings-tick" aria-hidden="true">{icons::icon(icons::CHECK)}</span>
                                    })}
                                </button>
                            }).collect_view()}
                        </div>
                        {move || trouble.get().then(|| view! {
                            <p class="door-trouble" role="alert">
                                {icons::icon(icons::ALERT)}
                                <span>{label_text(shared, "problem-failed")}</span>
                            </p>
                        })}
                        <div class="row-of-buttons">
                            <button
                                class="solid"
                                type="submit"
                                aria-busy=move || if sending.get() { "true" } else { "false" }
                                disabled=move || sending.get()
                            >
                                {move || label_text(shared, "common.done")}
                            </button>
                            <button class="glass" type="button" on:click=move |_| open.set(false)>
                                {move || label_text(shared, "common.cancel")}
                            </button>
                        </div>
                    </form>
                }.into_any()
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{PlayState, PlayView};
    use contract::{EpisodeRef, TitleKey, TitleKind};

    use super::{Trouble, build, report, report_for_title};
    use crate::surfaces::tests_support::english;

    fn play(state: PlayState, episode: Option<EpisodeRef>) -> PlayView {
        PlayView {
            state,
            title: TitleKey::new(TitleKind::Tv, 102).expect("a title key"),
            episode,
            attempt: Some(String::from("attempt-secret-ish")),
            windows: Vec::new(),
            next_episode: None,
            still_asking: false,
            #[cfg(not(target_arch = "wasm32"))]
            download_play_id: None,
            rate_percent: None,
            subtitles: None,
            active_subtitle_file: None,
        }
    }

    #[test]
    fn every_kind_is_named_with_words_the_strings_file_already_has() {
        let book = english();
        for kind in Trouble::ALL {
            assert!(
                book.contains_key(kind.label()),
                "strings/en.json has no {}",
                kind.label()
            );
            assert!(kind.code().len() <= 80);
        }
        // Four kinds, four codes, none twice: the server tells them apart by the code alone.
        let mut codes: Vec<&str> = Trouble::ALL.iter().map(|kind| kind.code()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 4);
        assert!(build().starts_with("web ") && build().len() <= 80);
    }

    #[test]
    fn a_report_says_the_title_episode_moment_and_state_and_no_one_s_name() {
        let playing = play(
            PlayState::Playing,
            Some(EpisodeRef {
                season: 1,
                episode: 3,
            }),
        );
        let sent = report(Trouble::Subtitles, Some(&playing), 61_250);
        assert_eq!(sent.code, "viewer_subtitles");
        assert_eq!(
            sent.detail.as_deref(),
            Some("title=tv:102 episode=1x3 at_ms=61250 state=playing")
        );
        // The attempt id stays out: the report is about a fault, not a session.
        assert!(
            !sent
                .detail
                .as_deref()
                .unwrap_or_default()
                .contains("attempt")
        );

        let film = PlayView {
            title: TitleKey::new(TitleKind::Movie, 205).expect("a title key"),
            ..play(PlayState::Failed, None)
        };
        assert_eq!(
            report(Trouble::Playback, Some(&film), 0).detail.as_deref(),
            Some("title=movie:205 at_ms=0 state=failed")
        );
        assert_eq!(report(Trouble::Other, None, 5).detail, None);

        let title_report = report_for_title(
            Trouble::Subtitles,
            TitleKey::new(TitleKind::Movie, 205).expect("a title key"),
        );
        assert_eq!(title_report.code, "viewer_subtitles");
        assert_eq!(
            title_report.detail.as_deref(),
            Some("title=movie:205 surface=title")
        );
    }
}
