//! Whole answers used again. Most of what a viewer asks for is what they asked for a moment ago:
//! home after a film, the count in the bar, the list. Such an answer is kept as it was sent,
//! beside everything it was made from, and is sent again only while all of that still holds. When
//! any of it moved, or cannot be told, the answer is made anew.
//!
//! One person's answer is found only by that person's session and profile. The profile's limits,
//! blocked names and consent are compared whole, not by a hash, so a changed limit shows in the
//! next answer.

use std::sync::{Arc, Weak};
use std::time::Duration;

use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::{CONTENT_ENCODING, ETAG, HeaderName, IF_NONE_MATCH};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse as _, Response};
use contract::client::DeviceClass;
use contract::screen::ScreenName;
use contract::{Rating, TitleKey};
use moka::sync::Cache;
use server_accounts::ProfileScope;
use server_cards::Lacks;
use server_catalog::DataSet;
use server_domain::{ProfileId, SessionId};
use server_rules::Tier;
use server_rules::age::RatingSystem;

use crate::answer::{holds, wants_dev_json};
use crate::caller::Watching;
use crate::error::ApiResult;
use crate::live::LiveValues;
use crate::pressed::{Way, depends};
use crate::state::AppState;

/// Memory for kept answers.
const KEPT_BYTES: u64 = 64 * 1024 * 1024;
/// What an entry costs beside its body: the key, the scope and the headers.
const ENTRY_BYTES: usize = 1200;
/// The longest an answer is used, as long as the rows it was made from are.
const KEPT_AT_MOST: Duration = Duration::from_secs(5 * 60);
/// Pages turn over with the slot their rows were built in, and every day starts one.
const SLOT_MS: u64 = 6 * 3_600_000;

/// What was asked for, with every part of the request the answer depends on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Asked {
    /// The menu, which is the same for everyone at one tier who reads one language.
    Nav(Tier, String),
    Screen(ScreenName, Option<String>, DeviceClass, bool),
    More(String, DeviceClass, bool),
    Title(Box<TitleAsked>),
    /// A season, once the rules let its series through. It is the same for everyone.
    Season(TitleKey, u32),
    Notifications(Option<String>),
    Unread,
    Changes(Option<String>),
    /// Titles found for some words, at one tier and in one language.
    Search(Tier, String, String, bool),
    /// The names offered for some words at one tier.
    Suggest(Tier, String),
    /// The names offered to one person before anything is typed.
    Offered,
}

/// Where a title picks up: the season and episode of a series, and the second in it.
pub type ResumeAt = (Option<(u32, u32)>, u32);

/// A title page with every fact on it that is a viewer's own. Everyone at one tier for whom these
/// are the same is sent the same page.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TitleAsked {
    pub title: TitleKey,
    pub system: RatingSystem,
    pub tier: Tier,
    pub language: String,
    pub saved: bool,
    pub rating: Option<Rating>,
    pub resume: Option<ResumeAt>,
    pub reminded: bool,
    pub compact_cards: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    /// Whose answer it is, or none for one that is the same for everyone.
    of: Option<(SessionId, ProfileId)>,
    asked: Asked,
    json: bool,
    pressed: bool,
}

/// Everything beside the question that an answer was made from.
struct MadeFrom {
    /// The profile as the door read it, and the stamp of its library before that was read.
    person: Option<(ProfileScope, u64)>,
    set: Weak<DataSet>,
    live: Arc<LiveValues>,
    slot: u64,
}

impl Asked {
    /// True when the answer shows wide cards, some of which may still be worked out.
    const fn shows_cards(&self) -> bool {
        match self {
            Self::Screen(.., cards) | Self::More(.., cards) | Self::Search(.., cards) => *cards,
            Self::Title(title) => title.compact_cards,
            _ => false,
        }
    }
}

impl MadeFrom {
    fn still_holds(&self, now: &Self) -> bool {
        self.person == now.person
            && self.slot == now.slot
            && Weak::ptr_eq(&self.set, &now.set)
            && Arc::ptr_eq(&self.live, &now.live)
    }
}

struct Sent {
    from: MadeFrom,
    lacks: Lacks,
    headers: Box<[(HeaderName, HeaderValue)]>,
    body: Bytes,
}

