//! Settings. Each one is optional: a missing setting turns its feature off, the server says so at
//! start and in `/v1/ready`, and nothing else stops. No address, name or key is built in.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use server_rules::Tier;

/// Every setting the server reads, with what a missing one turns off. The loader reads no name
/// this table leaves out, and a test fails on any that is only in one of the two.
pub const SETTINGS: &[(&str, &str)] = &[
    (
        "SERVER_LISTEN",
        "The address to bind. Without it the server does not listen.",
    ),
    (
        "DATA_MANIFEST",
        "Path of the data manifest. Without it titles, pages and search are off.",
    ),
    (
        "DATA_PUBLIC_KEYS",
        "Comma separated paths of the PEM keys that sign a data set. Without them no set can be \
         checked, so titles, pages and search are off.",
    ),
    (
        "INDEX_PATH",
        "Path of the index file. Without it pages use the exact scan.",
    ),
    (
        "DATABASE_URL",
        "Postgres address. Without it accounts, library and play are off.",
    ),
    (
        "DATABASE_MAX_CONNECTIONS",
        "Maximum Postgres connections in the pool. Without it the default 32 applies.",
    ),
    (
        "DATABASE_ACQUIRE_TIMEOUT_MS",
        "Database pool acquire timeout in milliseconds. Without it the default 3000 applies.",
    ),
    (
        "DATABASE_IDLE_TIMEOUT_S",
        "Database pool idle connection timeout in seconds. Without it the default 300 applies.",
    ),
    (
        "IMAGE_BASE",
        "Base address of images. Without it tiles carry no images.",
    ),
    (
        "IMAGE_BASE_ART",
        "Base address for gate art. Without it art defaults to w1280 of IMAGE_BASE.",
    ),
    (
        "IMAGE_SIZE_POSTER",
        "Size of posters. Without it posters use w342.",
    ),
    (
        "IMAGE_SIZE_BACKDROP",
        "Size of backdrops. Without it backdrops use w1280.",
    ),
    (
        "IMAGE_SIZES_TILE",
        "Narrower sizes a tile's backdrop is offered in, or the word none. Without it w780,w500.",
    ),
    (
        "IMAGE_SIZE_STILL",
        "Size of stills. Without it stills use w300.",
    ),
    (
        "IMAGE_SIZE_LOGO",
        "Size of logos. Without it logos use w500.",
    ),
    (
        "IMAGE_SIZE_AVATAR",
        "Size of avatars. Without it avatars use w185.",
    ),
    (
        "CARD_LISTS_ADDRESS",
        "Address of the service that lists a title's pictures and drawn names by the title's number. \
         Without it only titles the data set chose a wide card for have one.",
    ),
    (
        "CARD_LISTS_TOKEN",
        "Read token of that service. Without it no card is worked out.",
    ),
    (
        "CARDS_FILE",
        "File the worked out cards are kept in. Without it they are worked out again after a start.",
    ),
    (
        "FINDER_URLS",
        "Comma separated addresses for remote finders. Without them only local sources are used.",
    ),
    (
        "FINDER_TOKEN",
        "Service token for remote finders. Without it remote discovery is off.",
    ),
    (
        "OPEN_FILMS_FILE",
        "Operator JSON list for Open Films. Without it local Open Films discovery is off.",
    ),
    (
        "WEB_ROOT",
        "Folder of the built website. Without it this server answers the API only.",
    ),
    (
        "SITE_ADDRESS",
        "Public address of this site, used in mail links and the device page. Without it device \
         sign in is off.",
    ),
    (
        "MAIL_HOOK_SECRET",
        "Shared secret of the mail hook. Without it mail is off.",
    ),
    (
        "MAIL_ADDRESS",
        "Address of the mail provider. Without it mail is off.",
    ),
    (
        "MAIL_TOKEN",
        "Service token of the mail provider. Without it mail is off.",
    ),
    (
        "MAIL_SENDER",
        "The sender address mail goes out as. Without it mail is off.",
    ),
    (
        "HELP_ADDRESS",
        "Address of the help pages. Without it help links are left out.",
    ),
    (
        "BRAND_NAME",
        "The name shown to viewers. Without it the name is empty.",
    ),
    (
        "SUPPORT_EMAIL",
        "The contact shown to viewers. Without it the contact is empty.",
    ),
    (
        "VISITOR_TIER",
        "Age tier of signed out viewers: U, PG, 12 or 15. Without it public titles are off.",
    ),
    (
        "ACCOUNTS_REQUIRED",
        "Set to false, with a visitor tier, to let visitors browse. Without it accounts stay \
         required.",
    ),
    (
        "LIVE_SETTINGS",
        "Path of the live settings file. Without it the defaults apply.",
    ),
    (
        "STRINGS_DIR",
        "Folder of interface text as <lang>.json. Without it strings are off.",
    ),
    (
        "HELP_DIR",
        "Folder of help text as <lang>.json. Without it help is off.",
    ),
    (
        "SUBTITLE_URL",
        "Address of a subtitle program, called with FINDER_TOKEN. Without it SUBTITLE_URLS is used or subtitle files are off.",
    ),
    (
        "SUBTITLE_URLS",
        "Comma separated subtitle program addresses, called with FINDER_TOKEN. Without them SUBTITLE_URL is checked and otherwise subtitle files are off.",
    ),
    (
        "DRM_ENABLED",
        "false turns DRM off. Without it DRM is on when DRM_LICENSE_ADDRESS is set.",
    ),
    (
        "DRM_LICENSE_ADDRESS",
        "Address of the DRM licence service. Without it DRM key delivery is off.",
    ),
    (
        "DRM_CERT_ADDRESS",
        "Address of the DRM service certificate. Without it certificate delivery is off.",
    ),
    (
        "DRM_TOKEN",
        "Bearer token for the DRM service. Without it DRM requests carry no token.",
    ),
    (
        "CLIENT_ADDRESS_HEADER",
        "The one header the front proxy sets. Without it the peer address is used.",
    ),
    (
        "BUILD_ID",
        "The build shown in errors and ready. Without it the crate version is used.",
    ),
    (
        "OPERATOR_TOKEN",
        "Bearer token for operator routes. Without it the operator page is off.",
    ),
    (
        "STREAMS_RAYON_THREADS",
        "Rayon workers for catalogue and page work (1 to 256). Without it Rayon selects its usual pool size.",
    ),
    (
        "STREAMS_BCRYPT_CONCURRENCY",
        "Parallel password and PIN operations (1 to 64). Without it four operations may run at once.",
    ),
    (
        "MAX_IN_FLIGHT_REQUESTS",
        "Maximum concurrent HTTP requests admitted by the backpressure limiter. Without it up to 256 concurrent requests are allowed.",
    ),
    (
        "DEV_JSON",
        "Set to true to allow JSON inspection on /v1/* routes. Without it /v1/* routes speak protobuf only.",
    ),
];

