//! What every request shares.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arc_swap::ArcSwapOption;
use contract::client::DeviceClass;
use contract::screen::ScreenName;
use moka::sync::Cache;
use server_accounts::mail::MailSender;
use server_accounts::{
    DEFAULT_ACCESS_TTL_MS, Door, HybridClaims, KeyRing, Member, MemoryWebAuthnStore, ProfileScope,
    RevocationCache, RevocationSyncSource, SystemClock, WebAuthnStore,
};
use server_catalog::DataSlot;
use server_domain::session::IssuedTokens;
use server_domain::{AccountId, Clock, DoorError, Meter, ProfileId, SessionId};
use server_help::Help;
use server_library::Library;
use server_pages::Pages;
use server_play::{Drm, HttpDrm, HttpSubtitles, Play, PlayLog, Subtitles, host_penalties_from};
use server_rules::Tier;
use server_rules::answer::Images;
use tokio::sync::Semaphore;

use crate::answer::CachedSlice;
use crate::config::Config;
use crate::deadline;
use crate::error::ApiResult;
use crate::live::LiveFile;
use crate::metrics::RouteMetrics;
use crate::pressed::Pressed;
use crate::reuse::Reuse;

/// Calls per minute from one address, before any token lookup.
const CALLS_PER_MINUTE: u32 = 600;
/// Longest time one request may take.
pub const REQUEST_DEADLINE_MS: u64 = 15_000;
/// How long cached host reachability penalties stay fresh before SWR refresh.
const HOST_PENALTIES_TTL: Duration = Duration::from_secs(60);
/// Maximum stale-while-revalidate serving window for host penalties.
const HOST_PENALTIES_STALE_TTL: Duration = Duration::from_secs(300);
/// Minimum interval between debounced SWR refreshes after `invalidate_host_penalties`.
const HOST_PENALTIES_DEBOUNCE: Duration = Duration::from_secs(5);
/// Maximum cached anonymous browse slices and their TTL.
const BROWSE_CACHE_MAX: u64 = 512;
const BROWSE_CACHE_TTL: Duration = Duration::from_secs(30);
/// Maximum cached `ht1`-verified profile scopes and their TTL.
const SCOPE_CACHE_MAX: u64 = 16_384;
const SCOPE_CACHE_TTL: Duration = Duration::from_secs(60);

/// Epoch-validated [`ProfileScope`] + [`Member`] cached for zero-DB `ht1` authenticated reads.
#[derive(Clone, Debug)]
pub(crate) struct CachedScope {
    pub member: Member,
    pub scope: ProfileScope,
}

#[derive(Clone, Debug)]
struct PenaltySnapshot {
    fetched_at: Instant,
    penalties: Arc<BTreeMap<String, u8>>,
}

/// Cache key for immutable anonymous/public browse page slices (never used for signed-in profiles).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BrowseSliceKey {
    pub screen: ScreenName,
    pub genre: Option<String>,
    pub tier: Tier,
    pub class: DeviceClass,
    pub compact_cards: bool,
    pub language: String,
    pub data_hash: String,
    pub blocked_hash: u64,
}

