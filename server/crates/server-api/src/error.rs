//! Every error answer: a stable code, a label key, the build, and retry time when there is one.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use contract::error::{ErrorBody, ErrorCode, Notice};
use server_domain::DoorError;
use server_library::LibraryError;
use server_pages::PageError;
use server_play::PlayError;
use server_rules::RuleError;

/// An answer that is not a success.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: ErrorCode,
    pub label: String,
    pub retry_after_s: Option<u32>,
    pub notice: Option<Box<Notice>>,
}

impl ApiError {
    /// An error with a label key.
    #[must_use]
    pub fn new(status: StatusCode, code: ErrorCode, label: &str) -> Self {
        Self {
            status,
            code,
            label: format!("error.{label}"),
            retry_after_s: None,
            notice: None,
        }
    }

    /// A bad request, with what was bad.
    #[must_use]
    pub fn bad(label: &str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, ErrorCode::BadRequest, label)
    }

    /// Nothing here.
    #[must_use]
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorCode::NotFound, "not_found")
    }

    /// Held back by a rule. The same answer for a title that does not exist would leak nothing,
    /// but a client needs to tell refused from gone, so the code stays apart.
    #[must_use]
    pub fn refused(label: &str) -> Self {
        Self::new(StatusCode::FORBIDDEN, ErrorCode::Refused, label)
    }

    /// The session is in another profile than this request was meant for. The app reads the
    /// session again and carries on there, so a viewer seldom sees the words.
    #[must_use]
    pub fn another_profile() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, "try_again")
    }

    /// A feature this deployment left off.
    #[must_use]
    pub fn off(feature: &str) -> Self {
        let mut error = Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::Unsupported,
            &format!("off.{feature}"),
        );
        error.notice = Some(Box::new(Notice {
            label: format!("notice.off.{feature}"),
            // Drawn as it is by a client with no words for this label, so it says what a viewer can
            // use and not which part of the deployment is missing. The label carries that.
            text: "This is not available right now.".to_owned(),
            action_label: None,
            action_address: None,
        }));
        error
    }

    /// Too busy, or a part is down. Clients wait and keep their tokens.
    #[must_use]
    pub fn busy(code: ErrorCode, label: &str, retry_after_s: u32) -> Self {
        let mut error = Self::new(StatusCode::SERVICE_UNAVAILABLE, code, label);
        error.retry_after_s = Some(retry_after_s);
        error
    }

    /// A client below the floor, with a notice any old client can draw.
    #[must_use]
    pub fn upgrade(notice: Notice) -> Self {
        let mut error = Self::new(StatusCode::CONFLICT, ErrorCode::UpgradeRequired, "upgrade");
        error.notice = Some(Box::new(notice));
        error
    }
}

impl From<DoorError> for ApiError {
    fn from(error: DoorError) -> Self {
        use ErrorCode as Code;
        use StatusCode as Status;
        match error {
            DoorError::Unauthorized => {
                Self::new(Status::UNAUTHORIZED, Code::Unauthorized, "sign_in_required")
            }
            DoorError::SessionEnded => {
                Self::new(Status::UNAUTHORIZED, Code::SessionEnded, "session_ended")
            }
            DoorError::ProfileRequired => {
                Self::new(Status::FORBIDDEN, Code::ProfileRequired, "profile_required")
            }
            DoorError::PinRequired => {
                Self::new(Status::FORBIDDEN, Code::PinRequired, "pin_required")
            }
            DoorError::PinWrong => Self::new(Status::FORBIDDEN, Code::PinRequired, "pin_wrong"),
            DoorError::PinLocked { retry_after_s } => {
                // The label of every other wait, which is the one the apps have words for.
                let mut error =
                    Self::new(Status::TOO_MANY_REQUESTS, Code::RateLimited, "rate_limited");
                error.retry_after_s = Some(retry_after_s);
                error
            }
            DoorError::StepUpRequired => {
                Self::new(Status::FORBIDDEN, Code::StepUpRequired, "step_up_required")
            }
            DoorError::Refused("off.auth") => Self::off("sign_in"),
            DoorError::Refused(rule) => Self::refused(rule),
            DoorError::BadValue(what) => Self::bad(what),
            DoorError::NotFound => Self::not_found(),
            DoorError::RateLimited { retry_after_s } => {
                let mut error =
                    Self::new(Status::TOO_MANY_REQUESTS, Code::RateLimited, "rate_limited");
                error.retry_after_s = Some(retry_after_s);
                error
            }
            DoorError::Unavailable { retry_after_s } => {
                Self::busy(Code::Overloaded, "try_again", retry_after_s)
            }
            _ => Self::new(Status::INTERNAL_SERVER_ERROR, Code::Internal, "internal"),
        }
    }
}

