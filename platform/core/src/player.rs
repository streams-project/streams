//! Owns the play session: walks attempts, keeps the position across any source change, closes
//! before it opens, drops late events by generation and saves on a heartbeat. Drivers stay small
//! and only carry out what comes from here.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use contract::command::{Command, FeedbackEvent, PositionIntent, SettingKey};
use contract::core_msg::{PlayState, PlayView};
use contract::driver::{DriverCommand, DriverEvent, ErrorClass, Track};
use contract::play::{
    AgeCard, Attempt, AttemptKind, MarksRequest, MoreAttempts, PlayAnswer, PlayEvent,
    PlayEventName, PlayEvents, SubtitleList, TimeWindow, WindowKind,
};
use contract::{EpisodeRef, TitleKey};

use crate::Now;

/// While playing, the position is sent this often.
pub const HEARTBEAT_MS: u64 = 30_000;

/// A position at or under this is not worth sending.
const WORTH_SAVING_MS: u64 = 5_000;

/// No picture rule: time in, then how long by the clock and by the video.
const NO_PICTURE_AFTER_MS: u64 = 2_000;
const NO_PICTURE_WALL_MS: u64 = 3_000;
const NO_PICTURE_MEDIA_MS: u64 = 2_500;

/// How long the age card stays up.
const AGE_CARD_MS: u64 = 5_000;
/// Episodes that may start by themselves before the core asks whether anyone is watching.
const STILL_AFTER: u32 = 3;

/// A skip button hides this long before the end it moves to.
const SKIP_HIDES_EARLY_MS: u64 = 1_000;

/// The credits offer hides this long before the end of the video.
const CREDITS_HIDES_EARLY_MS: u64 = 2_000;

/// The host of an address: the text after `://` up to the first `/`, lower cased.
#[must_use]
pub fn host_of(url: &str) -> String {
    url.split_once("://")
        .and_then(|(_, rest)| rest.split('/').next())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// The main part of a language tag, so pt-BR meets pt.
fn main_language(tag: &str) -> &str {
    tag.split(['-', '_']).next().unwrap_or(tag)
}

/// The track of a language: the exact tag first, then the same language in any region.
fn track_for<'a>(tracks: &'a [Track], wanted: &str) -> Option<&'a Track> {
    let tagged = |same: &dyn Fn(&str) -> bool| {
        tracks
            .iter()
            .find(|track| track.lang.as_deref().is_some_and(same))
    };
    tagged(&|tag| tag.eq_ignore_ascii_case(wanted))
        .or_else(|| tagged(&|tag| main_language(tag).eq_ignore_ascii_case(main_language(wanted))))
}

fn language_of_track(tracks: &[Track], id: &str) -> Option<String> {
    tracks
        .iter()
        .find(|track| track.id == id)
        .and_then(|track| track.lang.clone())
}

fn find_subtitle_language<'a>(
    list: &'a SubtitleList,
    wanted: &str,
) -> Option<&'a contract::play::SubtitleLanguage> {
    list.languages
        .iter()
        .find(|lang| lang.lang.eq_ignore_ascii_case(wanted))
        .or_else(|| {
            list.languages
                .iter()
                .find(|lang| main_language(&lang.lang).eq_ignore_ascii_case(main_language(wanted)))
        })
}

fn find_subtitle_file(list: &SubtitleList, file_id: &str) -> Option<(String, usize)> {
    for lang in &list.languages {
        if let Some(idx) = lang.files.iter().position(|file| file.id == file_id) {
            return Some((lang.lang.clone(), idx));
        }
    }
    None
}

/// Choose the cleanest sidecar subtitle file for server-side intro/recap/credits cue detection:
/// prefer non-hearing-impaired English, then any non-hearing-impaired file, else the first file.
fn pick_marks_file(list: &SubtitleList) -> Option<String> {
    let pick_clean = |lang: &contract::play::SubtitleLanguage| {
        lang.files
            .iter()
            .find(|file| !file.hearing_impaired)
            .or_else(|| lang.files.first())
            .map(|file| file.id.clone())
    };
    if let Some(en) = find_subtitle_language(list, "en")
        && let Some(id) = pick_clean(en)
    {
        return Some(id);
    }
    list.languages
        .iter()
        .find_map(|lang| {
            lang.files
                .iter()
                .find(|file| !file.hearing_impaired)
                .map(|file| file.id.clone())
        })
        .or_else(|| {
            list.languages
                .iter()
                .find_map(|lang| lang.files.first().map(|file| file.id.clone()))
        })
}

/// Sets a new source to the languages this profile keeps. With no subtitle language kept,
/// subtitles stay off whatever the source marks as its default.
fn first_tracks(play: &Play, audio: &[Track], text: &[Track], tick: &mut Tick) {
    let sound = play
        .audio_default
        .as_deref()
        .and_then(|wanted| track_for(audio, wanted));
    if let Some(track) = sound.filter(|track| !track.selected) {
        tick.driver.push(DriverCommand::SelectAudio {
            track: track.id.clone(),
        });
    }
    let words = play
        .subtitle_default
        .as_deref()
        .and_then(|wanted| track_for(text, wanted));
    let showing = text.iter().find(|track| track.selected);
    if words.map(|track| &track.id) != showing.map(|track| &track.id) {
        tick.driver.push(DriverCommand::SelectText {
            track: words.map(|track| track.id.clone()),
        });
    }
}

/// The attempt to try after `failed`: the next on another host, skipping other streams of the
/// same group when a stream failed. Embeds of that group stay eligible. No wrap around.
#[must_use]
pub fn next_attempt(attempts: &[Attempt], failed: usize) -> Option<usize> {
    next_attempt_when(attempts, failed, None)
}

fn usable(attempt: &Attempt, wall_ms: u64) -> bool {
    attempt.expires_at_ms.is_none_or(|end| wall_ms < end)
}

