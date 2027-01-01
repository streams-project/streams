//! Play routes. A title refused by the rules reaches no finder, and a play id works only for the
//! session and profile that made it.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use contract::account::Done;
use contract::client::{CapabilityCard, DeviceClass};
use contract::error::ErrorCode;
use contract::play::{
    DownloadAsk, DownloadGrantRequest, DownloadOffer, Marks, MarksRequest, PlayEventName,
    PlayEvents, PlayRequest, Report,
};
use contract::{EpisodeRef, TitleKey, TitleKind};
use serde::Deserialize;
use server_play::health::{day_of, fold};
use server_play::{
    Drm, DrmError, DrmReply, MAX_CHALLENGE_BYTES, Play, PlayAsk, SubtitleError, SubtitleMeta,
    Subtitles, marks_of, pick_marks, windows_of,
};

use crate::answer::{Body, Keep, send, send_cleared};
use crate::caller::{Caller, Reader, Watching, client_class, viewer_of};
use crate::error::{ApiError, ApiResult};
use crate::routes::titles::{data, start_of};
use crate::state::Shared;

fn gate(state: &Shared) -> ApiResult<&Play> {
    state.play.as_ref().ok_or_else(|| ApiError::off("playback"))
}

/// `POST /v1/play`.
pub async fn play(
    State(state): State<Shared>,
    reader: Reader,
    headers: HeaderMap,
    Body(mut request): Body<PlayRequest>,
) -> ApiResult<Response> {
    let live = state.live.values();
    if !live.playback {
        return Err(ApiError::off("playback"));
    }
    let set = data(&state)?;
    let gate = gate(&state)?;
    let mut start_at_ms = None;
    if request.title.kind() == TitleKind::Tv && request.episode.is_none() {
        let start = start_of(&state, &set, &reader, request.title).await?;
        request.episode = Some(start.episode);
        start_at_ms = Some(start.at_ms);
    }
    let class = client_class(&headers);
    let budget_ms = live
        .start_deadline_ms
        .iter()
        .find(|entry| entry.class == class)
        .map(|entry| entry.value);
    let answer = match reader.watching {
        Some(watching) => {
            let library = state
                .library
                .as_ref()
                .ok_or_else(|| ApiError::off("accounts"))?;
            let door = state
                .door
                .as_ref()
                .ok_or_else(|| ApiError::off("accounts"))?;
            let card: Option<CapabilityCard> = door
                .card(watching.scope.session())
                .await?
                .and_then(|value| serde_json::from_value(value).ok());
            let ask = PlayAsk {
                request,
                start_at_ms,
                card,
                budget_ms,
                embeds: live.embeds,
                drm: state.drm.is_some(),
                drm_cert: state.drm.as_ref().is_some_and(Drm::has_certificate),
                host_penalties: state.host_penalties().await,
            };
            gate.play(&set, &reader.viewer, &watching.scope, library, ask)
                .await?
        }
        None => {
            let ask = PlayAsk {
                request,
                start_at_ms,
                card: None,
                budget_ms,
                embeds: live.embeds,
                drm: state.drm.is_some(),
                drm_cert: state.drm.as_ref().is_some_and(Drm::has_certificate),
                host_penalties: state.host_penalties().await,
            };
            gate.play_visitor(&set, &reader.viewer, ask).await?
        }
    };
    send_cleared(&headers, &answer, Keep::Never)
}

/// `POST /v1/play/{id}/more`.
pub async fn more(
    State(state): State<Shared>,
    reader: Reader,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let set = data(&state)?;
    let attempts = match reader.watching {
        Some(watching) => {
            gate(&state)?
                .more(&set, &reader.viewer, &watching.scope, &id)
                .await?
        }
        None => {
            gate(&state)?
                .more_visitor(&set, &reader.viewer, &id)
                .await?
        }
    };
    send(&headers, &attempts, Keep::Never)
}

