//! `POST /v1/play`: the door knows device and profile, eligibility runs before any finder call, and
//! a play id stays bound to the session and profile that made it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use contract::client::CapabilityCard;
use contract::finder::{FindOutcome, FindRequest};
use contract::play::{AgeCard, Attempt, DownloadGrant, MoreAttempts, PlayRequest};
use contract::{EpisodeRef, TitleKey, TitleKind};
use moka::sync::Cache;
use server_accounts::ProfileScope;
use server_catalog::manifest::role;
use server_catalog::seasons::next_episode;
use server_catalog::{DataSet, item_key};
use server_domain::catalog::cert_label;
use server_library::Library;
use server_rules::answer::{PlayExtras, SafeDownloadGrant, SafePlayAnswer};
use server_rules::{Viewer, Visible};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::finder::{Finder, FinderJob, FinderStatus};
use crate::rank::{Viewing, rank_with_health};
use crate::streams::{Claim, STREAMS_MAX_DEFAULT, StreamKey, StreamStore};

/// A play session lives this long.
const PLAY_TTL_S: u64 = 6 * 3600;
const PLAY_SESSIONS_MAX: u64 = 100_000;
/// The budget of a find when the operator set none for this class.
pub(crate) const DEFAULT_BUDGET_MS: u32 = 8000;
/// Most attempts one answer holds.
const ATTEMPTS_MAX: usize = 24;

/// Why a play has no answer.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlayError {
    /// The title is outside the catalogue.
    #[error("no longer available")]
    Gone,
    /// The rules refused this viewer.
    #[error("refused")]
    Refused,
    /// The request does not fit the title.
    #[error("bad request")]
    Bad,
    /// No finder answered. The rest of the service works.
    #[error("no finder answered")]
    NoFinder,
    /// Finders answered and found nothing.
    #[error("no source")]
    NoSource,
    /// Not a play of this session and profile.
    #[error("no such play")]
    Unknown,
    /// The account is already playing as many streams at once as it may.
    #[error("too many streams")]
    TooMany,
}

/// One play in progress.
#[derive(Clone, Debug)]
struct PlaySession {
    owner: String,
    title: TitleKey,
    episode: Option<EpisodeRef>,
    job: Option<FinderJob>,
    follow_up: Arc<tokio::sync::Mutex<()>>,
    viewing: Viewing,
    card: Option<CapabilityCard>,
    host_penalties: BTreeMap<String, u8>,
    attempts: BTreeMap<String, IssuedAttempt>,
    next_attempt: usize,
}

#[derive(Clone, Debug)]
struct IssuedAttempt {
    url: String,
    direct_clear_file: bool,
}

impl From<&Attempt> for IssuedAttempt {
    fn from(attempt: &Attempt) -> Self {
        Self {
            url: attempt.url.clone(),
            direct_clear_file: attempt.kind.is_direct_file()
                && attempt.key.is_none()
                && attempt.headers.is_empty(),
        }
    }
}

/// What a play request brings besides its title.
#[derive(Clone, Debug)]
pub struct PlayAsk {
    pub request: PlayRequest,
    /// Where it starts, when the server chose the episode and its place together. None for an
    /// episode or film asked for by name, whose place is looked up.
    pub start_at_ms: Option<u64>,
    pub card: Option<CapabilityCard>,
    pub budget_ms: Option<u32>,
    pub embeds: bool,
    pub drm: bool,
    pub drm_cert: bool,
    /// Soft host-failure penalties from recent reachability rollups.
    pub host_penalties: BTreeMap<String, u8>,
}

/// The play gate.
pub struct Play {
    pub(crate) finder: Arc<dyn Finder>,
    /// Plays in progress, for the id checks. Per process, and never the stream count: see
    /// [`crate::streams`].
    sessions: Cache<String, PlaySession>,
    /// Where simultaneous streams are counted. None leaves the limit off.
    streams: Option<Arc<dyn StreamStore>>,
    streams_max: u32,
}

impl std::fmt::Debug for Play {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Play")
    }
}

/// Owner tag for unauthenticated visitor plays when `ACCOUNTS_REQUIRED=false`.
/// Contains no `:` so it can never collide with a `{session}:{profile}` member owner.
const VISITOR_OWNER: &str = "visitor";