/// The state behind the router.
pub struct AppState {
    pub config: Config,
    pub clock: Arc<dyn Clock>,
    /// Off with no database.
    pub door: Option<Door>,
    /// Off with no manifest.
    pub data: Option<Arc<DataSlot>>,
    /// Off with no database.
    pub library: Option<Library>,
    pub pages: Pages,
    /// Off with no help folder.
    pub help: Option<Help>,
    /// Off with no finder.
    pub play: Option<Play>,
    /// Off with no database. Private on purpose: the only way to it from a handler is
    /// [`AppState::log_of_no_one`], and nothing it reaches takes a profile, an account or a
    /// session. Set it with [`AppState::keep_play_log`].
    play_log: Option<Arc<dyn PlayLog>>,
    /// Cached host penalties derived from today's anonymous reachability rollup (wait-free reads).
    host_penalties_cache: Arc<ArcSwapOption<PenaltySnapshot>>,
    host_penalties_dirty: Arc<AtomicBool>,
    host_penalties_refreshing: Arc<AtomicBool>,
    host_penalties_last_inval_refresh: Arc<std::sync::Mutex<Option<Instant>>>,
    /// Bounded `DataSlot`-versioned cache for immutable anonymous browse page slices.
    pub(crate) browse_cache: Cache<BrowseSliceKey, CachedSlice>,
    /// Whole answers of signed in viewers, used again while nothing they were made from moved.
    pub reuse: Reuse,
    /// Compressed bodies by what they hold.
    pub(crate) pressed: Pressed,
    /// Bounded, epoch-keyed `ProfileScope` cache for zero-DB `ht1` authenticated requests.
    pub(crate) scope_cache: Cache<(AccountId, ProfileId, SessionId, u64), CachedScope>,
    /// Bounded mapping from `SessionId` -> `(AccountId, ProfileId, permission_epoch)` for `ht1`
    /// tokens signed prior to `POST /v1/profiles/{id}/enter`.
    pub(crate) session_profiles: Cache<SessionId, (AccountId, ProfileId, u64)>,
    /// Off with no subtitle source.
    pub subtitles: Option<Subtitles>,
    /// Off with no DRM licence server.
    pub drm: Option<Drm>,
    /// Off with no mail provider.
    pub mail: Option<Arc<dyn MailSender>>,
    pub live: LiveFile,
    pub images: Images,
    pub calls: Meter,
    pub in_flight: Arc<Semaphore>,
    /// Lock-free per-route-group request, 5xx error, and latency-bucket counters.
    pub metrics: Arc<RouteMetrics>,
    /// Page work running at once. The rest wait, so page work cannot take every thread.
    pub page_work: Arc<Semaphore>,
    pub deadline_ms: u64,
    /// Optional hybrid signed `ht1` access tokens + edge `ArcSwap` revocation cache.
    pub hybrid_auth: Option<(Arc<KeyRing>, Arc<RevocationCache>)>,
    /// Authoritative revocation sync source used on fail-closed DB checks and epoch bumps.
    pub revocation_sync: Option<Arc<dyn RevocationSyncSource>>,
    /// WebAuthn passkeys and challenge store (in-memory default, PostgreSQL in `server`).
    pub webauthn: Arc<dyn WebAuthnStore>,
    /// Relying Party ID expected on passkey registration/login ceremonies.
    pub webauthn_rp_id: String,
}

