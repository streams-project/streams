//! Open routes: `/v1/hello`, `/v1/ready`, strings.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use contract::hello::{
    BrandValues, Features, Hello, Language, LanguageList, Limits, Ready, ServiceState, Strings,
    TextDirection,
};
use moka::sync::Cache;

use crate::answer::{Keep, PreEncodedResponse, encode_precompressed, send, send_cached_slice};
use crate::error::{ApiError, ApiResult};
use crate::guard::wire_range;
use crate::live::LiveValues;
use crate::state::{AppState, Shared};

/// Seconds a client may keep hello.
const HELLO_TTL_S: u32 = 300;

/// The key that makes a strings file a language, and names it in itself.
const LANGUAGE_NAME: &str = "language.name";

/// The key in a language's own file that says which way it runs: `rtl` or `ltr`.
const LANGUAGE_DIR: &str = "language.dir";

/// The file every other language falls back to.
const FALLBACK_LANGUAGE: &str = "en";

fn limits(state: &AppState) -> Limits {
    let values = state
        .door
        .as_ref()
        .map_or(server_domain::limits::DEFAULT_LIMITS, |door| *door.limits());
    Limits {
        profiles_max: values.profiles_max,
        profile_name_max: values.profile_name_max,
        pin_digits: values.pin_digits,
        password_min: values.password_min,
        step_up_s: values.step_up_s,
        phone_digits_min: values.phone_digits_min,
        phone_digits_max: values.phone_digits_max,
        blocked_title_max: values.blocked_name_max,
        blocked_titles_max: values.blocked_names_max,
        name_max: values.name_max,
        handle_min: values.handle_min,
        handle_max: values.handle_max,
        code_digits: values.code_digits,
        code_valid_s: values.code_valid_s,
        command_batch_max: values.command_batch_max,
    }
}

/// The first answer a client reads.
#[must_use]
pub fn hello_value(state: &AppState) -> Hello {
    let live = LiveValues::clone(&state.live.look());
    let visitor = (!state.config.accounts_required)
        .then_some(state.config.visitor_tier)
        .flatten();
    Hello {
        contract: wire_range(),
        client_min: live.client_min,
        features: Features {
            accounts_required: state.config.accounts_required,
            games: live.games,
            clips: live.clips,
            original_audio: live.original_audio,
            visitor_tier: visitor.map(|tier| tier.as_str().to_owned()),
        },
        limits: limits(state),
        playback: live.playback && state.config.playback_ready(),
        killed_builds: live.killed_builds,
        rollouts: live.rollouts,
        moved: live.moved,
        start_deadline_ms: live.start_deadline_ms,
        brand: BrandValues {
            name: state.config.brand_name.clone(),
            support_email: state.config.support_email.clone(),
        },
        ttl_s: HELLO_TTL_S,
    }
}

/// `GET /v1/hello`.
pub async fn hello(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    static CACHE: OnceLock<Cache<u64, PreEncodedResponse>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(64)
            .time_to_live(Duration::from_secs(u64::from(HELLO_TTL_S)))
            .build()
    });
    let value = hello_value(&state);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.contract.min.hash(&mut hasher);
    value.contract.max.hash(&mut hasher);
    if !value.client_min.is_empty() {
        format!("{:?}", value.client_min).hash(&mut hasher);
    }
    value.features.accounts_required.hash(&mut hasher);
    value.features.games.hash(&mut hasher);
    value.features.clips.hash(&mut hasher);
    value.features.original_audio.hash(&mut hasher);
    value.features.visitor_tier.hash(&mut hasher);
    value.playback.hash(&mut hasher);
    value.killed_builds.hash(&mut hasher);
    if !value.rollouts.is_empty() {
        format!("{:?}", value.rollouts).hash(&mut hasher);
    }
    if !value.moved.is_empty() {
        format!("{:?}", value.moved).hash(&mut hasher);
    }
    if !value.start_deadline_ms.is_empty() {
        format!("{:?}", value.start_deadline_ms).hash(&mut hasher);
    }
    value.brand.name.hash(&mut hasher);
    value.brand.support_email.hash(&mut hasher);
    let limits = &value.limits;
    [
        limits.profiles_max,
        limits.profile_name_max,
        limits.pin_digits,
        limits.password_min,
        limits.step_up_s,
        limits.phone_digits_min,
        limits.phone_digits_max,
        limits.blocked_title_max,
        limits.blocked_titles_max,
        limits.name_max,
        limits.handle_min,
        limits.handle_max,
        limits.code_digits,
        limits.code_valid_s,
        limits.command_batch_max,
    ]
    .hash(&mut hasher);
    let key = hasher.finish();
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELLO_TTL_S),
        ));
    }
    let slice = encode_precompressed(&value).await?;
    cache.insert(key, slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELLO_TTL_S),
    ))
}

