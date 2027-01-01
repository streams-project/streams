//! The library on Postgres. Queries use the run time API, as `server-accounts` does: compile time
//! checks need a live database to prepare, and none is available where this was written. The
//! tests in `tests/wired/tests/library_on_a_real_database.rs` run these queries on a real database.

use std::collections::HashMap;

use async_trait::async_trait;
use contract::command::{Change, FeedbackEvent, Outcome, SettingKey};
use contract::{EpisodeRef, Rating, TitleKey, TitleKind};
use server_domain::ProfileId;
use sqlx::postgres::{PgPool, PgRow};
use sqlx::{Postgres, Row as _, Transaction};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::apply::{progress_change, title_change};
use crate::model::{
    EpisodeProgress, EpisodeWatchSession, FeedRow, HiddenTitle, NotificationReadState,
    TitleReminder, TitleState,
};
use crate::positions::{
    PositionAsk, PositionFacts, PositionWrites, Reported, SavedPoint, SessionFact,
};
use crate::reads::SettingsView;
use crate::store::{LibraryError, LibraryRead, LibraryStore, LibraryTx, Row};
use crate::taste::Taste;

/// Rows of refused trailers kept per profile.
const REFUSED_KEPT: i64 = 300;

/// The library on one pool.
#[derive(Clone, Debug)]
pub struct PgLibrary {
    pool: PgPool,
}

impl PgLibrary {
    /// A store on an open pool.
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[allow(clippy::needless_pass_by_value)]
fn fail(_: sqlx::Error) -> LibraryError {
    LibraryError::Unavailable
}

fn to_time(ms: u64) -> OffsetDateTime {
    let nanos = i128::from(ms) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn to_ms(time: OffsetDateTime) -> u64 {
    u64::try_from(time.unix_timestamp_nanos() / 1_000_000).unwrap_or(0)
}

fn opt_ms(time: Option<OffsetDateTime>) -> u64 {
    time.map_or(0, to_ms)
}

fn big(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn wide(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn small(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn narrow(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn kind_word(title: TitleKey) -> &'static str {
    title.kind().word()
}

fn id_of(title: TitleKey) -> i32 {
    small(title.id())
}

fn key_of(kind: &str, id: i32) -> Result<TitleKey, LibraryError> {
    let kind = if kind == "tv" {
        TitleKind::Tv
    } else {
        TitleKind::Movie
    };
    TitleKey::new(kind, narrow(id)).map_err(|_| LibraryError::Unavailable)
}

fn rating_word(rating: Option<Rating>) -> Option<&'static str> {
    match rating {
        Some(Rating::Down) => Some("down"),
        Some(Rating::Up) => Some("up"),
        Some(Rating::Love) => Some("love"),
        _ => None,
    }
}

fn rating_of(word: Option<&str>) -> Option<Rating> {
    match word {
        Some("down") => Some(Rating::Down),
        Some("up") => Some(Rating::Up),
        Some("love") => Some(Rating::Love),
        _ => None,
    }
}

const fn outcome_word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Applied => "applied",
        Outcome::Superseded => "superseded",
        _ => "rejected",
    }
}

fn outcome_of(word: &str) -> Outcome {
    match word {
        "applied" => Outcome::Applied,
        "superseded" => Outcome::Superseded,
        _ => Outcome::Rejected,
    }
}

const fn event_word(event: FeedbackEvent) -> Option<&'static str> {
    match event {
        FeedbackEvent::Click => Some("click"),
        FeedbackEvent::Start => Some("start"),
        FeedbackEvent::Complete => Some("complete"),
        FeedbackEvent::Like => Some("like"),
        FeedbackEvent::Skip => Some("skip"),
        _ => None,
    }
}

fn parts(episode: Option<EpisodeRef>) -> (i32, i32) {
    episode.map_or((0, 0), |e| (small(e.season), small(e.episode)))
}

fn episode_of(season: i32, episode: i32) -> Option<EpisodeRef> {
    (season > 0 || episode > 0).then(|| EpisodeRef {
        season: narrow(season),
        episode: narrow(episode),
    })
}

fn title_row(row: &PgRow) -> Result<TitleState, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    let id: i32 = row.try_get("title_id")?;
    let rating: Option<String> = row.try_get("rating")?;
    Ok(TitleState {
        title: key_of(&kind, id).map_err(|_| sqlx::Error::RowNotFound)?,
        in_list: row.try_get("in_list")?,
        list_version: wide(row.try_get("list_version")?),
        list_changed_ms: opt_ms(row.try_get("list_changed_at")?),
        added_ms: row
            .try_get::<Option<OffsetDateTime>, _>("added_at")?
            .map(to_ms),
        rating: rating_of(rating.as_deref()),
        rating_version: wide(row.try_get("rating_version")?),
        rating_changed_ms: opt_ms(row.try_get("rating_changed_at")?),
        seq: wide(row.try_get("seq")?),
    })
}

fn progress_row(row: &PgRow) -> Result<EpisodeProgress, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    let id: i32 = row.try_get("title_id")?;
    Ok(EpisodeProgress {
        title: key_of(&kind, id).map_err(|_| sqlx::Error::RowNotFound)?,
        episode: episode_of(row.try_get("season")?, row.try_get("episode")?),
        position_s: narrow(row.try_get("position_s")?),
        duration_s: narrow(row.try_get("duration_s")?),
        completed: row.try_get("completed")?,
        version: wide(row.try_get("version")?),
        changed_ms: to_ms(row.try_get("changed_at")?),
        seq: wide(row.try_get("seq")?),
        active_session_id: row.try_get("active_session_id")?,
        restart_epoch: wide(row.try_get("restart_epoch")?),
    })
}

/// A point as [`progress_row`] reads it back once it is written under this change number: columns
/// are narrower than the numbers a device can send. None for a title no row can name.
fn as_read(row: &EpisodeProgress, seq: u64) -> Option<EpisodeProgress> {
    let (season, episode) = parts(row.episode.clone());
    (narrow(id_of(row.title)) == row.title.id()).then(|| EpisodeProgress {
        title: row.title,
        episode: episode_of(season, episode),
        position_s: narrow(small(row.position_s)),
        duration_s: narrow(small(row.duration_s)),
        completed: row.completed,
        version: wide(big(row.version)),
        changed_ms: to_ms(to_time(row.changed_ms)),
        seq: wide(big(seq)),
        active_session_id: row.active_session_id.clone(),
        restart_epoch: wide(big(row.restart_epoch)),
    })
}

