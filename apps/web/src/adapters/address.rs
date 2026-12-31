//! The address port: the bar, the back button and what they mean to the core.

use contract::address;
use contract::core_msg::{RouteTarget, Target};

use crate::host::window;

const OPS: &str = "/ops";
const TITLE_DEPTH_KEY: &str = "titleDepth";

pub fn pathname() -> String {
    window()
        .location()
        .pathname()
        .unwrap_or_else(|_| String::from("/"))
}

/// True when `path` addresses a title pop-up route.
#[must_use]
pub fn is_title_path(path: &str) -> bool {
    let bare = path.split(['?', '#']).next().unwrap_or(path);
    bare.starts_with(address::TITLE)
}

fn encode_title_depth(depth: Option<u32>) -> wasm_bindgen::JsValue {
    let Some(depth) = depth.filter(|&d| d > 0) else {
        return wasm_bindgen::JsValue::NULL;
    };
    let state = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &state,
        &wasm_bindgen::JsValue::from_str(TITLE_DEPTH_KEY),
        &wasm_bindgen::JsValue::from_f64(f64::from(depth)),
    );
    state.into()
}

fn decode_title_depth(state: &wasm_bindgen::JsValue) -> Option<u32> {
    if !state.is_object() || state.is_null() {
        return None;
    }
    let raw = js_sys::Reflect::get(state, &wasm_bindgen::JsValue::from_str(TITLE_DEPTH_KEY))
        .ok()?
        .as_f64()?;
    if !raw.is_finite() || raw < 1.0 || raw.fract() != 0.0 || raw > f64::from(u32::MAX) {
        return None;
    }
    Some(raw as u32)
}

/// The title pop-up depth recorded on the active browser history entry, if any.
pub fn title_depth() -> Option<u32> {
    let history = window().history().ok()?;
    let state = history.state().ok()?;
    decode_title_depth(&state)
}

/// True when `path` addresses the operator health console.
#[must_use]
pub fn is_ops_path(path: &str) -> bool {
    let bare = path.split(['?', '#']).next().unwrap_or(path);
    bare.trim_end_matches('/') == OPS
}

pub fn open_ops() {
    if is_ops_path(&pathname()) {
        return;
    }
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(OPS));
    }
}

pub fn leave_ops(target_address: &str) {
    if !is_ops_path(&pathname()) || is_ops_path(target_address) {
        return;
    }
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(target_address));
    }
}

pub fn current() -> String {
    let location = window().location();
    let path = location.pathname().unwrap_or_else(|_| "/".to_owned());
    let query = location.search().unwrap_or_default();
    format!("{path}{query}")
}

/// The word after the `#`, which names a place on a page the core has one address for.
pub fn fragment() -> String {
    let raw = window().location().hash().unwrap_or_default();
    raw.trim_start_matches('#').to_owned()
}

/// Open another place of the page in view, as a step the browser's own Back walks through.
pub fn set_fragment(word: &str) {
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("{}#{word}", current())),
        );
    }
}

/// One step back, as the viewer's own back button would.
pub fn back() {
    if let Ok(history) = window().history() {
        let _ = history.back();
    }
}

/// Step back `steps` entries in browser history (clamped to at least 1).
pub fn back_by(steps: i32) {
    let steps = steps.max(1);
    if steps == 1 {
        back();
        return;
    }
    if let Ok(history) = window().history() {
        let _ = history.go_with_delta(-steps);
    }
}

fn in_address(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

/// The address a target lives at, so the bar and the back button stay true.
fn address_of(target: &RouteTarget) -> Option<String> {
    let title = target.title.as_ref();
    let pair = title.map(|title| (title.kind().word(), title.id()));
    let address = match target.target {
        Target::Start => "/".to_owned(),
        Target::SignIn => match &target.next {
            Some(next) => format!("{}?next={}", address::SIGN_IN, in_address(next)),
            None => address::SIGN_IN.to_owned(),
        },
        Target::Activate => match &target.code {
            Some(code) => format!("/activate?code={}", in_address(code)),
            None => "/activate".to_owned(),
        },
        Target::Profiles => address::PROFILES.to_owned(),
        Target::Home => address::HOME.to_owned(),
        Target::KidsHome => "/kids".to_owned(),
        Target::Title => {
            let (kind, id) = pair?;
            format!("{}{kind}-{id}", address::TITLE)
        }
        Target::Watch => {
            let (kind, id) = pair?;
            match &target.episode {
                Some(episode) => {
                    format!("/watch/{kind}/{id}/{}/{}", episode.season, episode.episode)
                }
                None => format!("/watch/{kind}/{id}"),
            }
        }
        Target::Screen => address::of_screen(target.screen?, target.genre.as_deref()),
        _ => return None,
    };
    Some(address)
}

pub fn write(target: &RouteTarget, state: impl FnOnce(bool) -> Option<u32>) {
    let Some(address) = address_of(target) else {
        let _ = state(false);
        return;
    };
    let pushed = address != current();
    let depth = state(pushed);
    if !pushed {
        return;
    }
    if let Ok(history) = window().history() {
        let entry = encode_title_depth(depth);
        let _ = history.push_state_with_url(&entry, "", Some(&address));
    }
}

#[cfg(test)]
mod tests {
    use super::{is_ops_path, is_title_path};

    #[test]
    fn recognizes_ops_paths_with_or_without_trailing_slash_or_query() {
        assert!(is_ops_path("/ops"));
        assert!(is_ops_path("/ops/"));
        assert!(is_ops_path("/ops?refresh=1"));
        assert!(!is_ops_path("/"));
        assert!(!is_ops_path("/browse"));
        assert!(!is_ops_path("/ops/extra"));
    }

    #[test]
    fn recognizes_title_paths_with_or_without_query_or_fragment() {
        assert!(is_title_path("/title/movie-101"));
        assert!(is_title_path("/title/tv-42?x=1#cast"));
        assert!(!is_title_path("/browse"));
        assert!(!is_title_path("/watch/movie/101"));
    }
}
