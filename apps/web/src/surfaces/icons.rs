//! The marks this surface draws inside its controls.
//!
//! Every one is a decoration: the control around it carries the words, so each is hidden from a
//! reader. They take the colour of the text around them and their size from the style sheet.

use leptos::prelude::*;

pub const PLAY: &str = "M6 20.196V3.804a1 1 0 0 1 1.53-.848l13.113 8.196a1 1 0 0 1 0 1.696L7.53 21.044A1 1 0 0 1 6 20.196";
pub const PAUSE: &str = "M6 5h2v14H6zm10 0h2v14h-2z";
pub const SPEED: &str = "M20 13c0 2.21-.895 4.21-2.343 5.657l1.414 1.414A9.97 9.97 0 0 0 22 13c0-5.523-4.477-10-10-10S2 7.477 2 13a9.97 9.97 0 0 0 2.929 7.071l1.414-1.414A8 8 0 1 1 20 13m-4.707-4.707l-4.5 4.5l1.414 1.414l4.5-4.5z";
pub const FULL_SCREEN: &str =
    "M8 3v2H4v4H2V3zM2 21v-6h2v4h4v2zm20 0h-6v-2h4v-4h2zm0-12h-2V5h-4V3h6z";
pub const SPEAKER: &str = "M6.603 10L10 7.22v9.56L6.603 14H3v-4zM2 16h3.889l5.294 4.332a.5.5 0 0 0 .817-.387V4.055a.5.5 0 0 0-.817-.387L5.89 8H2a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1m21-4c0 3.292-1.446 6.246-3.738 8.262l-1.418-1.418A8.98 8.98 0 0 0 21 12a8.98 8.98 0 0 0-3.155-6.844l1.417-1.418A10.97 10.97 0 0 1 23 12m-5 0a5.99 5.99 0 0 0-2.287-4.713l-1.429 1.429A4 4 0 0 1 16 12c0 1.36-.679 2.561-1.716 3.284l1.43 1.43A5.99 5.99 0 0 0 18 12";
pub const MUTED: &str = "M10 7.22L6.603 10H3v4h3.603L10 16.78zM5.889 16H2a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1h3.889l5.294-4.332a.5.5 0 0 1 .817.387v15.89a.5.5 0 0 1-.817.387zm14.525-4l3.536 3.536l-1.415 1.414L19 13.414l-3.536 3.536l-1.414-1.414L17.586 12L14.05 8.465l1.414-1.415L19 10.586l3.535-3.536l1.415 1.415z";
pub const RESTART: &str = "M18.537 19.567A9.96 9.96 0 0 1 12 22C6.477 22 2 17.523 2 12S6.477 2 12 2s10 4.477 10 10c0 2.136-.67 4.116-1.81 5.74L17 12h3a8 8 0 1 0-2.46 5.772z";
pub const SUBTITLES_256: &str = "M84 100a12 12 0 0 1 12-12h64a12 12 0 0 1 0 24H96a12 12 0 0 1-12-12m12 52h64a12 12 0 0 0 0-24H96a12 12 0 0 0 0 24m140-96v128a20 20 0 0 1-20 20h-58.11l-12.52 21.92a20 20 0 0 1-34.74 0L98.11 204H40a20 20 0 0 1-20-20V56a20 20 0 0 1 20-20h176a20 20 0 0 1 20 20m-24 4H44v120h61.07a12 12 0 0 1 10.42 6.05L128 207.94l12.51-21.89a12 12 0 0 1 10.42-6.05H212Z";
pub const ADD: &str = "M11 11V5h2v6h6v2h-6v6h-2v-6H5v-2z";
/// Two strokes crossing: what clears a field.
pub const CROSS: &str = "M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z";
pub const CHECK: &str = "m10 15.17l9.192-9.191l1.414 1.414L10 17.999l-6.364-6.364l1.414-1.414z";
pub const CARET: &str = "m12 16l-6-6h12z";
/// A stroke that points down: there is more of this under it.
pub const DOWN: &str = "M12 16 5 9l1.4-1.4 5.6 5.6 5.6-5.6L19 9z";
pub const SEARCH: &str = "m18.031 16.617l4.283 4.282l-1.415 1.415l-4.282-4.283A8.96 8.96 0 0 1 11 20c-4.968 0-9-4.032-9-9s4.032-9 9-9s9 4.032 9 9a8.96 8.96 0 0 1-1.969 5.617m-2.006-.742A6.98 6.98 0 0 0 18 11c0-3.867-3.133-7-7-7s-7 3.133-7 7s3.133 7 7 7a6.98 6.98 0 0 0 4.875-1.975z";
pub const BELL: &str = "M20 17h2v2H2v-2h2v-7a8 8 0 1 1 16 0zm-2 0v-7a6 6 0 0 0-12 0v7zm-9 4h6v2H9z";
/// Points to the start of a line, so it turns over where lines run the other way (`.icon-turns`).
pub const BACK: &str =
    "M7.828 11H20v2H7.828l5.364 5.364l-1.414 1.414L4 12l7.778-7.778l1.414 1.414z";