impl From<LibraryError> for ApiError {
    /// A failed store read keeps every token, and the op stays queued on the device.
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::BatchTooLarge => Self::bad("batch_too_large"),
            _ => Self::busy(ErrorCode::Overloaded, "try_again", 5),
        }
    }
}

impl From<PageError> for ApiError {
    fn from(error: PageError) -> Self {
        match error {
            PageError::NotFound => Self::not_found(),
            PageError::Refused => Self::refused("page_refused"),
            PageError::Off(feature) => Self::off(feature),
            PageError::BadCursor => Self::bad("cursor"),
            _ => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
                "internal",
            ),
        }
    }
}

impl From<PlayError> for ApiError {
    fn from(error: PlayError) -> Self {
        match error {
            PlayError::Gone => Self::new(
                StatusCode::NOT_FOUND,
                ErrorCode::NoLongerAvailable,
                "no_longer_available",
            ),
            PlayError::Refused => Self::refused("title_refused"),
            PlayError::Bad => Self::bad("play"),
            PlayError::NoSource => {
                Self::new(StatusCode::NOT_FOUND, ErrorCode::NoSource, "no_source")
            }
            PlayError::NoFinder => Self::busy(ErrorCode::NoSource, "no_finder", 30),
            PlayError::Unknown => Self::not_found(),
            _ => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
                "internal",
            ),
        }
    }
}

impl From<RuleError> for ApiError {
    /// A profile whose limit cannot be read gets nothing, and never a wider view.
    fn from(_: RuleError) -> Self {
        Self::busy(ErrorCode::Overloaded, "limit_unreadable", 5)
    }
}

/// Carried on a response until the outer layer, which knows the build, writes the body.
#[derive(Clone, Debug)]
pub(crate) struct Failure(pub ErrorBody);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            code: self.code,
            label: self.label,
            build: String::new(),
            retry_after_s: self.retry_after_s,
            notice: self.notice.map(|notice| *notice),
        };
        let mut response = self.status.into_response();
        if let Some(seconds) = self.retry_after_s {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        response.extensions_mut().insert(Failure(body));
        response
    }
}

/// Write the body of a failure with the build that answered, so no error goes unnamed.
pub(crate) fn finish_failure(mut response: Response, build: &str, protobuf: bool) -> Response {
    let Some(Failure(mut body)) = response.extensions_mut().remove::<Failure>() else {
        return response;
    };
    body.build = build.to_owned();
    let (mut parts, _) = response.into_parts();
    parts
        .headers
        .insert(header::VARY, HeaderValue::from_static("Accept"));
    let (content_type, bytes) = if protobuf {
        (
            contract_proto::convert::PROTOBUF_MEDIA_TYPE,
            contract_proto::convert::ProtoWire::encode_proto(&body).unwrap_or_default(),
        )
    } else {
        (
            "application/json",
            serde_json::to_vec(&body).unwrap_or_default(),
        )
    };
    parts
        .headers
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    Response::from_parts(parts, axum::body::Body::from(bytes))
}

/// A route result.
pub type ApiResult<T> = Result<T, ApiError>;
