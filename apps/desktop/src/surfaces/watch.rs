//! The player screen: transport controls, age card, and `TimeWindow` skip marks.
//!
//! The core holds the play session and hands its active [`PlayView`] to the surface. As the player
//! advances, the shell reports the current position in milliseconds (`Surface::at`), and this
//! screen compares that position against `PlayView.windows` (`WindowKind::Intro`,
//! `WindowKind::Recap`, `WindowKind::Credits`, and `WindowKind::AgeCard`), matching the television
//! and web watch surfaces (`Moments.kt:33-34`, `Watch.kt:257-260,373-376,488-494`,
//! `Watch.swift:209-211,277,400-403`).

use contract::address;
use contract::core_msg::{Action, PlayState, PlayView};
use contract::play::{Cue, TimeWindow, WindowKind};
use contract::{EpisodeRef, TitleKey};

use super::door;
use super::scene::{Corner, Ink, Part, Rect, Scene, Touch};
use super::{Ask, Surface, readable_language, sizes};

/// Compact player control pill sized to keep transport and subtitle labels legible without
/// mid-word truncation at desktop body-font sizes.
fn watch_pill(scene: &mut Scene, rect: Rect, ink: Ink, on: Ink, text: &str, ask: Ask) -> f64 {
    let high = sizes::pill(scene.window.wide);
    let at = Rect::new(rect.x, rect.y, rect.wide, high);
    scene.add(
        Part::plate(at, ink, Corner::Button)
            .touched(Touch::Does(ask))
            .saying(text),
    );
    let font_size = if scene.window.wide < 600.0 {
        13.0
    } else {
        15.0
    };
    let line_high = font_size + 6.0;
    scene.add(
        Part::words(
            Rect::new(
                at.x + 8.0,
                at.y + (high - line_high) / 2.0,
                (at.wide - 16.0).max(0.0),
                line_high,
            ),
            on,
            text,
            font_size,
            500,
        )
        .middle(),
    );
    high
}

fn pill_width_for(wide: f64, text: &str, min_w: f64, max_w: f64) -> f64 {
    let per_char = if wide < 600.0 { 7.4 } else { 8.6 };
    let est = (text.chars().count() as f64) * per_char + 28.0;
    est.clamp(min_w, max_w)
}

/// What a skip control asks the shell to do when pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SkipTarget {
    /// Jump to the end of an intro or recap window (or its `seek_to_ms` target).
    Seek(u64),
    /// Open the next episode during closing credits.
    Next(String),
}

impl SkipTarget {
    #[must_use]
    pub(super) fn ask(&self) -> Ask {
        match self {
            Self::Seek(to_ms) => Ask::Act(Action::Seek { to_ms: *to_ms }),
            Self::Next(path) => Ask::Go(path.clone()),
        }
    }
}

/// The skip control offered at a moment of the film: its `strings/` key and target action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SkipOffer {
    pub label: &'static str,
    pub target: SkipTarget,
}

/// The first window of one of `kinds` that covers `at_ms`. Half-open (`start_ms..end_ms`),
/// matching `Moments.kt:33-34` and `Moments.swift:8-10`.
#[must_use]
pub(super) fn window_now<'a>(
    windows: &'a [TimeWindow],
    at_ms: u64,
    kinds: &[WindowKind],
) -> Option<&'a TimeWindow> {
    windows.iter().find(|window| {
        kinds.contains(&window.kind) && (window.start_ms..window.end_ms).contains(&at_ms)
    })
}

/// The watch address for an episode of a series, built from `contract::address::WATCH`.
#[must_use]
pub(super) fn watch_address(title: TitleKey, episode: &EpisodeRef) -> String {
    format!(
        "{}{}/{}/{}",
        address::WATCH,
        title.to_string().replace(':', "/"),
        episode.season,
        episode.episode
    )
}

/// The active skip offer for `play` at `at_ms`. Intro and recap windows seek to
/// `seek_to_ms.unwrap_or(end_ms)`; credits windows offer the next episode when one exists.
#[must_use]
pub(super) fn skip_offer(play: &PlayView, at_ms: u64) -> Option<SkipOffer> {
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
        target: SkipTarget::Next(watch_address(play.title, episode)),
    })
}