/// `POST /v1/play/{id}/download`.
pub async fn download(
    State(state): State<Shared>,
    watching: Watching,
    Path(id): Path<String>,
    headers: HeaderMap,
    Body(request): Body<DownloadGrantRequest>,
) -> ApiResult<Response> {
    if !state.live.values().playback {
        return Err(ApiError::off("playback"));
    }
    let set = data(&state)?;
    let viewer = viewer_of(&watching.scope)?;
    let grant = gate(&state)?.download_grant(
        &set,
        &viewer,
        &watching.scope,
        &id,
        &request.attempt_id,
        state.clock.now_ms(),
    )?;
    let mut response = send_cleared(&headers, &grant, Keep::Never)?;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    Ok(response)
}

/// `GET /v1/titles/{kind}/{id}/download`. No playback here means nothing to keep, which is an
/// answer and not a fault of the page that asks.
pub async fn download_offer(
    State(state): State<Shared>,
    watching: Watching,
    Path((kind, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let title = TitleKey::parse(&format!("{kind}:{id}")).map_err(|_| ApiError::not_found())?;
    let offer = match &state.play {
        Some(play) if state.live.values().playback => play.download_offer(
            &*data(&state)?,
            &viewer_of(&watching.scope)?,
            title,
            state.clock.now_ms(),
        )?,
        _ => DownloadOffer { total_bytes: None },
    };
    let mut response = send(&headers, &offer, Keep::Never)?;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    Ok(response)
}

/// `POST /v1/downloads`: a title or an episode to keep, with no play in progress.
pub async fn download_ask(
    State(state): State<Shared>,
    watching: Watching,
    headers: HeaderMap,
    Body(ask): Body<DownloadAsk>,
) -> ApiResult<Response> {
    if !state.live.values().playback {
        return Err(ApiError::off("playback"));
    }
    let grant = gate(&state)?.download_ask(
        &*data(&state)?,
        &viewer_of(&watching.scope)?,
        &watching.scope,
        ask,
        state.clock.now_ms(),
    )?;
    let mut response = send_cleared(&headers, &grant, Keep::Never)?;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    Ok(response)
}

/// `POST /v1/play/{id}/marks`: after first frame, series only. With a file the detector reads its
/// cues against the engine marks; with none the answer is the engine marks.
pub async fn marks(
    State(state): State<Shared>,
    reader: Reader,
    Path(id): Path<String>,
    headers: HeaderMap,
    Body(asked): Body<MarksRequest>,
) -> ApiResult<Response> {
    let (title, episode) = match &reader.watching {
        Some(watching) => gate(&state)?.check(&id, &watching.scope)?,
        None => gate(&state)?.check_visitor(&id)?,
    };
    if title.kind() != TitleKind::Tv {
        return send(
            &headers,
            &Marks {
                windows: Vec::new(),
            },
            Keep::Never,
        );
    }
    let set = data(&state)?;
    let number = episode.as_ref().map(|found| found.episode);
    let entry = set.play_facts.marks.get(&title.to_string());
    let prior = marks_of(&pick_marks(entry.as_ref(), number, false));
    let found = match (&state.subtitles, &asked.file) {
        (Some(service), Some(file)) => service
            .detect_marks(
                file,
                title,
                episode.as_ref(),
                asked.duration_ms,
                i64::from(asked.delay_ms),
                &prior,
            )
            .await
            .unwrap_or_else(|_| prior.clone()),
        _ => prior.clone(),
    };
    let answer = Marks {
        windows: windows_of(&found, asked.duration_ms),
    };
    send(&headers, &answer, Keep::Never)
}

/// The query of `/v1/subtitles`.
#[derive(Debug, Deserialize)]
pub struct SubtitleQuery {
    title: String,
    episode: Option<String>,
}

fn subtitles(state: &Shared) -> ApiResult<&Subtitles> {
    state
        .subtitles
        .as_ref()
        .ok_or_else(|| ApiError::off("subtitles"))
}

fn episode_of(text: Option<&str>) -> ApiResult<Option<EpisodeRef>> {
    let Some(text) = text else {
        return Ok(None);
    };
    let (season, episode) = text
        .split_once(':')
        .ok_or_else(|| ApiError::bad("episode"))?;
    let number = |part: &str| part.parse::<u32>().map_err(|_| ApiError::bad("episode"));
    Ok(Some(EpisodeRef {
        season: number(season)?,
        episode: number(episode)?,
    }))
}

fn packed(key: TitleKey) -> u32 {
    let word = if key.kind() == TitleKind::Tv {
        "tv"
    } else {
        "movie"
    };
    server_catalog::item_key(word, key.id())
}

impl From<SubtitleError> for ApiError {
    fn from(error: SubtitleError) -> Self {
        match error {
            SubtitleError::Unknown => Self::not_found(),
            SubtitleError::Unusable => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::NotFound,
                "subtitle_unusable",
            ),
            _ => Self::busy(ErrorCode::Overloaded, "try_again", 5),
        }
    }
}

/// `GET /v1/subtitles`: files per language, in the order to try. Runs after the stream is found.
pub async fn list_subtitles(
    State(state): State<Shared>,
    reader: Reader,
    Query(query): Query<SubtitleQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let title = TitleKey::parse(&query.title).map_err(|_| ApiError::bad("title"))?;
    let episode = episode_of(query.episode.as_deref())?;
    let set = data(&state)?;
    let visible = reader
        .viewer
        .see(set.as_ref(), packed(title))
        .ok_or_else(|| ApiError::refused("title_refused"))?;
    let item = visible.item();
    let meta = SubtitleMeta {
        name: Some(item.title.to_string()),
        year: item.release_year.and_then(|year| u32::try_from(year).ok()),
        original_language: (!item.original_language.is_empty())
            .then(|| item.original_language.to_string()),
    };
    let list = subtitles(&state)?
        .list_with_meta(title, episode.as_ref(), &meta)
        .await?;
    send(&headers, &list, Keep::Never)
}

/// The query of `/v1/subtitles/{file}`.
#[derive(Debug, Deserialize)]
pub struct SubtitleFileQuery {
    #[serde(default)]
    delay_ms: i64,
}

/// `GET /v1/subtitles/{file}`: clean JSON cues, or WebVTT shifted by the delay for a player that
/// loads a side file. The rules run again for the file's title.
pub async fn subtitle_file(
    State(state): State<Shared>,
    reader: Reader,
    Path(file): Path<String>,
    Query(query): Query<SubtitleFileQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let service = subtitles(&state)?;
    let title = service.title_of(&file).ok_or_else(ApiError::not_found)?;
    let set = data(&state)?;
    reader
        .viewer
        .see(set.as_ref(), packed(title))
        .ok_or_else(|| ApiError::refused("title_refused"))?;
    let wants_text = headers
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("text/vtt"));
    if wants_text {
        let text = service.vtt(&file, query.delay_ms).await?;
        return Ok(([(CONTENT_TYPE, "text/vtt; charset=utf-8")], text).into_response());
    }
    send(&headers, &service.body(&file).await?, Keep::Never)
}

