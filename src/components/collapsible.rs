//! A section that folds.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::{ValueHandler, button::IconButton},
    icon::{Icon, IconName},
    metrics::{radius, size, space},
    surface::FocusRing,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Content under a title that shows or hides it.
#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    title: SharedString,
    is_open: bool,
    count: Option<usize>,
    note: Option<SharedString>,
    actions: Vec<IconButton>,
    content: Vec<AnyElement>,
    on_toggle: Option<ValueHandler<bool>>,
}

impl Collapsible {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, is_open: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            is_open,
            count: None,
            note: None,
            actions: Vec::new(),
            content: Vec::new(),
            on_toggle: None,
        }
    }

    /// How many items it holds, readable while it is closed.
    #[must_use]
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// A few words at the end of the title.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    #[must_use]
    pub fn action(mut self, action: IconButton) -> Self {
        self.actions.push(action);
        self
    }

    /// Called with whether the section must be open.
    #[must_use]
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Collapsible {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.ink;
        let is_open = self.is_open;
        let title = div()
            .id("title")
            .role(Role::Button)
            .aria_label(self.title.clone())
            .aria_expanded(is_open)
            .tab_index(0)
            .flex()
            .flex_1()
            .items_center()
            .min_w_0()
            .gap(px(6.))
            .h(size::ROW)
            .pr(space::S2)
            .rounded(radius::CONTROL)
            .text_label()
            .focus_ring(theme, None)
            .when_some(self.on_toggle, |title, on_toggle| {
                title
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.surface.raised_hover))
                    .on_click(move |_, window, cx| on_toggle(!is_open, window, cx))
            })
            .child(
                Icon::new(if is_open {
                    IconName::CaretDown
                } else {
                    IconName::CaretRight
                })
                .color(ink.mid),
            )
            .child(div().min_w_0().truncate().child(self.title))
            .children(self.count.map(|count| {
                div()
                    .text_data()
                    .text_color(ink.low)
                    .child(count.to_string())
            }))
            .children(self.note.map(|note| {
                div()
                    .flex_none()
                    .ml_auto()
                    .text_note()
                    .text_color(ink.low)
                    .child(note)
            }));
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(title)
                    .children(self.actions),
            )
            .when(is_open, |section| {
                section.child(
                    div()
                        .flex()
                        .flex_col()
                        .pt(space::S1)
                        // Under the title, not under the chevron.
                        .pl(size::ICON + px(6.))
                        .children(self.content),
                )
            })
    }
}