fn next_attempt_when(attempts: &[Attempt], failed: usize, wall_ms: Option<u64>) -> Option<usize> {
    let bad = attempts.get(failed)?;
    let bad_host = host_of(&bad.url);
    let bad_stream = bad.kind != AttemptKind::Embed;
    (failed + 1..attempts.len()).find(|&index| {
        let next = &attempts[index];
        let same_group_stream =
            bad_stream && next.kind != AttemptKind::Embed && next.group == bad.group;
        wall_ms.is_none_or(|now| usable(next, now))
            && host_of(&next.url) != bad_host
            && !same_group_stream
    })
}

/// What one attempt of a play did, as this device saw it. Nothing in here is about the viewer:
/// the attempt index points at an address and a host, and the three numbers are how long the
/// picture took, how often it stopped, and what broke.
///
/// A rebuffer keeps a count and not a length. The Android driver reports position at 1 Hz and
/// only while playing, so a measured rebuffer is quantised to a second and biased upward; a count
/// is not. There is nowhere here to put a duration, which is the point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Moment {
    /// Index into `Play::attempts`.
    attempt: usize,
    /// Where the video was asked to start.
    start_at_ms: u64,
    /// Where the video was when this attempt was left.
    at_ms: u64,
    /// From the open of this attempt to its first frame.
    first_frame_ms: Option<u64>,
    rebuffers: u32,
    /// Where the video was at the last rebuffer of this attempt.
    rebuffer_at_ms: u64,
    failure: Option<ErrorClass>,
}

/// The most attempts one play reports on. A play that walks further reports its first ones, so
/// what this holds is bounded by a constant and not by how long a device is left running.
const MOMENTS_MAX: usize = 16;

/// The most rebuffers one attempt reports. Past this the count is a floor, and the server holds
/// the same limit, so a long night of a bad connection costs the same as a short one.
const REBUFFERS_MAX: u32 = 64;

/// The most events one report carries, so the request has a size a reader can predict. The end
/// is always the last of them, because the server reads an end with no first frame beside it as
/// an exit before the picture ever came.
const EVENTS_MAX: usize = 96;

/// Playback speed bounds (percent of normal speed).
const RATE_MIN_PERCENT: u32 = 25;
const RATE_DEFAULT_PERCENT: u32 = 100;
const RATE_MAX_PERCENT: u32 = 400;

/// What a player call asks the rest of the core to do.
#[derive(Default)]
pub(crate) struct Tick {
    pub driver: Vec<DriverCommand>,
    pub commands: Vec<Command>,
    /// Ask for late attempts of this play id.
    pub more: Option<String>,
    /// Ask for skip marks of this play id.
    pub marks: Option<(String, MarksRequest)>,
    /// Ask for sidecar subtitle files of this title/episode.
    pub subtitles: Option<(TitleKey, Option<EpisodeRef>)>,
    /// Report what happened during this play id. Sent once, when the session closes.
    pub events: Option<(String, PlayEvents)>,
    /// The next episode starts by itself.
    pub next: Option<(TitleKey, EpisodeRef)>,
    pub view: bool,
    pub failed: bool,
}

struct Play {
    serial: u32,
    title: TitleKey,
    episode: Option<EpisodeRef>,
    play_id: Option<String>,
    attempts: Vec<Attempt>,
    active: Option<usize>,
    more: bool,
    age_card: Option<AgeCard>,
    next_episode: Option<EpisodeRef>,
    still_asking: bool,
    /// The languages this profile keeps, and the tracks the driver last reported.
    audio_default: Option<String>,
    subtitle_default: Option<String>,
    audio: Vec<Track>,
    text: Vec<Track>,
    /// False until the tracks of this attempt have been set to what the profile keeps.
    tracks_set: bool,
    autoplay_next: bool,
    state: PlayState,
    /// Kept across every source change.
    position_ms: u64,
    duration_ms: u64,
    paused: bool,
    /// True once this generation showed a frame.
    frame_seen: bool,
    /// True once any generation of this play showed a frame.
    started: bool,
    marks_asked: bool,
    /// True once marks were requested with a discovered sidecar subtitle file.
    marks_with_file: bool,
    deadline_mono: Option<u64>,
    heartbeat_mono: Option<u64>,
    no_picture_since: Option<(u64, u64)>,
    windows: Vec<TimeWindow>,
    /// Playback speed percentage (25..=400; default 100 = 1.0x).
    rate_percent: u32,
    /// Sidecar subtitles discovered via `/v1/subtitles`.
    subtitles: Option<SubtitleList>,
    /// Active sidecar subtitle language and file index, if selected.
    active_subtitle_lang: Option<String>,
    active_subtitle_index: usize,
    active_subtitle_file: Option<String>,
    /// What each attempt did, oldest first. Emptied into one report when the session closes.
    moments: Vec<Moment>,
    /// The clock at the open of the attempt in use, for the first-frame delay.
    opened_mono: Option<u64>,
    /// True once the report for this play has gone, so leaving twice reports once.
    reported: bool,
    watch_session_id: String,
    intent: PositionIntent,
}