/// `POST /v1/play/{id}/events`: what happened during a play, folded into counts per host.
///
/// The report is about hosts, a network and a build, so nothing here reaches a person. The play
/// id still has to belong to this session, because an id that is not yours is not a thing you may
/// report on; what the report becomes is a set of counts under (client class, host, day, error
/// class), written through [`crate::state::AppState::log_of_no_one`], the path whose rows have no
/// account or profile column at all. It is not that consent is read and found to be on: there is
/// no profile in the row to consent to, and no parameter on the write to put one in.
///
/// The class is the one the server read from the request's own header, not a word the client may
/// put in a body, so a client cannot file its counts under someone else's class.
pub async fn events(
    State(state): State<Shared>,
    reader: Reader,
    Path(id): Path<String>,
    headers: HeaderMap,
    Body(asked): Body<PlayEvents>,
) -> ApiResult<Response> {
    let play_gate = gate(&state)?;
    match &reader.watching {
        Some(watching) => {
            play_gate.check(&id, &watching.scope)?;
            for event in &asked.events {
                if event.name == PlayEventName::Failure
                    && let Some(attempt_id) = event.attempt.as_deref()
                {
                    play_gate.report_invalid_attempt_soon(&id, &watching.scope, attempt_id);
                }
            }
        }
        None => {
            play_gate.check_visitor(&id)?;
            for event in &asked.events {
                if event.name == PlayEventName::Failure
                    && let Some(attempt_id) = event.attempt.as_deref()
                {
                    play_gate.report_invalid_attempt_soon_visitor(&id, attempt_id);
                }
            }
        }
    }
    if let Some(log) = state.log_of_no_one() {
        let class = client_class(&headers);
        let rows = fold(
            class_word(class),
            day_of(state.clock.now_ms()),
            &asked.events,
        );
        if !rows.is_empty() {
            log.health(&rows).await;
            state.invalidate_host_penalties();
        }
    }
    send(&headers, &Done { done: true }, Keep::Never)
}

