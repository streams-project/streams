//! Pages: the menu, screens, more of a screen, and search. Page building is CPU work, so it runs
//! on blocking threads behind one semaphore, and a request past its deadline is shed by the guard.

use std::hash::{Hash, Hasher};

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use contract::client::DeviceClass;
use contract::screen::ScreenName;
use serde::Deserialize;
use server_cards::Lacks;
use server_pages::{Personal, ScreenAsk, personal_of};

use crate::answer::{
    Keep, encode_page_precompressed, send, send_cached_slice, send_cleared, send_page, varying,
};
use crate::caller::{Reader, client_class};
use crate::error::{ApiError, ApiResult};
use crate::reuse::{self, Asked};
use crate::routes::titles::data;
use crate::state::{BrowseSliceKey, Shared};

/// The query of `/v1/screens/{name}`.
#[derive(Debug, Deserialize)]
pub struct ScreenQuery {
    genre: Option<String>,
}

/// The query of search routes.
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
}

fn name_of(word: &str) -> ApiResult<ScreenName> {
    let name: ScreenName =
        serde_json::from_value(serde_json::Value::from(word)).map_err(|_| ApiError::not_found())?;
    if name == ScreenName::Unknown {
        return Err(ApiError::not_found());
    }
    Ok(name)
}

/// Run page work off the async threads, a bounded number at a time.
async fn work<T: Send + 'static>(
    state: &Shared,
    job: impl FnOnce() -> T + Send + 'static,
) -> ApiResult<T> {
    let closed = || ApiError::busy(contract::error::ErrorCode::Overloaded, "overloaded", 2);
    let permit = state
        .page_work
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| closed())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job()
    })
    .await
    .map_err(|_| closed())
}

/// The language the caller's profile reads, or empty (English) for a visitor or no library.
///
/// # Errors
/// The store's failure. Words in the wrong language are not an answer to keep.
pub(crate) async fn language_of(state: &Shared, reader: &Reader) -> ApiResult<String> {
    let (Some(watching), Some(library)) = (&reader.watching, &state.library) else {
        return Ok(String::new());
    };
    let settings = library.store().settings(watching.scope.profile()).await?;
    Ok(settings.ui_language.unwrap_or_default())
}

/// What this caller's request asks of the page builder.
async fn ask_of(
    state: &Shared,
    reader: &Reader,
    screen: ScreenName,
    genre: Option<String>,
    headers: &HeaderMap,
) -> ApiResult<ScreenAsk> {
    let now_ms = state.clock.now_ms();
    let class = client_class(headers);
    let blocked_rows: Vec<String> = state
        .live
        .values()
        .blocked_rows
        .iter()
        .map(|title| title.to_lowercase())
        .collect();
    let language = language_of(state, reader).await?;
    let Some(watching) = &reader.watching else {
        return Ok(ScreenAsk {
            screen,
            genre,
            class,
            now_ms,
            owner: String::from("visitor"),
            seed: String::new(),
            personal: Personal::default(),
            blocked_rows,
            language,
        });
    };
    let scope = &watching.scope;
    let personal = match &state.library {
        Some(library) => personal_of(library, scope).await?,
        None => Personal::default(),
    };
    // with consent off no session seed exists, so a viewer gets the plain order
    let seed = if scope.consent().personal {
        scope.profile().to_string()
    } else {
        String::new()
    };
    Ok(ScreenAsk {
        screen,
        genre,
        class,
        now_ms,
        owner: format!("{}:{}", scope.session(), scope.profile()),
        seed,
        personal,
        blocked_rows,
        language,
    })
}

/// `GET /v1/nav`.
pub async fn nav(
    State(state): State<Shared>,
    reader: Reader,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let set = data(&state)?;
    let tier = reader.viewer.tier();
    // The menu still opens when the language cannot be read, in English.
    let language = language_of(&state, &reader).await.unwrap_or_default();
    let asked = Asked::Nav(tier, language.clone());
    reuse::answer(&state, &headers, None, &set, asked, async |headers| {
        let (job, set) = (state.clone(), set.clone());
        let menu = work(&state, move || job.pages.nav(&set, tier, &language)).await?;
        send(headers, &menu, Keep::Private)
    })
    .await
}

fn hash_blocked_rows(rows: &[String]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for row in rows {
        row.hash(&mut hasher);
    }
    hasher.finish()
}

/// `GET /v1/screens/{name}`. A visitor's answer is `public`, and it depends on there being no
/// token and on the class of the client.
pub async fn screen(
    state: State<Shared>,
    reader: Reader,
    name: Path<String>,
    query: Query<ScreenQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let response = screen_page(state, reader, name, query, headers).await?;
    Ok(varying(
        response,
        "authorization, client-class, client-card-art",
    ))
}

pub(crate) fn compact_cards(headers: &HeaderMap) -> bool {
    headers
        .get(contract::screen::CARD_ART_HEADER)
        .is_some_and(|value| value == contract::screen::CARD_ART_COMPACT)
        && matches!(
            client_class(headers),
            DeviceClass::Web | DeviceClass::Desktop
        )
}