/// The state of the index: ready, building (the exact scan serves), or no data at all.
fn index_state(state: &AppState) -> ServiceState {
    match &state.data {
        None => ServiceState::Down,
        Some(slot) if slot.load().index_healthy() => ServiceState::Ready,
        Some(_) => ServiceState::Degraded,
    }
}

/// `/v1/ready`: plain state words only, so an outsider reads no provider or meter.
#[must_use]
pub fn ready_value(state: &AppState) -> Ready {
    let data = state.data.as_ref().map(|slot| slot.load());
    let now = state.clock.now_ms();
    let (data_hash, data_age_s) = data.map_or((String::new(), 0), |set| {
        let age_ms = now.saturating_sub(set.manifest.built_at_ms);
        (set.data_hash.clone(), age_ms / 1000)
    });
    Ready {
        build: state.config.build.clone(),
        data_hash,
        data_age_s,
        index: index_state(state),
        finder: if state.config.playback_ready() {
            ServiceState::Ready
        } else {
            ServiceState::Down
        },
    }
}

/// `GET /v1/ready`. Always 200 while the process answers, so warming is told apart from broken.
pub async fn ready(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    send(&headers, &ready_value(&state), Keep::Never)
}

/// True for a language code this route will open as a file.
fn plain_lang(lang: &str) -> bool {
    (2..=12).contains(&lang.len()) && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The text of one file, if it is there and readable.
fn read_texts(dir: &std::path::Path, lang: &str) -> Option<BTreeMap<String, String>> {
    let bytes = std::fs::read(dir.join(format!("{lang}.json"))).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Which way a language runs, from its own file (never from English): left to right unless it says `rtl`.
fn direction_in(texts: &BTreeMap<String, String>) -> TextDirection {
    if texts.get(LANGUAGE_DIR).is_some_and(|dir| dir == "rtl") {
        TextDirection::Rtl
    } else {
        TextDirection::Ltr
    }
}

/// True when this server has text for the language.
pub fn has_language(state: &Shared, code: &str) -> bool {
    plain_lang(code)
        && state
            .config
            .strings_dir
            .as_deref()
            .and_then(|dir| read_texts(dir, code))
            .is_some_and(|texts| texts.contains_key(LANGUAGE_NAME))
}

/// `GET /v1/languages`: a file in the strings folder is a language, named in itself.
pub async fn languages(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    static CACHE: OnceLock<Cache<PathBuf, PreEncodedResponse>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(64)
            .time_to_live(Duration::from_secs(u64::from(HELLO_TTL_S)))
            .build()
    });
    let dir = state
        .config
        .strings_dir
        .as_ref()
        .ok_or_else(|| ApiError::off("strings"))?;
    if let Some(slice) = cache.get(dir) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELLO_TTL_S),
        ));
    }
    let entries = std::fs::read_dir(dir).map_err(|_| ApiError::off("strings"))?;
    let mut languages = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(code) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !plain_lang(code) || path.extension().is_none_or(|end| end != "json") {
            continue;
        }
        let Some(mut texts) = read_texts(dir, code) else {
            continue;
        };
        let dir = direction_in(&texts);
        if let Some(name) = texts.remove(LANGUAGE_NAME) {
            languages.push(Language {
                code: code.to_owned(),
                name,
                dir,
            });
        }
    }
    languages.sort_by_key(|language| language.name.to_lowercase());
    let slice = encode_precompressed(&LanguageList { languages }).await?;
    cache.insert(dir.clone(), slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELLO_TTL_S),
    ))
}

/// `GET /v1/strings/{lang}`: one file of text, with the brand filled in at render time. A word a
/// translation lacks comes back in English, so every family gets a whole set.
pub async fn strings(
    State(state): State<Shared>,
    Path(lang): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    static CACHE: OnceLock<Cache<(PathBuf, String), PreEncodedResponse>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(256)
            .time_to_live(Duration::from_secs(u64::from(HELLO_TTL_S)))
            .build()
    });
    let dir = state
        .config
        .strings_dir
        .as_ref()
        .ok_or_else(|| ApiError::off("strings"))?;
    if !plain_lang(&lang) {
        return Err(ApiError::not_found());
    }
    let key = (dir.clone(), lang.clone());
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELLO_TTL_S),
        ));
    }
    let asked = read_texts(dir, &lang).ok_or_else(ApiError::not_found)?;
    let way = direction_in(&asked);
    let mut texts = read_texts(dir, FALLBACK_LANGUAGE).unwrap_or_default();
    texts.extend(asked);
    let slice = encode_precompressed(&Strings {
        lang,
        dir: way,
        texts,
    })
    .await?;
    cache.insert(key, slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELLO_TTL_S),
    ))
}