/// One play session at a time.
pub struct Player {
    play: Option<Play>,
    /// Episodes that started by themselves since the viewer last did anything.
    run: u32,
    /// Never goes back, so a late event from any earlier open is dropped.
    generation: u32,
    serial: u32,
    session_seq: u32,
    /// True while a driver holds an open source, so close comes before open.
    open: bool,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            play: None,
            generation: 0,
            serial: 0,
            session_seq: 0,
            open: false,
            run: 0,
        }
    }

    fn next_session_id(&mut self, prefix: Option<&str>) -> String {
        self.session_seq += 1;
        format_session_id(prefix, self.session_seq)
    }

    /// The serial of the session in use.
    #[must_use]
    pub const fn serial(&self) -> u32 {
        self.serial
    }

    /// True while this request still belongs to the session in use.
    #[must_use]
    pub fn in_use(&self, serial: u32) -> bool {
        self.play
            .as_ref()
            .is_some_and(|play| play.serial == serial && play.state != PlayState::Ended)
    }

    /// True while a frame is on screen and the viewer has not paused.
    #[must_use]
    pub fn watching(&self) -> bool {
        self.play
            .as_ref()
            .is_some_and(|play| play.state == PlayState::Playing)
    }

    #[must_use]
    pub fn view(&self) -> Option<PlayView> {
        let play = self.play.as_ref()?;
        Some(PlayView {
            state: play.state,
            title: play.title,
            episode: play.episode.clone(),
            attempt: play
                .active
                .and_then(|index| play.attempts.get(index))
                .map(|attempt| attempt.id.clone()),
            windows: play.windows.clone(),
            next_episode: play.next_episode.clone(),
            still_asking: play.still_asking,
            #[cfg(not(target_arch = "wasm32"))]
            download_play_id: play
                .active
                .and_then(|index| play.attempts.get(index))
                .filter(|attempt| {
                    attempt.kind.is_direct_file()
                        && attempt.headers.is_empty()
                        && attempt.key.is_none()
                })
                .and(play.play_id.as_ref())
                .cloned(),
            rate_percent: (play.rate_percent != RATE_DEFAULT_PERCENT).then_some(play.rate_percent),
            subtitles: play.subtitles.clone(),
            active_subtitle_file: play.active_subtitle_file.clone(),
        })
    }

    /// The viewer did something, so the run of episodes that started by themselves is over.
    pub(crate) fn viewer_here(&mut self) {
        self.run = 0;
    }

    /// Start a new session. A new resolve means the same address attaches again.
    pub(crate) fn start(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        tick: &mut Tick,
    ) -> u32 {
        self.leave(tick);
        self.serial += 1;
        let watch_session_id = self.next_session_id(None);
        self.play = Some(Play {
            serial: self.serial,
            title,
            episode,
            play_id: None,
            attempts: Vec::new(),
            active: None,
            more: false,
            age_card: None,
            next_episode: None,
            still_asking: false,
            audio_default: None,
            subtitle_default: None,
            audio: Vec::new(),
            text: Vec::new(),
            tracks_set: false,
            autoplay_next: false,
            state: PlayState::Resolving,
            position_ms: 0,
            duration_ms: 0,
            paused: false,
            frame_seen: false,
            started: false,
            marks_asked: false,
            marks_with_file: false,
            deadline_mono: None,
            heartbeat_mono: None,
            no_picture_since: None,
            windows: Vec::new(),
            rate_percent: RATE_DEFAULT_PERCENT,
            subtitles: None,
            active_subtitle_lang: None,
            active_subtitle_index: 0,
            active_subtitle_file: None,
            moments: Vec::new(),
            opened_mono: None,
            reported: false,
            watch_session_id,
            intent: PositionIntent::Progress,
        });
        tick.view = true;
        self.serial
    }

    /// Save, close and forget the session in use.
    fn leave(&mut self, tick: &mut Tick) {
        if let Some(play) = self
            .play
            .as_ref()
            .filter(|play| play.state != PlayState::Ended)
        {
            save(play, tick);
        }
        if let Some(play) = self.play.as_mut() {
            tick.events = play.report();
        }
        self.close(tick);
        self.play = None;
    }

    fn close(&mut self, tick: &mut Tick) {
        if self.open {
            tick.driver.push(DriverCommand::Close);
            self.open = false;
        }
    }

    fn current(&mut self, serial: u32) -> Option<&mut Play> {
        self.play
            .as_mut()
            .filter(|play| play.serial == serial && play.state != PlayState::Ended)
    }

    /// The server's answer to a play request.
    pub(crate) fn answer(
        &mut self,
        serial: u32,
        answer: PlayAnswer,
        now: Now,
        deadline_ms: u32,
        tick: &mut Tick,
    ) {
        let session_seq = self.session_seq;
        let Some(play) = self.current(serial) else {
            return;
        };
        if !play.started && !answer.play_id.is_empty() {
            play.watch_session_id = format_session_id(Some(&answer.play_id), session_seq);
        }
        play.play_id = Some(answer.play_id);
        play.attempts = answer.attempts;
        play.position_ms = answer.start_at_ms;
        play.more = answer.more;
        play.age_card = answer.age_card;
        play.next_episode = answer.next_episode;
        play.autoplay_next = answer.autoplay_next;
        play.audio_default = answer.audio_default;
        play.subtitle_default = answer.subtitle_default;
        // First of all that names an episode: a series may be asked for without one, and an older
        // server names none.
        if answer.episode.is_some() {
            play.episode = answer.episode;
        }
        tick.subtitles = Some((play.title, play.episode.clone()));
        self.start_or_switch(PlayState::Starting, now, deadline_ms, tick);
    }

    /// Late attempts. Walking goes on from the attempt that failed.
    pub(crate) fn more(
        &mut self,
        serial: u32,
        answer: MoreAttempts,
        now: Now,
        deadline_ms: u32,
        tick: &mut Tick,
    ) {
        let Some(play) = self.current(serial) else {
            return;
        };
        play.attempts.extend(answer.attempts);
        play.more = answer.more;
        self.start_or_switch(PlayState::Switching, now, deadline_ms, tick);
    }

    /// The play request or a request for more failed.
    pub(crate) fn request_failed(&mut self, serial: u32, tick: &mut Tick) {
        if let Some(play) = self.current(serial) {
            play.more = false;
            self.give_up(tick);
        }
    }

    /// The server's skip marks arrived. Nothing ticks across the boundary: the host compares
    /// player time to these windows. Replaces any earlier skip windows while preserving AgeCard.
    pub(crate) fn marks(&mut self, serial: u32, windows: Vec<TimeWindow>, tick: &mut Tick) {
        if let Some(play) = self.current(serial) {
            let (duration_ms, last_episode) = (play.duration_ms, play.next_episode.is_none());
            play.windows
                .retain(|window| window.kind == WindowKind::AgeCard);
            play.windows.extend(
                windows
                    .into_iter()
                    .filter_map(|window| shown(window, duration_ms, last_episode)),
            );
            tick.view = true;
        }
    }

    /// Sidecar subtitles arrived from `/v1/subtitles`. Updates the view, auto-selects a matching
    /// default language if no embedded text track was selected, and triggers/refines skip marks
    /// with a discovered subtitle file so server-side cue detection fires.
    pub(crate) fn subtitles_loaded(&mut self, serial: u32, list: SubtitleList, tick: &mut Tick) {
        let Some(play) = self.current(serial) else {
            return;
        };
        if let Some(wanted) = play.subtitle_default.clone()
            && play.active_subtitle_file.is_none()
            && !play.text.iter().any(|track| track.selected)
            && let Some(lang) = find_subtitle_language(&list, &wanted)
            && let Some(first) = lang.files.first()
        {
            play.active_subtitle_lang = Some(lang.lang.clone());
            play.active_subtitle_index = 0;
            play.active_subtitle_file = Some(first.id.clone());
        }
        play.subtitles = Some(list);
        tick.view = true;
        if play.duration_ms > 0 {
            play.ask_marks(tick);
        }
    }

    /// Advance to the next sidecar subtitle file in the active language (or the first language
    /// if none is active yet).
    pub(crate) fn next_subtitle_file(&mut self, tick: &mut Tick) {
        let Some(play) = self
            .play
            .as_mut()
            .filter(|play| play.state != PlayState::Ended)
        else {
            return;
        };
        let Some(list) = play.subtitles.as_ref() else {
            return;
        };
        let chosen = play
            .active_subtitle_lang
            .as_deref()
            .and_then(|lang| find_subtitle_language(list, lang))
            .or_else(|| list.languages.iter().find(|lang| !lang.files.is_empty()));
        let Some(lang) = chosen else {
            return;
        };
        if lang.files.is_empty() {
            return;
        }
        let next_idx = if play.active_subtitle_file.is_some()
            && play.active_subtitle_lang.as_deref() == Some(lang.lang.as_str())
        {
            (play.active_subtitle_index + 1) % lang.files.len()
        } else {
            0
        };
        play.active_subtitle_lang = Some(lang.lang.clone());
        play.active_subtitle_index = next_idx;
        play.active_subtitle_file = Some(lang.files[next_idx].id.clone());
        tick.view = true;
    }

    /// Set playback speed as a percentage of normal speed (clamped 25..=400).
    pub(crate) fn set_rate(&mut self, percent: u32, tick: &mut Tick) {
        let open = self.open;
        let Some(play) = self
            .play
            .as_mut()
            .filter(|play| play.state != PlayState::Ended)
        else {
            return;
        };
        let clamped = percent.clamp(RATE_MIN_PERCENT, RATE_MAX_PERCENT);
        play.rate_percent = clamped;
        if open {
            tick.driver.push(DriverCommand::Rate { percent: clamped });
        }
        tick.view = true;
    }

    /// Close first, then open with a new generation, at the kept position.
    fn open_attempt(
        &mut self,
        index: usize,
        state: PlayState,
        mono_ms: u64,
        deadline_ms: u32,
        tick: &mut Tick,
    ) {
        self.close(tick);
        self.generation += 1;
        let generation = self.generation;
        let Some(play) = self.play.as_mut() else {
            return;
        };
        let Some(attempt) = play.attempts.get(index) else {
            return;
        };
        tick.driver.push(DriverCommand::Open {
            url: attempt.url.clone(),
            headers: attempt.headers.clone(),
            start_at_ms: play.position_ms,
            generation,
            max_height: None,
            max_bitrate: None,
            key: attempt.key.clone(),
        });
        let paused = play.paused;
        if play.moments.len() < MOMENTS_MAX {
            play.moments.push(Moment {
                attempt: index,
                start_at_ms: play.position_ms,
                at_ms: play.position_ms,
                ..Moment::default()
            });
        }
        play.opened_mono = Some(mono_ms);
        play.active = Some(index);
        play.state = state;
        play.frame_seen = false;
        play.tracks_set = false;
        play.heartbeat_mono = None;
        play.no_picture_since = None;
        play.deadline_mono = (!paused).then_some(mono_ms + u64::from(deadline_ms));
        self.open = true;
        if paused {
            tick.driver.push(DriverCommand::Pause);
        }
        if play.rate_percent != RATE_DEFAULT_PERCENT {
            tick.driver.push(DriverCommand::Rate {
                percent: play.rate_percent,
            });
        }
        tick.view = true;
    }

    /// Open a candidate or continue the search with the server.
    fn start_or_switch(&mut self, state: PlayState, now: Now, deadline_ms: u32, tick: &mut Tick) {
        let Some(play) = self.play.as_ref() else {
            return;
        };
        let active = play.active.filter(|_| state == PlayState::Switching);
        let next = match active {
            Some(active) => next_attempt_when(&play.attempts, active, Some(now.wall_ms)),
            None => play
                .attempts
                .iter()
                .position(|attempt| usable(attempt, now.wall_ms)),
        };
        match next {
            Some(index) => self.open_attempt(index, state, now.mono_ms, deadline_ms, tick),
            None => self.out_of_attempts(tick),
        }
    }

    fn out_of_attempts(&mut self, tick: &mut Tick) {
        let Some(play) = self.play.as_mut() else {
            return;
        };
        if play.more {
            play.more = false;
            play.state = PlayState::Switching;
            play.deadline_mono = None;
            tick.more.clone_from(&play.play_id);
            tick.view = true;
            self.close(tick);
        } else {
            self.give_up(tick);
        }
    }

    fn give_up(&mut self, tick: &mut Tick) {
        self.close(tick);
        if let Some(play) = self.play.as_mut() {
            play.state = PlayState::Failed;
            play.deadline_mono = None;
            play.heartbeat_mono = None;
            tick.view = true;
            tick.failed = true;
        }
    }

    /// A driver event. One from any generation but the newest is dropped.
    pub(crate) fn driver(
        &mut self,
        generation: u32,
        event: DriverEvent,
        now: Now,
        deadline_ms: u32,
        tick: &mut Tick,
    ) {
        if generation != self.generation || !self.open {
            return;
        }
        let Some(play) = self.play.as_mut() else {
            return;
        };
        match event {
            DriverEvent::FirstFrame => play.first_frame(now.mono_ms, tick),
            DriverEvent::Position {
                time_ms,
                duration_ms,
                video_width,
                has_picture,
            } => {
                let lost = match (video_width, has_picture) {
                    (Some(width), _) => Some(width == 0),
                    (None, Some(picture)) => Some(!picture),
                    (None, None) => None,
                };
                play.position(time_ms, duration_ms, now.mono_ms, tick);
                if play.no_picture_run_out(time_ms, lost == Some(true), now.mono_ms) {
                    let next = play.active.and_then(|active| {
                        next_attempt_when(&play.attempts, active, Some(now.wall_ms))
                    });
                    // With nowhere to go, the sound keeps playing.
                    if let Some(index) = next {
                        self.open_attempt(
                            index,
                            PlayState::Switching,
                            now.mono_ms,
                            deadline_ms,
                            tick,
                        );
                    }
                }
            }
            DriverEvent::Stalled => {
                // Paused time does not move, so a stall reported then could only run out.
                if play.frame_seen && !play.paused {
                    let at = play.position_ms;
                    if let Some(moment) = play.moments.last_mut() {
                        moment.rebuffers = moment.rebuffers.saturating_add(1).min(REBUFFERS_MAX);
                        moment.rebuffer_at_ms = at;
                    }
                    play.state = PlayState::Stalled;
                    play.heartbeat_mono = None;
                    play.deadline_mono = Some(now.mono_ms + u64::from(deadline_ms));
                    tick.view = true;
                }
            }
            DriverEvent::Ended => {
                play.position_ms = play.position_ms.max(play.duration_ms);
                play.state = PlayState::Ended;
                play.deadline_mono = None;
                play.heartbeat_mono = None;
                save(play, tick);
                tick.view = true;
                if play.autoplay_next && play.next_episode.is_some() {
                    if self.run + 1 < STILL_AFTER {
                        self.run += 1;
                        tick.next = play.next_episode.clone().map(|next| (play.title, next));
                    } else {
                        play.still_asking = true;
                    }
                }
                self.close(tick);
            }
            DriverEvent::Tracks { audio, text } => {
                if !play.tracks_set && !(audio.is_empty() && text.is_empty()) {
                    play.tracks_set = true;
                    first_tracks(play, &audio, &text, tick);
                }
                play.audio = audio;
                play.text = text;
            }
            DriverEvent::Error { class } => {
                let at = play.position_ms;
                if let Some(moment) = play.moments.last_mut() {
                    moment.failure = Some(class);
                    moment.at_ms = at;
                }
                self.start_or_switch(PlayState::Switching, now, deadline_ms, tick);
            }
            _ => {}
        }
    }

    /// Deadlines and the heartbeat.
    pub(crate) fn tick(&mut self, now: Now, deadline_ms: u32, tick: &mut Tick) {
        let Some(play) = self.play.as_mut() else {
            return;
        };
        if play.heartbeat_mono.is_some_and(|at| now.mono_ms >= at) {
            play.heartbeat_mono = Some(now.mono_ms + HEARTBEAT_MS);
            save(play, tick);
        }
        if play.deadline_mono.is_some_and(|at| now.mono_ms >= at) {
            play.deadline_mono = None;
            self.start_or_switch(PlayState::Switching, now, deadline_ms, tick);
        }
    }

    #[must_use]
    pub fn next_wake(&self) -> Option<u64> {
        let play = self.play.as_ref()?;
        match (play.deadline_mono, play.heartbeat_mono) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    pub(crate) fn pause(&mut self, tick: &mut Tick) {
        let open = self.open;
        let Some(play) = self.play.as_mut() else {
            return;
        };
        if play.paused || play.state == PlayState::Ended {
            return;
        }
        play.paused = true;
        play.deadline_mono = None;
        if open {
            tick.driver.push(DriverCommand::Pause);
        }
        if matches!(play.state, PlayState::Playing | PlayState::Stalled) {
            play.state = PlayState::Paused;
            play.heartbeat_mono = None;
            tick.view = true;
        }
        save(play, tick);
    }

    pub(crate) fn unpause(&mut self, mono_ms: u64, deadline_ms: u32, tick: &mut Tick) {
        let open = self.open;
        let Some(play) = self.play.as_mut() else {
            return;
        };
        if !play.paused {
            return;
        }
        play.paused = false;
        if open {
            tick.driver.push(DriverCommand::Play);
        }
        if play.state == PlayState::Paused {
            play.state = PlayState::Playing;
            play.heartbeat_mono = Some(mono_ms + HEARTBEAT_MS);
            tick.view = true;
        } else if open && matches!(play.state, PlayState::Starting | PlayState::Switching) {
            play.deadline_mono = Some(mono_ms + u64::from(deadline_ms));
            play.opened_mono = Some(mono_ms);
        }
    }

    /// Seek, held to the video's length. A seek starts the picture check again. A seek stalls by
    /// nature, so while the viewer keeps seeking the wait starts again from the latest one, and
    /// a dead source still runs out once they stop.
    pub(crate) fn seek(&mut self, to_ms: u64, mono_ms: u64, deadline_ms: u32, tick: &mut Tick) {
        let open = self.open;
        let is_restart = to_ms == 0
            && self
                .play
                .as_ref()
                .is_some_and(|play| play.state != PlayState::Ended && play.started);
        if is_restart {
            let prefix = self.play.as_ref().and_then(|play| play.play_id.clone());
            let ws = self.next_session_id(prefix.as_deref());
            if let Some(play) = self.play.as_mut() {
                play.watch_session_id = ws;
                play.intent = PositionIntent::Restart;
            }
        }
        let Some(play) = self
            .play
            .as_mut()
            .filter(|play| play.state != PlayState::Ended)
        else {
            return;
        };
        let to_ms = if play.duration_ms > 0 {
            to_ms.min(play.duration_ms)
        } else {
            to_ms
        };
        play.position_ms = to_ms;
        play.no_picture_since = None;
        if play.state == PlayState::Stalled {
            play.deadline_mono = Some(mono_ms + u64::from(deadline_ms));
        }
        if open {
            tick.driver.push(DriverCommand::Seek { to_ms });
        }
        let prev_intent = play.intent;
        if !is_restart && prev_intent != PositionIntent::Restart {
            play.intent = PositionIntent::Seek;
        }
        save(play, tick);
        play.intent = prev_intent;
    }

    /// The viewer's choice is kept for the profile, so the next episode starts the same way.
    pub(crate) fn select_audio(&self, track: String, tick: &mut Tick) {
        if !self.open {
            return;
        }
        let tracks = self.play.as_ref().map_or(&[][..], |play| &play.audio);
        if let Some(language) = language_of_track(tracks, &track) {
            tick.commands.push(Command::Setting {
                key: SettingKey::AudioLanguage,
                value: language,
            });
        }
        tick.driver.push(DriverCommand::SelectAudio { track });
    }

    /// Subtitles turned off are kept as no language. Matches either a sidecar file id from
    /// `PlayView.subtitles` or an embedded driver track id so both never draw at once.
    pub(crate) fn select_text(&mut self, track: Option<String>, tick: &mut Tick) {
        if !self.open {
            return;
        }
        let Some(play) = self
            .play
            .as_mut()
            .filter(|play| play.state != PlayState::Ended)
        else {
            return;
        };
        match track {
            Some(id) => {
                if let Some((lang, idx)) = play
                    .subtitles
                    .as_ref()
                    .and_then(|list| find_subtitle_file(list, &id))
                {
                    play.active_subtitle_lang = Some(lang.clone());
                    play.active_subtitle_index = idx;
                    play.active_subtitle_file = Some(id);
                    tick.commands.push(Command::Setting {
                        key: SettingKey::SubtitleLanguage,
                        value: lang,
                    });
                    tick.driver.push(DriverCommand::SelectText { track: None });
                    tick.view = true;
                    return;
                }
                if play.active_subtitle_file.take().is_some() {
                    play.active_subtitle_lang = None;
                    play.active_subtitle_index = 0;
                    tick.view = true;
                }
                if let Some(language) = language_of_track(&play.text, &id) {
                    tick.commands.push(Command::Setting {
                        key: SettingKey::SubtitleLanguage,
                        value: language,
                    });
                }
                tick.driver
                    .push(DriverCommand::SelectText { track: Some(id) });
            }
            None => {
                if play.active_subtitle_file.take().is_some() {
                    play.active_subtitle_lang = None;
                    play.active_subtitle_index = 0;
                    tick.view = true;
                }
                tick.commands.push(Command::Setting {
                    key: SettingKey::SubtitleLanguage,
                    value: String::new(),
                });
                tick.driver.push(DriverCommand::SelectText { track: None });
            }
        }
    }

    /// Exit: save, close and show the end. The session stays for its last view.
    pub(crate) fn stop(&mut self, tick: &mut Tick) {
        if let Some(play) = self
            .play
            .as_ref()
            .filter(|play| play.state != PlayState::Ended)
        {
            save(play, tick);
        }
        self.close(tick);
        if let Some(play) = self.play.as_mut() {
            play.state = PlayState::Ended;
            play.deadline_mono = None;
            play.heartbeat_mono = None;
            tick.events = play.report();
            tick.view = true;
        }
    }

    /// Going to the background or suspending saves where the viewer is. A session that ended
    /// has saved already, and sending that old position again could undo a newer one.
    pub(crate) fn save_now(&self, tick: &mut Tick) {
        if let Some(play) = self
            .play
            .as_ref()
            .filter(|play| play.state != PlayState::Ended)
        {
            save(play, tick);
        }
    }

    /// The session ended. Nothing is saved, because no token is left to send it with.
    pub(crate) fn drop_session(&mut self, tick: &mut Tick) {
        self.close(tick);
        if let Some(play) = self.play.as_mut() {
            play.state = PlayState::Ended;
            play.deadline_mono = None;
            play.heartbeat_mono = None;
            tick.view = true;
        }
    }
}