/// Points to the end of a line, and turns over as `BACK` does.
pub const ONWARD: &str = "M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6-6-6Z";
pub const MAIL: &str = "M20 4H4a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h16a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2Zm0 14H4V8l8 5 8-5v10Zm-8-7L4 6h16l-8 5Z";
pub const SCREEN: &str = "M21 3H3a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h5v2h8v-2h5a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2Zm0 14H3V5h18v12Z";
pub const DEVICES: &str = "M4 6h18V4H4a2 2 0 0 0-2 2v11H0v3h14v-3H4V6Zm19 2h-6c-.55 0-1 .45-1 1v10c0 .55.45 1 1 1h6c.55 0 1-.45 1-1V9c0-.55-.45-1-1-1Zm-1 9h-4v-7h4v7Z";
pub const LEAVE: &str = "M10 6v2H5v11h11v-5h2v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zm11-3v8h-2V6.413l-7.793 7.794l-1.414-1.414L17.585 5H13V3z";
pub const GLOBE: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm6.93 6h-2.95a15.7 15.7 0 0 0-1.38-3.56A8.03 8.03 0 0 1 18.92 8ZM12 4.04c.83 1.2 1.48 2.53 1.91 3.96h-3.82c.43-1.43 1.08-2.76 1.91-3.96ZM4.26 14a8.2 8.2 0 0 1 0-4h3.38a16.5 16.5 0 0 0 0 4H4.26Zm.82 2h2.95c.32 1.25.78 2.45 1.38 3.56A8 8 0 0 1 5.08 16Zm2.95-8H5.08a8 8 0 0 1 4.33-3.56A15.7 15.7 0 0 0 8.03 8ZM12 19.96A14 14 0 0 1 10.09 16h3.82A14 14 0 0 1 12 19.96ZM14.34 14H9.66a14.7 14.7 0 0 1 0-4h4.68a14.6 14.6 0 0 1 0 4Zm.25 5.56c.6-1.11 1.06-2.31 1.38-3.56h2.95a8.03 8.03 0 0 1-4.33 3.56ZM16.36 14a16.5 16.5 0 0 0 0-4h3.38a8.2 8.2 0 0 1 0 4h-3.38Z";
pub const NEXT: &str = "M6 18l8.5-6L6 6v12Zm2-8.14L11.03 12 8 14.14V9.86ZM16 6h2v12h-2V6Z";
pub const PREVIEW: &str = "M10 16.5l6-4.5-6-4.5v9ZM12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16Z";
pub const STAR: &str = "M22 9.24l-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24ZM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4Z";
pub const HISTORY: &str = "M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6a7 7 0 1 1 2.05 4.95l-1.42 1.42A9 9 0 1 0 13 3Zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12Z";
pub const DOWNLOAD: &str =
    "M3 19h18v2H3zm10-5.828L19.071 7.1l1.414 1.414L12 17L3.515 8.515L4.929 7.1L11 13.173V2h2z";
