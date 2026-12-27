//! One tab stop for a group, and the arrows to move inside it.

use gpui::{App, Axis, ElementId, FocusHandle, KeyDownEvent, Window};

/// The index reached by `key` from `current`, wrapping around, skipping unavailable items.
pub(crate) fn step(
    key: &str,
    axis: Axis,
    current: Option<usize>,
    len: usize,
    mut is_available: impl FnMut(usize) -> bool,
) -> Option<usize> {
    let (backward, forward) = match axis {
        Axis::Horizontal => ("left", "right"),
        Axis::Vertical => ("up", "down"),
    };
    let from_end = |distance: usize| (len - 1 + len - distance % len) % len;
    let mut candidates: Box<dyn Iterator<Item = usize>> = match (key, current) {
        _ if len == 0 => return None,
        ("home", _) => Box::new(0..len),
        ("end", _) => Box::new((0..len).map(from_end)),
        (key, None) if key == forward => Box::new(0..len),
        (key, None) if key == backward => Box::new((0..len).map(from_end)),
        (key, Some(current)) if key == forward => {
            Box::new((1..=len).map(move |distance| (current + distance) % len))
        }
        (key, Some(current)) if key == backward => {
            Box::new((1..=len).map(move |distance| (current + len - distance) % len))
        }
        _ => return None,
    };
    candidates.find(|index| is_available(*index))
}

pub(crate) fn is_plain(event: &KeyDownEvent) -> bool {
    !event.keystroke.modifiers.modified()
}

/// The focus handle of a group, and whether to draw its ring on the current item.
pub(crate) fn group_focus(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> (FocusHandle, bool) {
    let handle = window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone();
    let has_ring = handle.is_focused(window) && window.last_input_was_keyboard();
    (handle, has_ring)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertical(key: &str, current: Option<usize>, len: usize) -> Option<usize> {
        step(key, Axis::Vertical, current, len, |index| index != 1)
    }

    #[test]
    fn wraps_and_skips_unavailable_items() {
        assert_eq!(vertical("down", Some(0), 3), Some(2));
        assert_eq!(vertical("down", Some(2), 3), Some(0));
        assert_eq!(vertical("up", Some(0), 3), Some(2));
        assert_eq!(vertical("up", None, 3), Some(2));
        assert_eq!(vertical("end", Some(0), 2), Some(0));
    }

    #[test]
    fn ignores_other_keys_and_empty_groups() {
        assert_eq!(vertical("left", Some(0), 3), None);
        assert_eq!(vertical("down", None, 0), None);
        assert_eq!(step("down", Axis::Vertical, None, 2, |_| false), None);
    }
}
