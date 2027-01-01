//! The one binary: `serve`, `migrate`, and `index build` for the index this server owns.

mod heard;

use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use server_accounts::mail::{HttpMail, MailSender};
use server_accounts::{
    BuiltInAuth, DEFAULT_MAX_STALENESS_MS, Door, KeptAccounts, KeyRing, MailPost,
    PgRevocationSyncSource, PgStore, PgWebAuthnStore, RevocationCache, SystemClock,
};
use server_api::{AppState, Config};
use server_cards::{Book, Service};
use server_catalog::{DataSlot, DataTrust};
use server_domain::limits::DEFAULT_LIMITS;
use server_library::{KeptLibrary, Library, PgLibrary};
use server_pages::Pages;
use server_play::{BatchedPlayLog, HttpFinder, OpenFilms, PgPlayLog, Play};
use server_rules::Tier;
use server_rules::answer::Images;
use sqlx::{Connection as _, Executor as _};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

/// The keys every command checks a set with. With `DATA_PUBLIC_KEYS` unset there is no key, so
/// every set is refused and nothing reads one unsigned.
fn data_trust(config: &Config) -> Result<DataTrust> {
    DataTrust::from_key_files(&config.data_keys)
        .context("DATA_PUBLIC_KEYS names the PEM keys a data set is signed with")
}

/// Memory for what was read of the viewers' libraries: room for a few thousand people at once.
const LIBRARY_KEPT_BYTES: u64 = 48 * 1024 * 1024;

fn open_data(config: &Config) -> Option<Arc<DataSlot>> {
    let manifest = config.data_manifest.as_deref()?;
    let trust = match data_trust(config) {
        Ok(trust) => trust,
        Err(error) => {
            warn!("Data signatures cannot be checked, titles stay off: {error:#}");
            return None;
        }
    };
    match DataSlot::open(manifest, trust) {
        Ok(slot) => Some(Arc::new(slot)),
        Err(error) => {
            warn!("Data set refused, titles stay off: {error}");
            None
        }
    }
}

/// The wide cards this server works out for titles the data set chose none for.
fn open_cards(config: &Config) -> Option<Arc<Book>> {
    let lists = config.card_lists_address.as_deref()?;
    let token = config.card_lists_token.as_deref()?;
    match Service::new(lists, token, config.image_base.as_deref()?) {
        Ok(service) => Some(Book::open(service, config.cards_file.clone())),
        Err(error) => {
            warn!("Cards are off: {error}");
            None
        }
    }
}

/// A connection unused this long may have been closed by whatever sits on the way.
const ASK_AFTER: Duration = Duration::from_secs(30);

/// `me` is the name this server's writes go by.
async fn connect_pool(url: &str, me: &str, config: &Config) -> Result<sqlx::PgPool> {
    let options: sqlx::postgres::PgConnectOptions =
        url.parse().context("DATABASE_URL is not an address")?;
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(config.db_max_connections())
        .acquire_timeout(config.db_acquire_timeout())
        .idle_timeout(config.db_idle_timeout())
        // A connection that was just in use is taken as it is. One that sat still is asked first.
        .test_before_acquire(false)
        .before_acquire(|connection, about| {
            Box::pin(
                async move { Ok(about.idle_for < ASK_AFTER || connection.ping().await.is_ok()) },
            )
        })
        // Every statement here is written once and finds its rows by key, so one plan serves all
        // its uses. Left to itself the database plans the larger ones anew each time, which costs
        // several times what running them does.
        .after_connect(|connection, _| {
            Box::pin(async move {
                let one_plan = "set plan_cache_mode = force_generic_plan";
                connection.execute(one_plan).await.map(|_| ())
            })
        })
        .connect_with(options.application_name(me))
        .await
        .context("the database did not answer")
}

async fn open_accounts(config: &Config) -> Result<Option<(Door, Library, sqlx::PgPool)>> {
    let Some(url) = &config.database_url else {
        return Ok(None);
    };
    let me = format!("server-{}", server_accounts::new_session_id().0.simple());
    let pool = connect_pool(url, &me, config).await?;
    let store = Arc::new(KeptAccounts::new(Arc::new(PgStore::new(pool.clone()))));
    let books = Arc::new(KeptLibrary::new(
        Arc::new(PgLibrary::new(pool.clone())),
        LIBRARY_KEPT_BYTES,
    ));
    let heard = heard::Heard {
        me,
        accounts: store.clone(),
        library: books.clone(),
    };
    heard.follow(pool.clone());
    let clock = Arc::new(SystemClock);
    let site = config.site_address.clone().unwrap_or_default();
    let post = MailPost {
        mail: open_mail(config)?,
        name: config.brand_name.clone(),
        help_email: config.support_email.clone(),
        help_url: config.help_address.clone().unwrap_or_else(|| site.clone()),
        site_url: site,
    };
    let door = Door::new(store, clock.clone(), DEFAULT_LIMITS)
        .with_auth(Arc::new(BuiltInAuth::new(pool.clone(), Arc::new(post))));
    Ok(Some((door, Library::new(books, clock), pool)))
}

