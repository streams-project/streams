//! Modal focus containment and focus restoration to the opener.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::on_window;

const FOCUSABLE: &str = "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])";

/// Stack of active modal focus traps so nested or overlapping modals (for example Report over
/// Details, or Profiles gate over Details) never fight over Tab handling.
#[derive(Default)]
struct ModalStack(Vec<u64>);

impl ModalStack {
    fn push(&mut self, id: u64) {
        self.0.push(id);
    }

    fn remove(&mut self, id: u64) {
        self.0.retain(|&entry| entry != id);
    }

    fn is_top(&self, id: u64) -> bool {
        self.0.last() == Some(&id)
    }
}

thread_local! {
    static NEXT_MODAL: Cell<u64> = const { Cell::new(1) };
    static MODAL_STACK: RefCell<ModalStack> = RefCell::new(ModalStack::default());
}

fn next_modal_id() -> u64 {
    NEXT_MODAL.with(|cell| {
        let id = cell.get();
        cell.set(id.wrapping_add(1).max(1));
        id
    })
}

/// True when a control's computed display, visibility and layout box allow keyboard focus.
fn is_visible_control(display: &str, visibility: &str, width: f64, height: f64) -> bool {
    display != "none"
        && !matches!(visibility, "hidden" | "collapse")
        && (width > 0.0 || height > 0.0)
}

fn is_active_root(root: &web_sys::Element) -> bool {
    matches!(root.closest("[inert], [aria-hidden=\"true\"]"), Ok(None))
}

fn is_element_visible(el: &web_sys::Element) -> bool {
    if !matches!(el.closest("[inert], [hidden]"), Ok(None)) {
        return false;
    }
    let rect = el.get_bounding_client_rect();
    let Some(style) = web_sys::window().and_then(|w| w.get_computed_style(el).ok().flatten())
    else {
        return rect.width() > 0.0 || rect.height() > 0.0;
    };
    let display = style.get_property_value("display").unwrap_or_default();
    let visibility = style.get_property_value("visibility").unwrap_or_default();
    is_visible_control(&display, &visibility, rect.width(), rect.height())
}

fn focusable_elements(root: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    let Ok(list) = root.query_selector_all(FOCUSABLE) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for idx in 0..list.length() {
        if let Some(node) = list.item(idx)
            && let Ok(el) = node.dyn_into::<web_sys::HtmlElement>()
            && is_element_visible(el.as_ref())
        {
            found.push(el);
        }
    }
    found
}

/// Return keyboard focus to `el` once any sibling `inert` attribute clearing in the same flush has
/// settled, without stealing focus from another open modal.
pub fn restore(el: web_sys::HtmlElement) {
    if !el.is_connected() {
        return;
    }
    let _ = el.focus();
    let focused = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|active| active.is_same_node(Some(el.as_ref())));
    if !focused {
        request_animation_frame(move || {
            if !el.is_connected() || !is_element_visible(el.as_ref()) {
                return;
            }
            let el_modal = el.closest("[aria-modal=\"true\"]").ok().flatten();
            let active_in_other_modal = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.active_element())
                .and_then(|active| active.closest("[aria-modal=\"true\"]").ok().flatten())
                .filter(is_active_root)
                .is_some_and(|modal| {
                    el_modal
                        .as_ref()
                        .is_none_or(|mine| !modal.is_same_node(Some(mine.as_ref())))
                });
            if !active_in_other_modal {
                let _ = el.focus();
            }
        });
    }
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
    let modal_id = next_modal_id();
    MODAL_STACK.with_borrow_mut(|stack| stack.push(modal_id));
    on_cleanup(move || {
        MODAL_STACK.with_borrow_mut(|stack| stack.remove(modal_id));
    });

    Effect::new(move |_| {
        let Some(node) = container.get() else {
            return;
        };
        let Ok(root) = node.dyn_into::<web_sys::HtmlElement>() else {
            return;
        };
        if !is_active_root(root.as_ref()) {
            return;
        }
        let list = focusable_elements(&root);
        if let Some(first) = list.first() {
            let _ = first.focus();
        } else {
            let _ = root.set_attribute("tabindex", "-1");
            let _ = root.focus();
        }
    });

    on_window(leptos::ev::keydown, move |event| {
        if event.key() != "Tab" || event.default_prevented() {
            return;
        }
        if !MODAL_STACK.with_borrow(|stack| stack.is_top(modal_id)) {
            return;
        }
        let Some(node) = container.get_untracked() else {
            return;
        };
        let Ok(root) = node.dyn_into::<web_sys::Element>() else {
            return;
        };
        if !is_active_root(&root) {
            return;
        }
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
        if let Some(el) = opener {
            restore(el);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{ModalStack, Walk, is_visible_control, landed};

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

    #[test]
    fn hidden_or_zero_box_controls_are_excluded_from_focus_traps() {
        assert!(is_visible_control("inline-flex", "visible", 40.0, 40.0));
        assert!(is_visible_control("block", "visible", 100.0, 0.0));
        assert!(!is_visible_control("none", "visible", 0.0, 0.0));
        assert!(!is_visible_control("none", "visible", 24.0, 24.0));
        assert!(!is_visible_control("flex", "hidden", 40.0, 40.0));
        assert!(!is_visible_control("flex", "collapse", 40.0, 40.0));
        // A button inside a `display: none` ancestor has a zero layout box.
        assert!(!is_visible_control("inline-block", "visible", 0.0, 0.0));
    }

    #[test]
    fn only_the_topmost_modal_handles_tab_even_when_nested_or_closed_out_of_order() {
        let mut stack = ModalStack::default();
        stack.push(1);
        assert!(stack.is_top(1));
        stack.push(2);
        assert!(!stack.is_top(1));
        assert!(stack.is_top(2));
        // Closing an underlying modal leaves the topmost modal active.
        stack.remove(1);
        assert!(stack.is_top(2));
        stack.remove(2);
        assert!(!stack.is_top(2));
    }
}
