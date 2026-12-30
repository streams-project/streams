//! The one router. Handlers live in this library so route tests run against the real thing.

use std::time::Duration;

use axum::Router;
use axum::http::{HeaderName, Method, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use contract::error::ErrorCode;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};

use crate::error::ApiError;
use crate::guard::guard;
use crate::pressed::Pressed;
use crate::routes::{
    account, auth, commands, devices, help, mail, notifications, ops, pages, play, profiles, start,
    titles,
};
use crate::state::Shared;

/// Bearer only and no cookies, so any origin may call, and `Origin: null` from a packaged TV app is
/// safe. Preflight is answered before routing.
fn cors() -> CorsLayer {
    let headers = [
        "accept",
        "authorization",
        "content-type",
        "if-none-match",
        "api-version",
        "client-app",
        "client-version",
        "client-class",
        "client-os",
    ]
    .map(HeaderName::from_static);
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(headers)
        .max_age(Duration::from_secs(3600))
}

/// A panic ends one request, never the process.
fn panicked(_: Box<dyn std::any::Any + Send + 'static>) -> Response {
    let error = ApiError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        ErrorCode::Internal,
        "internal",
    );
    error.into_response()
}

async fn nothing_here() -> ApiError {
    ApiError::not_found()
}

/// Every route, with the layers every route shares.
pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/internal/health", get(ops::health))
        .route("/internal/metrics", get(ops::metrics))
        .route("/internal/mail", post(mail::hook))
        .route("/v1/hello", get(start::hello))
        .route("/v1/ready", get(start::ready))
        .route("/v1/strings/{lang}", get(start::strings))
        .route("/v1/languages", get(start::languages))
        .route("/v1/help", get(help::home))
        .route("/v1/help/articles/{slug}", get(help::article))
        .route("/v1/help/policies/{id}", get(help::policy))
        .route("/v1/help/search", get(help::search))
        .route("/v1/public/trending", get(titles::public_trending))
        .route("/v1/public/titles/{kind}/{id}", get(titles::public_title))
        .route("/v1/auth/password", post(auth::password))
        .route("/v1/auth/code", post(auth::send_code))
        .route("/v1/auth/code/verify", post(auth::verify_code))
        .route("/v1/auth/signup", post(auth::sign_up))
        .route("/v1/auth/refresh", post(auth::refresh))
        .route("/v1/auth/signout", post(devices::sign_out))
        .route("/v1/auth/confirm", post(auth::confirm))
        .route("/v1/auth/recovery/start", post(auth::recovery_start))
        .route("/v1/auth/recovery/finish", post(auth::recovery_finish))
        .route("/v1/auth/device/code", post(auth::device_code))
        .route("/v1/auth/device/token", post(auth::device_token))
        .route("/v1/auth/device/approve", post(auth::device_approve))
        .route("/v1/auth/device/deny", post(auth::device_deny))
        .route(
            "/v1/auth/passkeys/register/start",
            post(auth::passkey_register_start),
        )
        .route(
            "/v1/auth/passkeys/register/finish",
            post(auth::passkey_register_finish),
        )
        .route(
            "/v1/auth/passkeys/login/start",
            post(auth::passkey_login_start),
        )
        .route(
            "/v1/auth/passkeys/login/finish",
            post(auth::passkey_login_finish),
        )
        .route(
            "/v1/account",
            get(account::account)
                .patch(account::update)
                .delete(account::delete),
        )
        .route("/v1/account/export", get(account::export))
        .route("/v1/account/password", post(account::password))
        .route("/v1/account/email", post(account::email))
        .route("/v1/account/phone", post(account::phone))
        .route("/v1/account/passkeys", get(account::passkeys))
        .route("/v1/account/passkeys/{id}", delete(account::delete_passkey))
        .route("/v1/devices/me", post(devices::register))
        .route("/v1/devices", get(devices::list).delete(devices::remove))
        .route("/v1/consent", put(devices::set_consent))
        .route("/v1/profiles", get(profiles::list).post(profiles::create))
        .route(
            "/v1/profiles/{id}",
            patch(profiles::update).delete(profiles::delete),
        )
        .route("/v1/profiles/{id}/enter", post(profiles::enter))
        .route("/v1/profiles/gate", get(profiles::gate))
        .route("/v1/profiles/{id}/feature", get(profiles::feature))
        .route("/v1/profiles/{id}/avatars", get(profiles::avatars))
        .route("/v1/profiles/{id}/pin", put(profiles::set_pin))
        .route("/v1/profiles/{id}/main", post(profiles::set_main))
        .route("/v1/profiles/{id}/transfer", post(profiles::transfer))
        .route(
            "/v1/profiles/{id}/limits",
            get(profiles::limits).put(profiles::set_limits),
        )
        .route("/v1/profiles/me/settings", get(commands::settings))
        .route("/v1/titles/{kind}/{id}", get(titles::title))
        .route("/v1/titles/{kind}/{id}/download", get(play::download_offer))
        .route("/v1/titles/{kind}/{id}/seasons/{n}", get(titles::season))
        .route("/v1/nav", get(pages::nav))
        .route("/v1/screens/{name}", get(pages::screen))
        .route("/v1/more/{cursor}", get(pages::more))
        .route("/v1/search", get(pages::search))
        .route("/v1/search/suggest", get(pages::suggest))
        .route("/v1/notifications", get(notifications::list))
        .route("/v1/notifications/count", get(notifications::count))
        .route("/v1/notifications/read", post(notifications::mark_read))
        .route("/v1/commands", post(commands::commands))
        .route("/v1/changes", get(commands::changes))
        .route("/v1/play", post(play::play))
        .route("/v1/play/{id}/more", post(play::more))
        .route("/v1/play/{id}/download", post(play::download))
        .route("/v1/downloads", post(play::download_ask))
        .route("/v1/play/{id}/marks", post(play::marks))
        .route("/v1/play/{id}/events", post(play::events))
        .route("/v1/play/{id}/key", post(play::key))
        .route("/v1/play/{id}/key/cert", get(play::key_cert))
        .route("/v1/subtitles", get(play::list_subtitles))
        .route("/v1/subtitles/{file}", get(play::subtitle_file))
        .route("/v1/reports", post(play::report))
        .fallback(nothing_here)
        .layer(CatchPanicLayer::custom(panicked))
        .layer(from_fn_with_state(state.clone(), guard))
        .layer(from_fn_with_state(
            Pressed::default(),
            crate::pressed::layer,
        ))
        .layer(CompressionLayer::new())
        .layer(cors())
        .with_state(state)
}