/// One reported moment, named with the host and attempt it is about and nothing else.
fn about(name: PlayEventName, at_ms: u64, attempt: &Attempt) -> PlayEvent {
    PlayEvent {
        name,
        at_ms,
        attempt: Some(attempt.id.clone()),
        first_frame_ms: None,
        failure: None,
        host: Some(host_of(&attempt.url)),
        rung: None,
    }
}

fn save(play: &Play, tick: &mut Tick) {
    if play.started
        && (play.position_ms > WORTH_SAVING_MS || play.intent == PositionIntent::Restart)
    {
        tick.commands.push(Command::Position {
            title: play.title,
            episode: play.episode.clone(),
            position_s: seconds(play.position_ms),
            duration_s: seconds(play.duration_ms),
            watch_session_id: Some(play.watch_session_id.clone()),
            intent: Some(play.intent),
            base_version: None,
        });
    }
}

/// The span a screen compares to player time. `None` when nothing is left to show. The
/// credits offer leads to the next episode, so the last episode has none.
fn shown(mut window: TimeWindow, duration_ms: u64, last_episode: bool) -> Option<TimeWindow> {
    match window.kind {
        WindowKind::Recap | WindowKind::Intro => {
            window.seek_to_ms = window.seek_to_ms.or(Some(window.end_ms));
            window.end_ms = window.end_ms.saturating_sub(SKIP_HIDES_EARLY_MS);
        }
        WindowKind::Credits if last_episode => return None,
        WindowKind::Credits => {
            window.end_ms = window
                .end_ms
                .min(duration_ms.saturating_sub(CREDITS_HIDES_EARLY_MS));
        }
        _ => {}
    }
    (window.start_ms < window.end_ms).then_some(window)
}