fn drm(state: &Shared) -> ApiResult<&Drm> {
    state.drm.as_ref().ok_or_else(|| ApiError::off("drm"))
}

impl From<DrmError> for ApiError {
    fn from(error: DrmError) -> Self {
        match error {
            DrmError::Bad => Self::bad("drm_challenge"),
            DrmError::NoCert => Self::off("drm"),
            DrmError::Refused(400) => Self::bad("drm_challenge"),
            DrmError::Refused(403) => Self::refused("drm_refused"),
            _ => Self::busy(ErrorCode::Overloaded, "drm_unavailable", 5),
        }
    }
}

fn drm_response(reply: DrmReply) -> Response {
    let mut headers = HeaderMap::new();
    let content_type = reply
        .content_type
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
        .unwrap_or_else(|| HeaderValue::from_static("application/octet-stream"));
    headers.insert(CONTENT_TYPE, content_type);
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    (StatusCode::OK, headers, reply.bytes).into_response()
}

/// `POST /v1/play/{id}/key`: proxy a licence challenge for this session's play.
pub async fn key(
    State(state): State<Shared>,
    watching: Watching,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    gate(&state)?.check(&id, &watching.scope)?;
    let service = drm(&state)?;
    if body.len() > MAX_CHALLENGE_BYTES {
        return Err(ApiError::bad("drm_challenge"));
    }
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    let reply = service.licence(&body, content_type).await?;
    Ok(drm_response(reply))
}

/// `GET /v1/play/{id}/key/cert`: proxy the DRM service certificate for this session's play.
pub async fn key_cert(
    State(state): State<Shared>,
    watching: Watching,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    gate(&state)?.check(&id, &watching.scope)?;
    let service = drm(&state)?;
    let reply = service.certificate().await?;
    Ok(drm_response(reply))
}

/// The wire word of a client class, which is how the table spells it.
fn class_word(class: DeviceClass) -> &'static str {
    match class {
        DeviceClass::Web => "web",
        DeviceClass::Phone => "phone",
        DeviceClass::Tablet => "tablet",
        DeviceClass::Desktop => "desktop",
        DeviceClass::Tv => "tv",
        DeviceClass::Box => "box",
        DeviceClass::Car => "car",
        _ => "unknown",
    }
}

/// `POST /v1/reports`: a build, a code and the client's own words about a failure. It carries no
/// profile and no account column (`0110_play.sql:19`), so it is not a record of a person's
/// viewing and the personal-rows answer does not govern it; it is kept 30 days like the rest of
/// `client_reports`.
pub async fn report(
    State(state): State<Shared>,
    Caller(_): Caller,
    headers: HeaderMap,
    Body(asked): Body<Report>,
) -> ApiResult<Response> {
    if let Some(log) = state.log_of_no_one() {
        log.report(&asked).await;
    }
    send(&headers, &Done { done: true }, Keep::Never)
}
