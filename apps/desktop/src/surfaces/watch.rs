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
use contract::screen::ImageRole;
use contract::{EpisodeRef, TitleKey};

use super::cards;
use super::downloads::DownloadStatus;
use super::scene::{Corner, Glyph, Ink, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, Surface, readable_language, sizes};

/// Sleek dark-translucent cinema pill used for secondary Watch actions (Back, Speed, Subtitles, Download).
fn watch_pill(scene: &mut Scene, rect: Rect, ink: Ink, on: Ink, text: &str, ask: Ask) -> f64 {
    let mut plate = Part::plate(rect, ink, Corner::Button)
        .touched(Touch::Does(ask))
        .saying(text);
    if matches!(ink, Ink::Surface | Ink::Raised) {
        plate = plate.opacity(0.20);
    }
    scene.add(plate);
    let font_size = if scene.window.wide < 600.0 {
        12.5
    } else {
        14.0
    };
    scene.add(
        Part::words(
            Rect::new(
                rect.x + 12.0,
                rect.y,
                (rect.wide - 24.0).max(0.0),
                rect.high,
            ),
            on,
            text,
            font_size,
            500,
        )
        .middle(),
    );
    rect.high
}

/// Sleek cinema pill with a centered icon + label pair (zero lopsided trailing whitespace).
fn watch_icon_pill(
    scene: &mut Scene,
    rect: Rect,
    ink: Ink,
    on: Ink,
    glyph: Glyph,
    text: &str,
    ask: Ask,
) {
    watch_icon_pill_styled(scene, rect, ink, on, on, None, glyph, text, ask);
}

#[allow(clippy::too_many_arguments)]
fn watch_icon_pill_styled(
    scene: &mut Scene,
    rect: Rect,
    ink: Ink,
    glyph_on: Ink,
    text_on: Ink,
    border: Option<(Ink, f64, f64)>,
    glyph: Glyph,
    text: &str,
    ask: Ask,
) {
    let mut plate = Part::plate(rect, ink, Corner::Button)
        .touched(Touch::Does(ask))
        .saying(text);
    if let Some((b_ink, b_alpha, b_w)) = border {
        plate = plate.opacity(0.92).border(b_ink, b_alpha, b_w);
    } else if matches!(ink, Ink::Surface | Ink::Raised) {
        plate = plate.opacity(0.20);
    }
    scene.add(plate);
    let icon_s = 16.0;
    let gap = 8.0;
    let font_size = if scene.window.wide < 600.0 {
        12.5
    } else {
        14.0
    };
    let text_w = (text.chars().count() as f64) * 8.0;
    let group_w = (icon_s + gap + text_w).min((rect.wide - 20.0).max(icon_s));
    let start_x = rect.x + (rect.wide - group_w) / 2.0;
    scene.add(Part::glyph(
        Rect::new(start_x, rect.y + (rect.high - icon_s) / 2.0, icon_s, icon_s),
        glyph_on,
        glyph,
    ));
    scene.add(Part::words(
        Rect::new(
            start_x + icon_s + gap,
            rect.y,
            (rect.right() - (start_x + icon_s + gap) - 8.0).max(0.0),
            rect.high,
        ),
        text_on,
        text,
        font_size,
        600,
    ));
}

fn pill_width_for(wide: f64, text: &str, min_w: f64, max_w: f64) -> f64 {
    let per_char = if wide < 600.0 { 7.2 } else { 8.0 };
    let est = (text.chars().count() as f64) * per_char + 32.0;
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
    let card = cards::card(scene, high);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += cards::heading(scene, at, &surface.text("player.still")) + sizes::GUTTER;
    let yes_ask = match &play.next_episode {
        Some(episode) => Ask::Go(watch_address(play.title, episode)),
        None => Ask::Act(Action::Unpause),
    };
    at.y += cards::button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("player.still.yes"),
        yes_ask,
    ) + sizes::GUTTER;
    cards::button(
        scene,
        at,
        Ink::Surface,
        Ink::Text,
        &surface.text("player.still.no"),
        Ask::Act(Action::Stop),
    );
}

