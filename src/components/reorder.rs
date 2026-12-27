//! Rows that the user puts in order.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, BoxShadow, Context, CursorStyle, Div, ElementId, EntityId, Hsla,
    IntoElement, KeyDownEvent, Render, RenderOnce, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use crate::{
    components::{ValueHandler, roving::is_plain},
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::FocusRing,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// An item that changes place: taken out of `from`, then put back at `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemMove {
    pub from: usize,
    pub to: usize,
}

impl ItemMove {
    /// Move the item. An index out of the list changes nothing.
    pub fn apply<T>(self, items: &mut Vec<T>) {
        if self.from < items.len() && self.to < items.len() {
            let item = items.remove(self.from);
            items.insert(self.to, item);
        }
    }

    /// The move asked by an arrow, unless the item is already at the end.
    pub(crate) fn from_key(
        event: &KeyDownEvent,
        axis: Axis,
        index: usize,
        len: usize,
    ) -> Option<Self> {
        let (backward, forward) = match axis {
            Axis::Horizontal => ("left", "right"),
            Axis::Vertical => ("up", "down"),
        };
        let to = match event.keystroke.key.as_str() {
            key if key == backward => index.checked_sub(1)?,
            key if key == forward => index + 1,
            _ => return None,
        };
        (to < len).then_some(Self { from: index, to })
    }
}

/// An item under the pointer. `group` keeps it in the list it comes from.
#[derive(Clone)]
struct DraggedItem {
    group: EntityId,
    index: usize,
    label: SharedString,
}

impl Render for DraggedItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(space::S3)
            .py(px(6.))
            .rounded(radius::CONTROL)
            .bg(theme.surface.raised)
            .text_label()
            .text_color(theme.ink.high)
            .shadow(vec![theme.shadow_drag()])
            .child(self.label.clone())
    }
}

/// What makes the items of one list draggable among themselves.
#[derive(Clone)]
pub(crate) struct ReorderGroup {
    id: EntityId,
    axis: Axis,
    on_move: ValueHandler<ItemMove>,
}

impl ReorderGroup {
    pub fn new(
        id: &ElementId,
        axis: Axis,
        on_move: ValueHandler<ItemMove>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = window
            .use_keyed_state((id.clone(), "reorder"), cx, |_, _| ())
            .entity_id();
        Self { id, axis, on_move }
    }

    pub fn draggable(
        &self,
        element: Stateful<Div>,
        index: usize,
        label: SharedString,
    ) -> Stateful<Div> {
        let item = DraggedItem {
            group: self.id,
            index,
            label,
        };
        element.on_drag(item, |item, _, _, cx| cx.new(|_| item.clone()))
    }

    /// Accept the other items. A line shows on which side the item will land.
    pub fn target(&self, element: Stateful<Div>, index: usize, line: Hsla) -> Stateful<Div> {
        let (group, axis, on_move) = (self.id, self.axis, self.on_move.clone());
        element
            .can_drop(move |dragged, _, _| {
                dragged
                    .downcast_ref::<DraggedItem>()
                    .is_some_and(|item| item.group == group && item.index != index)
            })
            .drag_over::<DraggedItem>(move |style, item, _, _| {
                let width = if item.index > index { px(2.) } else { px(-2.) };
                let (x, y) = match axis {
                    Axis::Horizontal => (width, px(0.)),
                    Axis::Vertical => (px(0.), width),
                };
                // An inset shadow pushed to one side: a line that takes no room, unlike a border.
                style.shadow(vec![BoxShadow::new(x, y, line).inset()])
            })
            .on_drop(move |item: &DraggedItem, window, cx| {
                let moved = ItemMove {
                    from: item.index,
                    to: index,
                };
                on_move(moved, window, cx);
            })
    }
}

/// A row of a [`ReorderableList`].
pub struct ReorderableRow {
    id: ElementId,
    label: SharedString,
    content: AnyElement,
}

impl ReorderableRow {
    /// `id` must follow the item, not its position. `label` names it while it moves.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            content: content.into_any_element(),
        }
    }
}

/// Rows with a grip: drag it, or give it the focus and press the arrows.
#[derive(IntoElement)]
pub struct ReorderableList {
    id: ElementId,
    label: SharedString,
    rows: Vec<ReorderableRow>,
    on_move: ValueHandler<ItemMove>,
}

impl ReorderableList {
    /// `on_move` changes the order of the items: see [`ItemMove::apply`].
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        rows: impl IntoIterator<Item = ReorderableRow>,
        on_move: impl Fn(ItemMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rows: rows.into_iter().collect(),
            on_move: Rc::new(on_move),
        }
    }
}

impl RenderOnce for ReorderableList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = ReorderGroup::new(&self.id, Axis::Vertical, self.on_move.clone(), window, cx);
        let theme = cx.theme();
        let count = self.rows.len();
        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .children(self.rows.into_iter().enumerate().map(|(index, row)| {
                let on_move = self.on_move.clone();
                let grip = div()
                    .id("grip")
                    .role(Role::Button)
                    .aria_label(fill_in(&Labels::get(cx).reorder, &[("name", &row.label)]))
                    .tab_index(0)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(size::CONTROL_SM)
                    .rounded(radius::CONTROL)
                    .text_color(theme.ink.low)
                    .cursor(CursorStyle::OpenHand)
                    .hover(|style| style.text_color(theme.ink.high))
                    .focus_ring(theme, None)
                    .on_key_down(move |event, window, cx| {
                        if !is_plain(event) {
                            return;
                        }
                        if let Some(moved) = ItemMove::from_key(event, Axis::Vertical, index, count)
                        {
                            cx.stop_propagation();
                            on_move(moved, window, cx);
                        }
                    })
                    .child(Icon::new(IconName::Grip));
                let element = div()
                    .id(row.id)
                    .role(Role::ListItem)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .min_h(size::CONTROL_LG)
                    .child(group.draggable(grip, index, row.label))
                    .child(div().flex_1().min_w_0().child(row.content));
                group.target(element, index, theme.focus.ring)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_lands_at_the_index_it_was_dropped_on() {
        let moved = |from, to| {
            let mut items = vec!['a', 'b', 'c', 'd'];
            ItemMove { from, to }.apply(&mut items);
            items.into_iter().collect::<String>()
        };
        assert_eq!(moved(0, 2), "bcad");
        assert_eq!(moved(3, 1), "adbc");
        assert_eq!(moved(1, 4), "abcd");
    }
}