fn format_session_id(prefix: Option<&str>, seq: u32) -> String {
    let base = match prefix {
        Some(raw) if !raw.is_empty() => {
            let mut keep = raw.len().min(48);
            while !raw.is_char_boundary(keep) {
                keep -= 1;
            }
            &raw[..keep]
        }
        _ => "ws",
    };
    alloc::format!("{base}-{seq}")
}

fn seconds(ms: u64) -> u32 {
    u32::try_from(ms / 1_000).unwrap_or(u32::MAX)
}

impl Play {
    /// What this play will report, once, as the session closes. `None` when there is nothing to
    /// say or no play id to say it against.
    ///
    /// Every event names a host and an attempt and nothing else. There is no viewer in it, no
    /// title and no episode: the server folds it into counts under (client class, host, day,
    /// error class), and a title would make the row a record of what someone watched.
    ///
    /// An exit before the picture ever came needs no word of its own. The report carries an end
    /// and no first frame, and that absence is the fact.
    fn report(&mut self) -> Option<(String, PlayEvents)> {
        if self.reported {
            return None;
        }
        let play_id = self.play_id.clone()?;
        let mut events: Vec<PlayEvent> = Vec::new();
        for moment in &self.moments {
            let Some(attempt) = self.attempts.get(moment.attempt) else {
                continue;
            };
            let about = |name: PlayEventName, at_ms: u64| about(name, at_ms, attempt);
            if let Some(delay) = moment.first_frame_ms {
                let mut event = about(PlayEventName::FirstFrame, moment.start_at_ms);
                event.first_frame_ms = Some(delay);
                events.push(event);
            }
            for _ in 0..moment.rebuffers {
                events.push(about(PlayEventName::Rebuffer, moment.rebuffer_at_ms));
            }
            if let Some(failure) = moment.failure {
                let mut event = about(PlayEventName::Failure, moment.at_ms);
                event.failure = Some(failure);
                events.push(event);
            }
        }
        // The end goes last whatever else was dropped, because the server reads an end with no
        // first frame beside it as an exit before the picture ever came.
        let end = self
            .moments
            .last()
            .and_then(|moment| Some((moment, self.attempts.get(moment.attempt)?)));
        if let Some((moment, attempt)) = end {
            events.truncate(EVENTS_MAX - 1);
            events.push(about(PlayEventName::Ended, moment.at_ms, attempt));
        }
        if events.is_empty() {
            return None;
        }
        self.reported = true;
        Some((play_id, PlayEvents { events }))
    }