fn watch_session_row(row: &PgRow) -> Result<EpisodeWatchSession, sqlx::Error> {
    let kind: String = row.try_get("kind")?;
    let id: i32 = row.try_get("title_id")?;
    Ok(EpisodeWatchSession {
        title: key_of(&kind, id).map_err(|_| sqlx::Error::RowNotFound)?,
        episode: episode_of(row.try_get("season")?, row.try_get("episode")?),
        watch_session_id: row.try_get("watch_session_id")?,
        position_s: narrow(row.try_get("position_s")?),
        duration_s: narrow(row.try_get("duration_s")?),
        completed: row.try_get("completed")?,
        restart_epoch: wide(row.try_get("restart_epoch")?),
        age_known: row.try_get("age_known")?,
        changed_ms: to_ms(row.try_get("changed_at")?),
    })
}

fn settings_row(row: &PgRow) -> Result<SettingsView, sqlx::Error> {
    let style: serde_json::Value = row.try_get("subtitle_style")?;
    Ok(SettingsView {
        autoplay_next: row.try_get("autoplay_next")?,
        autoplay_previews: row.try_get("autoplay_previews")?,
        audio_language: row.try_get("audio_language")?,
        subtitle_language: row.try_get("subtitle_language")?,
        subtitle_style: serde_json::from_value(style).unwrap_or_default(),
        ui_language: row.try_get("ui_language")?,
        handle: row.try_get("game_handle")?,
        gender: row.try_get("gender")?,
    })
}

const fn setting_column(key: SettingKey) -> Option<&'static str> {
    match key {
        SettingKey::AutoplayNext => Some("autoplay_next"),
        SettingKey::AutoplayPreviews => Some("autoplay_previews"),
        SettingKey::AudioLanguage => Some("audio_language"),
        SettingKey::SubtitleLanguage => Some("subtitle_language"),
        SettingKey::SubtitleStyle => Some("subtitle_style"),
        SettingKey::UiLanguage => Some("ui_language"),
        SettingKey::Handle => Some("game_handle"),
        SettingKey::Gender => Some("gender"),
        _ => None,
    }
}

/// Names the profile whose library this statement wrote to every server on this database, as
/// `writer|l|profile`. It leaves with the commit of the write itself, or not at all.
macro_rules! heard {
    ($id:literal) => {
        concat!(
            "pg_notify('writes', current_setting('application_name') || '|l|' || ",
            $id,
            "::text)"
        )
    };
}

/// The counter row of a profile, locked for one transaction.
struct Held {
    seq: u64,
    cleared_ms: Option<u64>,
}