/// One feature the server could not turn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Off {
    pub feature: &'static str,
    pub reason: String,
}

/// What the server starts with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub listen: Option<String>,
    pub data_manifest: Option<PathBuf>,
    pub data_keys: Vec<PathBuf>,
    pub index_path: Option<PathBuf>,
    pub database_url: Option<String>,
    pub db_max_connections: Option<u32>,
    pub db_acquire_timeout_ms: Option<u64>,
    pub db_idle_timeout_s: Option<u64>,
    pub image_base: Option<String>,
    pub image_base_art: Option<String>,
    pub image_size_poster: Option<String>,
    pub image_size_backdrop: Option<String>,
    pub image_sizes_tile: Option<String>,
    pub image_size_still: Option<String>,
    pub image_size_logo: Option<String>,
    pub image_size_avatar: Option<String>,
    pub card_lists_address: Option<String>,
    pub card_lists_token: Option<String>,
    pub cards_file: Option<PathBuf>,
    pub finder_urls: Vec<String>,
    pub finder_token: Option<String>,
    pub open_films_path: Option<PathBuf>,
    /// First subtitle program, kept for callers expecting one address. Off without any.
    pub subtitle_url: Option<String>,
    /// Subtitle programs queried in parallel. Off when empty.
    pub subtitle_urls: Vec<String>,
    pub drm_license_address: Option<String>,
    pub drm_cert_address: Option<String>,
    pub drm_token: Option<String>,
    pub site_address: Option<String>,
    pub web_root: Option<String>,
    pub mail_hook_secret: Option<String>,
    pub mail_address: Option<String>,
    pub mail_token: Option<String>,
    pub mail_sender: Option<String>,
    pub help_address: Option<String>,
    pub brand_name: String,
    pub support_email: String,
    pub visitor_tier: Option<Tier>,
    pub accounts_required: bool,
    pub live_settings: Option<PathBuf>,
    pub strings_dir: Option<PathBuf>,
    pub help_dir: Option<PathBuf>,
    pub address_header: Option<String>,
    pub build: String,
    pub operator_token: Option<String>,
    pub max_in_flight_requests: Option<usize>,
    pub rayon_threads: Option<usize>,
    pub bcrypt_concurrency: Option<usize>,
    pub invalid_limits: Vec<&'static str>,
    /// Allow JSON inspection on `/v1/*` routes (off by default; decision 82, D7).
    pub dev_json: bool,
    /// Features that are off, each with its reason.
    pub off: Vec<Off>,
}