    fn first_frame(&mut self, mono_ms: u64, tick: &mut Tick) {
        let first_of_play = !self.started;
        let since_open = self
            .opened_mono
            .map(|opened| mono_ms.saturating_sub(opened));
        if let (Some(delay), Some(moment)) = (since_open, self.moments.last_mut()) {
            moment.first_frame_ms.get_or_insert(delay);
        }
        self.frame_seen = true;
        self.started = true;
        self.deadline_mono = None;
        if self.paused {
            self.state = PlayState::Paused;
        } else {
            self.state = PlayState::Playing;
            self.heartbeat_mono = Some(mono_ms + HEARTBEAT_MS);
        }
        tick.view = true;
        if first_of_play {
            tick.commands.push(Command::Feedback {
                title: self.title,
                event: FeedbackEvent::Start,
            });
            if let Some(card) = self.age_card.take() {
                self.windows.push(TimeWindow {
                    kind: WindowKind::AgeCard,
                    start_ms: self.position_ms,
                    end_ms: self.position_ms + AGE_CARD_MS,
                    seek_to_ms: None,
                    text: Some(card.label),
                });
            }
        }
    }

    fn position(&mut self, time_ms: u64, duration_ms: Option<u64>, mono_ms: u64, tick: &mut Tick) {
        // Before a frame shows, a driver may still report 0, and that must not replace the
        // kept position.
        if !self.frame_seen {
            return;
        }
        if self.state == PlayState::Stalled && time_ms > self.position_ms {
            self.state = PlayState::Playing;
            self.deadline_mono = None;
            self.heartbeat_mono = Some(mono_ms + HEARTBEAT_MS);
            tick.view = true;
        }
        self.position_ms = time_ms;
        if let Some(moment) = self.moments.last_mut() {
            moment.at_ms = time_ms;
        }
        if let Some(duration) = duration_ms.filter(|duration| *duration > 0) {
            self.duration_ms = duration;
            self.ask_marks(tick);
        }
    }