/// Lock the profiles of these reports, in the order of their ids so that two servers never wait
/// for each other. A profile's first report makes its row.
async fn hold(
    tx: &mut Transaction<'static, Postgres>,
    asks: &[PositionAsk],
) -> Row<HashMap<ProfileId, Held>> {
    let ids: Vec<Uuid> = asks.iter().map(|ask| ask.profile.0).collect();
    for again in [true, false] {
        let rows = sqlx::query(
            "select profile_id, seq, history_cleared_at from profile_library
             where profile_id = any($1) order by profile_id for update",
        )
        .bind(&ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(fail)?;
        if again && rows.len() < ids.len() {
            sqlx::query(
                "insert into profile_library (profile_id)
                 select id from unnest($1::uuid[]) id order by id on conflict do nothing",
            )
            .bind(&ids)
            .execute(&mut **tx)
            .await
            .map_err(fail)?;
            continue;
        }
        let held = |row: &PgRow| -> Result<_, sqlx::Error> {
            let cleared: Option<OffsetDateTime> = row.try_get("history_cleared_at")?;
            let held = Held {
                seq: wide(row.try_get("seq")?),
                cleared_ms: cleared.map(to_ms),
            };
            Ok((ProfileId(row.try_get("profile_id")?), held))
        };
        return rows
            .iter()
            .map(held)
            .collect::<Result<_, _>>()
            .map_err(fail);
    }
    Err(LibraryError::Unavailable)
}

fn session_fact(
    row: &PgRow,
    [changed, epoch, known]: [&str; 3],
) -> Result<Option<SessionFact>, sqlx::Error> {
    let Some(changed) = row.try_get::<Option<OffsetDateTime>, _>(changed)? else {
        return Ok(None);
    };
    Ok(Some(SessionFact {
        changed_ms: to_ms(changed),
        restart_epoch: wide(row.try_get(epoch)?),
        age_known: row.try_get(known)?,
    }))
}

fn facts_row(row: &PgRow) -> Result<(Option<Outcome>, PositionFacts), sqlx::Error> {
    let answered: Option<String> = row.try_get("outcome")?;
    let hidden: Option<OffsetDateTime> = row.try_get("hidden_at")?;
    let changed: Option<OffsetDateTime> = row.try_get("changed_at")?;
    let saved = changed
        .map(|changed| -> Result<_, sqlx::Error> {
            Ok(SavedPoint {
                position_s: narrow(row.try_get("position_s")?),
                version: wide(row.try_get("version")?),
                changed_ms: to_ms(changed),
                active_session_id: row.try_get("active_session_id")?,
                restart_epoch: wide(row.try_get("restart_epoch")?),
            })
        })
        .transpose()?;
    let facts = PositionFacts {
        cleared_ms: None,
        hidden_ms: hidden.map(to_ms),
        saved,
        own: session_fact(row, ["own_changed", "own_epoch", "own_known"])?,
        active: session_fact(row, ["active_changed", "active_epoch", "active_known"])?,
    };
    Ok((answered.as_deref().map(outcome_of), facts))
}

/// What the rule reads for each report, in their order. Asked after `hold`, so it sees what the
/// writer before this one wrote.
async fn report_facts(
    tx: &mut Transaction<'static, Postgres>,
    asks: &[PositionAsk],
) -> Row<Vec<(Option<Outcome>, PositionFacts)>> {
    let mut places = Places::default();
    for ask in asks {
        places.push(ask);
    }
    let ops: Vec<&str> = asks.iter().map(|ask| ask.op_id.as_str()).collect();
    let rows = sqlx::query(
        "select o.outcome, h.hidden_at,
           p.position_s, p.version, p.changed_at, p.active_session_id, p.restart_epoch,
           own.changed_at own_changed, own.restart_epoch own_epoch, own.age_known own_known,
           act.changed_at active_changed, act.restart_epoch active_epoch,
           act.age_known active_known
         from unnest($1::uuid[], $2::text[], $3::int[], $4::int[], $5::int[], $6::text[],
           $7::text[]) with ordinality
           a(profile_id, kind, title_id, season, episode, session, op_id, n)
         left join applied_ops o using (profile_id, op_id)
         left join hidden_titles h using (profile_id, kind, title_id)
         left join episode_progress p using (profile_id, kind, title_id, season, episode)
         left join episode_watch_sessions own
           on (own.profile_id, own.kind, own.title_id, own.season, own.episode,
               own.watch_session_id)
            = (a.profile_id, a.kind, a.title_id, a.season, a.episode, a.session)
         left join episode_watch_sessions act
           on (act.profile_id, act.kind, act.title_id, act.season, act.episode,
               act.watch_session_id)
            = (a.profile_id, a.kind, a.title_id, a.season, a.episode, p.active_session_id)
         order by a.n",
    )
    .bind(&places.profile)
    .bind(&places.kind)
    .bind(&places.title)
    .bind(&places.season)
    .bind(&places.episode)
    .bind(&places.session)
    .bind(&ops)
    .fetch_all(&mut **tx)
    .await
    .map_err(fail)?;
    rows.iter()
        .map(facts_row)
        .collect::<Result<_, _>>()
        .map_err(fail)
}

/// Where reports point, a column each.
#[derive(Default)]
struct Places {
    profile: Vec<Uuid>,
    kind: Vec<&'static str>,
    title: Vec<i32>,
    season: Vec<i32>,
    episode: Vec<i32>,
    session: Vec<Option<String>>,
}

impl Places {
    fn push(&mut self, ask: &PositionAsk) {
        let (season, episode) = parts(ask.episode.clone());
        self.profile.push(ask.profile.0);
        self.kind.push(kind_word(ask.title));
        self.title.push(id_of(ask.title));
        self.season.push(season);
        self.episode.push(episode);
        self.session.push(ask.watch_session_id.clone());
    }
}

/// What the reports of one transaction write, a column each.
#[derive(Default)]
struct ReportColumns {
    places: Places,
    op: Vec<String>,
    outcome: Vec<&'static str>,
    position: Vec<i32>,
    duration: Vec<i32>,
    completed: Vec<bool>,
    said_at: Vec<OffsetDateTime>,
    age_known: Vec<bool>,
    /// The restart epoch of the session row, or none to leave that row alone.
    session_epoch: Vec<Option<i64>>,
    unhide: Vec<bool>,
    /// The version of the saved point, or none to leave that alone.
    version: Vec<Option<i64>>,
    changed_at: Vec<OffsetDateTime>,
    seq: Vec<i64>,
    active: Vec<Option<String>>,
    epoch: Vec<i64>,
}

impl ReportColumns {
    fn push(&mut self, ask: &PositionAsk, writes: PositionWrites, seq: u64) {
        let progress = writes.progress.as_ref();
        self.places.push(ask);
        self.op.push(ask.op_id.clone());
        self.outcome.push(outcome_word(writes.outcome));
        let position_s = ask.position_s.min(ask.duration_s);
        self.position.push(small(position_s));
        self.duration.push(small(ask.duration_s));
        self.completed.push(
            progress.is_some_and(|row| row.completed)
                || writes.session.as_ref().is_some_and(|row| row.completed),
        );
        self.said_at.push(to_time(ask.at));
        self.age_known.push(ask.age_known);
        self.session_epoch
            .push(writes.session.as_ref().map(|row| big(row.restart_epoch)));
        self.unhide.push(writes.unhide);
        self.version.push(progress.map(|row| big(row.version)));
        self.changed_at
            .push(to_time(progress.map_or(ask.at, |row| row.changed_ms)));
        self.seq.push(big(seq));
        self.active
            .push(progress.and_then(|row| row.active_session_id.clone()));
        self.epoch
            .push(progress.map_or(0, |row| big(row.restart_epoch)));
    }

    /// One statement for every table, so a hundred reports are one trip to the database.
    async fn write(self, tx: &mut Transaction<'static, Postgres>, now_ms: u64) -> Row<()> {
        if self.op.is_empty() {
            return Ok(());
        }
        sqlx::query(concat!(
            "with v as (
               select * from unnest($1::uuid[], $2::text[], $3::int[], $4::int[], $5::int[],
                 $6::text[], $7::text[], $8::text[], $9::int[], $10::int[], $11::bool[],
                 $12::timestamptz[], $13::bool[], $14::bigint[], $15::bool[], $16::bigint[],
                 $17::timestamptz[], $18::bigint[], $19::text[], $20::bigint[])
                 v(profile_id, kind, title_id, season, episode, session, op_id, outcome,
                   position_s, duration_s, completed, said_at, age_known, session_epoch, unhide,
                   version, changed_at, seq, active, epoch)
             ), sessions as (
               insert into episode_watch_sessions (profile_id, kind, title_id, season, episode,
                 watch_session_id, position_s, duration_s, completed, restart_epoch, age_known,
                 changed_at, updated_at)
               select profile_id, kind, title_id, season, episode, session, position_s,
                 duration_s, completed, session_epoch, age_known, said_at, now()
               from v where session_epoch is not null
               on conflict (profile_id, kind, title_id, season, episode, watch_session_id)
               do update set
                 position_s = excluded.position_s, duration_s = excluded.duration_s,
                 completed = excluded.completed, restart_epoch = excluded.restart_epoch,
                 age_known = excluded.age_known, changed_at = excluded.changed_at,
                 updated_at = now()
             ), shown as (
               delete from hidden_titles h using v
               where v.unhide and h.profile_id = v.profile_id and h.kind = v.kind
                 and h.title_id = v.title_id
             ), progress as (
               insert into episode_progress (profile_id, kind, title_id, season, episode,
                 position_s, duration_s, completed, version, changed_at, seq, active_session_id,
                 restart_epoch)
               select profile_id, kind, title_id, season, episode, position_s, duration_s,
                 completed, version, changed_at, seq, active, epoch
               from v where version is not null
               on conflict (profile_id, kind, title_id, season, episode) do update set
                 position_s = excluded.position_s, duration_s = excluded.duration_s,
                 completed = excluded.completed, version = excluded.version,
                 changed_at = excluded.changed_at, seq = excluded.seq,
                 active_session_id = excluded.active_session_id,
                 restart_epoch = excluded.restart_epoch
             ), ops as (
               insert into applied_ops (profile_id, op_id, outcome, at)
               select profile_id, op_id, outcome, $21 from v on conflict do nothing
             )
             update profile_library l set seq = v.seq from v
             where v.version is not null and l.profile_id = v.profile_id
             returning ",
            heard!("l.profile_id")
        ))
        .bind(self.places.profile)
        .bind(self.places.kind)
        .bind(self.places.title)
        .bind(self.places.season)
        .bind(self.places.episode)
        .bind(self.places.session)
        .bind(self.op)
        .bind(self.outcome)
        .bind(self.position)
        .bind(self.duration)
        .bind(self.completed)
        .bind(self.said_at)
        .bind(self.age_known)
        .bind(self.session_epoch)
        .bind(self.unhide)
        .bind(self.version)
        .bind(self.changed_at)
        .bind(self.seq)
        .bind(self.active)
        .bind(self.epoch)
        .bind(to_time(now_ms))
        .execute(&mut **tx)
        .await
        .map_err(fail)?;
        Ok(())
    }
}