fn open_play(config: &Config) -> Result<Option<Play>> {
    if !config.playback_ready() {
        return Ok(None);
    }
    let (addresses, token) = config
        .finder_token
        .as_deref()
        .map_or((&[][..], ""), |token| {
            (config.finder_urls.as_slice(), token)
        });
    let mut finder =
        HttpFinder::new(addresses, token).context("the finder client did not build")?;
    if let Some(path) = &config.open_films_path {
        let films = match std::fs::read_to_string(path) {
            Ok(text) => OpenFilms::from_json(&text).unwrap_or_else(|_| {
                warn!("Open Films list is invalid; check JSON, licences and media addresses");
                OpenFilms::default()
            }),
            Err(err) => {
                warn!(kind = ?err.kind(), "Open Films list is unavailable");
                OpenFilms::default()
            }
        };
        finder = finder.with_open_films(films);
    }
    // Simultaneous stream limiting stays off by default: this app has no paid tiers, does not proxy
    // video bytes, and `PlayError::TooMany` / heartbeat / stop-release are not wired end to end.
    Ok(Some(Play::new(Arc::new(finder))))
}

fn open_mail(config: &Config) -> Result<Option<Arc<dyn MailSender>>> {
    let (Some(address), Some(token), Some(sender)) = (
        &config.mail_address,
        &config.mail_token,
        &config.mail_sender,
    ) else {
        return Ok(None);
    };
    let mail = HttpMail::new(address, token, sender).map_err(|error| anyhow!("{error}"))?;
    Ok(Some(Arc::new(mail)))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

async fn serve(config: Config) -> Result<()> {
    for off in &config.off {
        warn!("Off: {} ({})", off.feature, off.reason);
    }
    let Some(listen) = config.listen.clone() else {
        bail!("SERVER_LISTEN is not set, so there is nothing to listen on");
    };
    let data = open_data(&config);
    let (door, library, pool) = match open_accounts(&config).await? {
        Some((door, library, pool)) => (Some(door), Some(library), Some(pool)),
        None => (None, None, None),
    };
    let play = open_play(&config)?;
    let mail = open_mail(&config)?;
    if let Ok(raw) = std::env::var("STREAMS_SQLITE_MMAP_BYTES")
        && let Ok(bytes) = raw.trim().parse::<u64>()
    {
        server_catalog::sqlite::set_configured_mmap_bytes(bytes);
    }
    if let Ok(raw) = std::env::var("STREAMS_GAMES_ENABLED") {
        server_pages::set_games_enabled_default(matches!(
            raw.trim(),
            "1" | "true" | "TRUE" | "yes" | "on"
        ));
    }
    if let Ok(raw) = std::env::var("FINDER_HEDGE_MS")
        && let Ok(ms) = raw.trim().parse::<u64>()
    {
        server_play::set_default_hedge_ms(ms);
    }
    let web_root = config.web_root.clone();
    let cards = open_cards(&config);
    let mut state = AppState::new(config, door, data, library);
    if let Some(cards) = cards {
        state.with_cards(cards);
    }
    let sync_source = pool
        .as_ref()
        .map(|p| Arc::new(PgRevocationSyncSource::new(p.clone())));
    if let Some(p) = &pool {
        state.with_webauthn(Arc::new(PgWebAuthnStore::new(p.clone())));
    }
    if let Some(sync) = &sync_source {
        state.with_revocation_sync(sync.clone());
    }
    if let Ok(rp_id) = std::env::var("WEBAUTHN_RP_ID")
        && !rp_id.trim().is_empty()
    {
        state.with_webauthn_rp_id(rp_id.trim());
    }
    let mut revocation_sync_task = None;
    if let Ok(secret) = std::env::var("HYBRID_TOKEN_SECRET")
        && !secret.trim().is_empty()
    {
        let key_id = std::env::var("HYBRID_TOKEN_KEY_ID")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| String::from("k1"));
        let ring = Arc::new(KeyRing::from_secret_bytes(key_id, secret.as_bytes()));
        let cache = Arc::new(RevocationCache::new_unprimed(DEFAULT_MAX_STALENESS_MS));
        if let Some(sync) = &sync_source {
            if let Err(err) = cache
                .bootstrap_from_store(sync.as_ref(), state.clock.now_ms())
                .await
            {
                warn!("RevocationCache cold-start bootstrap failed (failing closed): {err}");
            }
            revocation_sync_task = Some((cache.clone(), sync.clone(), state.clock.clone()));
        }
        state.with_hybrid_auth(ring, cache);
    }
    let batched_log = pool.map(|p| {
        let log = Arc::new(BatchedPlayLog::new(Arc::new(PgPlayLog::new(p))));
        state.keep_play_log(log.clone());
        log
    });
    state.play = play;
    state.mail = mail;
    let state = Arc::new(state);
    if let Some((cache, sync, clock)) = revocation_sync_task {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(
                DEFAULT_MAX_STALENESS_MS / 2,
            ));
            interval.tick().await;
            loop {
                interval.tick().await;
                let _ = cache
                    .refresh_from_store(sync.as_ref(), clock.now_ms())
                    .await;
            }
        });
    }
    if let Some(set) = state.data.as_ref().map(|slot| slot.load()) {
        // Nobody is let in before the pages can be made. The index may take minutes the first time,
        // so that one does not hold the door.
        state.pages.ready(&set);
        server_api::jobs::cards_ahead(&state, &set);
        let state = state.clone();
        tokio::task::spawn_blocking(move || server_api::jobs::ready_index(&state, &set));
    }
    server_api::jobs::start(&state);
    let pictures = state.config.image_base.clone();
    let app = server_api::router(state);
    let app = match web_root {
        Some(root) => server_api::site::with_site(app, Path::new(&root), pictures.as_deref()),
        None => app,
    };
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    info!("Listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    if let Some(log) = batched_log {
        log.shutdown().await;
    }
    Ok(())
}

