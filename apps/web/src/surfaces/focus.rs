//! Modal focus containment and focus restoration to the opener.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::on_window;

const FOCUSABLE: &str = "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])";

fn focusable_elements(root: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    let Ok(list) = root.query_selector_all(FOCUSABLE) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for idx in 0..list.length() {
        if let Some(node) = list.item(idx)
            && let Ok(el) = node.dyn_into::<web_sys::HtmlElement>()
            && matches!(el.closest("[inert]"), Ok(None))
        {
            found.push(el);
        }
    }
    found
}

/// Where a step through a menu goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    First,
    Last,
    Next,
    Back,
}

/// The place a step lands on among `count`, from `at`. A menu goes round: past the last line is
/// the first. With the keyboard on none of them, a step on starts at the first and a step back at
/// the last.
fn landed(walk: Walk, at: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (walk, at) {
        (Walk::First, _) | (Walk::Next, None) => 0,
        (Walk::Last, _) | (Walk::Back, None | Some(0)) => last,
        (Walk::Next, Some(at)) => {
            if at >= last {
                0
            } else {
                at + 1
            }
        }
        (Walk::Back, Some(at)) => at - 1,
    })
}

/// Move the keyboard through the controls inside `root`.
pub fn walk(root: &web_sys::Element, walk: Walk) {
    let list = focusable_elements(root);
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let at = active.and_then(|active| list.iter().position(|el| el.is_same_node(Some(&active))));
    if let Some(to) = landed(walk, at, list.len()) {
        let _ = list[to].focus();
    }
}

/// Move focus into `container` on mount and wrap `Tab` / `Shift+Tab` inside it. Callers that
/// manage focus restoration themselves (for example, restoring immediately as a close animation
/// starts rather than after unmount) use this directly; [`trap_modal`] adds cleanup restoration.
pub fn trap_modal_contained<E>(container: NodeRef<E>)
where
    E: leptos::html::ElementType + 'static,
    E::Output: JsCast + Clone + 'static,
{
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

    on_window(leptos::ev::keydown, move |event| {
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
            // The first control, or a heading over it that holds the keyboard and is no stop itself.
            let at_first = active.as_ref().is_some_and(|el| {
                el == first.as_ref()
                    || first.compare_document_position(el)
                        & web_sys::Node::DOCUMENT_POSITION_PRECEDING
                        != 0
            });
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

    trap_modal_contained(container);

    on_cleanup(move || {
        if let Some(el) = opener
            && el.is_connected()
        {
            let _ = el.focus();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Walk, landed};

    #[test]
    fn a_menu_goes_round_and_an_empty_one_goes_nowhere() {
        assert_eq!(landed(Walk::Next, Some(0), 3), Some(1));
        assert_eq!(landed(Walk::Next, Some(2), 3), Some(0));
        assert_eq!(landed(Walk::Back, Some(0), 3), Some(2));
        assert_eq!(landed(Walk::Back, Some(2), 3), Some(1));
        assert_eq!(landed(Walk::Next, None, 3), Some(0));
        assert_eq!(landed(Walk::Back, None, 3), Some(2));
        assert_eq!(landed(Walk::First, Some(2), 3), Some(0));
        assert_eq!(landed(Walk::Last, Some(0), 3), Some(2));
        assert_eq!(landed(Walk::Next, None, 0), None);
    }
}