async fn screen_page(
    State(state): State<Shared>,
    reader: Reader,
    Path(name): Path<String>,
    Query(query): Query<ScreenQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let name = name_of(&name)?;
    let set = data(&state)?;
    let compact = compact_cards(&headers);
    if let Some(watching) = &reader.watching {
        let asked = Asked::Screen(name, query.genre.clone(), client_class(&headers), compact);
        return reuse::answer(
            &state,
            &headers,
            Some(watching),
            &set,
            asked,
            async |headers| {
                let ask = ask_of(&state, &reader, name, query.genre, headers).await?;
                let (job, set, viewer) = (state.clone(), set.clone(), reader.viewer.clone());
                let page = work(&state, move || job.pages.screen(&set, &viewer, &ask)).await??;
                let page = if compact {
                    page.for_compact_cards()
                } else {
                    page.without_cards()
                };
                send_page(headers, &page, Keep::Private)
            },
        )
        .await;
    }

    // What a visitor sees is the same for every visitor at one tier, and holds nobody's facts.
    let ask = ask_of(&state, &reader, name, query.genre.clone(), &headers).await?;
    let viewer = reader.viewer;
    let key = BrowseSliceKey {
        screen: name,
        genre: query.genre,
        tier: viewer.tier(),
        class: ask.class,
        compact_cards: compact,
        language: ask.language.clone(),
        data_hash: set.data_hash.clone(),
        blocked_hash: hash_blocked_rows(&ask.blocked_rows),
    };
    if let Some((slice, lacks)) = state.browse_cache.get(&key)
        && state.cards_hold(lacks)
    {
        return Ok(send_cached_slice(&headers, &slice, visitor_keep(lacks)));
    }
    let before = state.cards_before(compact);
    let job = state.clone();
    let page = work(&state, move || job.pages.screen(&set, &viewer, &ask)).await??;
    let page = if compact {
        page.for_compact_cards()
    } else {
        page.without_cards()
    };
    let slice = encode_page_precompressed(&page)?;
    let lacks = state.cards_lacking(before);
    state.browse_cache.insert(key, (slice.clone(), lacks));
    Ok(send_cached_slice(&headers, &slice, visitor_keep(lacks)))
}

/// How long a visitor's page is used on the way to them. One that lacks cards is whole a moment
/// later, so that one is asked for again.
pub(crate) const fn visitor_keep(lacks: Lacks) -> Keep {
    if lacks.nothing() {
        Keep::PublicSwr {
            max_age: 30,
            swr: 60,
        }
    } else {
        Keep::PublicSwr { max_age: 1, swr: 0 }
    }
}

/// `GET /v1/more/{cursor}`: the screen comes from the cursor, and the rows are filtered again.
pub async fn more(
    State(state): State<Shared>,
    reader: Reader,
    Path(cursor): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let set = data(&state)?;
    let compact = compact_cards(&headers);
    let make = async |headers: &HeaderMap| {
        let ask = ask_of(&state, &reader, ScreenName::Home, None, headers).await?;
        let (job, set, viewer) = (state.clone(), set.clone(), reader.viewer.clone());
        let at = cursor.clone();
        let part = work(&state, move || job.pages.more(&set, &viewer, &at, &ask)).await??;
        let part = if compact {
            part.for_compact_cards()
        } else {
            part.without_cards()
        };
        send_page(headers, &part, Keep::Never)
    };
    let response = if let Some(watching) = &reader.watching {
        let asked = Asked::More(cursor.clone(), client_class(&headers), compact);
        reuse::answer(&state, &headers, Some(watching), &set, asked, make).await?
    } else {
        make(&headers).await?
    };
    Ok(varying(response, "client-class, client-card-art"))
}

/// The most typed bytes an answer is kept for. More than that is one person's own words.
const KEPT_WORDS: usize = 48;

/// `GET /v1/search`.
pub async fn search(
    State(state): State<Shared>,
    reader: Reader,
    Query(query): Query<SearchQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    if query.q.trim().is_empty() {
        return Err(ApiError::bad("q"));
    }
    let set = data(&state)?;
    let language = language_of(&state, &reader).await?;
    let compact = compact_cards(&headers);
    let make = async |headers: &HeaderMap| {
        let (job, set, viewer) = (state.clone(), set.clone(), reader.viewer.clone());
        let (words, language) = (query.q.clone(), language.clone());
        let now_ms = state.clock.now_ms();
        let page = work(&state, move || {
            job.pages.search(&set, &viewer, &words, &language, now_ms)
        })
        .await?;
        let page = if compact {
            page.for_compact_cards()
        } else {
            page.without_cards()
        };
        send_page(headers, &page, Keep::Never)
    };
    let response = if query.q.len() > KEPT_WORDS {
        make(&headers).await?
    } else {
        let asked = Asked::Search(
            reader.viewer.tier(),
            query.q.clone(),
            language.clone(),
            compact,
        );
        reuse::answer(&state, &headers, reader.apart(), &set, asked, make).await?
    };
    Ok(varying(response, "client-class, client-card-art"))
}

/// `GET /v1/search/suggest`.
pub async fn suggest(
    State(state): State<Shared>,
    reader: Reader,
    Query(query): Query<SearchQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let set = data(&state)?;
    let words = query.q.trim();
    let make = async |headers: &HeaderMap| {
        // What was typed decides alone. Before that the offer is this person's.
        let ask = match words {
            "" => Some(ask_of(&state, &reader, ScreenName::Search, None, headers).await?),
            _ => None,
        };
        let (job, set, viewer) = (state.clone(), set.clone(), reader.viewer.clone());
        let words = words.to_owned();
        let names = work(&state, move || match ask {
            Some(ask) => job.pages.offer(&set, &viewer, &ask),
            None => job.pages.suggest(&set, &viewer, &words),
        })
        .await?;
        send_cleared(headers, &names, Keep::Never)
    };
    let (who, asked) = match (words, &reader.watching) {
        ("", Some(watching)) => (Some(watching), Asked::Offered),
        ("", None) => return make(&headers).await,
        (typed, _) if typed.len() > KEPT_WORDS => return make(&headers).await,
        (typed, _) => {
            let asked = Asked::Suggest(reader.viewer.tier(), typed.to_owned());
            (reader.apart(), asked)
        }
    };
    reuse::answer(&state, &headers, who, &set, asked, make).await
}