struct PgTx {
    tx: Transaction<'static, Postgres>,
    profile: ProfileId,
}

#[async_trait]
impl LibraryTx for PgTx {
    fn profile(&self) -> ProfileId {
        self.profile
    }

    async fn next_seq(&mut self) -> Row<u64> {
        let row = sqlx::query(concat!(
            "update profile_library set seq = seq + 1 where profile_id = $1 returning seq, ",
            heard!("profile_id")
        ))
        .bind(self.profile.0)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(wide(row.try_get("seq").map_err(fail)?))
    }

    async fn seen_op(&mut self, op_id: &str) -> Row<Option<Outcome>> {
        let row =
            sqlx::query("select outcome from applied_ops where profile_id = $1 and op_id = $2")
                .bind(self.profile.0)
                .bind(op_id)
                .fetch_optional(&mut *self.tx)
                .await
                .map_err(fail)?;
        row.map(|row| row.try_get::<String, _>("outcome").map(|w| outcome_of(&w)))
            .transpose()
            .map_err(fail)
    }

    async fn record_op(&mut self, op_id: &str, outcome: Outcome, now_ms: u64) -> Row<()> {
        sqlx::query("insert into applied_ops (profile_id, op_id, outcome, at) values ($1, $2, $3, $4) on conflict do nothing")
            .bind(self.profile.0)
            .bind(op_id)
            .bind(outcome_word(outcome))
            .bind(to_time(now_ms))
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        Ok(())
    }

