//! Modal focus containment and focus restoration to the opener.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

const FOCUSABLE: &str = "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])";

fn focusable_elements(root: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    let Ok(list) = root.query_selector_all(FOCUSABLE) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for idx in 0..list.length() {
        if let Some(node) = list.item(idx)
            && let Ok(el) = node.dyn_into::<web_sys::HtmlElement>()
        {
            found.push(el);
        }
    }
    found
}

/// Move focus into `container` on mount, wrap `Tab` / `Shift+Tab` inside it, and restore focus to
/// the previously focused element on cleanup if it is still connected.
pub fn trap_modal<E>(container: NodeRef<E>)
where
    E: leptos::html::ElementType + 'static,
    E::Output: JsCast + Clone + 'static,
{
    let opener = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());

    Effect::new(move |_| {
        let Some(node) = container.get() else {
            return;
        };
        let Ok(root) = node.dyn_into::<web_sys::HtmlElement>() else {
            return;
        };
        let list = focusable_elements(&root);
        if let Some(first) = list.first() {
            let _ = first.focus();
        } else {
            let _ = root.set_attribute("tabindex", "-1");
            let _ = root.focus();
        }
    });

    let _tab = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() != "Tab" {
            return;
        }
        let Some(node) = container.get_untracked() else {
            return;
        };
        let Ok(root) = node.dyn_into::<web_sys::Element>() else {
            return;
        };
        let list = focusable_elements(&root);
        if list.is_empty() {
            event.prevent_default();
            return;
        }
        let active = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element());
        let first = &list[0];
        let last = &list[list.len() - 1];
        let inside = active
            .as_ref()
            .is_some_and(|el| root.contains(Some(el.as_ref())));
        if event.shift_key() {
            let at_first = active.as_ref().is_some_and(|el| el == first.as_ref());
            if at_first || !inside {
                event.prevent_default();
                let _ = last.focus();
            }
        } else {
            let at_last = active.as_ref().is_some_and(|el| el == last.as_ref());
            if at_last || !inside {
                event.prevent_default();
                let _ = first.focus();
            }
        }
    });

    on_cleanup(move || {
        if let Some(el) = opener
            && el.is_connected()
        {
            let _ = el.focus();
        }
    });
}