impl AppState {
    /// State from settings, with the parts the settings opened.
    #[must_use]
    pub fn new(
        config: Config,
        door: Option<Door>,
        data: Option<Arc<DataSlot>>,
        library: Option<Library>,
    ) -> Self {
        let subtitles = subtitle_urls_and_token(&config)
            .and_then(|(urls, token)| HttpSubtitles::from_urls(urls, token).ok())
            .map(|source| Subtitles::new(Arc::new(source)));
        let drm = config.drm_license_address.as_deref().and_then(|license| {
            match HttpDrm::new(
                license,
                config.drm_cert_address.as_deref(),
                config.drm_token.as_deref(),
            ) {
                Ok(source) => Some(Drm::new(Arc::new(source))),
                Err(error) => {
                    tracing::warn!("drm is off: {error}");
                    None
                }
            }
        });
        let live = LiveFile::new(config.live_settings.clone());
        let mut sizes = server_rules::answer::ImageSizes::default();
        if let Some(s) = &config.image_size_poster {
            sizes.poster = s.clone();
        }
        if let Some(s) = &config.image_size_backdrop {
            sizes.backdrop = s.clone();
        }
        if let Some(s) = &config.image_size_still {
            sizes.still = s.clone();
        }
        if let Some(s) = &config.image_size_logo {
            sizes.logo = s.clone();
        }
        if let Some(s) = &config.image_size_avatar {
            sizes.avatar = s.clone();
        }
        if let Some(s) = &config.image_sizes_tile {
            let sizes_said = s.split(',').map(str::trim);
            sizes.tile = sizes_said
                .filter(|size| !size.is_empty())
                .map(str::to_owned)
                .collect();
        }
        let images = Images::with_options(
            config.image_base.as_deref(),
            config.image_base_art.as_deref(),
            &sizes,
        );
        let brand = config.brand_name.clone();
        let help = config
            .help_dir
            .as_deref()
            .and_then(|dir| match Help::open(dir) {
                Ok(help) => Some(help),
                Err(error) => {
                    tracing::warn!("help is off: {error}");
                    None
                }
            });
        // Every language's words for the pages, from the same folder `/v1/strings` reads.
        let books = Arc::new(config.strings_dir.as_deref().map_or_else(
            server_pages::words::Books::default,
            server_pages::words::Books::read,
        ));
        let max_in_flight = config.max_in_flight_requests();
        Self {
            help,
            config,
            clock: Arc::new(SystemClock),
            door,
            data,
            library,
            pages: Pages::new(images.clone())
                .speaking_from(books)
                .branded(&brand),
            play: None,
            play_log: None,
            host_penalties_cache: Arc::new(ArcSwapOption::from(None)),
            host_penalties_dirty: Arc::new(AtomicBool::new(false)),
            host_penalties_refreshing: Arc::new(AtomicBool::new(false)),
            host_penalties_last_inval_refresh: Arc::new(std::sync::Mutex::new(None)),
            browse_cache: Cache::builder()
                .max_capacity(BROWSE_CACHE_MAX)
                .time_to_live(BROWSE_CACHE_TTL)
                .build(),
            reuse: Reuse::default(),
            pressed: Pressed::default(),
            scope_cache: Cache::builder()
                .max_capacity(SCOPE_CACHE_MAX)
                .time_to_live(SCOPE_CACHE_TTL)
                .build(),
            session_profiles: Cache::builder()
                .max_capacity(SCOPE_CACHE_MAX)
                .time_to_live(SCOPE_CACHE_TTL)
                .build(),
            subtitles,
            drm,
            mail: None,
            live,
            images,
            calls: Meter::new(CALLS_PER_MINUTE),
            in_flight: Arc::new(Semaphore::new(max_in_flight)),
            metrics: Arc::new(RouteMetrics::default()),
            page_work: Arc::new(Semaphore::new(page_workers())),
            deadline_ms: REQUEST_DEADLINE_MS,
            hybrid_auth: None,
            revocation_sync: None,
            webauthn: Arc::new(MemoryWebAuthnStore::default()),
            webauthn_rp_id: String::from("localhost"),
        }
    }
}

impl AppState {
    /// Keep playback telemetry in this log.
    pub fn keep_play_log(&mut self, log: Arc<dyn PlayLog>) {
        self.play_log = Some(log);
        self.invalidate_host_penalties();
    }

    /// Mark the cached host penalties snapshot dirty for debounced SWR refresh without dropping
    /// the current `ArcSwap` snapshot on the hot read path.
    pub fn invalidate_host_penalties(&self) {
        self.host_penalties_dirty.store(true, Ordering::Release);
    }

    async fn refresh_host_penalties_from(&self, log: &Arc<dyn PlayLog>) -> BTreeMap<String, u8> {
        let summaries = log
            .health_summary(server_play::health::day_of(self.clock.now_ms()))
            .await;
        let penalties = host_penalties_from(&summaries);
        let snap = Arc::new(PenaltySnapshot {
            fetched_at: Instant::now(),
            penalties: Arc::new(penalties.clone()),
        });
        self.host_penalties_cache.store(Some(snap));
        self.host_penalties_dirty.store(false, Ordering::Release);
        penalties
    }