pub const TRANSFER: &str =
    "M6.99 11 3 15l3.99 4v-3H14v-2H6.99v-3ZM21 9l-3.99-4v3H10v2h7.01v3L21 9Z";
pub const PERSON: &str = "M4 22a8 8 0 1 1 16 0h-2a6 6 0 0 0-12 0zm8-9c-3.315 0-6-2.685-6-6s2.685-6 6-6s6 2.685 6 6s-2.685 6-6 6m0-2c2.21 0 4-1.79 4-4s-1.79-4-4-4s-4 1.79-4 4s1.79 4 4 4";
pub const GEAR: &str = "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58ZM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2Z";
pub const HELP: &str = "M12 22C6.477 22 2 17.523 2 12S6.477 2 12 2s10 4.477 10 10s-4.477 10-10 10m0-2a8 8 0 1 0 0-16a8 8 0 0 0 0 16m-1-5h2v2h-2zm2-1.645V14h-2v-1.5a1 1 0 0 1 1-1a1.5 1.5 0 1 0-1.471-1.794l-1.962-.393A3.501 3.501 0 1 1 13 13.355";
pub const FLAG: &str =
    "M5 21V4h9.2l.4 2H20v10h-6.2l-.4-2H7v7H5Zm2-9h8.05l.4 2H18V8h-5.05l-.4-2H7v6Z";
