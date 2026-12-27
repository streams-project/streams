//! The files port: hand the viewer a file that their browser keeps, with what a browser has.
//!
//! One use today, the account export (`GET /v1/account/export`). The bytes never leave this page:
//! they become a `Blob`, a short-lived object address names it, and a hidden link with `download`
//! asks the browser to save it. The address is revoked after a brief grace window once the browser
//! has started the save, so nothing of the export stays reachable from the page.

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

/// Ask the browser to save `bytes` as a file called `name` of media type `media`. True when the
/// browser took the request; false when this page has no document or the browser refused a step.
pub fn save(name: &str, media: &str, bytes: &[u8]) -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(document) = window.document() else {
        return false;
    };
    let Some(body) = document.body() else {
        return false;
    };
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(bytes).into());
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(media);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag) else {
        return false;
    };
    let Ok(address) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return false;
    };
    let link = document
        .create_element("a")
        .ok()
        .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    let Some(link) = link else {
        let _ = web_sys::Url::revoke_object_url(&address);
        return false;
    };
    link.set_href(&address);
    link.set_download(name);
    let _ = link.set_attribute("hidden", "");
    let _ = body.append_child(&link);
    link.click();
    link.remove();
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&address);
    });
    // Leave a brief grace window before revoking so WebKit/Safari does not abort blob: downloads.
    let _ =
        window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 1_000);
    true
}