    /// Lock-free host-failure penalties computed from today's anonymous reachability summary,
    /// served via `ArcSwap` with debounced stale-while-revalidate refresh.
    pub async fn host_penalties(&self) -> BTreeMap<String, u8> {
        let current = self.host_penalties_cache.load();
        if let Some(snap) = current.as_ref() {
            let age = snap.fetched_at.elapsed();
            let dirty = self.host_penalties_dirty.load(Ordering::Acquire);
            if age < HOST_PENALTIES_TTL && !dirty {
                return (*snap.penalties).clone();
            }
            if dirty {
                let can_refresh_now = self
                    .host_penalties_last_inval_refresh
                    .lock()
                    .ok()
                    .is_some_and(|g| g.is_none_or(|at| at.elapsed() >= HOST_PENALTIES_DEBOUNCE));
                if can_refresh_now && let Some(log) = self.log_of_no_one().cloned() {
                    if let Ok(mut g) = self.host_penalties_last_inval_refresh.lock() {
                        *g = Some(Instant::now());
                    }
                    return self.refresh_host_penalties_from(&log).await;
                }
                return (*snap.penalties).clone();
            }
            if age < HOST_PENALTIES_STALE_TTL {
                if let Some(log) = self.log_of_no_one().cloned()
                    && self
                        .host_penalties_refreshing
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    let cache = Arc::clone(&self.host_penalties_cache);
                    let dirty_flag = Arc::clone(&self.host_penalties_dirty);
                    let refreshing_flag = Arc::clone(&self.host_penalties_refreshing);
                    let day = server_play::health::day_of(self.clock.now_ms());
                    if let Ok(handle) = tokio::runtime::Handle::try_current() {
                        handle.spawn(async move {
                            let summaries = log.health_summary(day).await;
                            let penalties = host_penalties_from(&summaries);
                            cache.store(Some(Arc::new(PenaltySnapshot {
                                fetched_at: Instant::now(),
                                penalties: Arc::new(penalties),
                            })));
                            dirty_flag.store(false, Ordering::Release);
                            refreshing_flag.store(false, Ordering::Release);
                        });
                    } else {
                        self.host_penalties_refreshing
                            .store(false, Ordering::Release);
                    }
                }
                return (*snap.penalties).clone();
            }
        }
        let Some(log) = self.log_of_no_one().cloned() else {
            return BTreeMap::new();
        };
        self.refresh_host_penalties_from(&log).await
    }

    /// The log for what names no person: playback health by client class and host, a client's
    /// fault report, and the hourly prune. There is no other way to the log, and nothing it
    /// reaches has a parameter a profile, an account or a session could be passed through.
    #[must_use]
    pub(crate) fn log_of_no_one(&self) -> Option<&Arc<dyn PlayLog>> {
        self.play_log.as_ref()
    }

    /// Enable hybrid `ht1` signed access tokens backed by `ring` and `cache`.
    pub fn with_hybrid_auth(&mut self, ring: Arc<KeyRing>, cache: Arc<RevocationCache>) {
        self.hybrid_auth = Some((ring, cache));
    }

    /// Attach an authoritative revocation sync source for DB-backed fail-closed checks and epoch bumps.
    pub fn with_revocation_sync(&mut self, sync: Arc<dyn RevocationSyncSource>) {
        self.revocation_sync = Some(sync);
    }

    /// Replace the WebAuthn credential/challenge store.
    pub fn with_webauthn(&mut self, store: Arc<dyn WebAuthnStore>) {
        self.webauthn = store;
    }

    /// Override the Relying Party ID used for passkey challenges.
    pub fn with_webauthn_rp_id(&mut self, rp_id: impl Into<String>) {
        self.webauthn_rp_id = rp_id.into();
    }

    /// Replace `issued.access` with a signed `ht1` token when hybrid auth is enabled.
    pub async fn mint_access_if_hybrid(
        &self,
        session: SessionId,
        account: AccountId,
        profile: Option<ProfileId>,
        client_ip: Option<IpAddr>,
        issued: &mut IssuedTokens,
    ) {
        let Some((ring, cache)) = &self.hybrid_auth else {
            return;
        };
        let epoch = match &self.revocation_sync {
            Some(sync) => sync
                .account_epoch(account)
                .await
                .unwrap_or_else(|_| cache.account_epoch(account)),
            None => cache.account_epoch(account),
        };
        let now = self.clock.now_ms();
        let mut claims =
            HybridClaims::new(session, account, profile, epoch, now, ring.active_key_id());
        if let Some(ip) = client_ip {
            claims = claims.with_client_ip(ip);
        }
        if let Ok(token) = ring.sign(&claims) {
            issued.access = token;
            issued.expires_in = u32::try_from(DEFAULT_ACCESS_TTL_MS / 1000).unwrap_or(300);
        }
    }

    /// Refuse this session from here on with no read at all. Every other server, and this one
    /// after a restart, refuses it because its row is gone.
    pub fn revoke_session_now(&self, session: SessionId) {
        if let Some((_, cache)) = &self.hybrid_auth {
            cache.revoke_session(session, self.clock.now_ms());
        }
        self.invalidate_session_scope(session);
    }

    /// Look up the last cached active profile for `session` if it belongs to `(account, epoch)`.
    #[must_use]
    pub fn cached_session_profile(
        &self,
        session: SessionId,
        account: AccountId,
        epoch: u64,
    ) -> Option<ProfileId> {
        self.session_profiles
            .get(&session)
            .filter(|(a, _, e)| *a == account && *e == epoch)
            .map(|(_, p, _)| p)
    }

    /// Look up the last cached active profile for `session` belonging to `account` across epochs.
    #[must_use]
    pub fn cached_session_profile_for_account(
        &self,
        session: SessionId,
        account: AccountId,
    ) -> Option<ProfileId> {
        self.session_profiles
            .get(&session)
            .filter(|(a, _, _)| *a == account)
            .map(|(_, p, _)| p)
    }

    pub(crate) fn cached_profile_scope(
        &self,
        account: AccountId,
        profile: ProfileId,
        session: SessionId,
        epoch: u64,
    ) -> Option<CachedScope> {
        self.scope_cache.get(&(account, profile, session, epoch))
    }

    pub(crate) fn store_profile_scope(
        &self,
        session: SessionId,
        account: AccountId,
        epoch: u64,
        member: Member,
        scope: ProfileScope,
    ) {
        let profile = scope.profile();
        self.session_profiles
            .insert(session, (account, profile, epoch));
        self.scope_cache.insert(
            (account, profile, session, epoch),
            CachedScope { member, scope },
        );
    }

    /// Evict any cached `ProfileScope` for `session` (called on `enter`, `set_consent`, sign-out).
    pub fn invalidate_session_scope(&self, session: SessionId) {
        if let Some((account, profile, epoch)) = self.session_profiles.get(&session) {
            self.scope_cache
                .invalidate(&(account, profile, session, epoch));
        }
        self.session_profiles.invalidate(&session);
    }

    /// Make every signed token of this account lapse now, so its devices ask for one that was
    /// made after the change.
    ///
    /// # Errors
    /// Busy, when the database did not take it: only this server would know then, so the change
    /// is not reported as done.
    pub async fn bump_account_epoch_now(&self, account: AccountId) -> ApiResult<()> {
        let Some((_, cache)) = &self.hybrid_auth else {
            return Ok(());
        };
        let next = match &self.revocation_sync {
            Some(sync) => {
                deadline::store(async {
                    let bumped = sync.bump_account_epoch(account).await;
                    bumped.map_err(|_| DoorError::Unavailable { retry_after_s: 2 })
                })
                .await?
            }
            None => cache.account_epoch(account).saturating_add(1),
        };
        cache.bump_account_epoch(account, next, self.clock.now_ms());
        Ok(())
    }

    /// Verify `claims.permission_epoch` against the authoritative sync source on fail-closed DB checks.
    ///
    /// # Errors
    /// Returns `DoorError::Unavailable` if sync lookup fails, or `DoorError::Unauthorized` if revoked.
    pub async fn check_db_epoch_ok(&self, claims: &HybridClaims) -> Result<(), DoorError> {
        if let Some(sync) = &self.revocation_sync {
            let db_epoch = sync
                .account_epoch(claims.account_id)
                .await
                .map_err(|_| DoorError::Unavailable { retry_after_s: 2 })?;
            if claims.permission_epoch < db_epoch {
                return Err(DoorError::Unauthorized);
            }
        }
        Ok(())
    }
}