fn active_cue_text(cues: &[Cue], time_ms: u64) -> Option<String> {
    let mut lines = Vec::new();
    for cue in cues {
        if cue.start_ms <= time_ms && time_ms < cue.end_ms && !cue.text.trim().is_empty() {
            lines.push(cue.text.trim());
        }
    }
    (!lines.is_empty()).then(|| lines.join(" — "))
}

fn format_clock(surface: &Surface, ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    let plain = if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    };
    surface.in_digits(&plain)
}

/// How wide a control pill in a corner of the player may be without colliding with its neighbour
/// across the window.
fn control_wide(wide: f64) -> f64 {
    ((sizes::content(wide) - sizes::GUTTER) / 2.0).clamp(0.0, sizes::READING / 2.0)
}

/// The age rating card shown once at the start of play (`WindowKind::AgeCard`).
fn age_card(scene: &mut Scene, wide: f64, label: &str) {
    let margin = sizes::margin(wide);
    let top = margin + sizes::pill(wide) + sizes::HERO_GAP;
    let (size, line_high) = sizes::row_title(wide);
    let bar_wide = 6.0;
    let gap = sizes::GUTTER * 2.0;
    let text_wide = (sizes::content(wide) - bar_wide - gap).max(0.0);
    scene.add(Part::plate(
        Rect::new(margin, top, bar_wide, line_high),
        Ink::Accent,
        Corner::Square,
    ));
    scene.add(
        Part::words(
            Rect::new(margin + bar_wide + gap, top, text_wide, line_high),
            Ink::Text,
            label,
            size,
            500,
        )
        .displayed(),
    );
}