    /// Skip marks wait for the first frame and a known length, series only.
    /// When sidecar subtitles have already arrived, `file` carries the best candidate so server-side
    /// cue detection runs; if sidecar subtitles arrive later, one refined request upgrades the marks.
    fn ask_marks(&mut self, tick: &mut Tick) {
        if self.episode.is_none() || self.duration_ms == 0 {
            return;
        }
        let file = self.subtitles.as_ref().and_then(pick_marks_file);
        if self.marks_asked && (self.marks_with_file || file.is_none()) {
            return;
        }
        let (Some(play_id), Some(attempt)) = (
            self.play_id.clone(),
            self.active.and_then(|index| self.attempts.get(index)),
        ) else {
            return;
        };
        self.marks_asked = true;
        if file.is_some() {
            self.marks_with_file = true;
        }
        tick.marks = Some((
            play_id,
            MarksRequest {
                attempt: attempt.id.clone(),
                file,
                duration_ms: self.duration_ms,
                delay_ms: 0,
            },
        ));
    }

    /// True when sound has played with no picture for long enough.
    fn no_picture_run_out(&mut self, time_ms: u64, lost: bool, mono_ms: u64) -> bool {
        let watching = lost
            && self.frame_seen
            && !self.paused
            && self.state == PlayState::Playing
            && time_ms > NO_PICTURE_AFTER_MS;
        if !watching {
            self.no_picture_since = None;
            return false;
        }
        let (at, from) = *self.no_picture_since.get_or_insert((mono_ms, time_ms));
        let run_out = mono_ms.saturating_sub(at) > NO_PICTURE_WALL_MS
            && time_ms.saturating_sub(from) > NO_PICTURE_MEDIA_MS;
        if run_out {
            self.no_picture_since = None;
        }
        run_out
    }
}