/// Page builds at once: the machine's threads, less one for everything else.
fn page_workers() -> usize {
    std::thread::available_parallelism().map_or(2, |count| count.get().saturating_sub(1).max(1))
}

/// The handle routes receive.
pub type Shared = Arc<AppState>;

fn subtitle_urls_and_token(config: &Config) -> Option<(&[String], &str)> {
    if config.subtitle_urls.is_empty() {
        return None;
    }
    Some((
        config.subtitle_urls.as_slice(),
        config.finder_token.as_deref()?,
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use contract::driver::ErrorClass;
    use contract::play::{PlayEvent, PlayEventName};
    use server_play::MemoryPlayLog;
    use server_play::health::{day_of, fold};

    use super::*;

    #[tokio::test]
    async fn arcswap_penalty_cache_serves_swr_after_invalidation_and_benchmark_reads() {
        let log = Arc::new(MemoryPlayLog::default());
        let fail_events: Vec<PlayEvent> = (0..6)
            .map(|_| PlayEvent {
                name: PlayEventName::Failure,
                at_ms: 0,
                attempt: Some(String::from("a1")),
                first_frame_ms: None,
                failure: Some(ErrorClass::Segment),
                host: Some(String::from("flaky.example")),
                rung: None,
            })
            .collect();
        for ev in fail_events {
            log.health(&fold("web", day_of(SystemClock.now_ms()), &[ev]))
                .await;
        }

        let mut state = AppState::new(Config::default(), None, None, None);
        state.keep_play_log(log);

        // Cold load populates ArcSwap.
        let p1 = state.host_penalties().await;
        assert_eq!(p1.get("flaky.example"), Some(&1));

        // First invalidation updates the ArcSwap snapshot; subsequent rapid invalidations within
        // the debounce window keep serving the ArcSwap snapshot lock-free (SWR, no thrashing).
        state.invalidate_host_penalties();
        assert!(state.host_penalties_cache.load().is_some());
        let p2 = state.host_penalties().await;
        assert_eq!(p2.get("flaky.example"), Some(&1));

        state.invalidate_host_penalties();
        assert!(state.host_penalties_cache.load().is_some());
        let p3 = state.host_penalties().await;
        assert_eq!(p3.get("flaky.example"), Some(&1));

        // Microbenchmark: measure lock-free ArcSwap load vs Mutex lock+clone over 20k reads.
        let iters = 20_000usize;
        let t_arc = Instant::now();
        let mut sum_arc = 0usize;
        for _ in 0..iters {
            if let Some(snap) = state.host_penalties_cache.load().as_ref() {
                sum_arc += snap.penalties.len();
            }
        }
        let arc_ns = t_arc.elapsed().as_nanos() / iters as u128;

        let mutex_cache = Mutex::new(Some((Instant::now(), p1)));
        let t_mtx = Instant::now();
        let mut sum_mtx = 0usize;
        for _ in 0..iters {
            if let Ok(guard) = mutex_cache.lock()
                && let Some((_, map)) = guard.as_ref()
            {
                sum_mtx += map.len();
            }
        }
        let mtx_ns = t_mtx.elapsed().as_nanos() / iters as u128;

        assert_eq!(sum_arc, sum_mtx);
        eprintln!(
            "BENCH host_penalties_read iters={iters} arcswap_ns_per_op={arc_ns} mutex_ns_per_op={mtx_ns}"
        );
    }
}
