//! Two panels, with an edge that moves.

use std::rc::Rc;

use gpui::{
    Along, AnyElement, App, Axis, Bounds, CursorStyle, DragMoveEvent, ElementId, Empty, EntityId,
    IntoElement, Orientation, Pixels, Point, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::{ValueHandler, roving::is_plain},
    metrics::space,
    theme::ActiveTheme,
};

/// Wide enough to be caught by the pointer. The line it shows is thinner.
const GRAB_WIDTH: Pixels = px(8.);
const KEY_STEP: Pixels = space::S4;

/// Which side of a [`SplitView`] keeps its size when the window changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SplitSide {
    /// The left panel, or the top one.
    #[default]
    Start,
    /// The right panel, or the bottom one.
    End,
}

/// The edge being dragged, told apart from those of the other views.
struct DraggedEdge(EntityId);

/// A panel whose size the user chooses, next to content that takes the rest.
///
/// Keep the size given to [`SplitView::on_resize`], and save it with the preferences of the user.
#[derive(IntoElement)]
pub struct SplitView {
    id: ElementId,
    label: SharedString,
    axis: Axis,
    side: SplitSide,
    size: Pixels,
    min: Pixels,
    max: Pixels,
    default_size: Option<Pixels>,
    panel: AnyElement,
    content: AnyElement,
    on_resize: Option<ValueHandler<Pixels>>,
}

impl SplitView {
    /// `label` names the edge, such as "Width of the file list".
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        size: Pixels,
        panel: impl IntoElement,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            axis: Axis::Horizontal,
            side: SplitSide::default(),
            size,
            min: px(120.),
            max: px(640.),
            default_size: None,
            panel: panel.into_any_element(),
            content: content.into_any_element(),
            on_resize: None,
        }
    }

    /// Put one panel above the other.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }

    /// Where the sized panel sits.
    #[must_use]
    pub fn side(mut self, side: SplitSide) -> Self {
        self.side = side;
        self
    }

    #[must_use]
    pub fn limits(mut self, min: Pixels, max: Pixels) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    /// The size taken back on a double click, and on Enter.
    #[must_use]
    pub fn default_size(mut self, size: Pixels) -> Self {
        self.default_size = Some(size);
        self
    }

    /// Called while the edge moves, with a size already between the limits.
    #[must_use]
    pub fn on_resize(mut self, handler: impl Fn(Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }
}

/// The size of the panel when its edge follows the pointer.
fn size_under(
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    axis: Axis,
    side: SplitSide,
) -> Pixels {
    let from_start = position.along(axis) - bounds.origin.along(axis);
    match side {
        SplitSide::Start => from_start,
        SplitSide::End => bounds.size.along(axis) - from_start,
    }
}

impl RenderOnce for SplitView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (axis, side) = (self.axis, self.side);
        let (min, max) = (self.min, self.max);
        let size = self.size.max(min).min(max);
        let edge = window
            .use_keyed_state((self.id.clone(), "edge"), cx, |_, _| ())
            .entity_id();
        let theme = cx.theme();
        let is_horizontal = axis == Axis::Horizontal;
        let line = theme.line.strong;
        let (lit_line, ring) = (theme.line.control, theme.focus.ring);

        let handle = div()
            .id("edge")
            .group("edge")
            .role(Role::Splitter)
            .aria_label(self.label)
            .aria_orientation(if is_horizontal {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .aria_numeric_value(f32::from(size).into())
            .aria_min_numeric_value(f32::from(min).into())
            .aria_max_numeric_value(f32::from(max).into())
            .absolute()
            .map(|handle| {
                let offset = size - GRAB_WIDTH / 2.;
                match (axis, side) {
                    (Axis::Horizontal, SplitSide::Start) => handle.left(offset),
                    (Axis::Horizontal, SplitSide::End) => handle.right(offset),
                    (Axis::Vertical, SplitSide::Start) => handle.top(offset),
                    (Axis::Vertical, SplitSide::End) => handle.bottom(offset),
                }
            })
            .map(|handle| {
                if is_horizontal {
                    handle.top_0().h_full().w(GRAB_WIDTH)
                } else {
                    handle.left_0().w_full().h(GRAB_WIDTH)
                }
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .bg(line)
                    .group_hover("edge", |style| style.bg(lit_line))
                    .map(|line| {
                        if is_horizontal {
                            line.w(px(1.)).h_full()
                        } else {
                            line.h(px(1.)).w_full()
                        }
                    }),
            )
            .when_some(self.on_resize.clone(), |handle, on_resize| {
                let on_reset = on_resize.clone();
                let default_size = self.default_size.map(|size| size.max(min).min(max));
                handle
                    .occlude()
                    .cursor(if is_horizontal {
                        CursorStyle::ResizeLeftRight
                    } else {
                        CursorStyle::ResizeUpDown
                    })
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(ring))
                    .on_drag(DraggedEdge(edge), |_, _, _, cx| cx.new(|_| Empty))
                    .on_click(move |event, window, cx| {
                        if let Some(default_size) = default_size
                            && (event.is_keyboard() || event.click_count() == 2)
                        {
                            on_reset(default_size, window, cx);
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let (shrink, grow) = match (axis, side) {
                            (Axis::Horizontal, SplitSide::Start) => ("left", "right"),
                            (Axis::Horizontal, SplitSide::End) => ("right", "left"),
                            (Axis::Vertical, SplitSide::Start) => ("up", "down"),
                            (Axis::Vertical, SplitSide::End) => ("down", "up"),
                        };
                        let target = match event.keystroke.key.as_str() {
                            key if key == shrink => size - KEY_STEP,
                            key if key == grow => size + KEY_STEP,
                            "home" => min,
                            "end" => max,
                            _ => return,
                        };
                        if is_plain(event) {
                            cx.stop_propagation();
                            on_resize(target.max(min).min(max), window, cx);
                        }
                    })
            });

        let panel = div()
            .flex_none()
            .overflow_hidden()
            .map(|panel| {
                if is_horizontal {
                    panel.w(size).h_full()
                } else {
                    panel.h(size).w_full()
                }
            })
            .child(self.panel);
        let content = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.content);
        div()
            .id(self.id)
            .relative()
            .flex()
            .when(!is_horizontal, |view| view.flex_col())
            .size_full()
            .when_some(self.on_resize, |view, on_resize| {
                view.on_drag_move(move |event: &DragMoveEvent<DraggedEdge>, window, cx| {
                    if event.drag(cx).0 == edge {
                        let target = size_under(event.event.position, event.bounds, axis, side);
                        on_resize(target.max(min).min(max), window, cx);
                    }
                })
            })
            .map(|view| match side {
                SplitSide::Start => view.child(panel).child(content),
                SplitSide::End => view.child(content).child(panel),
            })
            // Last, to be above the content of both panels.
            .child(handle)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn the_edge_follows_the_pointer_from_each_side() {
        let bounds = Bounds::new(point(px(100.), px(50.)), size(px(800.), px(400.)));
        let pointer = point(px(300.), px(150.));
        let sized = |axis, side| size_under(pointer, bounds, axis, side);
        assert_eq!(sized(Axis::Horizontal, SplitSide::Start), px(200.));
        assert_eq!(sized(Axis::Horizontal, SplitSide::End), px(600.));
        assert_eq!(sized(Axis::Vertical, SplitSide::Start), px(100.));
        assert_eq!(sized(Axis::Vertical, SplitSide::End), px(300.));
    }
}