/// The "Are you still watching?" card shown when several episodes autoplayed untouched.
fn still_asking(surface: &Surface, scene: &mut Scene, play: &PlayView) {
    let wide = scene.window.wide;
    let (_, head_high) = sizes::row_title(wide);
    let pill = sizes::pill(wide);
    let inset = sizes::hero_inset(wide);
    let high = head_high + 2.0 * pill + 2.0 * sizes::GUTTER + 2.0 * inset;
    let card = door::card(scene, high);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += door::heading(scene, at, &surface.text("player.still")) + sizes::GUTTER;
    let yes_ask = match &play.next_episode {
        Some(episode) => Ask::Go(watch_address(play.title, episode)),
        None => Ask::Act(Action::Unpause),
    };
    at.y += door::button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("player.still.yes"),
        yes_ask,
    ) + sizes::GUTTER;
    door::button(
        scene,
        at,
        Ink::Surface,
        Ink::Text,
        &surface.text("player.still.no"),
        Ask::Act(Action::Stop),
    );
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    let margin = sizes::margin(wide);
    let pill = sizes::pill(wide);
    let button_wide = control_wide(wide);

    // Top-left back control.
    let back_label = surface.text("player.back");
    let back_w = pill_width_for(wide, &back_label, 88.0, button_wide);
    watch_pill(
        scene,
        Rect::new(margin, margin, back_w, pill),
        Ink::Surface,
        Ink::Text,
        &back_label,
        Ask::Act(Action::Stop),
    );

    let failed = surface
        .play
        .as_ref()
        .is_some_and(|play| play.state == PlayState::Failed);
    if failed {
        let (_, line_high) = sizes::body_type(wide);
        let inset = sizes::hero_inset(wide);
        let card = door::card(scene, line_high + pill + sizes::GUTTER + 2.0 * inset);
        let said = surface
            .notice
            .as_ref()
            .filter(|notice| !notice.text.is_empty())
            .map(|notice| notice.text.clone())
            .or_else(|| surface.maybe_text("error.no_source"))
            .unwrap_or_default();
        let line_rect = Rect::new(
            card.x + inset,
            card.y + inset,
            (card.wide - 2.0 * inset).max(0.0),
            line_high,
        );
        door::line(scene, line_rect, Ink::Text, &said);
        if let Some(play) = &surface.play {
            door::button(
                scene,
                Rect::new(
                    card.x + inset,
                    line_rect.bottom() + sizes::GUTTER,
                    line_rect.wide,
                    pill,
                ),
                Ink::Accent,
                Ink::AccentText,
                &surface.text("problem.retry"),
                Ask::Act(Action::Play {
                    title: play.title,
                    episode: play.episode.clone(),
                }),
            );
        }
        return;
    }

    let bottom_y = (high - margin - pill).max(margin + pill + sizes::GUTTER);
    let playing = surface
        .play
        .as_ref()
        .is_some_and(|play| play.state == PlayState::Playing);
    let transport_word = surface.text(if playing { "say.pause" } else { "common.play" });
    let transport_ask = Ask::Act(if playing {
        Action::Pause
    } else {
        Action::Unpause
    });
    let small_max = if wide < 600.0 { 112.0 } else { 200.0 };
    let small_min = if wide < 600.0 { 64.0 } else { 92.0 };
    let mut bx = margin;
    let back10_text = surface.text("player.back_10");
    let back10_w = pill_width_for(wide, &back10_text, small_min, small_max);
    watch_pill(
        scene,
        Rect::new(bx, bottom_y, back10_w, pill),
        Ink::Surface,
        Ink::Text,
        &back10_text,
        Ask::Act(Action::Seek {
            to_ms: surface.position_ms.saturating_sub(10_000),
        }),
    );
    bx += back10_w + sizes::GUTTER;
    let play_w = pill_width_for(wide, &transport_word, small_min, small_max);
    watch_pill(
        scene,
        Rect::new(bx, bottom_y, play_w, pill),
        Ink::Surface,
        Ink::Text,
        &transport_word,
        transport_ask,
    );
    bx += play_w + sizes::GUTTER;
    let fwd_target = {
        let next = surface.position_ms.saturating_add(10_000);
        if surface.duration_ms > 0 {
            next.min(surface.duration_ms)
        } else {
            next
        }
    };
    let fwd10_text = surface.text("player.forward_10");
    let fwd10_w = pill_width_for(wide, &fwd10_text, small_min, small_max);
    watch_pill(
        scene,
        Rect::new(bx, bottom_y, fwd10_w, pill),
        Ink::Surface,
        Ink::Text,
        &fwd10_text,
        Ask::Act(Action::Seek { to_ms: fwd_target }),
    );
    // Top-right playback speed control (cycles 1× → 1.25× → 1.5× → 2× → 0.75× → 0.5× → 1×).
    let current_rate = surface
        .play
        .as_ref()
        .and_then(|play| play.rate_percent)
        .unwrap_or(100);
    let next_rate = match current_rate {
        100 => 125,
        125 => 150,
        150 => 200,
        200 => 75,
        75 => 50,
        _ => 100,
    };
    let rate_plain = match current_rate {
        50 => "0.5×",
        75 => "0.75×",
        100 => "1×",
        125 => "1.25×",
        150 => "1.5×",
        200 => "2×",
        _ => "1×",
    };
    let rate_label = surface.in_digits(rate_plain);
    let rate_w = pill_width_for(wide, &rate_label, 76.0, 120.0);
    watch_pill(
        scene,
        Rect::new((wide - margin - rate_w).max(margin), margin, rate_w, pill),
        Ink::Surface,
        Ink::Text,
        &rate_label,
        Ask::Act(Action::SetRate { percent: next_rate }),
    );
    bx += fwd10_w + sizes::GUTTER;
    if surface.position_ms > 5_000 {
        let restart_text = surface.text("player.restart");
        let restart_w = pill_width_for(wide, &restart_text, small_min, small_max);
        if bx + restart_w <= wide - margin {
            watch_pill(
                scene,
                Rect::new(bx, bottom_y, restart_w, pill),
                Ink::Surface,
                Ink::Text,
                &restart_text,
                Ask::Act(Action::Seek { to_ms: 0 }),
            );
            bx += restart_w + sizes::GUTTER;
        }
    }
    if surface.duration_ms > 0 || surface.position_ms > 0 {
        let clock_words = if surface.duration_ms > 0 {
            surface
                .filled(
                    "say.position",
                    "at",
                    &format_clock(surface, surface.position_ms),
                )
                .map(|partial| {
                    partial.replace(
                        "{length}",
                        &format!(
                            "\u{2068}{}\u{2069}",
                            format_clock(surface, surface.duration_ms)
                        ),
                    )
                })
                .unwrap_or_else(|| format_clock(surface, surface.position_ms))
        } else {
            format_clock(surface, surface.position_ms)
        };
        let clock_room = (wide - margin - bx).max(0.0);
        if clock_room >= 96.0 {
            let (_, line_high) = sizes::body_type(wide);
            scene.add(Part::words(
                Rect::new(
                    bx,
                    bottom_y + (pill - line_high) / 2.0,
                    clock_room.min(220.0),
                    line_high,
                ),
                Ink::Muted,
                clock_words,
                sizes::body_type(wide).0.min(15.0),
                400,
            ));
        }
    }

    // Track selection pills when the driver or Core sidecar subtitles reported tracks.
    let mut right_edge = wide - margin;
    let track_y = (bottom_y - pill - sizes::GUTTER).max(margin + pill + sizes::GUTTER);
    let mut place_track_pill = |label: &str, ink: Ink, on: Ink, ask: Ask| {
        let w = pill_width_for(wide, label, small_min, small_max);
        let x = (right_edge - w).max(margin);
        if right_edge - margin >= small_min {
            watch_pill(scene, Rect::new(x, track_y, w, pill), ink, on, label, ask);
            right_edge = x - sizes::GUTTER;
        }
    };
    let active_sidecar = surface
        .play
        .as_ref()
        .and_then(|play| play.active_subtitle_file.as_deref());
    let any_sub_selected =
        active_sidecar.is_some() || surface.text_tracks.iter().any(|t| t.selected);
    if any_sub_selected {
        let off_text = surface.text("player.subtitles_off");
        place_track_pill(
            &off_text,
            Ink::Surface,
            Ink::Text,
            Ask::Act(Action::SelectText { track: None }),
        );
    }
    if let Some(subtitles) = surface
        .play
        .as_ref()
        .and_then(|play| play.subtitles.as_ref())
    {
        if let Some(active) = active_sidecar
            && subtitles
                .languages
                .iter()
                .any(|lang| lang.files.len() > 1 && lang.files.iter().any(|f| f.id == active))
        {
            let next_sub_text = surface.text("player.next_subtitle");
            place_track_pill(
                &next_sub_text,
                Ink::Raised,
                Ink::Text,
                Ask::Act(Action::NextSubtitleFile),
            );
        }
        for lang in subtitles.languages.iter().take(3) {
            if let Some(first) = lang.files.first() {
                let is_active =
                    active_sidecar.is_some_and(|act| lang.files.iter().any(|f| f.id == act));
                let target_id = active_sidecar
                    .filter(|act| lang.files.iter().any(|f| f.id == *act))
                    .unwrap_or(first.id.as_str())
                    .to_owned();
                let label = readable_language(&lang.lang, &lang.label);
                place_track_pill(
                    &label,
                    if is_active { Ink::Accent } else { Ink::Raised },
                    if is_active {
                        Ink::AccentText
                    } else {
                        Ink::Text
                    },
                    Ask::Act(Action::SelectText {
                        track: Some(target_id),
                    }),
                );
            }
        }
    }
    for track in surface.text_tracks.iter().take(2) {
        let resolved = readable_language(
            track.lang.as_deref().unwrap_or(""),
            track.label.as_deref().unwrap_or(""),
        );
        let label = if resolved.is_empty() {
            track.id.clone()
        } else {
            resolved
        };
        let is_active = active_sidecar.is_none() && track.selected;
        place_track_pill(
            &label,
            if is_active { Ink::Accent } else { Ink::Raised },
            if is_active {
                Ink::AccentText
            } else {
                Ink::Text
            },
            Ask::Act(Action::SelectText {
                track: Some(track.id.clone()),
            }),
        );
    }
    if surface.audio_tracks.len() > 1 {
        for track in surface.audio_tracks.iter().take(2) {
            let resolved = readable_language(
                track.lang.as_deref().unwrap_or(""),
                track.label.as_deref().unwrap_or(""),
            );
            let label = if resolved.is_empty() {
                track.id.clone()
            } else {
                resolved
            };
            place_track_pill(
                &label,
                if track.selected {
                    Ink::Accent
                } else {
                    Ink::Surface
                },
                if track.selected {
                    Ink::AccentText
                } else {
                    Ink::Text
                },
                Ask::Act(Action::SelectAudio {
                    track: track.id.clone(),
                }),
            );
        }
    }

    // Active sidecar subtitle cue overlay above the bottom controls.
    if let Some(cue_text) = active_cue_text(&surface.sidecar_cues, surface.position_ms) {
        let (cue_size, cue_line) = sizes::body_type(wide);
        let cue_wide = sizes::content(wide).min(sizes::READING);
        let cue_high = cue_line + sizes::GUTTER * 2.0;
        let cue_y = (track_y - cue_high - sizes::GUTTER * 2.0).max(margin + pill + sizes::GUTTER);
        let cue_rect = Rect::new(
            ((wide - cue_wide) / 2.0).max(margin),
            cue_y,
            cue_wide,
            cue_high,
        );
        scene.add(Part::plate(cue_rect, Ink::Surface, Corner::Field));
        scene.add(
            Part::words(
                Rect::new(
                    cue_rect.x + sizes::GUTTER,
                    cue_rect.y + sizes::GUTTER,
                    (cue_rect.wide - 2.0 * sizes::GUTTER).max(0.0),
                    cue_line,
                ),
                Ink::Text,
                cue_text,
                cue_size.min(20.0),
                500,
            )
            .middle(),
        );
    }

    let Some(play) = &surface.play else {
        return;
    };

    if let Some(age) = window_now(&play.windows, surface.position_ms, &[WindowKind::AgeCard])
        .and_then(|window| window.text.as_deref())
        .filter(|text| !text.is_empty())
    {
        age_card(scene, wide, age);
    }

    if let Some(offer) = skip_offer(play, surface.position_ms) {
        let words = surface.text(offer.label);
        if !words.is_empty() {
            let skip_x = (wide - margin - button_wide).max(margin);
            door::button(
                scene,
                Rect::new(skip_x, bottom_y, button_wide, pill),
                Ink::Accent,
                Ink::AccentText,
                &words,
                offer.target.ask(),
            );
        }
    }

    if play.still_asking {
        still_asking(surface, scene, play);
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{Action, PlayState, PlayView, Target, View};
    use contract::play::{TimeWindow, WindowKind};
    use contract::{EpisodeRef, TitleKey, TitleKind};

    use super::super::reading::english;
    use super::super::tests::route;
    use super::super::{Ask, Face, Surface, Window};
    use super::{SkipOffer, SkipTarget, skip_offer, window_now};
    use crate::host::Turn;

    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    fn sample_play() -> PlayView {
        PlayView {
            state: PlayState::Playing,
            title: TitleKey::new(TitleKind::Tv, 42).expect("valid title key"),
            episode: Some(EpisodeRef {
                season: 1,
                episode: 2,
            }),
            attempt: Some("a1".to_owned()),
            windows: vec![
                TimeWindow {
                    kind: WindowKind::AgeCard,
                    start_ms: 0,
                    end_ms: 4_000,
                    seek_to_ms: None,
                    text: Some("16+".to_owned()),
                },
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
            rate_percent: None,
            subtitles: None,
            active_subtitle_file: None,
        }
    }

    fn watching(play: PlayView) -> Surface {
        let mut surface = Surface::new();
        route(&mut surface, Target::Watch);
        let mut turn = Turn::default();
        turn.views.push(View {
            play: Some(play),
            ..View::default()
        });
        surface.apply(&turn);
        assert_eq!(surface.face(), Face::Watch);
        surface
    }

    #[test]
    fn window_now_matches_half_open_bounds_and_requested_kinds() {
        let play = sample_play();
        assert_eq!(
            window_now(
                &play.windows,
                4_999,
                &[WindowKind::Recap, WindowKind::Intro]
            ),
            None
        );
        assert_eq!(
            window_now(
                &play.windows,
                5_000,
                &[WindowKind::Recap, WindowKind::Intro]
            )
            .map(|window| window.kind),
            Some(WindowKind::Recap)
        );
        // End boundary is exclusive (`start_ms..end_ms`).
        assert_eq!(
            window_now(
                &play.windows,
                25_000,
                &[WindowKind::Recap, WindowKind::Intro]
            ),
            None
        );
        assert_eq!(
            window_now(&play.windows, 30_000, &[WindowKind::Intro]).map(|window| window.kind),
            Some(WindowKind::Intro)
        );
    }

    #[test]
    fn skip_window_visibility_and_seek_behavior_across_recap_intro_and_credits() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut surface = watching(sample_play());

        // Before recap starts (and inside age card): age card is drawn, no skip pill is visible.
        surface.at(2_000);
        assert_eq!(
            surface
                .window_now(&[WindowKind::AgeCard])
                .and_then(|w| w.text.as_deref()),
            Some("16+")
        );
        assert_eq!(
            surface.window_now(&[WindowKind::Intro, WindowKind::Recap]),
            None
        );
        let scene = surface.draw(window);
        assert!(scene.says("16+"));
        assert!(!scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        assert!(!scene.says(&book["player.next"]));

        // Inside recap (`5_000..25_000`, `seek_to_ms: None`): shows "Skip Recap" and seeks to `end_ms`.
        surface.at(5_000);
        let scene = surface.draw(window);
        assert!(scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        let asks = surface.press(window, &book["player.skip_recap"]);
        assert_eq!(asks, vec![Ask::Act(Action::Seek { to_ms: 25_000 })]);

        // At exact end of recap (`25_000`): skip pill disappears.
        surface.at(25_000);
        let scene = surface.draw(window);
        assert!(!scene.says(&book["player.skip_recap"]));
        assert!(!scene.says(&book["player.skip_intro"]));

        // Inside intro (`30_000..90_000`, `seek_to_ms: Some(92_000)`): shows "Skip Intro" and seeks to `seek_to_ms`.
        for (wide, high) in WINDOWS {
            let win = Window::new(wide, high);
            surface.at(45_000);
            let scene = surface.draw(win);
            assert!(scene.says(&book["player.skip_intro"]), "at {wide}");
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let asks = surface.press(win, &book["player.skip_intro"]);
            assert_eq!(
                asks,
                vec![Ask::Act(Action::Seek { to_ms: 92_000 })],
                "at {wide}"
            );
        }

        // Inside credits with `next_episode`: shows "Next Episode" and navigates to `/watch/tv/42/1/3`.
        surface.at(1_210_000);
        let scene = surface.draw(window);
        assert!(scene.says(&book["player.next"]));
        let asks = surface.press(window, &book["player.next"]);
        assert_eq!(asks, vec![Ask::Go("/watch/tv/42/1/3".to_owned())]);
    }

    #[test]
    fn credits_without_next_episode_and_failed_play_hide_skip_controls() {
        let book = english();
        let window = Window::new(1440.0, 900.0);

        let mut finale = sample_play();
        finale.next_episode = None;
        assert_eq!(skip_offer(&finale, 1_210_000), None);
        let mut surface = watching(finale);
        surface.at(1_210_000);
        assert!(!surface.draw(window).says(&book["player.next"]));

        let mut failed = sample_play();
        failed.state = PlayState::Failed;
        assert_eq!(
            skip_offer(&failed, 45_000),
            None,
            "failed play must not offer skip"
        );
        let mut failed_surface = watching(failed);
        failed_surface.at(45_000);
        let scene = failed_surface.draw(window);
        assert!(scene.says(&book["error.no_source"]));
        assert!(!scene.says(&book["player.skip_intro"]));
        assert_eq!(
            SkipOffer {
                label: "player.skip_intro",
                target: SkipTarget::Seek(92_000),
            }
            .target
            .ask(),
            Ask::Act(Action::Seek { to_ms: 92_000 })
        );
    }

    #[test]
    fn every_label_this_player_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.play",
            "error.no_source",
            "player.back",
            "player.back_10",
            "player.forward_10",
            "player.next",
            "player.next_subtitle",
            "player.restart",
            "player.skip_intro",
            "player.skip_recap",
            "player.still",
            "player.still.no",
            "player.still.yes",
            "player.subtitles_off",
            "problem.retry",
            "say.pause",
            "say.position",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn watch_expands_raw_iso_subtitle_codes_and_renders_fetched_sidecar_cues() {
        use crate::host::Reply;
        use crate::surfaces::reading::on_the_wire;
        use contract::play::{SubtitleBody, SubtitleFile, SubtitleLanguage, SubtitleList};

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut play = sample_play();
        play.subtitles = Some(SubtitleList {
            languages: vec![
                SubtitleLanguage {
                    lang: "ar".to_owned(),
                    label: "ar".to_owned(),
                    files: vec![SubtitleFile {
                        id: "ar-1".to_owned(),
                        hearing_impaired: false,
                    }],
                },
                SubtitleLanguage {
                    lang: "es".to_owned(),
                    label: "spa".to_owned(),
                    files: vec![
                        SubtitleFile {
                            id: "es-bad".to_owned(),
                            hearing_impaired: false,
                        },
                        SubtitleFile {
                            id: "es-good".to_owned(),
                            hearing_impaired: false,
                        },
                    ],
                },
            ],
        });
        play.active_subtitle_file = Some("es-bad".to_owned());

        let mut surface = Surface::new();
        route(&mut surface, Target::Watch);
        let mut turn = Turn::default();
        turn.views.push(View {
            play: Some(play.clone()),
            ..View::default()
        });
        let asks = surface.apply(&turn);
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/subtitles/es-bad")),
            "Surface must fetch active sidecar subtitle file: {asks:?}"
        );

        // HTTP 422 on unusable first candidate automatically asks Core for NextSubtitleFile.
        let mut bad_reply = Turn::default();
        bad_reply.replies.push(Reply {
            request: "surface.subtitle:es-bad".to_owned(),
            status: 422,
            body: Vec::new(),
        });
        assert_eq!(
            surface.apply(&bad_reply),
            vec![Ask::Act(Action::NextSubtitleFile)]
        );

        // Core advances to `es-good`, whose cues arrive and render at `position_ms`.
        play.active_subtitle_file = Some("es-good".to_owned());
        let mut next_turn = Turn::default();
        next_turn.views.push(View {
            play: Some(play),
            ..View::default()
        });
        let _ = surface.apply(&next_turn);
        let mut cue_reply = Turn::default();
        cue_reply.replies.push(Reply {
            request: "surface.subtitle:es-good".to_owned(),
            status: 200,
            body: on_the_wire::<SubtitleBody>(
                r#"{"cues":[{"start_ms":1000,"end_ms":4000,"text":"¡Hola desde el reproductor!"}],"last_end_ms":4000}"#,
            ),
        });
        let _ = surface.apply(&cue_reply);
        surface.clock(2_500, 60_000);

        let scene = surface.draw(window);
        // Raw codes `"ar"` and `"spa"` expand to readable native names, `"Off"` pill appears,
        // and the active sidecar cue renders on screen.
        assert!(scene.says("العربية"));
        assert!(scene.says("Español"));
        assert!(scene.says(&book["player.subtitles_off"]));
        assert!(scene.says("¡Hola desde el reproductor!"));
    }

    #[test]
    fn watch_surface_exposes_retry_tracks_restart_and_keyboard_shortcuts() {
        use contract::driver::Track;

        let book = english();
        let window = Window::new(1440.0, 900.0);

        // Failed state offers Retry with Action::Play.
        let mut failed = sample_play();
        failed.state = PlayState::Failed;
        let mut surface = watching(failed);
        let scene = surface.draw(window);
        assert!(scene.says(&book["problem.retry"]));
        let asks = surface.press(window, &book["problem.retry"]);
        assert_eq!(
            asks,
            vec![Ask::Act(Action::Play {
                title: TitleKey::new(TitleKind::Tv, 42).expect("valid"),
                episode: Some(EpisodeRef {
                    season: 1,
                    episode: 2
                }),
            })]
        );

        // Active playback supports keyboard shortcuts, Start Over, and audio/subtitle track pills.
        let mut active = watching(sample_play());
        active.clock(30_000, 120_000);
        active.tracks(
            vec![
                Track {
                    id: "1".to_owned(),
                    lang: Some("en".to_owned()),
                    label: Some("English Audio".to_owned()),
                    selected: true,
                },
                Track {
                    id: "2".to_owned(),
                    lang: Some("fr".to_owned()),
                    label: Some("French Audio".to_owned()),
                    selected: false,
                },
            ],
            vec![Track {
                id: "s1".to_owned(),
                lang: Some("en".to_owned()),
                label: Some("English CC".to_owned()),
                selected: false,
            }],
        );
        let scene = active.draw(window);
        assert!(scene.says(&book["player.restart"]));
        assert!(scene.says("English CC"));
        assert!(scene.says("French Audio"));
        assert_eq!(
            active.press(window, "English CC"),
            vec![Ask::Act(Action::SelectText {
                track: Some("s1".to_owned()),
            })]
        );
        assert_eq!(
            active.key("ArrowLeft"),
            vec![Ask::Act(Action::Seek { to_ms: 20_000 })]
        );
        assert_eq!(
            active.key("ArrowRight"),
            vec![Ask::Act(Action::Seek { to_ms: 40_000 })]
        );
        assert_eq!(active.key(" "), vec![Ask::Act(Action::Pause)]);
        assert_eq!(active.key("Escape"), vec![Ask::Act(Action::Stop)]);
    }
}