/// The three ratings are drawn on 32 squares: see [`wide`].
pub const THUMB_UP: &str = "M26 12h-6V6a3.003 3.003 0 0 0-3-3h-2.133a2.01 2.01 0 0 0-1.98 1.717l-.845 5.917L8.465 16H2v14h21a7.01 7.01 0 0 0 7-7v-7a4.005 4.005 0 0 0-4-4M8 28H4V18h4Zm20-5a5.006 5.006 0 0 1-5 5H10V17.303l3.958-5.937l.91-6.366H17a1 1 0 0 1 1 1v8h8a2.003 2.003 0 0 1 2 2Z";
pub const THUMB_DOWN: &str = "M30 16V9a7.01 7.01 0 0 0-7-7H2v14h6.465l3.577 5.366l.846 5.917A2.01 2.01 0 0 0 14.868 29H17a3.003 3.003 0 0 0 3-3v-6h6a4.005 4.005 0 0 0 4-4M8 14H4V4h4Zm20 2a2.003 2.003 0 0 1-2 2h-8v8a1 1 0 0 1-1 1h-2.133l-.91-6.366L10 14.697V4h13a5.006 5.006 0 0 1 5 5Z";
pub const LOVE: &str = "M20.764 14H15l-.002-4.432C14.998 7.468 13.765 6 12 6h-1C9.473 6 9.246 7.527 9.125 8.348c-.023.15-.683 4.805-.683 4.805L6.399 17H2v13h16.333A6.675 6.675 0 0 0 25 23.333V18.23A4.234 4.234 0 0 0 20.764 14M4 28v-9h2l-.002 9zm19-4.668A4.673 4.673 0 0 1 18.333 28H8v-9.751l2.374-4.47s.798-5.603.843-5.78H12c.97 0 .998 1.409.998 1.57l.002 6.43h7.764c1.234 0 2.236.996 2.236 2.23zm8-10.103v5.104a6.67 6.67 0 0 1-2.998 5.56l-1.004-1.739A4.66 4.66 0 0 0 29 18.333V13.23A2.23 2.23 0 0 0 26.764 11H19l-.002-6.43C18.998 4.409 18.97 3 18 3h-.783c-.018.069-.148.949-.3 2.001h-2.028l.235-1.652C15.246 2.528 15.473 1 17 1h1c1.765 0 2.998 1.467 2.998 3.568L21 9h5.764A4.234 4.234 0 0 1 31 13.23";
pub const EYE: &str = "M12 6a9.77 9.77 0 0 1 8.82 5.5 9.77 9.77 0 0 1-17.64 0A9.77 9.77 0 0 1 12 6Zm0-2C7 4 2.73 7.11 1 11.5 2.73 15.89 7 19 12 19s9.27-3.11 11-7.5C21.27 7.11 17 4 12 4Zm0 5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5Zm0-2a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z";
pub const EYE_OFF: &str = "M12 6a9.77 9.77 0 0 1 8.82 5.5 9.65 9.65 0 0 1-2.41 3.12l1.41 1.41A11.8 11.8 0 0 0 23 11.5C21.27 7.11 17 4 12 4c-1.27 0-2.49.2-3.64.57l1.65 1.65A9.6 9.6 0 0 1 12 6Zm-1.07 1.14L13 9.21c.57.25 1.03.71 1.28 1.28l2.07 2.07c.08-.34.14-.7.14-1.07A4.5 4.5 0 0 0 10.93 7.14ZM2.01 3.87l2.68 2.68A11.74 11.74 0 0 0 1 11.5C2.73 15.89 7 19 12 19c1.52 0 2.98-.29 4.32-.82l3.42 3.42 1.41-1.41L3.42 2.45 2.01 3.87Zm7.5 7.5 2.61 2.61a2.5 2.5 0 0 1-2.61-2.61Zm-3.4-3.4 1.75 1.75a4.5 4.5 0 0 0 5.91 5.91l.98.98c-.88.24-1.8.38-2.75.38a9.77 9.77 0 0 1-8.82-5.5 9.9 9.9 0 0 1 2.93-3.52Z";
pub const ALERT: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm1 15h-2v-2h2v2Zm0-4h-2V7h2v6Z";
pub const LOCK: &str = "M19 10h1a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V11a1 1 0 0 1 1-1h1V9a7 7 0 0 1 14 0zM5 12v8h14v-8zm6 2h2v4h-2zm6-4V9A5 5 0 0 0 7 9v1z";
pub const FACE: &str = "M12 22C6.477 22 2 17.523 2 12S6.477 2 12 2s10 4.477 10 10s-4.477 10-10 10m0-2a8 8 0 1 0 0-16a8 8 0 0 0 0 16m-4-7h8a4 4 0 0 1-8 0m0-2a1.5 1.5 0 1 1 0-3a1.5 1.5 0 0 1 0 3m8 0a1.5 1.5 0 1 1 0-3a1.5 1.5 0 0 1 0 3";
/// A screen with two lines of words at its foot.
pub const SUBTITLES: &str = "M7.875 9.375a1.125 1.125 0 0 1 1.125 -1.125h6a1.125 1.125 0 0 1 0 2.25H9a1.125 1.125 0 0 1 -1.125 -1.125m1.125 4.875h6a1.125 1.125 0 0 0 0 -2.25H9a1.125 1.125 0 0 0 0 2.25m13.125 -9v12a1.875 1.875 0 0 1 -1.875 1.875h-5.448l-1.174 2.055a1.875 1.875 0 0 1 -3.257 0L9.198 19.125H3.75a1.875 1.875 0 0 1 -1.875 -1.875V5.25a1.875 1.875 0 0 1 1.875 -1.875h16.5a1.875 1.875 0 0 1 1.875 1.875m-2.25 0.375H4.125v11.25h5.725a1.125 1.125 0 0 1 0.977 0.567L12 19.494l1.173 -2.052a1.125 1.125 0 0 1 0.977 -.567H19.875Z";
pub const EDIT: &str = "M14.06 9.02l.92.92L5.92 19H5v-.92l9.06-9.06ZM17.66 3a1 1 0 0 0-.7.29l-1.83 1.83 3.75 3.75 1.83-1.83a1 1 0 0 0 0-1.41l-2.34-2.34a1 1 0 0 0-.71-.29Zm-3.6 3.19L3 17.25V21h3.75L17.81 9.94l-3.75-3.75Z";

/// One mark.
pub fn icon(shape: &'static str) -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <path fill="currentColor" fill-rule="evenodd" d=shape/>
        </svg>
    }
}