impl Sent {
    fn answer(&self, request: &HeaderMap) -> Response {
        let held = self
            .headers
            .iter()
            .find(|(name, _)| name == ETAG)
            .is_some_and(|(_, tag)| holds(request, tag));
        let body = if held {
            Body::empty()
        } else {
            Body::from(self.body.clone())
        };
        let mut response = Response::new(body);
        response.headers_mut().extend(self.headers.iter().cloned());
        if held {
            *response.status_mut() = StatusCode::NOT_MODIFIED;
            response.headers_mut().remove(CONTENT_ENCODING);
        }
        response
    }
}

/// The kept answers of one server, or none for one that makes every answer anew.
pub struct Reuse(Option<Cache<Key, Arc<Sent>>>);

impl Reuse {
    /// Keep nothing.
    #[must_use]
    pub const fn nothing() -> Self {
        Self(None)
    }
}

impl Default for Reuse {
    fn default() -> Self {
        let kept = Cache::builder()
            .max_capacity(KEPT_BYTES)
            .weigher(|_, sent: &Arc<Sent>| {
                u32::try_from(ENTRY_BYTES + sent.body.len()).unwrap_or(u32::MAX)
            })
            .time_to_live(KEPT_AT_MOST);
        Self(Some(kept.build()))
    }
}

impl std::fmt::Debug for Reuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reuse")
    }
}

/// The answer to this question: the one kept, or the one `make` gives. `make` is handed the
/// headers to answer by. An answer for one person names that person in `who`.
///
/// # Errors
/// The failure of `make`, which is never kept.
pub async fn answer(
    state: &AppState,
    request: &HeaderMap,
    who: Option<&Watching>,
    set: &Arc<DataSet>,
    asked: Asked,
    make: impl AsyncFnOnce(&HeaderMap) -> ApiResult<Response>,
) -> ApiResult<Response> {
    let Some(kept) = &state.reuse.0 else {
        return make(request).await;
    };
    let person = match who {
        None => None,
        Some(watching) => {
            let profile = watching.scope.profile();
            // The stamp is taken before anything is read. A write that lands while the answer is
            // made moves it, and the answer is then not used again.
            let library = state.library.as_ref();
            let Some(stamp) = library.and_then(|library| library.store().stamp(profile)) else {
                return make(request).await;
            };
            Some((watching.scope.clone(), stamp))
        }
    };
    let key = Key {
        of: person
            .as_ref()
            .map(|(scope, _)| (scope.session(), scope.profile())),
        asked,
        json: wants_dev_json(request),
        pressed: Way::Gzip.read_by(request),
    };
    let from = MadeFrom {
        person,
        set: Arc::downgrade(set),
        live: state.live.values(),
        slot: state.clock.now_ms() / SLOT_MS,
    };
    if let Some(sent) = kept.get(&key)
        && sent.from.still_holds(&from)
        && state.cards_hold(sent.lacks)
    {
        return Ok(sent.answer(request));
    }
    let faults = set.faults();
    let before = state.cards_before(key.asked.shows_cards());
    // The whole body is wanted, whatever copy this client holds.
    let mut whole = request.clone();
    whole.remove(IF_NONE_MATCH);
    let made = make(&whole).await?;
    if made.status() != StatusCode::OK {
        return Ok(made);
    }
    let (mut parts, body) = made.into_parts();
    let Ok(raw) = to_bytes(body, usize::MAX).await else {
        return Ok(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };
    depends(&mut parts.headers);
    let small = key
        .pressed
        .then(|| state.pressed.small(&parts.headers, &raw));
    let body = match small.flatten() {
        Some(small) => {
            Way::Gzip.mark(&mut parts.headers);
            small
        }
        None => raw,
    };
    let headers = parts.headers.iter();
    let sent = Arc::new(Sent {
        from,
        lacks: state.cards_lacking(before),
        headers: headers
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        body,
    });
    let answer = sent.answer(request);
    // A page made while the catalogue file could not be read lacks something.
    if set.faults() == faults {
        kept.insert(key, sent);
    }
    Ok(answer)
}