/// Target device class for playback resource, bitrate, and buffer budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevicePlaybackProfile {
    ConstrainedTv,
    Mobile,
    Desktop,
    Web,
}

/// Adaptive streaming vs direct file preference within the device's playback budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdaptivePolicy {
    PreferAdaptiveWithinBudget,
    PreferDirectWithinBudget,
    Unrestricted,
}

/// Resource, resolution, bitrate, and container budget derived from a [`DevicePlaybackProfile`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackBudget {
    pub profile: DevicePlaybackProfile,
    pub max_height: Option<u32>,
    pub max_bitrate_kbps: Option<u32>,
    pub target_forward_buffer_ms: u32,
    pub preferred_containers: Vec<String>,
    pub adaptive_policy: AdaptivePolicy,
}

impl DevicePlaybackProfile {
    /// Derive a [`DevicePlaybackProfile`] from `CoreConfig` device `class` / `form` strings.
    #[must_use]
    pub fn from_device_hint(class: &str, form: &str) -> Self {
        let c = class.trim().to_ascii_lowercase();
        let f = form.trim().to_ascii_lowercase();
        if c.contains("tv") || f == "tv" || f == "stb" {
            Self::ConstrainedTv
        } else if c == "android" || c == "ios" || f == "phone" || f == "tablet" || f == "mobile" {
            Self::Mobile
        } else if c == "web" || f == "browser" {
            Self::Web
        } else {
            Self::Desktop
        }
    }

    /// Return the default [`PlaybackBudget`] for this device profile.
    #[must_use]
    pub fn budget(self) -> PlaybackBudget {
        match self {
            Self::ConstrainedTv => PlaybackBudget {
                profile: self,
                max_height: Some(1080),
                max_bitrate_kbps: Some(12_000),
                target_forward_buffer_ms: 15_000,
                preferred_containers: vec![
                    String::from("mp4"),
                    String::from("m4v"),
                    String::from("ts"),
                ],
                adaptive_policy: AdaptivePolicy::PreferAdaptiveWithinBudget,
            },
            Self::Mobile => PlaybackBudget {
                profile: self,
                max_height: Some(1080),
                max_bitrate_kbps: Some(15_000),
                target_forward_buffer_ms: 25_000,
                preferred_containers: vec![
                    String::from("mp4"),
                    String::from("m4v"),
                    String::from("webm"),
                ],
                adaptive_policy: AdaptivePolicy::PreferAdaptiveWithinBudget,
            },
            Self::Desktop => PlaybackBudget {
                profile: self,
                max_height: None,
                max_bitrate_kbps: None,
                target_forward_buffer_ms: 60_000,
                preferred_containers: vec![
                    String::from("mkv"),
                    String::from("mp4"),
                    String::from("webm"),
                    String::from("mov"),
                ],
                adaptive_policy: AdaptivePolicy::Unrestricted,
            },
            Self::Web => PlaybackBudget {
                profile: self,
                max_height: None,
                max_bitrate_kbps: None,
                target_forward_buffer_ms: 45_000,
                preferred_containers: vec![String::from("mp4"), String::from("webm")],
                adaptive_policy: AdaptivePolicy::Unrestricted,
            },
        }
    }
}

impl PlaybackBudget {
    /// True when `attempt` fits within this profile's resolution and bitrate caps.
    #[must_use]
    pub fn allows_attempt(&self, attempt: &Attempt) -> bool {
        if let (Some(max_h), Some(h)) = (self.max_height, attempt.height)
            && h > max_h
        {
            return false;
        }
        if let (Some(max_kbps), Some(bps)) = (self.max_bitrate_kbps, attempt.bitrate)
            && u64::from(bps) > u64::from(max_kbps).saturating_mul(1_000)
        {
            return false;
        }
        true
    }

    /// Filter and stably rank `attempts` that satisfy this budget according to `adaptive_policy`
    /// and `preferred_containers`.
    #[must_use]
    pub fn filter_attempts(&self, attempts: &[Attempt]) -> Vec<Attempt> {
        let mut eligible: Vec<(usize, Attempt)> = attempts
            .iter()
            .enumerate()
            .filter(|(_, a)| self.allows_attempt(a))
            .map(|(idx, a)| (idx, a.clone()))
            .collect();

        eligible.sort_by_key(|(idx, attempt)| {
            (
                self.policy_rank(attempt),
                self.container_rank(attempt.container.as_deref()),
                *idx,
            )
        });
        eligible.into_iter().map(|(_, a)| a).collect()
    }

    /// Select attempts within budget, or fall back to the lowest-cost attempt if every candidate
    /// exceeds the budget so playback degrades gracefully rather than failing outright.
    #[must_use]
    pub fn select_attempts_with_fallback(&self, attempts: &[Attempt]) -> Vec<Attempt> {
        let compliant = self.filter_attempts(attempts);
        if !compliant.is_empty() {
            return compliant;
        }
        attempts
            .iter()
            .min_by_key(|a| (a.height.unwrap_or(u32::MAX), a.bitrate.unwrap_or(u32::MAX)))
            .cloned()
            .into_iter()
            .collect()
    }

    const fn policy_rank(&self, attempt: &Attempt) -> u8 {
        match self.adaptive_policy {
            AdaptivePolicy::PreferAdaptiveWithinBudget => match attempt.kind {
                AttemptKind::Hls | AttemptKind::Dash => 0,
                kind if kind.is_direct_file() => 1,
                _ => 2,
            },
            AdaptivePolicy::PreferDirectWithinBudget => match attempt.kind {
                kind if kind.is_direct_file() => 0,
                AttemptKind::Hls | AttemptKind::Dash => 1,
                _ => 2,
            },
            AdaptivePolicy::Unrestricted => 0,
        }
    }

    fn container_rank(&self, container: Option<&str>) -> usize {
        let Some(c) = container.map(str::trim).filter(|s| !s.is_empty()) else {
            return self.preferred_containers.len();
        };
        self.preferred_containers
            .iter()
            .position(|pref| pref.eq_ignore_ascii_case(c))
            .unwrap_or(self.preferred_containers.len())
    }
}