/// The title of a play, looked at again by the viewer as they are now. A play opened for a grown
/// up holds sources nobody vouched for, so it ends for a profile that became a Kids one since.
fn still_allowed<'a>(
    data: &'a DataSet,
    viewer: &Viewer,
    held: &PlaySession,
) -> Result<Visible<'a>, PlayError> {
    if viewer.tier().is_kids() && !held.viewing.kids {
        return Err(PlayError::Refused);
    }
    viewer
        .see(data, packed(held.title))
        .ok_or(PlayError::Refused)
}

fn owner_of(scope: &ProfileScope) -> String {
    format!("{}:{}", scope.session(), scope.profile())
}

pub(crate) fn packed(key: TitleKey) -> u32 {
    let word = if key.kind() == TitleKind::Tv {
        "tv"
    } else {
        "movie"
    };
    item_key(word, key.id())
}

pub(crate) fn episode_fits(title: TitleKey, episode: Option<&EpisodeRef>) -> bool {
    match episode {
        Some(found) => {
            title.kind() == TitleKind::Tv && found.season <= 9_999 && found.episode <= 99_999
        }
        None => title.kind() != TitleKind::Tv,
    }
}

/// The content reasons of a video, words from a fixed list.
fn reasons_of(data: &DataSet, title: TitleKey, episode: Option<&EpisodeRef>) -> Vec<String> {
    let entry = data.play_facts.reasons.get(&title.to_string());
    let (season, number) = (episode.map(|e| e.season), episode.map(|e| e.episode));
    crate::marks::pick_reasons(entry.as_ref(), season, number)
        .as_array()
        .map(|words| {
            words
                .iter()
                .filter_map(|word| word.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The stream slot of a play that has not started. It goes back however the play ends before that:
/// with an error, or cut short by the deadline of its request or a viewer who hung up. A device that
/// was already playing something else gives back the slot that play was using too, because the
/// claim replaced it; that errs towards letting a viewer play, which is the direction a count
/// should err in.
#[derive(Default)]
struct Slot(Option<(Arc<dyn StreamStore>, StreamKey, String)>);

impl Slot {
    async fn give_back(mut self) {
        if let Some((streams, key, play_id)) = &self.0 {
            streams.release(*key, play_id).await;
        }
        self.0 = None;
    }

    /// The play has started, or never had the slot.
    fn let_go(mut self) {
        self.0 = None;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some((streams, key, play_id)) = self.0.take()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            handle.spawn(async move { streams.release(key, &play_id).await });
        }
    }
}

impl Play {
    /// A gate over a finder, with no limit on simultaneous streams.
    #[must_use]
    pub fn new(finder: Arc<dyn Finder>) -> Self {
        Self {
            finder,
            sessions: Cache::builder()
                .max_capacity(PLAY_SESSIONS_MAX)
                .time_to_live(Duration::from_secs(PLAY_TTL_S))
                .build(),
            streams: None,
            streams_max: STREAMS_MAX_DEFAULT,
        }
    }

    /// This gate, counting simultaneous streams in this store and allowing this many at once.
    ///
    /// The store is shared, not a field of one process, which is what makes the count right when
    /// a deployment answers from more than one server.
    #[must_use]
    pub fn limiting(mut self, streams: Arc<dyn StreamStore>, max: u32) -> Self {
        self.streams = Some(streams);
        self.streams_max = max.max(1);
        self
    }

    fn stream_key(scope: &ProfileScope) -> StreamKey {
        StreamKey {
            account: scope.account(),
            session: scope.session(),
            profile: scope.profile(),
        }
    }

    /// Ask to play for a signed-in profile. Refused titles reach no finder.
    ///
    /// # Errors
    /// See [`PlayError`].
    pub async fn play(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        scope: &ProfileScope,
        library: &Library,
        ask: PlayAsk,
    ) -> Result<SafePlayAnswer, PlayError> {
        self.play_inner(data, viewer, Some((scope, library)), ask)
            .await
    }

    /// Ask to play as a visitor when the deployment sets `ACCOUNTS_REQUIRED=false`.
    /// Runs the same eligibility and Kids verified-only rules without profile storage.
    ///
    /// # Errors
    /// See [`PlayError`].
    pub async fn play_visitor(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: PlayAsk,
    ) -> Result<SafePlayAnswer, PlayError> {
        self.play_inner(data, viewer, None, ask).await
    }

    async fn play_inner(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        member: Option<(&ProfileScope, &Library)>,
        ask: PlayAsk,
    ) -> Result<SafePlayAnswer, PlayError> {
        let PlayRequest { title, episode } = ask.request;
        if !episode_fits(title, episode.as_ref()) {
            return Err(PlayError::Bad);
        }
        let key = packed(title);
        if !data.catalog.contains_key(&key) {
            return Err(PlayError::Gone);
        }
        let visible = viewer.see(data, key).ok_or(PlayError::Refused)?;
        let item = visible.item();
        let settings = match member {
            Some((scope, library)) => library
                .store()
                .settings(scope.profile())
                .await
                .unwrap_or_default(),
            None => Default::default(),
        };
        // Eligibility is settled and no finder has been asked anything yet, which is where the
        // stream limit belongs: a play this account may not have reaches no finder, and a play
        // that fails to find a source gives its slot straight back below.
        let play_id = Uuid::new_v4().to_string();
        let mut slot = Slot::default();
        if let (Some((scope, _)), Some(streams)) = (member, &self.streams) {
            let key = Self::stream_key(scope);
            slot = Slot(Some((streams.clone(), key, play_id.clone())));
            let claim = streams.claim(key, &play_id, self.streams_max).await;
            if matches!(claim, Claim::Full { .. }) {
                slot.let_go();
                return Err(PlayError::TooMany);
            }
        }
        let request = FindRequest {
            title,
            episode: episode.clone(),
            name: item.title.to_string(),
            year: item.release_year.and_then(|year| u32::try_from(year).ok()),
            budget_ms: ask.budget_ms.unwrap_or(DEFAULT_BUDGET_MS),
            imdb_id: None,
            original_language: (!item.original_language.is_empty())
                .then(|| item.original_language.to_string()),
            is_anime: item.is_anime.then_some(true),
            other_names: item.other_names.iter().map(ToString::to_string).collect(),
            runtime_min: (item.runtime > 0).then_some(item.runtime),
        };
        let found = match self.finder.find(&request).await {
            Ok(found) => found,
            Err(_) => {
                slot.give_back().await;
                return Err(PlayError::NoFinder);
            }
        };
        if found.sources.is_empty() && found.outcome != FindOutcome::Pending && found.job.is_none()
        {
            slot.give_back().await;
            return Err(PlayError::NoSource);
        }
        let viewing = Viewing {
            language: settings
                .audio_language
                .clone()
                .unwrap_or_else(|| String::from("en")),
            original_language: item.original_language.to_string(),
            kids: viewer.tier().is_kids(),
            embeds: ask.embeds,
            drm: ask.drm,
            drm_cert: ask.drm_cert,
        };
        let (mut attempts, dropped) = rank_with_health(
            found.sources,
            ask.card.as_ref(),
            &viewing,
            &play_id,
            &ask.host_penalties,
        );
        attempts.truncate(ATTEMPTS_MAX);
        if attempts.is_empty() && found.outcome != FindOutcome::Pending && found.job.is_none() {
            slot.give_back().await;
            return Err(PlayError::NoSource);
        }
        let start_at_ms = match (ask.start_at_ms, member) {
            (Some(chosen), _) => chosen,
            (None, Some((scope, library))) => library
                .start_at_ms(scope.profile(), title, episode.clone())
                .await
                .unwrap_or(0),
            (None, None) => 0,
        };
        let more = found.job.is_some();
        let reasons = reasons_of(data, title, episode.as_ref());
        let next_episode = episode.as_ref().and_then(|now| {
            let catalog = data.files.get(role::CATALOG)?;
            let (season, episode) = next_episode(catalog, title.id(), now.season, now.episode)?;
            Some(EpisodeRef { season, episode })
        });
        let issued = attempts
            .iter()
            .map(|a| (a.id.clone(), IssuedAttempt::from(a)))
            .collect();
        let owner = match member {
            Some((scope, _)) => owner_of(scope),
            None => VISITOR_OWNER.to_owned(),
        };
        slot.let_go();
        self.sessions.insert(
            play_id.clone(),
            PlaySession {
                owner,
                title,
                episode: episode.clone(),
                job: found.job,
                follow_up: Arc::new(tokio::sync::Mutex::new(())),
                viewing,
                card: ask.card,
                host_penalties: ask.host_penalties,
                attempts: issued,
                next_attempt: attempts.len(),
            },
        );
        let extras = PlayExtras {
            play_id,
            start_at_ms,
            age_card: Some(AgeCard {
                label: cert_label(item.cert).to_owned(),
                reasons,
            }),
            audio_default: settings.audio_language,
            subtitle_default: settings.subtitle_language,
            next_episode,
            autoplay_next: settings.autoplay_next,
            dropped,
            more,
            episode,
        };
        Ok(SafePlayAnswer::new(visible, attempts, extras))
    }

    fn session_for(&self, id: &str, owner: &str) -> Result<PlaySession, PlayError> {
        self.sessions
            .get(id)
            .filter(|held| held.owner == owner)
            .ok_or(PlayError::Unknown)
    }

    fn session(&self, id: &str, scope: &ProfileScope) -> Result<PlaySession, PlayError> {
        self.session_for(id, &owner_of(scope))
    }

    /// Attempts that arrived late. The title is checked again, so a play outlives no change.
    ///
    /// # Errors
    /// `Unknown` for a play of another session or profile.
    pub async fn more(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        scope: &ProfileScope,
        id: &str,
    ) -> Result<MoreAttempts, PlayError> {
        self.more_for(data, viewer, &owner_of(scope), id).await
    }

    /// Late attempts for an unauthenticated visitor play (`ACCOUNTS_REQUIRED=false`).
    ///
    /// # Errors
    /// `Unknown` if `id` is not an active visitor play.
    pub async fn more_visitor(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        id: &str,
    ) -> Result<MoreAttempts, PlayError> {
        self.more_for(data, viewer, VISITOR_OWNER, id).await
    }

    async fn more_for(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        owner: &str,
        id: &str,
    ) -> Result<MoreAttempts, PlayError> {
        let lock = self.session_for(id, owner)?.follow_up;
        let _serial = lock.lock().await;
        let mut held = self.session_for(id, owner)?;
        still_allowed(data, viewer, &held)?;
        let Some(job) = held.job.clone() else {
            return Ok(MoreAttempts {
                attempts: Vec::new(),
                more: false,
            });
        };
        let found = self
            .finder
            .rest(&job)
            .await
            .map_err(|_| PlayError::NoFinder)?;
        let mut attempts: Vec<Attempt> = rank_with_health(
            found.sources,
            held.card.as_ref(),
            &held.viewing,
            id,
            &held.host_penalties,
        )
        .0;
        let mut issued: std::collections::HashSet<String> =
            held.attempts.values().map(|a| a.url.clone()).collect();
        attempts.retain(|a| issued.insert(a.url.clone()));
        held.job = found.job;
        // A late batch starts its rank at zero. Keep issued IDs stable across batches
        // so a request for a previous attempt cannot select a different file.
        for attempt in &mut attempts {
            attempt.id = format!("a{}", held.next_attempt);
            held.next_attempt += 1;
            if held.attempts.len() < ATTEMPTS_MAX * 2 {
                held.attempts
                    .insert(attempt.id.clone(), IssuedAttempt::from(&*attempt));
            }
        }
        let more = held.job.is_some();
        if more && attempts.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        use moka::ops::compute::{CompResult, Op};
        let updated = self.sessions.entry_by_ref(id).and_compute_with(|entry| {
            if entry.is_some_and(|entry| Arc::ptr_eq(&entry.value().follow_up, &lock)) {
                Op::Put(held)
            } else {
                Op::Nop
            }
        });
        if !matches!(updated, CompResult::ReplacedWith(_)) {
            return Err(PlayError::Unknown);
        }
        Ok(MoreAttempts { attempts, more })
    }

    /// Issue the operator's direct-file grant for an attempt on this active play.
    ///
    /// # Errors
    /// The play, attempt, or grant is unavailable, or the viewer cannot currently see the title.
    pub fn download_grant(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        scope: &ProfileScope,
        play_id: &str,
        attempt_id: &str,
        now_ms: u64,
    ) -> Result<SafeDownloadGrant, PlayError> {
        let held = self.session(play_id, scope)?;
        let visible = still_allowed(data, viewer, &held)?;
        let attempt = held
            .attempts
            .get(attempt_id)
            .filter(|attempt| attempt.direct_clear_file)
            .ok_or(PlayError::Unknown)?;
        let grant = self
            .finder
            .download(held.title, held.episode.as_ref(), &attempt.url)
            .ok_or(PlayError::Unknown)?;
        let expires_at_ms = net_guard::url_expiry_ms(&attempt.url)
            .map_or(grant.expires_at_ms, |url_expiry| {
                url_expiry.min(grant.expires_at_ms)
            });
        if expires_at_ms <= now_ms {
            return Err(PlayError::Unknown);
        }
        SafeDownloadGrant::new(
            visible,
            DownloadGrant {
                title: held.title,
                episode: held.episode,
                profile_id: scope.profile().to_string(),
                url: attempt.url.clone(),
                total_bytes: grant.total_bytes,
                sha256: grant.sha256.clone(),
                expires_at_ms,
            },
        )
        .ok_or(PlayError::Refused)
    }

    /// Look up the stream URL behind `attempt_id` in this session's play and dispatch a validated
    /// background staleness check to the finder (never blocks the caller).
    pub fn report_invalid_attempt_soon(&self, id: &str, scope: &ProfileScope, attempt_id: &str) {
        self.report_invalid_for(
            id,
            &owner_of(scope),
            scope.session().to_string().as_bytes(),
            attempt_id,
        );
    }

    /// Same as [`Play::report_invalid_attempt_soon`] for a visitor play (`ACCOUNTS_REQUIRED=false`).
    pub fn report_invalid_attempt_soon_visitor(&self, id: &str, attempt_id: &str) {
        self.report_invalid_for(id, VISITOR_OWNER, id.as_bytes(), attempt_id);
    }

    fn report_invalid_for(&self, id: &str, owner: &str, hash_seed: &[u8], attempt_id: &str) {
        let Ok(held) = self.session_for(id, owner) else {
            return;
        };
        let Some(attempt) = held.attempts.get(attempt_id).cloned() else {
            return;
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let session_hash: String = Sha256::digest(hash_seed)
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect();
        let finder = Arc::clone(&self.finder);
        let title = held.title;
        let episode = held.episode;
        handle.spawn(async move {
            finder
                .report_invalid_attempt(&session_hash, title, episode.as_ref(), &attempt.url)
                .await;
        });
    }

    /// Check that a play belongs to this session and profile.
    ///
    /// Every caller of this is a device saying something about a play it is in the middle of, so
    /// it also says the stream is alive. The beat is sent off to run on its own: the slot it
    /// keeps fresh is worth nothing if a lost write can cost a viewer their playback, and
    /// [`Play::beat`] is the same work for a caller that can wait for it.
    ///
    /// # Errors
    /// `Unknown` otherwise.
    pub fn check(
        &self,
        id: &str,
        scope: &ProfileScope,
    ) -> Result<(TitleKey, Option<EpisodeRef>), PlayError> {
        let held = self.session(id, scope)?;
        self.beat_soon(id, scope);
        Ok((held.title, held.episode))
    }

    /// Check that a play belongs to a visitor (`ACCOUNTS_REQUIRED=false`).
    ///
    /// # Errors
    /// `Unknown` otherwise.
    pub fn check_visitor(&self, id: &str) -> Result<(TitleKey, Option<EpisodeRef>), PlayError> {
        let held = self.session_for(id, VISITOR_OWNER)?;
        Ok((held.title, held.episode))
    }

    /// This play is still running, so its stream keeps its slot.
    ///
    /// # Errors
    /// `Unknown` for a play of another session or profile.
    pub async fn beat(&self, id: &str, scope: &ProfileScope) -> Result<(), PlayError> {
        self.session(id, scope)?;
        if let Some(streams) = &self.streams {
            streams.beat(Self::stream_key(scope), id).await;
        }
        Ok(())
    }

    /// The beat of [`Play::check`], on whatever runtime the caller is on. Nothing without one,
    /// and nothing with the limit off.
    fn beat_soon(&self, id: &str, scope: &ProfileScope) {
        let Some(streams) = self.streams.clone() else {
            return;
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (key, id) = (Self::stream_key(scope), id.to_owned());
        handle.spawn(async move { streams.beat(key, &id).await });
    }

    /// How many streams this account has running, for a test or an operator's count.
    pub async fn live_streams(&self, scope: &ProfileScope) -> u32 {
        match &self.streams {
            Some(streams) => streams.live(scope.account()).await,
            None => 0,
        }
    }

    /// Health of the configured finder endpoints.
    pub async fn finder_health(&self) -> Vec<FinderStatus> {
        self.finder.health().await
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    use contract::finder::{FindAnswer, FindOutcome, FoundSource};
    use contract::play::{AttemptKind, PlayRequest};
    use contract::{TitleKey, TitleKind};
    use server_accounts::{Door, MemoryStore, ProfileScope, StepUpMethod, new_account_id};
    use server_catalog::sample::{sample_trust, write_sample};
    use server_catalog::{DataSet, DataSlot};
    use server_domain::limits::DEFAULT_LIMITS;
    use server_domain::{AccountId, AccountStore, ManualClock, NewAccount};
    use server_library::{Library, LibraryStore, MemoryLibrary};
    use server_rules::Viewer;

    use super::{Play, PlayAsk, PlayError};
    use crate::finder::MemoryFinder;
    use crate::streams::{MemoryStreamStore, STREAM_STALE_S};

    /// The sample set, built once for every test in this file.
    fn data() -> Arc<DataSet> {
        static SET: OnceLock<Arc<DataSet>> = OnceLock::new();
        SET.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("server_play_gate_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("sample folder");
            let manifest = write_sample(&dir);
            DataSlot::open(&manifest, sample_trust())
                .expect("sample set")
                .load()
        })
        .clone()
    }

    /// A finder that answers every call with one source.
    fn finder() -> Arc<MemoryFinder> {
        Arc::new(MemoryFinder::default())
    }

    fn answer() -> FindAnswer {
        FindAnswer {
            outcome: FindOutcome::Found,
            sources: vec![FoundSource {
                url: String::from("https://host.example/1.m3u8"),
                kind: AttemptKind::Hls,
                group: String::from("a-provider"),
                headers: std::collections::BTreeMap::new(),
                verified: true,
                container: None,
                height: None,
                audio: Vec::new(),
                key_system: None,
                ttl_s: None,
                cache_scope: None,
            }],
            job: None,
        }
    }

    /// A door on an empty store, and one account on it.
    async fn account() -> (Door, AccountId) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let clock = Arc::new(ManualClock::new(1_700_000_000_000));
        let store: Arc<dyn AccountStore> = Arc::new(MemoryStore::default());
        let door = Door::new(store, clock, DEFAULT_LIMITS);
        let id = NEXT.fetch_add(1, Ordering::SeqCst);
        let account = NewAccount {
            id: new_account_id(),
            email: format!("a{id}@b.test"),
            first_name: String::from("Ada"),
            last_name: String::from("L"),
        };
        door.create_account(&account).await.expect("an account");
        (door, account.id)
    }

    /// One more device of this account, signed in and on its main profile.
    async fn device(door: &Door, account: AccountId) -> ProfileScope {
        let (_, tokens) = door
            .open_session(account, "a-device", StepUpMethod::Password)
            .await
            .expect("a session");
        let member = door.member(&tokens.access).await.expect("a member");
        let main = door.profiles(&member).await.expect("profiles").remove(0);
        door.enter_profile(&member, main.id, None)
            .await
            .expect("the profile");
        let member = door.member(&tokens.access).await.expect("a member");
        door.scope(&member).await.expect("a scope")
    }

    fn library() -> Library {
        let books: Arc<dyn LibraryStore> = Arc::new(Arc::new(MemoryLibrary::default()));
        Library::new(books, Arc::new(ManualClock::new(1_700_000_000_000)))
    }

    fn ask() -> PlayAsk {
        PlayAsk {
            start_at_ms: None,
            request: PlayRequest {
                title: TitleKey::new(TitleKind::Movie, 100).expect("a title"),
                episode: None,
            },
            card: None,
            budget_ms: None,
            embeds: false,
            drm: false,
            drm_cert: false,
            host_penalties: BTreeMap::new(),
        }
    }

    /// Start a play on this gate for this device, and give back its play id.
    async fn start(gate: &Play, scope: &ProfileScope) -> Result<String, PlayError> {
        let set = data();
        let viewer = Viewer::of_parts(
            scope.age_limit(),
            scope.maturity(),
            scope.kind(),
            scope.blocked_names(),
        )
        .expect("a viewer");
        gate.play(&set, &viewer, scope, &library(), ask())
            .await
            .map(|answer| answer.wire().play_id.clone())
    }

    fn gate_with(store: Arc<MemoryStreamStore>, max: u32) -> Play {
        let found = finder();
        for _ in 0..8 {
            found.push(answer());
        }
        Play::new(found).limiting(store, max)
    }

    #[tokio::test]
    async fn overlapping_follow_ups_read_successive_continuations() {
        use std::future::{Future, poll_fn};
        use std::task::Poll;

        use crate::finder::{Finder, FinderError, FinderJob, FinderReply};
        use contract::finder::FindRequest;

        #[derive(Default)]
        struct StagedFinder {
            saw_first: tokio::sync::Notify,
            release_first: tokio::sync::Notify,
            calls: std::sync::Mutex<Vec<String>>,
        }

        #[async_trait::async_trait]
        impl Finder for StagedFinder {
            async fn find(&self, _: &FindRequest) -> Result<FinderReply, FinderError> {
                let mut answer = answer();
                answer.job = Some("first".into());
                Ok(answer.into())
            }

            async fn rest(&self, job: &FinderJob) -> Result<FinderReply, FinderError> {
                let job = job.opaque_id().unwrap();
                self.calls.lock().unwrap().push(job.to_owned());
                let mut answer = answer();
                if job == "first" {
                    self.saw_first.notify_one();
                    self.release_first.notified().await;
                    answer.job = Some("second".into());
                }
                Ok(answer.into())
            }
        }

        let finder = Arc::new(StagedFinder::default());
        let gate = Play::new(finder.clone());
        let (door, account) = account().await;
        let scope = device(&door, account).await;
        let id = start(&gate, &scope).await.unwrap();
        let set = data();
        let viewer = Viewer::of_parts(
            scope.age_limit(),
            scope.maturity(),
            scope.kind(),
            scope.blocked_names(),
        )
        .unwrap();
        let first = gate.more(&set, &viewer, &scope, &id);
        let overlap = async {
            finder.saw_first.notified().await;
            let mut second = std::pin::pin!(gate.more(&set, &viewer, &scope, &id));
            assert!(poll_fn(|cx| Poll::Ready(second.as_mut().poll(cx).is_pending())).await);
            assert_eq!(*finder.calls.lock().unwrap(), ["first"]);
            finder.release_first.notify_one();
            second.await.unwrap()
        };
        let (first, second) = tokio::join!(first, overlap);
        assert!(first.unwrap().more);
        assert!(!second.more);
        assert_eq!(*finder.calls.lock().unwrap(), ["first", "second"]);

        let id = start(&gate, &scope).await.unwrap();
        let pending = gate.more(&set, &viewer, &scope, &id);
        let remove = async {
            finder.saw_first.notified().await;
            gate.sessions.invalidate(&id);
            finder.release_first.notify_one();
        };
        let (pending, ()) = tokio::join!(pending, remove);
        assert!(matches!(pending, Err(PlayError::Unknown)));
        assert!(gate.session(&id, &scope).is_err());
    }

    #[tokio::test]
    async fn a_third_stream_is_refused_where_two_are_allowed() {
        let store = Arc::new(MemoryStreamStore::new());
        let gate = gate_with(store, 2);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        let three = device(&door, account).await;
        assert!(start(&gate, &one).await.is_ok());
        assert!(start(&gate, &two).await.is_ok());
        assert_eq!(start(&gate, &three).await, Err(PlayError::TooMany));
        assert_eq!(gate.live_streams(&one).await, 2);
    }

    #[tokio::test]
    async fn a_stream_that_stopped_beating_stops_counting() {
        let store = Arc::new(MemoryStreamStore::new());
        let gate = gate_with(store.clone(), 2);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        let three = device(&door, account).await;
        let playing = start(&gate, &one).await.expect("a play");
        assert!(start(&gate, &two).await.is_ok());
        assert_eq!(start(&gate, &three).await, Err(PlayError::TooMany));
        // One keeps playing and says so; two is a device that lost power.
        let stale_ms = u64::from(STREAM_STALE_S) * 1000;
        for _ in 0..4 {
            store.advance_ms(stale_ms / 2);
            gate.beat(&playing, &one).await.expect("a beat");
        }
        assert_eq!(gate.live_streams(&one).await, 1, "only the one beating");
        assert!(
            start(&gate, &three).await.is_ok(),
            "the dead stream must not hold its slot for ever"
        );
    }

    #[tokio::test]
    async fn the_count_is_shared_between_two_servers() {
        let store = Arc::new(MemoryStreamStore::new());
        // Two gates, each with its own `moka` cache of plays, over one store.
        let first = gate_with(store.clone(), 2);
        let second = gate_with(store, 2);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        let three = device(&door, account).await;
        assert!(start(&first, &one).await.is_ok());
        assert!(start(&second, &two).await.is_ok());
        assert_eq!(
            start(&first, &three).await,
            Err(PlayError::TooMany),
            "the second server's play must count against the first"
        );
    }

    /// The same two servers with a store each, which is what a count held in this process would
    /// be. The third play is let through, so the refusal above came from the shared store and
    /// not from anything else in the test.
    #[tokio::test]
    async fn a_count_per_server_would_let_the_third_stream_through() {
        let first = gate_with(Arc::new(MemoryStreamStore::new()), 2);
        let second = gate_with(Arc::new(MemoryStreamStore::new()), 2);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        let three = device(&door, account).await;
        assert!(start(&first, &one).await.is_ok());
        assert!(start(&second, &two).await.is_ok());
        assert!(start(&first, &three).await.is_ok());
    }

    #[tokio::test]
    async fn a_play_that_found_no_source_gives_its_slot_back() {
        let store = Arc::new(MemoryStreamStore::new());
        let gate = Play::new(finder()).limiting(store, 1);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        assert_eq!(start(&gate, &one).await, Err(PlayError::NoSource));
        assert_eq!(gate.live_streams(&one).await, 0);
        assert_eq!(start(&gate, &two).await, Err(PlayError::NoSource));
    }

    /// A finder that fails gives the slot back, and so does a request that runs out of time, or is
    /// hung up on, while the finder is still looking.
    #[tokio::test]
    async fn a_play_that_failed_or_was_cut_short_gives_its_slot_back() {
        use crate::finder::{Finder, FinderError, FinderJob, FinderReply};
        use contract::finder::FindRequest;

        struct NeverFinds;

        #[async_trait::async_trait]
        impl Finder for NeverFinds {
            async fn find(&self, _: &FindRequest) -> Result<FinderReply, FinderError> {
                std::future::pending().await
            }
            async fn rest(&self, _: &FinderJob) -> Result<FinderReply, FinderError> {
                std::future::pending().await
            }
        }

        let (door, account) = account().await;
        let one = device(&door, account).await;
        let down = finder();
        down.down.store(true, Ordering::SeqCst);
        let gate = Play::new(down).limiting(Arc::new(MemoryStreamStore::new()), 1);
        assert_eq!(start(&gate, &one).await, Err(PlayError::NoFinder));
        assert_eq!(gate.live_streams(&one).await, 0);

        let gate = Play::new(Arc::new(NeverFinds));
        let gate = gate.limiting(Arc::new(MemoryStreamStore::new()), 1);
        let mut cut = Box::pin(start(&gate, &one));
        let soon = std::time::Duration::from_millis(20);
        assert!(tokio::time::timeout(soon, &mut cut).await.is_err());
        assert_eq!(gate.live_streams(&one).await, 1, "held while it looks");
        drop(cut);
        tokio::time::sleep(soon).await;
        assert_eq!(gate.live_streams(&one).await, 0);
    }

    #[tokio::test]
    async fn with_no_store_nothing_is_counted() {
        let gate = {
            let found = finder();
            for _ in 0..4 {
                found.push(answer());
            }
            Play::new(found)
        };
        let (door, account) = account().await;
        let one = device(&door, account).await;
        let two = device(&door, account).await;
        let three = device(&door, account).await;
        assert!(start(&gate, &one).await.is_ok());
        assert!(start(&gate, &two).await.is_ok());
        assert!(start(&gate, &three).await.is_ok());
        assert_eq!(gate.live_streams(&one).await, 0);
    }

    #[tokio::test]
    async fn capability_filtered_protected_sources_return_no_source_and_release_slot() {
        use contract::driver::KeySystem;

        let store = Arc::new(MemoryStreamStore::new());
        let found = finder();
        let mut protected = FoundSource {
            url: String::from("https://host.example/protected.mpd"),
            kind: AttemptKind::Dash,
            group: String::from("a-provider"),
            headers: std::collections::BTreeMap::new(),
            verified: true,
            container: Some(String::from("fmp4")),
            height: Some(1080),
            audio: Vec::new(),
            key_system: Some(KeySystem::Widevine),
            ttl_s: None,
            cache_scope: None,
        };
        found.push(FindAnswer {
            outcome: FindOutcome::Found,
            sources: vec![protected.clone()],
            job: None,
        });
        protected.key_system = None;
        protected.kind = AttemptKind::Hls;
        protected.url = String::from("https://host.example/clear.m3u8");
        protected.container = None;
        found.push(FindAnswer {
            outcome: FindOutcome::Found,
            sources: vec![protected],
            job: None,
        });

        let gate = Play::new(found).limiting(store, 1);
        let (door, account) = account().await;
        let one = device(&door, account).await;
        assert_eq!(start(&gate, &one).await, Err(PlayError::NoSource));
        assert_eq!(gate.live_streams(&one).await, 0);
        assert!(start(&gate, &one).await.is_ok());
    }
}