    async fn title(&mut self, title: TitleKey) -> Row<Option<TitleState>> {
        let row = sqlx::query(
            "select * from title_state where profile_id = $1 and kind = $2 and title_id = $3",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        row.as_ref().map(title_row).transpose().map_err(fail)
    }

    async fn put_title(&mut self, row: &TitleState) -> Row<()> {
        sqlx::query(
            "insert into title_state (profile_id, kind, title_id, in_list, list_version, list_changed_at,
               added_at, rating, rating_version, rating_changed_at, seq)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             on conflict (profile_id, kind, title_id) do update set
               in_list = excluded.in_list, list_version = excluded.list_version,
               list_changed_at = excluded.list_changed_at, added_at = excluded.added_at,
               rating = excluded.rating, rating_version = excluded.rating_version,
               rating_changed_at = excluded.rating_changed_at, seq = excluded.seq",
        )
        .bind(self.profile.0)
        .bind(kind_word(row.title))
        .bind(id_of(row.title))
        .bind(row.in_list)
        .bind(big(row.list_version))
        .bind((row.list_changed_ms > 0).then(|| to_time(row.list_changed_ms)))
        .bind(row.added_ms.map(to_time))
        .bind(rating_word(row.rating))
        .bind(big(row.rating_version))
        .bind((row.rating_changed_ms > 0).then(|| to_time(row.rating_changed_ms)))
        .bind(big(row.seq))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn progress(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>> {
        let (season, number) = parts(episode);
        let row = sqlx::query(
            "select * from episode_progress
             where profile_id = $1 and kind = $2 and title_id = $3 and season = $4 and episode = $5",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .bind(season)
        .bind(number)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        row.as_ref().map(progress_row).transpose().map_err(fail)
    }

    async fn put_progress(&mut self, row: &EpisodeProgress) -> Row<()> {
        let (season, number) = parts(row.episode.clone());
        sqlx::query(
            "insert into episode_progress (profile_id, kind, title_id, season, episode, position_s,
               duration_s, completed, version, changed_at, seq, active_session_id, restart_epoch)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             on conflict (profile_id, kind, title_id, season, episode) do update set
               position_s = excluded.position_s, duration_s = excluded.duration_s,
               completed = excluded.completed, version = excluded.version,
               changed_at = excluded.changed_at, seq = excluded.seq,
               active_session_id = excluded.active_session_id,
               restart_epoch = excluded.restart_epoch",
        )
        .bind(self.profile.0)
        .bind(kind_word(row.title))
        .bind(id_of(row.title))
        .bind(season)
        .bind(number)
        .bind(small(row.position_s))
        .bind(small(row.duration_s))
        .bind(row.completed)
        .bind(big(row.version))
        .bind(to_time(row.changed_ms))
        .bind(big(row.seq))
        .bind(row.active_session_id.as_deref())
        .bind(big(row.restart_epoch))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn watch_session(
        &mut self,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        watch_session_id: &str,
    ) -> Row<Option<EpisodeWatchSession>> {
        let (season, number) = parts(episode);
        let row = sqlx::query(
            "select * from episode_watch_sessions
             where profile_id = $1 and kind = $2 and title_id = $3
               and season = $4 and episode = $5 and watch_session_id = $6",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .bind(season)
        .bind(number)
        .bind(watch_session_id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        row.as_ref()
            .map(watch_session_row)
            .transpose()
            .map_err(fail)
    }

    async fn put_watch_session(&mut self, row: &EpisodeWatchSession) -> Row<()> {
        let (season, number) = parts(row.episode.clone());
        sqlx::query(
            "insert into episode_watch_sessions (profile_id, kind, title_id, season, episode,
               watch_session_id, position_s, duration_s, completed, restart_epoch, age_known,
               changed_at, updated_at)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, now())
             on conflict (profile_id, kind, title_id, season, episode, watch_session_id)
             do update set
               position_s = excluded.position_s, duration_s = excluded.duration_s,
               completed = excluded.completed, restart_epoch = excluded.restart_epoch,
               age_known = excluded.age_known, changed_at = excluded.changed_at,
               updated_at = now()",
        )
        .bind(self.profile.0)
        .bind(kind_word(row.title))
        .bind(id_of(row.title))
        .bind(season)
        .bind(number)
        .bind(&row.watch_session_id)
        .bind(small(row.position_s))
        .bind(small(row.duration_s))
        .bind(row.completed)
        .bind(big(row.restart_epoch))
        .bind(row.age_known)
        .bind(to_time(row.changed_ms))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn hidden(&mut self, title: TitleKey) -> Row<Option<HiddenTitle>> {
        let row = sqlx::query("select hidden_at, seq from hidden_titles where profile_id = $1 and kind = $2 and title_id = $3")
            .bind(self.profile.0)
            .bind(kind_word(title))
            .bind(id_of(title))
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(fail)?;
        row.map(|row| {
            Ok(HiddenTitle {
                title,
                hidden_ms: to_ms(row.try_get("hidden_at").map_err(fail)?),
                seq: wide(row.try_get("seq").map_err(fail)?),
            })
        })
        .transpose()
    }

    async fn put_hidden(&mut self, row: &HiddenTitle) -> Row<()> {
        sqlx::query(
            "insert into hidden_titles (profile_id, kind, title_id, hidden_at, seq) values ($1, $2, $3, $4, $5)
             on conflict (profile_id, kind, title_id) do update set hidden_at = excluded.hidden_at, seq = excluded.seq",
        )
        .bind(self.profile.0)
        .bind(kind_word(row.title))
        .bind(id_of(row.title))
        .bind(to_time(row.hidden_ms))
        .bind(big(row.seq))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn drop_hidden(&mut self, title: TitleKey) -> Row<()> {
        sqlx::query(
            "delete from hidden_titles where profile_id = $1 and kind = $2 and title_id = $3",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn clear_history(&mut self, at_ms: u64, seq: u64) -> Row<()> {
        let at = to_time(at_ms);
        sqlx::query(
            "delete from episode_watch_sessions where profile_id = $1 and changed_at <= $2",
        )
        .bind(self.profile.0)
        .bind(at)
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        sqlx::query("delete from episode_progress where profile_id = $1 and changed_at <= $2")
            .bind(self.profile.0)
            .bind(at)
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        sqlx::query("delete from hidden_titles where profile_id = $1 and hidden_at <= $2")
            .bind(self.profile.0)
            .bind(at)
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        sqlx::query("update profile_library set history_cleared_at = $2, history_cleared_seq = $3 where profile_id = $1")
            .bind(self.profile.0)
            .bind(at)
            .bind(big(seq))
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        Ok(())
    }

    async fn cleared_at(&mut self) -> Row<Option<u64>> {
        let row =
            sqlx::query("select history_cleared_at from profile_library where profile_id = $1")
                .bind(self.profile.0)
                .fetch_one(&mut *self.tx)
                .await
                .map_err(fail)?;
        let at: Option<OffsetDateTime> = row.try_get("history_cleared_at").map_err(fail)?;
        Ok(at.map(to_ms))
    }

    async fn put_setting(
        &mut self,
        key: SettingKey,
        value: &str,
        at_ms: u64,
        seq: u64,
    ) -> Row<bool> {
        let Some(column) = setting_column(key) else {
            return Ok(false);
        };
        sqlx::query("insert into profile_settings (profile_id) values ($1) on conflict do nothing")
            .bind(self.profile.0)
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        let row = sqlx::query(
            "select field_times from profile_settings where profile_id = $1 for update",
        )
        .bind(self.profile.0)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(fail)?;
        let times: serde_json::Value = row.try_get("field_times").map_err(fail)?;
        if times
            .get(column)
            .and_then(serde_json::Value::as_u64)
            .is_some_and(|old| at_ms < old)
        {
            return Ok(false);
        }
        // The column name comes from the closed match above, never from a client.
        let statement = match key {
            SettingKey::AutoplayNext | SettingKey::AutoplayPreviews => {
                format!("update profile_settings set {column} = ($2 = 'true')")
            }
            SettingKey::SubtitleStyle => {
                format!("update profile_settings set {column} = $2::jsonb")
            }
            _ => format!("update profile_settings set {column} = nullif($2, '')"),
        };
        let statement = format!(
            "{statement}, field_times = jsonb_set(field_times, $3, to_jsonb($4::bigint)), version = version + 1, seq = $5, updated_at = now() where profile_id = $1"
        );
        sqlx::query(&statement)
            .bind(self.profile.0)
            .bind(value)
            .bind(vec![column])
            .bind(big(at_ms))
            .bind(big(seq))
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        Ok(true)
    }

    async fn taste(&mut self) -> Row<Taste> {
        let row = sqlx::query(
            "select genre_weights, taste_version from profile_taste where profile_id = $1",
        )
        .bind(self.profile.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        taste_of(row)
    }

    async fn put_taste(&mut self, taste: &Taste) -> Row<()> {
        sqlx::query(concat!(
            "insert into profile_taste (profile_id, genre_weights, taste_version) values ($1, $2, $3)
             on conflict (profile_id) do update set genre_weights = excluded.genre_weights,
               taste_version = excluded.taste_version, updated_at = now() returning ",
            heard!("profile_id")
        ))
        .bind(self.profile.0)
        .bind(serde_json::to_value(&taste.weights).unwrap_or_default())
        .bind(i32::try_from(taste.version).unwrap_or(i32::MAX))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn add_feed(&mut self, row: FeedRow) -> Row<()> {
        let Some(event) = event_word(row.event) else {
            return Ok(());
        };
        sqlx::query("insert into feed_events (profile_id, ts, event, kind, title_id) values ($1, $2, $3, $4, $5)")
            .bind(self.profile.0)
            .bind(to_time(row.at_ms))
            .bind(event)
            .bind(kind_word(row.title))
            .bind(id_of(row.title))
            .execute(&mut *self.tx)
            .await
            .map_err(fail)?;
        Ok(())
    }

    async fn add_refused_trailer(&mut self, title: TitleKey, at_ms: u64) -> Row<()> {
        sqlx::query(
            "insert into refused_trailers (profile_id, kind, title_id, at) values ($1, $2, $3, $4)
             on conflict (profile_id, kind, title_id) do update set at = excluded.at",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .bind(to_time(at_ms))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        sqlx::query(
            "delete from refused_trailers where profile_id = $1 and (kind, title_id) not in
             (select kind, title_id from refused_trailers where profile_id = $1 order by at desc limit $2)",
        )
        .bind(self.profile.0)
        .bind(REFUSED_KEPT)
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn reminder(&mut self, title: TitleKey) -> Row<Option<TitleReminder>> {
        let row = sqlx::query(
            "select remind, remind_version, remind_changed_at, seq from profile_reminders where profile_id = $1 and kind = $2 and title_id = $3",
        )
        .bind(self.profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        row.map(|r| {
            let remind: bool = r.try_get("remind").map_err(fail)?;
            let version: i64 = r.try_get("remind_version").map_err(fail)?;
            let changed_at: Option<OffsetDateTime> =
                r.try_get("remind_changed_at").map_err(fail)?;
            let seq: i64 = r.try_get("seq").map_err(fail)?;
            Ok(TitleReminder {
                title,
                remind,
                version: wide(version),
                changed_ms: opt_ms(changed_at),
                seq: wide(seq),
            })
        })
        .transpose()
    }

    async fn put_reminder(&mut self, row: &TitleReminder) -> Row<()> {
        sqlx::query(
            "insert into profile_reminders (profile_id, kind, title_id, remind, remind_version, remind_changed_at, seq)
             values ($1, $2, $3, $4, $5, $6, $7)
             on conflict (profile_id, kind, title_id) do update set
               remind = excluded.remind, remind_version = excluded.remind_version,
               remind_changed_at = excluded.remind_changed_at, seq = excluded.seq",
        )
        .bind(self.profile.0)
        .bind(kind_word(row.title))
        .bind(id_of(row.title))
        .bind(row.remind)
        .bind(big(row.version))
        .bind((row.changed_ms > 0).then(|| to_time(row.changed_ms)))
        .bind(big(row.seq))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn mark_notifications_read(&mut self, ids: &[String]) -> Row<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let existing = sqlx::query(
            "select dismissed from notification_reads where profile_id = $1 for update",
        )
        .bind(self.profile.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(fail)?;
        let mut merged: std::collections::BTreeSet<String> = match existing {
            Some(row) => {
                let value: serde_json::Value = row.try_get("dismissed").map_err(fail)?;
                serde_json::from_value::<Vec<String>>(value)
                    .unwrap_or_default()
                    .into_iter()
                    .collect()
            }
            None => std::collections::BTreeSet::new(),
        };
        merged.extend(ids.iter().cloned());
        let dismissed: Vec<String> = merged.into_iter().collect();
        // A zero cutoff denotes no legacy date-based read mark. Preserve any old cutoff.
        sqlx::query(concat!(
            "insert into notification_reads (profile_id, read_up_to, dismissed)
             values ($1, $2, $3)
             on conflict (profile_id) do update set
               dismissed = excluded.dismissed returning ",
            heard!("profile_id")
        ))
        .bind(self.profile.0)
        .bind(OffsetDateTime::UNIX_EPOCH)
        .bind(serde_json::json!(dismissed))
        .execute(&mut *self.tx)
        .await
        .map_err(fail)?;
        Ok(())
    }

    async fn commit(self: Box<Self>) -> Row<()> {
        self.tx.commit().await.map_err(fail)
    }
}

fn taste_of(row: Option<PgRow>) -> Row<Taste> {
    let Some(row) = row else {
        return Ok(Taste::default());
    };
    let weights: serde_json::Value = row.try_get("genre_weights").map_err(fail)?;
    let version: i32 = row.try_get("taste_version").map_err(fail)?;
    Ok(Taste {
        weights: serde_json::from_value(weights).unwrap_or_default(),
        version: u32::try_from(version).unwrap_or(0),
    })
}

#[async_trait]
impl LibraryRead for PgLibrary {
    async fn list(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        let rows = sqlx::query(
            "select kind, title_id from title_state where profile_id = $1 and in_list
             order by added_at desc, seq desc limit $2",
        )
        .bind(profile.0)
        .bind(big(limit as u64))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        rows.iter()
            .map(|row| {
                let kind: String = row.try_get("kind").map_err(fail)?;
                key_of(&kind, row.try_get("title_id").map_err(fail)?)
            })
            .collect()
    }

    async fn rated(&self, profile: ProfileId, limit: usize) -> Row<Vec<(TitleKey, Rating)>> {
        let rows = sqlx::query(
            "select kind, title_id, rating from title_state where profile_id = $1 and rating is not null
             order by rating_changed_at desc, seq desc limit $2",
        )
        .bind(profile.0)
        .bind(big(limit as u64))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let kind: String = row.try_get("kind").map_err(fail)?;
            let key = key_of(&kind, row.try_get("title_id").map_err(fail)?)?;
            let word: Option<String> = row.try_get("rating").map_err(fail)?;
            if let Some(rating) = rating_of(word.as_deref()) {
                out.push((key, rating));
            }
        }
        Ok(out)
    }

    async fn standing(&self, profile: ProfileId, title: TitleKey) -> Row<(bool, Option<Rating>)> {
        let row = sqlx::query(
            "select in_list, rating from title_state
             where profile_id = $1 and kind = $2 and title_id = $3",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        let Some(row) = row else {
            return Ok((false, None));
        };
        let word: Option<String> = row.try_get("rating").map_err(fail)?;
        Ok((
            row.try_get("in_list").map_err(fail)?,
            rating_of(word.as_deref()),
        ))
    }

    async fn newest_of(&self, profile: ProfileId, title: TitleKey) -> Row<Option<EpisodeProgress>> {
        let row = sqlx::query(
            "select p.* from episode_progress p
             where p.profile_id = $1 and p.kind = $2 and p.title_id = $3
               and (p.kind <> 'tv' or p.season > 0 or p.episode > 0) and not exists (
               select 1 from hidden_titles h
               where h.profile_id = p.profile_id and h.kind = p.kind and h.title_id = p.title_id)
             order by p.changed_at desc, p.seq desc limit 1",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        row.as_ref().map(progress_row).transpose().map_err(fail)
    }

    async fn recent(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>> {
        let rows = sqlx::query(
            "select p.* from episode_progress p
             where p.profile_id = $1
               and (p.kind <> 'tv' or p.season > 0 or p.episode > 0) and not exists (
               select 1 from hidden_titles h
               where h.profile_id = p.profile_id and h.kind = p.kind and h.title_id = p.title_id)
             order by p.changed_at desc, p.seq desc limit $2",
        )
        .bind(profile.0)
        .bind(big(limit as u64))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        rows.iter()
            .map(progress_row)
            .collect::<Result<_, _>>()
            .map_err(fail)
    }

    async fn places_of(&self, profile: ProfileId, title: TitleKey) -> Row<Vec<EpisodeProgress>> {
        let rows = sqlx::query(
            "select p.* from episode_progress p
             where p.profile_id = $1 and p.kind = $2 and p.title_id = $3
               and (p.kind <> 'tv' or p.season > 0 or p.episode > 0) and not exists (
               select 1 from hidden_titles h
               where h.profile_id = p.profile_id and h.kind = p.kind and h.title_id = p.title_id)
             order by p.changed_at desc, p.seq desc",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        rows.iter()
            .map(progress_row)
            .collect::<Result<_, _>>()
            .map_err(fail)
    }

    async fn positions(&self, profile: ProfileId, limit: usize) -> Row<Vec<EpisodeProgress>> {
        let rows = sqlx::query(
            "select * from episode_progress where profile_id = $1
             order by changed_at desc, seq desc limit $2",
        )
        .bind(profile.0)
        .bind(big(limit as u64))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        rows.iter()
            .map(progress_row)
            .collect::<Result<_, _>>()
            .map_err(fail)
    }

    async fn hidden_titles(&self, profile: ProfileId, limit: usize) -> Row<Vec<HiddenTitle>> {
        let rows = sqlx::query(
            "select kind, title_id, hidden_at, seq from hidden_titles where profile_id = $1
             order by hidden_at desc, seq desc limit $2",
        )
        .bind(profile.0)
        .bind(big(limit as u64))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let kind: String = row.try_get("kind").map_err(fail)?;
            let at: OffsetDateTime = row.try_get("hidden_at").map_err(fail)?;
            out.push(HiddenTitle {
                title: key_of(&kind, row.try_get("title_id").map_err(fail)?)?,
                hidden_ms: to_ms(at),
                seq: wide(row.try_get("seq").map_err(fail)?),
            });
        }
        Ok(out)
    }

    async fn position(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Option<EpisodeProgress>> {
        let (season, number) = parts(episode);
        let row = sqlx::query(
            "select * from episode_progress
             where profile_id = $1 and kind = $2 and title_id = $3 and season = $4 and episode = $5",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .bind(season)
        .bind(number)
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        row.as_ref().map(progress_row).transpose().map_err(fail)
    }

    async fn watch_sessions(
        &self,
        profile: ProfileId,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Row<Vec<EpisodeWatchSession>> {
        let (season, number) = parts(episode);
        let rows = sqlx::query(
            "select * from episode_watch_sessions
             where profile_id = $1 and kind = $2 and title_id = $3
               and season = $4 and episode = $5
             order by changed_at desc",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .bind(season)
        .bind(number)
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        rows.iter()
            .map(watch_session_row)
            .collect::<Result<_, _>>()
            .map_err(fail)
    }

    async fn taste_of(&self, profile: ProfileId) -> Row<Taste> {
        let row = sqlx::query(
            "select genre_weights, taste_version from profile_taste where profile_id = $1",
        )
        .bind(profile.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        taste_of(row)
    }

    async fn seen(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        let rows = self.recent(profile, limit).await?;
        Ok(rows.into_iter().map(|row| row.title).collect())
    }

    async fn settings(&self, profile: ProfileId) -> Row<SettingsView> {
        let row = sqlx::query("select * from profile_settings where profile_id = $1")
            .bind(profile.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(fail)?;
        row.as_ref()
            .map(settings_row)
            .transpose()
            .map_err(fail)
            .map(Option::unwrap_or_default)
    }

    async fn latest(&self, profile: ProfileId) -> Row<u64> {
        let seq: Option<i64> =
            sqlx::query_scalar("select seq from profile_library where profile_id = $1")
                .bind(profile.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(fail)?;
        Ok(seq.map_or(0, wide))
    }

    async fn changes_after(
        &self,
        profile: ProfileId,
        after: u64,
        limit: usize,
    ) -> Row<(Vec<Change>, u64)> {
        let (id, after_big, cap) = (profile.0, big(after), big(limit as u64));
        let titles = sqlx::query(
            "select * from title_state where profile_id = $1 and seq > $2 order by seq limit $3",
        )
        .bind(id)
        .bind(after_big)
        .bind(cap)
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let progress = sqlx::query(
            "select p.*, exists (select 1 from hidden_titles h where h.profile_id = p.profile_id
               and h.kind = p.kind and h.title_id = p.title_id) as is_hidden
             from episode_progress p where p.profile_id = $1 and p.seq > $2 order by p.seq limit $3",
        )
        .bind(id)
        .bind(after_big)
        .bind(cap)
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let hidden = sqlx::query("select kind, title_id, seq from hidden_titles where profile_id = $1 and seq > $2 order by seq limit $3")
            .bind(id)
            .bind(after_big)
            .bind(cap)
            .fetch_all(&self.pool)
            .await
            .map_err(fail)?;
        let reminders = sqlx::query(
            "select kind, title_id, remind, seq from profile_reminders where profile_id = $1 and seq > $2 order by seq limit $3",
        )
        .bind(id)
        .bind(after_big)
        .bind(cap)
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let cleared = sqlx::query(
            "select history_cleared_at, history_cleared_seq from profile_library
             where profile_id = $1 and history_cleared_seq > $2",
        )
        .bind(id)
        .bind(after_big)
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        let mut rows: Vec<(u64, Change)> = Vec::new();
        for row in &titles {
            let state = title_row(row).map_err(fail)?;
            rows.push((state.seq, title_change(&state)));
        }
        for row in &progress {
            let state = progress_row(row).map_err(fail)?;
            let is_hidden: bool = row.try_get("is_hidden").map_err(fail)?;
            rows.push((state.seq, progress_change(&state, is_hidden)));
        }
        for row in &hidden {
            let kind: String = row.try_get("kind").map_err(fail)?;
            let title = key_of(&kind, row.try_get("title_id").map_err(fail)?)?;
            rows.push((
                wide(row.try_get("seq").map_err(fail)?),
                Change::Hidden { title },
            ));
        }
        for row in &reminders {
            let kind: String = row.try_get("kind").map_err(fail)?;
            let title = key_of(&kind, row.try_get("title_id").map_err(fail)?)?;
            let on: bool = row.try_get("remind").map_err(fail)?;
            rows.push((
                wide(row.try_get("seq").map_err(fail)?),
                Change::Remind { title, on },
            ));
        }
        if let Some(row) = cleared {
            let at: OffsetDateTime = row.try_get("history_cleared_at").map_err(fail)?;
            let seq: i64 = row.try_get("history_cleared_seq").map_err(fail)?;
            rows.push((
                wide(seq),
                Change::HistoryCleared {
                    changed_at_ms: to_ms(at),
                },
            ));
        }
        rows.sort_by_key(|(seq, _)| *seq);
        rows.truncate(limit);
        let last = rows.last().map_or(after, |(seq, _)| *seq);
        Ok((rows.into_iter().map(|(_, change)| change).collect(), last))
    }

    async fn forget_taste(&self, profile: ProfileId) -> Row<()> {
        for statement in [
            concat!(
                "delete from profile_taste where profile_id = $1 returning ",
                heard!("profile_id")
            ),
            "delete from feed_events where profile_id = $1",
        ] {
            sqlx::query(statement)
                .bind(profile.0)
                .execute(&self.pool)
                .await
                .map_err(fail)?;
        }
        Ok(())
    }

    async fn prune_feed(&self, before_ms: u64) -> Row<u64> {
        let done = sqlx::query("delete from feed_events where ts < $1")
            .bind(to_time(before_ms))
            .execute(&self.pool)
            .await
            .map_err(fail)?;
        Ok(done.rows_affected())
    }

    async fn reminders(&self, profile: ProfileId, limit: usize) -> Row<Vec<TitleKey>> {
        let rows = sqlx::query(
            "select kind, title_id from profile_reminders where profile_id = $1 and remind order by remind_changed_at desc limit $2",
        )
        .bind(profile.0)
        .bind(big(u64::try_from(limit).unwrap_or(u64::MAX)))
        .fetch_all(&self.pool)
        .await
        .map_err(fail)?;
        let mut titles = Vec::with_capacity(rows.len());
        for row in rows {
            let kind: String = row.try_get("kind").map_err(fail)?;
            let id: i32 = row.try_get("title_id").map_err(fail)?;
            titles.push(key_of(&kind, id)?);
        }
        Ok(titles)
    }

    async fn is_reminded(&self, profile: ProfileId, title: TitleKey) -> Row<bool> {
        let row = sqlx::query(
            "select remind from profile_reminders where profile_id = $1 and kind = $2 and title_id = $3",
        )
        .bind(profile.0)
        .bind(kind_word(title))
        .bind(id_of(title))
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        row.map_or(Ok(false), |r| r.try_get("remind").map_err(fail))
    }

    async fn notification_reads(&self, profile: ProfileId) -> Row<NotificationReadState> {
        let row = sqlx::query(
            "select read_up_to, dismissed from notification_reads where profile_id = $1",
        )
        .bind(profile.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(fail)?;
        let Some(row) = row else {
            return Ok(NotificationReadState::default());
        };
        let at: OffsetDateTime = row.try_get("read_up_to").map_err(fail)?;
        let dismissed_val: serde_json::Value = row.try_get("dismissed").map_err(fail)?;
        let dismissed: Vec<String> = serde_json::from_value(dismissed_val).unwrap_or_default();
        Ok(NotificationReadState {
            read_up_to_ms: to_ms(at),
            dismissed,
        })
    }
}

#[async_trait]
impl LibraryStore for PgLibrary {
    /// Takes the counter row lock, so a second batch for this profile waits.
    async fn begin(&self, profile: ProfileId) -> Row<Box<dyn LibraryTx>> {
        let mut tx = self.pool.begin().await.map_err(fail)?;
        sqlx::query("insert into profile_library (profile_id) values ($1) on conflict do nothing")
            .bind(profile.0)
            .execute(&mut *tx)
            .await
            .map_err(fail)?;
        sqlx::query("select seq from profile_library where profile_id = $1 for update")
            .bind(profile.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(fail)?;
        Ok(Box::new(PgTx { tx, profile }))
    }

    async fn report(&self, asks: &[PositionAsk], now_ms: u64) -> Row<Vec<Reported>> {
        let mut tx = self.pool.begin().await.map_err(fail)?;
        let held = hold(&mut tx, asks).await?;
        let read = report_facts(&mut tx, asks).await?;
        if read.len() != asks.len() {
            return Err(LibraryError::Unavailable);
        }
        let mut outcomes = Vec::with_capacity(asks.len());
        let mut columns = ReportColumns::default();
        for (ask, (answered, mut facts)) in asks.iter().zip(read) {
            let held = held.get(&ask.profile).ok_or(LibraryError::Unavailable)?;
            if let Some(old) = answered {
                outcomes.push(old.into());
                continue;
            }
            facts.cleared_ms = held.cleared_ms;
            let writes = ask.decide(&facts);
            let seq = held.seq + 1;
            let point = writes.progress.as_ref().filter(|_| !writes.unhide);
            outcomes.push(Reported {
                outcome: writes.outcome,
                point: point.and_then(|row| as_read(row, seq)),
            });
            columns.push(ask, writes, seq);
        }
        columns.write(&mut tx, now_ms).await?;
        tx.commit().await.map_err(fail)?;
        Ok(outcomes)
    }

    /// One transaction over every table of this store keyed to the profile. The names come from
    /// `server_domain::holdings::HELD`, where each of them is an entry, and the counter row goes
    /// last so a batch that is waiting on it is not left holding a lock on a row that is gone.
    async fn delete_profile(&self, profile: ProfileId) -> Row<()> {
        let mut tx = self.pool.begin().await.map_err(fail)?;
        for table in [
            "title_state",
            "episode_watch_sessions",
            "episode_progress",
            "hidden_titles",
            "applied_ops",
            "profile_settings",
            "refused_trailers",
            "profile_taste",
            "feed_events",
            "profile_reminders",
            "notification_reads",
            "profile_library",
        ] {
            sqlx::query(&format!("delete from {table} where profile_id = $1"))
                .bind(profile.0)
                .execute(&mut *tx)
                .await
                .map_err(fail)?;
        }
        sqlx::query(concat!("select ", heard!("$1::uuid")))
            .bind(profile.0)
            .execute(&mut *tx)
            .await
            .map_err(fail)?;
        tx.commit().await.map_err(fail)?;
        Ok(())
    }
}
