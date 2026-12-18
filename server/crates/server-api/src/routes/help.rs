//! Help. Open routes, so a person who cannot sign in can still read how to.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use moka::sync::Cache;
use serde::Deserialize;
use server_help::{Help, Named};

use crate::answer::{Keep, PreEncodedResponse, encode_precompressed, send, send_cached_slice};
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, Shared};

/// Seconds a client may keep a help page.
const HELP_TTL_S: u32 = 300;

/// The query of help routes.
#[derive(Debug, Deserialize)]
pub struct HelpQuery {
    lang: Option<String>,
    #[serde(default)]
    q: String,
}

fn library(state: &AppState) -> ApiResult<&Help> {
    state.help.as_ref().ok_or_else(|| ApiError::off("help"))
}

fn named(state: &AppState) -> Named<'_> {
    Named {
        brand: &state.config.brand_name,
        support_email: &state.config.support_email,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct HelpCacheKey {
    help_dir: Option<PathBuf>,
    kind: &'static str,
    target: String,
    lang: Option<String>,
    brand: String,
    support_email: String,
}

fn help_cache() -> &'static Cache<HelpCacheKey, PreEncodedResponse> {
    static CACHE: OnceLock<Cache<HelpCacheKey, PreEncodedResponse>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(512)
            .time_to_live(Duration::from_secs(u64::from(HELP_TTL_S)))
            .build()
    })
}

/// `GET /v1/help`.
pub async fn home(
    State(state): State<Shared>,
    Query(query): Query<HelpQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let help = library(&state)?;
    let key = HelpCacheKey {
        help_dir: state.config.help_dir.clone(),
        kind: "home",
        target: String::new(),
        lang: query.lang.clone(),
        brand: state.config.brand_name.clone(),
        support_email: state.config.support_email.clone(),
    };
    let cache = help_cache();
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELP_TTL_S),
        ));
    }
    let page = help
        .home(query.lang.as_deref(), named(&state))
        .ok_or_else(ApiError::not_found)?;
    let slice = encode_precompressed(&page).await?;
    cache.insert(key, slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELP_TTL_S),
    ))
}

/// `GET /v1/help/articles/{slug}`.
pub async fn article(
    State(state): State<Shared>,
    Path(slug): Path<String>,
    Query(query): Query<HelpQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let help = library(&state)?;
    let key = HelpCacheKey {
        help_dir: state.config.help_dir.clone(),
        kind: "article",
        target: slug.clone(),
        lang: query.lang.clone(),
        brand: state.config.brand_name.clone(),
        support_email: state.config.support_email.clone(),
    };
    let cache = help_cache();
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELP_TTL_S),
        ));
    }
    let page = help
        .article(&slug, query.lang.as_deref(), named(&state))
        .ok_or_else(ApiError::not_found)?;
    let slice = encode_precompressed(&page).await?;
    cache.insert(key, slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELP_TTL_S),
    ))
}

/// `GET /v1/help/policies/{id}`.
pub async fn policy(
    State(state): State<Shared>,
    Path(id): Path<String>,
    Query(query): Query<HelpQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let help = library(&state)?;
    let key = HelpCacheKey {
        help_dir: state.config.help_dir.clone(),
        kind: "policy",
        target: id.clone(),
        lang: query.lang.clone(),
        brand: state.config.brand_name.clone(),
        support_email: state.config.support_email.clone(),
    };
    let cache = help_cache();
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(HELP_TTL_S),
        ));
    }
    let page = help
        .policy(&id, query.lang.as_deref(), named(&state))
        .ok_or_else(ApiError::not_found)?;
    let slice = encode_precompressed(&page).await?;
    cache.insert(key, slice.clone());
    Ok(send_cached_slice(
        &headers,
        &slice,
        Keep::Public(HELP_TTL_S),
    ))
}

/// `GET /v1/help/search`.
pub async fn search(
    State(state): State<Shared>,
    Query(query): Query<HelpQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let page = library(&state)?
        .search(&query.q, query.lang.as_deref(), named(&state))
        .ok_or_else(ApiError::not_found)?;
    send(&headers, &page, Keep::Never)
}
