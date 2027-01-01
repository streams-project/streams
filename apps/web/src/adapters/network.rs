//! The network port, on fetch.

use std::collections::BTreeMap;

use contract::Body;
use contract::core_msg::{BodyTarget, EventBody, HttpMethod, NoAnswerReason};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, RequestInit, Response};

use crate::adapters::timers::Timeout;
use crate::host::{
    answer, current_title_request, hand_reply, keep_page, may_hear, retry_title_request, step,
    title_path, window,
};

/// Whom an answer is for: a screen or the core, and the scope that was in use when it was asked.
pub struct Asked {
    pub to: BodyTarget,
    pub scope: Option<String>,
}

pub async fn perform(
    id: String,
    method: HttpMethod,
    path: String,
    headers: BTreeMap<String, String>,
    body: Option<Body>,
    deadline_ms: u32,
    asked: Asked,
) {
    let Asked { to, scope } = asked;
    let carried_token = headers.contains_key("Authorization");
    let title = to == BodyTarget::Screen && title_path(&path).is_some();
    if title && !current_title_request(&id) {
        step(vec![answer(id, EventBody::Cancelled)]);
        return;
    }
    let result = send(method, &path, &headers, body, deadline_ms).await;
    let mine = may_hear(method, &headers, scope.as_deref());
    if title && !current_title_request(&id) {
        step(vec![answer(id, EventBody::Cancelled)]);
        return;
    }
    let event = match result {
        Err(reason) => {
            hand_reply(&id, 0, Vec::new());
            EventBody::HttpFailed { reason }
        }
        Ok((status, etag, text)) => {
            let mut headers = BTreeMap::new();
            if let Some(etag) = etag {
                headers.insert("etag".to_owned(), etag);
            }
            let good = (200..300).contains(&status);
            let to_screen = to == BodyTarget::Screen && good;
            if to_screen {
                keep_page(&id, &path, scope.as_deref(), &text);
            }
            if title && status == 401 && carried_token {
                retry_title_request(&id);
            }
            // The core answers this 401 by refreshing and sending the same id again, so the reply
            // waits for that answer. Sending again from a screen would be a second request.
            if status != 401 || !carried_token {
                let (status, text) = if mine {
                    (status, text.clone())
                } else {
                    (0, Vec::new())
                };
                hand_reply(&id, status, text);
            }
            EventBody::HttpDone {
                status,
                headers,
                body: (!to_screen && !text.is_empty()).then_some(Body(text)),
            }
        }
    };
    step(vec![answer(id, event)]);
}

/// A request's deadline, held for as long as the request is. It is dropped only when the whole
/// call is over, body and all, so the deadline the core asked for covers reading the answer: a
/// server that sends headers at once and then stalls used to hold a call open for ever.
struct Deadline {
    _timer: Option<Timeout>,
}

impl Deadline {
    fn stops(ms: u32, abort: &AbortController) -> Self {
        let stop = abort.clone();
        Self {
            _timer: Timeout::set(ms as i32, move || stop.abort()),
        }
    }
}

fn method_word(method: HttpMethod) -> &'static str {
    match method {
        HttpMethod::Post => "POST",
        HttpMethod::Put => "PUT",
        HttpMethod::Patch => "PATCH",
        HttpMethod::Delete => "DELETE",
        _ => "GET",
    }
}

async fn send(
    method: HttpMethod,
    path: &str,
    headers: &BTreeMap<String, String>,
    body: Option<Body>,
    deadline_ms: u32,
) -> Result<(u32, Option<String>, Vec<u8>), NoAnswerReason> {
    let abort = AbortController::new().map_err(|_| NoAnswerReason::Offline)?;
    let init = RequestInit::new();
    init.set_method(method_word(method));
    init.set_signal(Some(&abort.signal()));
    let list = web_sys::Headers::new().map_err(|_| NoAnswerReason::Offline)?;
    for (name, value) in headers {
        let _ = list.set(name, value);
    }
    // The media type is the core's, in `headers`: this app's handle sends protobuf.
    if let Some(body) = body {
        init.set_body(&js_sys::Uint8Array::from(body.as_bytes()).into());
    }
    if path.starts_with("/v1/screens/")
        || path.starts_with("/v1/more/")
        || path == "/v1/search"
        || path.starts_with("/v1/search?")
        || (path.starts_with("/v1/titles/") && !path.contains("/seasons/"))
    {
        let _ = list.set(
            contract::screen::CARD_ART_HEADER,
            contract::screen::CARD_ART_COMPACT,
        );
    }
    init.set_headers(&list);
    let _deadline = Deadline::stops(deadline_ms, &abort);
    let answer = JsFuture::from(window().fetch_with_str_and_init(path, &init)).await;
    let response: Response = answer
        .map_err(|_| NoAnswerReason::Offline)?
        .dyn_into()
        .map_err(|_| NoAnswerReason::Offline)?;
    let status = u32::from(response.status());
    let etag = response.headers().get("etag").ok().flatten();
    let reading = response
        .array_buffer()
        .map_err(|_| NoAnswerReason::Offline)?;
    let buffer = JsFuture::from(reading)
        .await
        .map_err(|_| NoAnswerReason::Timeout)?;
    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
    Ok((status, etag, bytes))
}