/// Tier word of a visitor. An adult tier needs a person, so `18` is refused.
fn visitor_tier(word: &str) -> Option<Tier> {
    Tier::from_rating(word).filter(|tier| *tier != Tier::Adult)
}

impl Config {
    /// Read settings from a lookup, normally the environment. Values are never logged.
    #[must_use]
    pub fn read(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name: &str| {
            lookup(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let mut off = Vec::new();
        let mut note = |feature: &'static str, reason: &str| {
            off.push(Off {
                feature,
                reason: reason.to_owned(),
            });
        };
        let listen = value("SERVER_LISTEN");
        if listen.is_none() {
            note("listen", "SERVER_LISTEN is not set");
        }
        let data_manifest = value("DATA_MANIFEST").map(PathBuf::from);
        if data_manifest.is_none() {
            note("titles", "DATA_MANIFEST is not set");
        }
        let data_keys: Vec<PathBuf> = value("DATA_PUBLIC_KEYS")
            .map(|list| {
                list.split(',')
                    .map(|path| PathBuf::from(path.trim()))
                    .collect()
            })
            .unwrap_or_default();
        if data_keys.is_empty() {
            note(
                "titles",
                "DATA_PUBLIC_KEYS is not set, so no set can be checked and none is served",
            );
        }
        let index_path = value("INDEX_PATH").map(PathBuf::from);
        if index_path.is_none() {
            note("index", "INDEX_PATH is not set, pages use the exact scan");
        }
        let database_url = value("DATABASE_URL");
        if database_url.is_none() {
            note("accounts", "DATABASE_URL is not set");
        }
        let db_max_connections =
            value("DATABASE_MAX_CONNECTIONS").and_then(|v| v.parse::<u32>().ok());
        let db_acquire_timeout_ms =
            value("DATABASE_ACQUIRE_TIMEOUT_MS").and_then(|v| v.parse::<u64>().ok());
        let db_idle_timeout_s =
            value("DATABASE_IDLE_TIMEOUT_S").and_then(|v| v.parse::<u64>().ok());
        let mut invalid_limits = Vec::new();
        let mut limit = |name: &'static str, max: usize| {
            let raw = value(name)?;
            let parsed = raw.parse::<usize>().ok().filter(|n| (1..=max).contains(n));
            if parsed.is_none() {
                invalid_limits.push(name);
            }
            parsed
        };
        let max_in_flight_requests = limit("MAX_IN_FLIGHT_REQUESTS", 65_536);
        let rayon_threads = limit("STREAMS_RAYON_THREADS", 256);
        let bcrypt_concurrency = limit("STREAMS_BCRYPT_CONCURRENCY", 64);
        let image_base = value("IMAGE_BASE");
        if image_base.is_none() {
            note("images", "IMAGE_BASE is not set");
        }
        let image_base_art = value("IMAGE_BASE_ART");
        let image_size_poster = value("IMAGE_SIZE_POSTER");
        let image_size_backdrop = value("IMAGE_SIZE_BACKDROP");
        let image_sizes_tile = value("IMAGE_SIZES_TILE");
        let image_size_still = value("IMAGE_SIZE_STILL");
        let image_size_logo = value("IMAGE_SIZE_LOGO");
        let image_size_avatar = value("IMAGE_SIZE_AVATAR");
        let card_lists_address = value("CARD_LISTS_ADDRESS");
        let card_lists_token = value("CARD_LISTS_TOKEN");
        if card_lists_address.is_none() || card_lists_token.is_none() {
            note(
                "cards",
                "CARD_LISTS_ADDRESS or CARD_LISTS_TOKEN is not set, only the data set's cards are used",
            );
        }
        let cards_file = value("CARDS_FILE").map(PathBuf::from);
        let finder_urls: Vec<String> = value("FINDER_URLS")
            .map(|list| {
                list.split(',')
                    .map(|url| url.trim().to_owned())
                    .filter(|url| !url.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let finder_token = value("FINDER_TOKEN");
        let open_films_path = value("OPEN_FILMS_FILE").map(PathBuf::from);
        if open_films_path.is_none() && (finder_urls.is_empty() || finder_token.is_none()) {
            note(
                "playback",
                "no open films file or remote finder is configured",
            );
        }
        let web_root = value("WEB_ROOT");
        if web_root.is_none() {
            note("website", "WEB_ROOT is not set");
        }
        let site_address = value("SITE_ADDRESS");
        if site_address.is_none() {
            note("device sign in", "SITE_ADDRESS is not set");
        }
        let mail_hook_secret = value("MAIL_HOOK_SECRET");
        let mail_address = value("MAIL_ADDRESS");
        let mail_token = value("MAIL_TOKEN");
        let mail_sender = value("MAIL_SENDER");
        let mail_ready = mail_hook_secret.is_some()
            && mail_address.is_some()
            && mail_token.is_some()
            && mail_sender.is_some();
        if !mail_ready {
            note(
                "mail",
                "MAIL_HOOK_SECRET, MAIL_ADDRESS, MAIL_TOKEN or MAIL_SENDER is not set",
            );
        }
        let brand_name = value("BRAND_NAME").unwrap_or_default();
        if brand_name.is_empty() {
            note("brand", "BRAND_NAME is not set");
        }
        let support_email = value("SUPPORT_EMAIL").unwrap_or_default();
        if support_email.is_empty() {
            note("support", "SUPPORT_EMAIL is not set");
        }
        let tier_word = value("VISITOR_TIER");
        let visitor_tier = tier_word.as_deref().and_then(visitor_tier);
        if visitor_tier.is_none() {
            let reason = if tier_word.is_some() {
                "VISITOR_TIER must be U, PG, 12 or 15"
            } else {
                "VISITOR_TIER is not set"
            };
            note("public titles", reason);
        }
        let asked_open =
            value("ACCOUNTS_REQUIRED").is_some_and(|v| v.eq_ignore_ascii_case("false"));
        if asked_open && visitor_tier.is_none() {
            note("visitors", "ACCOUNTS_REQUIRED=false needs a visitor tier");
        }
        let live_settings = value("LIVE_SETTINGS").map(PathBuf::from);
        let subtitle_url_single = value("SUBTITLE_URL");
        let mut subtitle_urls: Vec<String> = value("SUBTITLE_URLS")
            .map(|list| {
                list.split(',')
                    .map(|url| url.trim().to_owned())
                    .filter(|url| !url.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if subtitle_urls.is_empty()
            && let Some(single) = subtitle_url_single
        {
            subtitle_urls.push(single);
        }
        let subtitle_url = subtitle_urls.first().cloned();
        // One switch for the whole feature, so it can be turned off without taking the address out.
        let drm_switched_off = value("DRM_ENABLED").as_deref() == Some("false");
        let drm_license_address = value("DRM_LICENSE_ADDRESS").filter(|_| !drm_switched_off);
        let drm_cert_address = value("DRM_CERT_ADDRESS");
        let drm_token = value("DRM_TOKEN");
        if drm_switched_off {
            note("drm", "DRM_ENABLED is false");
        } else if drm_license_address.is_none() {
            note("drm", "DRM_LICENSE_ADDRESS is not set");
        }
        let help_dir = value("HELP_DIR").map(PathBuf::from);
        if help_dir.is_none() {
            note("help", "HELP_DIR is not set");
        }
        let strings_dir = value("STRINGS_DIR").map(PathBuf::from);
        if strings_dir.is_none() {
            note("strings", "STRINGS_DIR is not set");
        }
        Self {
            listen,
            subtitle_url,
            subtitle_urls,
            drm_license_address,
            drm_cert_address,
            drm_token,
            data_manifest,
            data_keys,
            index_path,
            database_url,
            db_max_connections,
            db_acquire_timeout_ms,
            db_idle_timeout_s,
            image_base,
            image_base_art,
            image_size_poster,
            image_size_backdrop,
            image_sizes_tile,
            image_size_still,
            image_size_logo,
            image_size_avatar,
            card_lists_address,
            card_lists_token,
            cards_file,
            finder_urls,
            finder_token,
            open_films_path,
            site_address,
            web_root,
            mail_hook_secret,
            mail_address,
            mail_token,
            mail_sender,
            help_address: value("HELP_ADDRESS"),
            brand_name,
            support_email,
            visitor_tier,
            accounts_required: !(asked_open && visitor_tier.is_some()),
            live_settings,
            strings_dir,
            help_dir,
            address_header: value("CLIENT_ADDRESS_HEADER").map(|h| h.to_ascii_lowercase()),
            build: value("BUILD_ID").unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned()),
            operator_token: value("OPERATOR_TOKEN"),
            max_in_flight_requests,
            rayon_threads,
            bcrypt_concurrency,
            invalid_limits,
            dev_json: value("DEV_JSON").is_some_and(|v| v.eq_ignore_ascii_case("true")),
            off,
        }
    }

    /// Settings from the process environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self::read(|name| std::env::var(name).ok())
    }

    /// Settings from pairs, for tests and fixtures.
    #[must_use]
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        Self::read(|name| map.get(name).cloned())
    }

    /// Maximum Postgres connections for the pool (default `32`, clamped `[1, 256]`).
    #[must_use]
    pub fn db_max_connections(&self) -> u32 {
        self.db_max_connections.unwrap_or(32).clamp(1, 256)
    }

    /// Postgres pool acquire timeout (default `3000ms`, clamped `[100ms, 60s]`).
    #[must_use]
    pub fn db_acquire_timeout(&self) -> Duration {
        Duration::from_millis(
            self.db_acquire_timeout_ms
                .unwrap_or(3_000)
                .clamp(100, 60_000),
        )
    }

    /// Postgres pool idle connection timeout (default `300s`, clamped `[10s, 3600s]`).
    #[must_use]
    pub fn db_idle_timeout(&self) -> Duration {
        Duration::from_secs(self.db_idle_timeout_s.unwrap_or(300).clamp(10, 3_600))
    }

    /// Maximum concurrent HTTP requests before immediate load shedding (default `256`,
    /// clamped `[1, 65536]`).
    #[must_use]
    pub fn max_in_flight_requests(&self) -> usize {
        self.max_in_flight_requests.unwrap_or(256).clamp(1, 65_536)
    }

    /// True when playback has what it needs.
    #[must_use]
    pub fn playback_ready(&self) -> bool {
        self.open_films_path.is_some()
            || (!self.finder_urls.is_empty() && self.finder_token.is_some())
    }

    /// True when DRM licence delivery has a configured service address.
    #[must_use]
    pub fn drm_ready(&self) -> bool {
        self.drm_license_address.is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Every name the loader asks its lookup for, with the lookup answering nothing and then
    /// answering a value, so a name read only on one branch is still seen.
    fn names_read() -> BTreeSet<String> {
        let seen = std::cell::RefCell::new(BTreeSet::new());
        for answer in [None, Some("x")] {
            let _ = Config::read(|name| {
                seen.borrow_mut().insert(name.to_owned());
                answer.map(str::to_owned)
            });
        }
        seen.into_inner()
    }

    #[test]
    fn open_films_configures_playback_without_remote_credentials() {
        let config = Config::from_pairs(&[("OPEN_FILMS_FILE", "/operator/films.json")]);
        assert!(config.playback_ready());
        assert!(config.finder_urls.is_empty());
        assert!(config.finder_token.is_none());
        assert!(!config.off.iter().any(|off| off.feature == "playback"));
    }

    #[test]
    fn s213_the_table_lists_every_setting_the_loader_reads_and_no_other() {
        let read = names_read();
        let listed: BTreeSet<String> = SETTINGS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        let missing: Vec<&String> = read.difference(&listed).collect();
        assert!(
            missing.is_empty(),
            "the loader reads settings the table leaves out: {missing:?}"
        );
        let unread: Vec<&String> = listed.difference(&read).collect();
        assert!(
            unread.is_empty(),
            "the table lists settings the loader never reads: {unread:?}"
        );
        assert_eq!(
            listed.len(),
            SETTINGS.len(),
            "the table names a setting twice"
        );
        for (name, what) in SETTINGS {
            assert!(
                what.len() > 20 && what.contains("Without"),
                "{name} does not say what a missing value turns off"
            );
        }
    }

    #[test]
    fn drm_enabled_false_turns_drm_off_even_with_an_address() {
        let pairs = [
            ("DRM_LICENSE_ADDRESS", "https://drm.example/key"),
            ("DRM_ENABLED", "false"),
        ];
        let config = Config::from_pairs(&pairs);
        assert!(!config.drm_ready());
        assert!(config.off.iter().any(|off| off.feature == "drm"));
        let on = Config::from_pairs(&[pairs[0], ("DRM_ENABLED", "true")]);
        assert!(on.drm_ready());
    }

    #[test]
    fn s213_a_missing_setting_turns_its_feature_off_and_says_so() {
        let config = Config::from_pairs(&[]);
        let names: Vec<&str> = config.off.iter().map(|off| off.feature).collect();
        for feature in [
            "titles",
            "accounts",
            "images",
            "playback",
            "drm",
            "public titles",
            "brand",
        ] {
            assert!(names.contains(&feature), "{feature} is not reported off");
        }
        let with_drm = Config::from_pairs(&[("DRM_LICENSE_ADDRESS", "https://drm.example/key")]);
        assert!(with_drm.drm_ready());
        assert!(
            !with_drm.off.iter().any(|off| off.feature == "drm"),
            "drm should not be reported off when DRM_LICENSE_ADDRESS is set"
        );
        assert!(
            config.accounts_required,
            "S153: accounts stay required by default"
        );
        assert!(config.listen.is_none(), "no default address exists");
    }

    #[test]
    fn tmk14_only_a_stated_tier_opens_visitors_and_adult_is_never_one() {
        let open = Config::from_pairs(&[("ACCOUNTS_REQUIRED", "false")]);
        assert!(open.accounts_required, "no tier, so accounts stay required");
        let adult = Config::from_pairs(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "18")]);
        assert!(adult.accounts_required && adult.visitor_tier.is_none());
        let pg = Config::from_pairs(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "PG")]);
        assert!(!pg.accounts_required);
        assert_eq!(pg.visitor_tier, Some(Tier::OlderKids));
    }