/// Two-column dark-glass Audio & Subtitles overlay panel (`mac-watch-tracks-14langs.png`).
fn draw_tracks_panel(surface: &Surface, scene: &mut Scene, anchor_right: f64, anchor_bottom: f64) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);

    // Build Audio options. Always show the active default track when the driver has not reported
    // multiple streams yet so the left Audio column is never an empty void.
    let mut audio_rows: Vec<(String, bool, Ask)> = Vec::new();
    for track in surface.audio_tracks.iter().take(6) {
        let resolved = readable_language(
            track.lang.as_deref().unwrap_or(""),
            track.label.as_deref().unwrap_or(""),
        );
        let label = if resolved.is_empty() {
            track.id.clone()
        } else {
            resolved
        };
        audio_rows.push((
            label,
            track.selected,
            Ask::Act(Action::SelectAudio {
                track: track.id.clone(),
            }),
        ));
    }
    if audio_rows.is_empty() {
        let fallback_lang = readable_language(surface.lang(), &surface.text("language.name"));
        let label = if fallback_lang.is_empty() {
            surface.text("player.audio")
        } else {
            fallback_lang
        };
        audio_rows.push((label, true, Ask::Local(LocalMove::Noop)));
    }

    // Build Subtitle options (Off + sidecar languages + embedded text tracks).
    let active_sidecar = surface
        .play
        .as_ref()
        .and_then(|play| play.active_subtitle_file.as_deref());
    let any_sub_selected =
        active_sidecar.is_some() || surface.text_tracks.iter().any(|t| t.selected);
    let mut sub_rows: Vec<(String, bool, Ask)> = vec![(
        surface.text("player.subtitles_off"),
        !any_sub_selected,
        Ask::Act(Action::SelectText { track: None }),
    )];
    if let Some(subtitles) = surface
        .play
        .as_ref()
        .and_then(|play| play.subtitles.as_ref())
    {
        for lang in subtitles.languages.iter().take(6) {
            if let Some(first) = lang.files.first() {
                let is_active =
                    active_sidecar.is_some_and(|act| lang.files.iter().any(|f| f.id == act));
                let target_id = active_sidecar
                    .filter(|act| lang.files.iter().any(|f| f.id == *act))
                    .unwrap_or(first.id.as_str())
                    .to_owned();
                let label = readable_language(&lang.lang, &lang.label);
                sub_rows.push((
                    label,
                    is_active,
                    Ask::Act(Action::SelectText {
                        track: Some(target_id),
                    }),
                ));
            }
        }
    }
    for track in surface.text_tracks.iter().take(4) {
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
        sub_rows.push((
            label,
            is_active,
            Ask::Act(Action::SelectText {
                track: Some(track.id.clone()),
            }),
        ));
    }

    let has_audio = !audio_rows.is_empty();
    let two_col = wide >= 560.0;
    let col_w = if two_col { 204.0 } else { 236.0 };
    let pad = 16.0_f64;
    let col_gap = 16.0;
    let panel_w = if two_col {
        pad * 2.0 + col_w * 2.0 + col_gap
    } else {
        (pad * 2.0 + col_w).min(sizes::content(wide))
    };
    let row_h = 38.0;
    let row_gap = 4.0;
    let max_rows = if two_col {
        audio_rows.len().max(sub_rows.len())
    } else {
        audio_rows.len() + sub_rows.len() + usize::from(has_audio)
    };
    let panel_h = (pad * 2.0 + 28.0 + (max_rows as f64) * (row_h + row_gap) + 4.0)
        .min((anchor_bottom - margin - 52.0).max(120.0));
    let panel_x = (anchor_right - panel_w).max(margin);
    let panel_y = (anchor_bottom - panel_h).max(margin + 48.0);
    let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);

    scene.add(
        Part::plate(panel, Ink::Surface, Corner::Card)
            .opacity(0.95)
            .border(Ink::Text, 0.14, 1.0),
    );

    let draw_column = |scene: &mut Scene,
                       x: f64,
                       mut y: f64,
                       w: f64,
                       heading: &str,
                       rows: &[(String, bool, Ask)],
                       limit_y: f64| {
        scene.add(Part::words(
            Rect::new(x + 8.0, y, w - 16.0, 20.0),
            Ink::Muted,
            heading,
            12.5,
            600,
        ));
        y += 28.0;
        for (label, selected, ask) in rows {
            if y + row_h > limit_y {
                break;
            }
            let r = Rect::new(x, y, w, row_h);
            let mut plate = Part::plate(
                r,
                if *selected { Ink::Raised } else { Ink::Surface },
                Corner::Field,
            )
            .opacity(if *selected { 0.92 } else { 0.01 })
            .touched(Touch::Does(ask.clone()))
            .saying(label.clone());
            if *selected {
                plate = plate.border(Ink::Text, 0.12, 1.0);
            }
            scene.add(plate);
            scene.add(Part::words(
                Rect::new(r.x + 12.0, r.y, (r.wide - 38.0).max(24.0), r.high),
                Ink::Text,
                label.clone(),
                14.0,
                if *selected { 600 } else { 400 },
            ));
            if *selected {
                scene.add(Part::glyph(
                    Rect::new(r.right() - 26.0, r.y + (r.high - 15.0) / 2.0, 15.0, 15.0),
                    Ink::Accent,
                    Glyph::Check,
                ));
            }
            y += row_h + row_gap;
        }
    };

    let limit_y = panel.bottom() - 8.0;
    if two_col {
        draw_column(
            scene,
            panel.x + pad,
            panel.y + pad,
            col_w,
            &surface.text("player.audio"),
            &audio_rows,
            limit_y,
        );
        scene.add(
            Part::plate(
                Rect::new(
                    panel.x + pad + col_w + col_gap / 2.0,
                    panel.y + pad,
                    1.0,
                    panel.high - pad * 2.0,
                ),
                Ink::Text,
                Corner::Square,
            )
            .opacity(0.10),
        );
        draw_column(
            scene,
            panel.x + pad + col_w + col_gap,
            panel.y + pad,
            col_w,
            &surface.text("player.subtitles"),
            &sub_rows,
            limit_y,
        );
    } else {
        draw_column(
            scene,
            panel.x + pad,
            panel.y + pad,
            panel.wide - pad * 2.0,
            &surface.text("player.subtitles"),
            &sub_rows,
            limit_y,
        );
    }
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    let margin = sizes::margin(wide);
    let pill = 38.0_f64;
    let button_wide = control_wide(wide);

    // The picture plays in the player's own window. Behind these controls is what is playing, so
    // the window that holds them is not an empty one.
    if let Some(still) = surface
        .play
        .as_ref()
        .and_then(|play| surface.facts_of(play.title))
        .and_then(|facts| {
            [ImageRole::Backdrop, ImageRole::Still, ImageRole::Art]
                .iter()
                .find_map(|role| facts.images.iter().find(|image| image.role == *role))
        })
    {
        let all = Rect::new(0.0, 0.0, wide, high);
        scene.add(Part::picture(all, Corner::Square, still.url.clone()));
        scene.add(Part::plate(all, Ink::Background, Corner::Square).opacity(0.18));
    }

    // Top and bottom cinema vignette gradients so controls read crisply over any video frame.
    scene.add(Part::scrim(
        Rect::new(0.0, 0.0, wide, 128.0_f64.min(high * 0.30)),
        Ink::Background,
        Corner::Square,
        ScrimDir::TopToBottom,
        0.84,
        0.0,
    ));
    let bottom_scrim_h = 210.0_f64.min(high * 0.45);
    scene.add(Part::scrim(
        Rect::new(0.0, (high - bottom_scrim_h).max(0.0), wide, bottom_scrim_h),
        Ink::Background,
        Corner::Square,
        ScrimDir::BottomToTop,
        0.90,
        0.0,
    ));

    // Top-left sleek translucent Back pill + title/episode context (`mac-watch-subtitles-1280x720.png`).
    let top_y = (margin * 0.65).max(18.0);
    let back_label = surface.text("player.back");
    let back_w = pill_width_for(wide, &back_label, 92.0, 140.0);
    watch_icon_pill(
        scene,
        Rect::new(margin, top_y, back_w, pill),
        Ink::Surface,
        Ink::Text,
        Glyph::Back,
        &back_label,
        Ask::Act(Action::Stop),
    );
    if let Some(play) = &surface.play {
        let mut header_parts = Vec::new();
        if let Some(detail) = surface.facts_of(play.title) {
            header_parts.push(detail.name.clone());
        }
        if let Some(ep) = &play.episode {
            header_parts.push(format!(
                "S{} · E{}",
                surface.in_digits(&ep.season.to_string()),
                surface.in_digits(&ep.episode.to_string())
            ));
        }
        if !header_parts.is_empty() {
            let hx = margin + back_w + 16.0;
            let hw = (wide - margin - hx - 160.0).max(0.0);
            if hw >= 80.0 {
                scene.add(Part::words(
                    Rect::new(hx, top_y, hw, pill),
                    Ink::Text,
                    header_parts.join("   "),
                    15.5,
                    600,
                ));
            }
        }
    }

    let failed = surface
        .play
        .as_ref()
        .is_some_and(|play| play.state == PlayState::Failed);
    if failed {
        let (_, line_high) = sizes::body_type(wide);
        let inset = sizes::hero_inset(wide);
        let btn_h = sizes::pill(wide);
        let card = cards::card(scene, line_high + btn_h + sizes::GUTTER + 2.0 * inset);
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
        cards::line(scene, line_rect, Ink::Text, &said);
        if let Some(play) = &surface.play {
            cards::button(
                scene,
                Rect::new(
                    card.x + inset,
                    line_rect.bottom() + sizes::GUTTER,
                    line_rect.wide,
                    btn_h,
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

    let is_live = surface.is_live_stream();

    // Top-right offline download pill (VOD + grant-capable + signed-in).
    if !is_live
        && let Some(play) = &surface.play
        && play.download_play_id.is_some()
        && play.attempt.is_some()
        && surface.active_download_scope().is_some()
    {
        let already_saved = surface.is_downloaded(play.title, play.episode.as_ref());
        let (dl_label, dl_glyph, dl_ink, dl_on, dl_ask) =
            if already_saved || surface.download_status == DownloadStatus::Downloaded {
                (
                    surface.text("player.downloaded"),
                    Glyph::Check,
                    Ink::Accent,
                    Ink::AccentText,
                    Ask::Local(LocalMove::OpenDownloads),
                )
            } else if surface.download_status == DownloadStatus::Downloading {
                (
                    surface.text("player.downloading"),
                    Glyph::Download,
                    Ink::Raised,
                    Ink::Muted,
                    Ask::Local(LocalMove::Noop),
                )
            } else {
                (
                    surface.text("player.download"),
                    Glyph::Download,
                    Ink::Surface,
                    Ink::Text,
                    Ask::Local(LocalMove::RequestDownload),
                )
            };
        let dl_w = pill_width_for(wide, &dl_label, 124.0, 190.0);
        let dl_x = (wide - margin - dl_w).max(margin + back_w + 16.0);
        if dl_x + dl_w <= wide - margin + 0.01 {
            watch_icon_pill(
                scene,
                Rect::new(dl_x, top_y, dl_w, pill),
                dl_ink,
                dl_on,
                dl_glyph,
                &dl_label,
                dl_ask,
            );
        }
    }

    let row_h = 44.0_f64;
    let bottom_y = (high - (margin * 0.65).max(20.0) - row_h).max(top_y + pill + 16.0);
    let playing = surface.play.as_ref().is_some_and(|play| {
        !matches!(
            play.state,
            PlayState::Paused | PlayState::Ended | PlayState::Failed
        )
    });
    let transport_word = surface.text(if playing { "say.pause" } else { "common.play" });
    let transport_ask = Ask::Act(if playing {
        Action::Pause
    } else {
        Action::Unpause
    });

    // VOD cinema progress bar with left/right timestamps above transport row (`mac-watch-subtitles-1280x720.png`).
    let scrubber_y = (bottom_y - 22.0).max(top_y + pill + 12.0);
    if !is_live && (surface.duration_ms > 0 || surface.position_ms > 0) {
        let elapsed_str = format_clock(surface, surface.position_ms);
        let total_str = if surface.duration_ms > 0 {
            format_clock(surface, surface.duration_ms)
        } else {
            String::new()
        };
        let left_w = 54.0;
        let right_w = if total_str.is_empty() { 0.0 } else { 54.0 };
        scene.add(Part::words(
            Rect::new(margin, scrubber_y - 8.0, left_w, 20.0),
            Ink::Text,
            elapsed_str,
            12.5,
            500,
        ));
        if !total_str.is_empty() {
            scene.add(
                Part::words(
                    Rect::new(wide - margin - right_w, scrubber_y - 8.0, right_w, 20.0),
                    Ink::Muted,
                    total_str,
                    12.5,
                    500,
                )
                .ending(),
            );
        }
        let track_x = margin + left_w + 10.0;
        let track_w = (wide - margin - right_w - 10.0 - track_x).max(40.0);
        let track = Rect::new(track_x, scrubber_y, track_w, 4.0);
        scene.add(Part::plate(track, Ink::Text, Corner::Chip).opacity(0.26));
        if surface.duration_ms > 0 {
            let frac = (surface.position_ms as f64 / surface.duration_ms as f64).clamp(0.0, 1.0);
            let filled_w = (track_w * frac).max(0.0);
            if filled_w > 0.0 {
                scene.add(Part::plate(
                    Rect::new(track.x, track.y, filled_w, track.high),
                    Ink::Accent,
                    Corner::Chip,
                ));
            }
            let knob_x = (track.x + filled_w - 7.0).clamp(track.x, track.right() - 14.0);
            scene.add(Part::plate(
                Rect::new(knob_x, track.y - 5.0, 14.0, 14.0),
                Ink::Accent,
                Corner::Button,
            ));
        }
    }

    // Bottom-left borderless cinema transport cluster + circular white Play/Pause disc.
    let mut bx = margin;
    if !is_live && surface.position_ms > 5_000 {
        let r_rect = Rect::new(bx, bottom_y + 4.0, 36.0, 36.0);
        scene.add(
            Part::plate(r_rect, Ink::Surface, Corner::Button)
                .opacity(0.01)
                .touched(Touch::Does(Ask::Act(Action::Seek { to_ms: 0 })))
                .saying(surface.text("player.restart")),
        );
        scene.add(Part::glyph(
            Rect::new(r_rect.x + 8.0, r_rect.y + 8.0, 20.0, 20.0),
            Ink::Text,
            Glyph::Refresh,
        ));
        bx += 42.0;
    }

    if !is_live {
        let back10_rect = Rect::new(bx, bottom_y + 4.0, 50.0, 36.0);
        scene.add(
            Part::plate(back10_rect, Ink::Surface, Corner::Button)
                .opacity(0.01)
                .touched(Touch::Does(Ask::Act(Action::Seek {
                    to_ms: surface.position_ms.saturating_sub(10_000),
                })))
                .saying(surface.text("player.back_10")),
        );
        scene.add(
            Part::words(
                back10_rect,
                Ink::Text,
                format!("↺ {}", surface.in_digits("10")),
                14.5,
                600,
            )
            .middle(),
        );
        bx += 58.0;
    }

    // Primary circular white 44x44 Play/Pause disc (`mac-watch-subtitles-1280x720.png`).
    let disc = Rect::new(bx, bottom_y, 44.0, 44.0);
    scene.add(
        Part::plate(disc, Ink::Text, Corner::Button)
            .touched(Touch::Does(transport_ask))
            .saying(transport_word),
    );
    scene.add(Part::glyph(
        Rect::new(disc.x + 13.0, disc.y + 12.0, 20.0, 20.0),
        Ink::Background,
        if playing { Glyph::Pause } else { Glyph::Play },
    ));
    bx += 54.0;

    if is_live {
        // Crisp red-dot LIVE badge next to circular Play/Pause disc.
        let live_w = 70.0;
        let live_rect = Rect::new(bx + 4.0, bottom_y + 7.0, live_w, 30.0);
        scene.add(
            Part::plate(live_rect, Ink::Join, Corner::Chip)
                .opacity(0.24)
                .border(Ink::Join, 0.85, 1.2)
                .saying("LIVE"),
        );
        scene.add(Part::glyph(
            Rect::new(live_rect.x + 12.0, live_rect.y + 10.0, 10.0, 10.0),
            Ink::Join,
            Glyph::LiveDot,
        ));
        scene.add(Part::words(
            Rect::new(live_rect.x + 27.0, live_rect.y, live_w - 31.0, 30.0),
            Ink::Text,
            "LIVE",
            12.5,
            700,
        ));
    } else {
        let fwd_target = {
            let next = surface.position_ms.saturating_add(10_000);
            if surface.duration_ms > 0 {
                next.min(surface.duration_ms)
            } else {
                next
            }
        };
        let fwd10_rect = Rect::new(bx, bottom_y + 4.0, 50.0, 36.0);
        scene.add(
            Part::plate(fwd10_rect, Ink::Surface, Corner::Button)
                .opacity(0.01)
                .touched(Touch::Does(Ask::Act(Action::Seek { to_ms: fwd_target })))
                .saying(surface.text("player.forward_10")),
        );
        scene.add(
            Part::words(
                fwd10_rect,
                Ink::Text,
                format!("{} ↻", surface.in_digits("10")),
                14.5,
                600,
            )
            .middle(),
        );
    }

    // Bottom-right sleek pills: Subtitles/Audio toggle, Try another subtitle, Speed (VOD only).
    let mut right_edge = wide - margin;
    let pill_y = bottom_y + (row_h - pill) / 2.0;

    let has_tracks = surface
        .play
        .as_ref()
        .and_then(|p| p.subtitles.as_ref())
        .is_some_and(|s| !s.languages.is_empty())
        || !surface.text_tracks.is_empty()
        || surface.audio_tracks.len() > 1;

    if has_tracks {
        let sub_label = format!(
            "{} & {}",
            surface.text("player.audio"),
            surface.text("player.subtitles")
        );
        let sub_w = pill_width_for(wide, &sub_label, 152.0, 200.0);
        let sub_x = (right_edge - sub_w).max(margin);
        if sub_x >= bx + 64.0 {
            if surface.tracks_panel_open {
                watch_icon_pill_styled(
                    scene,
                    Rect::new(sub_x, pill_y, sub_w, pill),
                    Ink::Raised,
                    Ink::Accent,
                    Ink::Text,
                    Some((Ink::Accent, 0.85, 1.2)),
                    Glyph::Subtitles,
                    &sub_label,
                    Ask::Local(LocalMove::ToggleTracksPanel),
                );
            } else {
                watch_icon_pill(
                    scene,
                    Rect::new(sub_x, pill_y, sub_w, pill),
                    Ink::Surface,
                    Ink::Text,
                    Glyph::Subtitles,
                    &sub_label,
                    Ask::Local(LocalMove::ToggleTracksPanel),
                );
            }
            right_edge = sub_x - 10.0;
        }
    }

    let active_sidecar = surface
        .play
        .as_ref()
        .and_then(|play| play.active_subtitle_file.as_deref());
    if let Some(subtitles) = surface
        .play
        .as_ref()
        .and_then(|play| play.subtitles.as_ref())
        && let Some(active) = active_sidecar
        && subtitles
            .languages
            .iter()
            .any(|lang| lang.files.len() > 1 && lang.files.iter().any(|f| f.id == active))
    {
        let next_sub_text = surface.text("player.next_subtitle");
        let nw = pill_width_for(wide, &next_sub_text, 148.0, 210.0);
        let nx = right_edge - nw;
        if nx >= bx + 64.0 {
            watch_pill(
                scene,
                Rect::new(nx, pill_y, nw, pill),
                Ink::Surface,
                Ink::Text,
                &next_sub_text,
                Ask::Act(Action::NextSubtitleFile),
            );
            right_edge = nx - 10.0;
        }
    }

    if !is_live {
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
        let rate_w = pill_width_for(wide, &rate_label, 68.0, 100.0);
        let rate_x = right_edge - rate_w;
        if rate_x >= bx + 64.0 {
            watch_pill(
                scene,
                Rect::new(rate_x, pill_y, rate_w, pill),
                Ink::Surface,
                Ink::Text,
                &rate_label,
                Ask::Act(Action::SetRate { percent: next_rate }),
            );
        }
    }

    // Active sidecar subtitle cue overlay centered cleanly above the scrubber bar.
    // Hidden while the Audio & Subtitles picker is open so captions never collide behind the panel.
    if !surface.tracks_panel_open
        && let Some(cue_text) = active_cue_text(&surface.sidecar_cues, surface.position_ms)
    {
        let (cue_size, cue_line) = sizes::body_type(wide);
        let cue_wide = sizes::content(wide).min(sizes::READING);
        let cue_high = cue_line + 14.0;
        let cue_y = (scrubber_y - cue_high - 28.0).max(top_y + pill + 16.0);
        let cue_rect = Rect::new(
            ((wide - cue_wide) / 2.0).max(margin),
            cue_y,
            cue_wide,
            cue_high,
        );
        scene.add(Part::plate(cue_rect, Ink::Background, Corner::Field).opacity(0.68));
        scene.add(
            Part::words(
                Rect::new(
                    cue_rect.x + 14.0,
                    cue_rect.y,
                    (cue_rect.wide - 28.0).max(0.0),
                    cue_rect.high,
                ),
                Ink::Text,
                cue_text,
                cue_size.min(20.0),
                600,
            )
            .middle(),
        );
    }

    // Two-column dark-glass Audio & Subtitles overlay panel when toggled open.
    if has_tracks && surface.tracks_panel_open {
        draw_tracks_panel(surface, scene, wide - margin, scrubber_y - 16.0);
        return;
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

    if !is_live && let Some(offer) = skip_offer(play, surface.position_ms) {
        let words = surface.text(offer.label);
        if !words.is_empty() {
            let skip_w = pill_width_for(wide, &words, 124.0, button_wide);
            let skip_x = (wide - margin - skip_w).max(margin);
            let skip_y = (scrubber_y - pill - 24.0).max(top_y + pill + 16.0);
            watch_pill(
                scene,
                Rect::new(skip_x, skip_y, skip_w, pill),
                Ink::Text,
                Ink::Background,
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
    use super::super::scene::{Ink, Mark};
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
            "player.audio",
            "player.back",
            "player.back_10",
            "player.download",
            "player.download_failed",
            "player.downloaded",
            "player.downloading",
            "player.forward_10",
            "player.next",
            "player.next_subtitle",
            "player.restart",
            "player.skip_intro",
            "player.skip_recap",
            "player.still",
            "player.still.no",
            "player.still.yes",
            "player.subtitles",
            "player.subtitles_off",
            "problem.retry",
            "say.pause",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn vod_movie_at_startup_before_duration_arrives_is_not_misclassified_as_live() {
        let mut movie = sample_play();
        movie.title = TitleKey::new(TitleKind::Movie, 77).expect("movie");
        movie.episode = None;
        movie.windows.clear();
        let surface = watching(movie);
        let scene = surface.draw(Window::new(1440.0, 900.0));
        assert!(
            !scene.says("LIVE"),
            "VOD movie before duration_ms arrives must never show LIVE badge"
        );
    }

    /// What has played is the red the rest of the app marks progress with, and it ends where the
    /// film is.
    #[test]
    fn the_scrubber_marks_what_has_played_in_the_accent_ink() {
        let mut surface = watching(sample_play());
        surface.clock(25_000, 100_000);
        let scene = surface.draw(Window::new(1280.0, 800.0));
        let line = |ink: Ink| {
            scene
                .parts
                .iter()
                .find(|part| part.mark == Mark::Plate && part.ink == ink && part.rect.high == 4.0)
                .expect("a line")
                .rect
        };
        let (whole, played) = (line(Ink::Text), line(Ink::Accent));
        assert!((played.wide / whole.wide - 0.25).abs() < 0.001);
        assert!(scene.parts.iter().any(|part| part.ink == Ink::Accent
            && part.rect.high == 14.0
            && (part.rect.x + 7.0 - played.right()).abs() < 0.001));
    }

    #[test]
    fn live_stream_guard_suppresses_seek_skip_speed_and_shows_live_badge() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut live_play = sample_play();
        live_play.windows.retain(|w| w.kind == WindowKind::AgeCard);
        let mut surface = watching(live_play);
        surface.clock(25_000, 0);

        let scene = surface.draw(window);
        assert!(scene.says("LIVE"), "live stream must display LIVE badge");
        assert!(!scene.says(&book["player.back_10"]));
        assert!(!scene.says(&book["player.forward_10"]));
        assert!(!scene.says(&book["player.restart"]));
        assert!(!scene.says("1×"));
        assert!(scene.outside().is_empty());

        // Keyboard seek arrows are suppressed on live streams; pause and stop still work.
        assert!(surface.key("ArrowLeft").is_empty());
        assert!(surface.key("ArrowRight").is_empty());
        assert_eq!(surface.key(" "), vec![Ask::Act(Action::Pause)]);
        assert_eq!(surface.key("Escape"), vec![Ask::Act(Action::Stop)]);
    }

    #[test]
    fn watch_download_button_requests_grant_and_emits_save_download() {
        use crate::host::Reply;
        use crate::surfaces::reading::on_the_wire;
        use contract::core_msg::{HttpMethod, SessionState, SessionView};
        use contract::play::DownloadGrant;

        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut play = sample_play();
        play.download_play_id = Some("play-dl-7".to_owned());
        let mut surface = watching(play);
        surface.set_download_scope_prefix("https://srv.example");
        let mut sess_turn = Turn::default();
        sess_turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-1".to_owned()),
                scope: Some("p-1".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = surface.apply(&sess_turn);
        surface.clock(12_000, 120_000);

        let scene = surface.draw(window);
        assert!(scene.says(&book["player.download"]));
        let req_asks = surface.press(window, &book["player.download"]);
        let grant_id = req_asks
            .iter()
            .find_map(|a| match a {
                Ask::Request {
                    id,
                    method: HttpMethod::Post,
                    path,
                    ..
                } if path == "/v1/play/play-dl-7/download" => Some(id.clone()),
                _ => None,
            })
            .expect("Watch Download button must POST /v1/play/{id}/download");

        let mut grant_reply = Turn::default();
        grant_reply.replies.push(Reply {
            request: grant_id,
            status: 200,
            elapsed_ms: 10,
            body: on_the_wire::<DownloadGrant>(
                r#"{
                    "title": "tv:42",
                    "episode": {"season": 1, "episode": 2},
                    "profile_id": "p-1",
                    "url": "https://cdn.example/ep2.mp4",
                    "total_bytes": 1024,
                    "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "expires_at_ms": 9999999999999
                }"#,
            ),
        });
        let save_asks = surface.apply(&grant_reply);
        assert!(
            save_asks.iter().any(|a| matches!(
                a,
                Ask::SaveDownload { scope, grant, .. }
                    if scope == "https://srv.example/p-1" && grant.profile_id == "p-1"
            )),
            "Valid DownloadGrant reply must emit Ask::SaveDownload: {save_asks:?}"
        );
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
            elapsed_ms: 10,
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
            elapsed_ms: 10,
            body: on_the_wire::<SubtitleBody>(
                r#"{"cues":[{"start_ms":1000,"end_ms":4000,"text":"¡Hola desde el reproductor!"}],"last_end_ms":4000}"#,
            ),
        });
        let _ = surface.apply(&cue_reply);
        surface.clock(2_500, 60_000);

        // Active sidecar cue renders cleanly when the tracks panel is closed.
        let closed_scene = surface.draw(window);
        assert!(closed_scene.says("¡Hola desde el reproductor!"));

        // Open Audio & Subtitles overlay panel via the Subtitles toggle pill.
        let _ = surface.press(window, "Audio & Subtitles");
        let scene = surface.draw(window);
        // Raw codes `"ar"` and `"spa"` expand to readable native names, `"Off"` row appears,
        // default Audio column is populated, and the subtitle caption hides to prevent collision.
        assert!(scene.says("العربية"));
        assert!(scene.says("Español"));
        assert!(scene.says(&book["player.subtitles_off"]));
        assert!(scene.says(&book["language.name"]));
        assert!(!scene.says("¡Hola desde el reproductor!"));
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
        let _ = active.press(window, "Audio & Subtitles");
        let scene = active.draw(window);
        assert!(scene.says(&book["player.restart"]));
        assert!(scene.says("English CC"));
        assert!(scene.says("French Audio"));
        // Escape closes the open Audio & Subtitles overlay first without stopping playback.
        assert_eq!(active.key("Escape"), Vec::new());
        assert!(!active.draw(window).says("French Audio"));
        // Reopen and pick a subtitle track: picking dismisses the overlay so Escape stops play.
        let _ = active.press(window, "Audio & Subtitles");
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