/// Bring the database up to this build. The chain only goes forward, and each file leaves the
/// previous release working.
async fn migrate(config: &Config) -> Result<()> {
    let url = config
        .database_url
        .as_deref()
        .context("DATABASE_URL is not set")?;
    let pool = connect_pool(url, "migrate", config).await?;
    sqlx::migrate!("../../migrations").run(&pool).await?;
    info!("Migrated");
    Ok(())
}

/// Print how every genre page stands for each tier: `check pages`.
fn check_pages(config: &Config) -> Result<()> {
    let manifest = config
        .data_manifest
        .as_deref()
        .context("DATA_MANIFEST is not set")?;
    let slot = DataSlot::open(manifest, data_trust(config)?)?;
    let set = slot.load();
    let pages = Pages::new(Images::new(None));
    let mut out = std::io::stdout().lock();
    for tier in Tier::ALL.into_iter().rev() {
        for line in pages.check_pages(&set, tier) {
            writeln!(
                out,
                "{} {} {} cap={} {}",
                tier.as_str(),
                line.surface,
                line.id,
                line.cap,
                if line.offered { "offered" } else { "too thin" }
            )?;
        }
    }
    Ok(())
}

fn build_index(config: &Config) -> Result<()> {
    let manifest = config
        .data_manifest
        .as_deref()
        .context("DATA_MANIFEST is not set")?;
    let path = config
        .index_path
        .as_deref()
        .context("INDEX_PATH is not set")?;
    let slot = DataSlot::open(manifest, data_trust(config)?)?;
    let set = slot.load();
    set.build_index(Path::new(path))?;
    info!("Index built");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let config = Config::from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if !config.invalid_limits.is_empty() {
        bail!(
            "invalid concurrency settings: {}",
            config.invalid_limits.join(", ")
        );
    }
    if matches!(words.as_slice(), ["--check-config"]) {
        let listen = config
            .listen
            .as_deref()
            .context("SERVER_LISTEN is required")?;
        let valid_host = listen.rsplit_once(':').is_some_and(|(host, port)| {
            !host.is_empty()
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                && port.parse::<u16>().is_ok()
        });
        if listen.parse::<SocketAddr>().is_err() && !valid_host {
            bail!("invalid SERVER_LISTEN");
        }
        if config.data_manifest.is_some() && config.data_keys.is_empty() {
            bail!("DATA_MANIFEST needs DATA_PUBLIC_KEYS");
        }
        let needs_finder_token = !config.finder_urls.is_empty() || !config.subtitle_urls.is_empty();
        if needs_finder_token != config.finder_token.is_some() {
            bail!("FINDER_URLS or SUBTITLE_URLS must be configured together with FINDER_TOKEN");
        }
        writeln!(
            std::io::stdout().lock(),
            "Static configuration checked. No connections or files opened for validation."
        )?;
        return Ok(());
    }
    if let Some(threads) = config.rayon_threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .context("could not initialize the Rayon pool")?;
    }
    if let Some(permits) = config.bcrypt_concurrency {
        server_accounts::configure_bcrypt(permits)
            .map_err(|_| anyhow!("bcrypt budget already initialized"))?;
    }
    match words.as_slice() {
        [] | ["serve"] => serve(config).await,
        ["migrate"] => migrate(&config).await,
        ["index", "build"] => build_index(&config),
        ["check", "pages"] => check_pages(&config),
        _ => bail!("use: server [serve | migrate | index build | check pages | --check-config]"),
    }
}