    #[test]
    fn empty_values_count_as_missing() {
        let config = Config::from_pairs(&[("DATA_MANIFEST", "  "), ("FINDER_URLS", " , ")]);
        assert!(config.data_manifest.is_none());
        assert!(config.finder_urls.is_empty());
        assert!(!config.playback_ready());
    }

    #[test]
    fn subtitle_urls_supports_multiple_addresses_and_falls_back_to_single_url() {
        let multi = Config::from_pairs(&[(
            "SUBTITLE_URLS",
            " http://127.0.0.1:9001 , http://127.0.0.1:9002 ",
        )]);
        assert_eq!(
            multi.subtitle_urls,
            vec![
                String::from("http://127.0.0.1:9001"),
                String::from("http://127.0.0.1:9002"),
            ]
        );
        assert_eq!(multi.subtitle_url.as_deref(), Some("http://127.0.0.1:9001"));

        let fallback = Config::from_pairs(&[
            ("SUBTITLE_URLS", " , "),
            ("SUBTITLE_URL", "http://127.0.0.1:9003"),
        ]);
        assert_eq!(
            fallback.subtitle_urls,
            vec![String::from("http://127.0.0.1:9003")]
        );
        assert_eq!(
            fallback.subtitle_url.as_deref(),
            Some("http://127.0.0.1:9003")
        );
    }

    #[test]
    fn dev_json_defaults_to_false_and_enables_only_on_true() {
        assert!(!Config::from_pairs(&[]).dev_json);
        assert!(!Config::from_pairs(&[("DEV_JSON", "false")]).dev_json);
        assert!(!Config::from_pairs(&[("DEV_JSON", "1")]).dev_json);
        assert!(Config::from_pairs(&[("DEV_JSON", "true")]).dev_json);
        assert!(Config::from_pairs(&[("DEV_JSON", "TRUE")]).dev_json);
    }
}