/// A mark that points along the line, turned over where lines run from right to left.
pub fn turning(shape: &'static str) -> impl IntoView {
    view! {
        <svg class="icon icon-turns" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <path fill="currentColor" d=shape/>
        </svg>
    }
}

/// A mark drawn on 32 squares and not 24.
pub fn wide(shape: &'static str) -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 32 32" aria-hidden="true" focusable="false">
            <path fill="currentColor" d=shape/>
        </svg>
    }
}

/// A mark drawn on 256 squares (shared subtitles glyph).
pub fn icon_256(shape: &'static str) -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 256 256" aria-hidden="true" focusable="false">
            <path fill="currentColor" d=shape/>
        </svg>
    }
}

/// Shared stroke-based Seek Back 10s icon (`icon_back_10`).
pub fn back_10() -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5">
                <path stroke-linejoin="round" d="m12 5l-1.104-1.545c-.41-.576-.617-.864-.487-1.13c.13-.268.46-.283 1.12-.314Q11.763 2 12 2c5.523 0 10 4.477 10 10s-4.477 10-10 10S2 17.523 2 12a9.99 9.99 0 0 1 4-8"/>
                <path d="M7.992 11.004C8.52 10.584 9 9.891 9.3 10.02s.204.552.204 1.212v4.776m6.498-3.408c0-1.38.066-1.752-.198-2.196s-.924-.406-1.584-.406s-1.14-.038-1.458.322c-.39.42-.222 1.2-.27 2.28c.108 1.44-.186 2.58.264 3.06c.324.396.9.336 1.584.348c.68-.008 1.092.024 1.428-.36c.372-.336.192-1.668.234-3.048Z"/>
            </g>
        </svg>
    }
}

/// Shared stroke-based Seek Forward 10s icon (`icon_forward_10`).
pub fn forward_10() -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5">
                <path stroke-linejoin="round" d="m12 5l1.104-1.545c.41-.576.617-.864.487-1.13c-.13-.268-.46-.283-1.12-.314Q12.237 2 12 2C6.477 2 2 6.477 2 12s4.477 10 10 10s10-4.477 10-10a9.99 9.99 0 0 0-4-8"/>
                <path d="M7.992 11.004C8.52 10.584 9 9.891 9.3 10.02s.204.552.204 1.212v4.776m6.498-3.408c0-1.38.066-1.752-.198-2.196s-.924-.406-1.584-.406s-1.14-.038-1.458.322c-.39.42-.222 1.2-.27 2.28c.108 1.44-.186 2.58.264 3.06c.324.396.9.336 1.584.348c.68-.008 1.092.024 1.428-.36c.372-.336.192-1.668.234-3.048Z"/>
            </g>
        </svg>
    }
}

#[cfg(test)]
mod tests {
    use crate::surfaces::tests_support::source;

    /// The marks every app shows are one set of drawings, `platform/icons/icons.json`.
    #[test]
    fn the_marks_are_the_shared_drawings() {
        for (name, shape) in [
            ("play", super::PLAY),
            ("plus", super::ADD),
            ("locked", super::LOCK),
            ("face", super::FACE),
            ("check", super::CHECK),
            ("caret_down", super::CARET),
            ("search", super::SEARCH),
            ("bell", super::BELL),
            ("back", super::BACK),
            ("leave", super::LEAVE),
            ("download", super::DOWNLOAD),
            ("person", super::PERSON),
            ("question", super::HELP),
            ("gear", super::GEAR),
            ("thumb_up", super::THUMB_UP),
            ("thumb_down", super::THUMB_DOWN),
            ("love", super::LOVE),
        ] {
            let file = source(&format!(
                "apps/apple/Sources/SurfacesShared/Resources/Icons.xcassets/icon_{name}.imageset/icon_{name}.svg"
            ));
            assert!(
                file.contains(&format!(" d=\"{shape}\"")),
                "{name} is drawn apart"
            );
        }
    }
}
