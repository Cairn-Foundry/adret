//! The tabs, the navigation item and the sidebar.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ClickEvent, CursorStyle, ElementId, IntoElement, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ClickHandler, ValueHandler,
        choice::{ChoiceOption, exclusive_group},
        roving::group_focus,
        tooltip::Tooltip,
    },
    icon::{Icon, IconName},
    metrics::{motion, radius, size, space},
    surface::{FocusRing, SurfaceStyles, inner_line},
    theme::ActiveTheme,
    typography::TextStyles,
};

/// The views of one object. The active tab is cut out of the sheet under it.
///
/// Belongs in a [`crate::components::window::ViewHeader`], directly on the light.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    tabs: Vec<ChoiceOption>,
    selected: usize,
    on_change: Option<ValueHandler<usize>>,
}

impl Tabs {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        tabs: impl IntoIterator<Item = impl Into<ChoiceOption>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: tabs.into_iter().map(Into::into).collect(),
            selected,
            on_change: None,
        }
    }

    /// Called with the index of the chosen tab.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let theme = cx.theme();
        let (slope, glass) = (theme.slope, theme.glass);
        exclusive_group(
            self.id,
            self.label,
            Axis::Horizontal,
            &self.tabs,
            Some(self.selected),
            self.on_change.clone(),
            &handle,
        )
        .role(Role::TabList)
        .gap(space::HALF)
        .text_label()
        .children(self.tabs.into_iter().enumerate().map(|(index, tab)| {
            let is_selected = index == self.selected;
            div()
                .id(index)
                .role(Role::Tab)
                .aria_label(tab.label.clone())
                .aria_selected(is_selected)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(size::CONTROL_LG)
                .px(space::S3)
                .rounded_t(radius::CONTROL)
                .whitespace_nowrap()
                .map(|element| {
                    if is_selected {
                        element
                            .bg(theme.surface.sheet)
                            .text_color(theme.ink.high)
                            .when(has_ring, |element| {
                                element.shadow(vec![inner_line(theme.focus.ring, px(2.))])
                            })
                    } else if tab.is_disabled {
                        element
                            .text_color(slope.ink_mid)
                            .opacity(0.5)
                            .cursor(CursorStyle::OperationNotAllowed)
                    } else {
                        element
                            .text_color(slope.ink_mid)
                            .cursor_pointer()
                            .hover(|style| style.bg(glass.hover).text_color(slope.ink_high))
                    }
                })
                .when_some(
                    self.on_change.clone().filter(|_| !tab.is_disabled),
                    |element, on_change| {
                        element.on_click(move |_, window, cx| on_change(index, window, cx))
                    },
                )
                .children(tab.icon.map(|icon| Icon::new(icon).active(is_selected)))
                .child(tab.label)
        }))
    }
}

/// What a navigation item shows at its end.
enum ItemEnd {
    Data(SharedString),
    Note(SharedString),
}

/// A destination in the sidebar. The smoke clears on the current one.
#[derive(IntoElement)]
pub struct NavItem {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    end: Option<ItemEnd>,
    is_current: bool,
    is_disabled: bool,
    is_collapsed: bool,
    on_click: Option<ClickHandler>,
}

impl NavItem {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            end: None,
            is_current: false,
            is_disabled: false,
            is_collapsed: false,
            on_click: None,
        }
    }

    /// A counter or an identifier at the end of the row.
    #[must_use]
    pub fn data(mut self, data: impl Into<SharedString>) -> Self {
        self.end = Some(ItemEnd::Data(data.into()));
        self
    }

    /// A word at the end of the row.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.end = Some(ItemEnd::Note(note.into()));
        self
    }

    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        self.is_current = current;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for NavItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let glass = theme.glass;
        let end_ink = if self.is_current {
            glass.ink_high
        } else {
            glass.ink_low
        };
        let end = self.end.map(|end| {
            let slot = div().flex_none().ml_auto().text_color(end_ink);
            match end {
                ItemEnd::Data(data) => slot.text_data().child(data),
                ItemEnd::Note(note) => slot.text_note().child(note),
            }
        });
        div()
            .id(self.id)
            .role(Role::Link)
            .aria_label(self.label.clone())
            .aria_selected(self.is_current)
            .flex()
            .flex_none()
            .items_center()
            .gap(space::S2)
            .w_full()
            .h(size::ROW)
            .rounded(radius::CONTROL)
            .text_label()
            .whitespace_nowrap()
            .text_color(glass.ink_mid)
            .map(|item| {
                if self.is_disabled {
                    return item.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
                }
                let item = item
                    .tab_index(0)
                    .cursor_pointer()
                    .focus_ring_inside(glass.focus_ring);
                if self.is_current {
                    item.bg(theme.light.clear).text_color(glass.ink_high)
                } else {
                    item.hover(|style| style.bg(glass.hover).text_color(glass.ink_high))
                }
            })
            .when_some(
                self.on_click.filter(|_| !self.is_disabled),
                |item, on_click| item.on_click(on_click),
            )
            .child(Icon::new(self.icon).active(self.is_current))
            .map(|item| {
                if self.is_collapsed {
                    item.justify_center()
                        .tooltip(Tooltip::new(self.label).build())
                        .tooltip_show_delay(motion::TOOLTIP_DELAY)
                } else {
                    item.px(space::S2)
                        .child(div().min_w_0().truncate().child(self.label))
                        .children(end)
                }
            })
    }
}

/// Destinations that belong together.
pub struct NavSection {
    title: Option<SharedString>,
    items: Vec<NavItem>,
}

impl NavSection {
    pub fn new(items: impl IntoIterator<Item = NavItem>) -> Self {
        Self {
            title: None,
            items: items.into_iter().collect(),
        }
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    fn render(self, is_collapsed: bool, cx: &App) -> AnyElement {
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(space::HALF)
            .when_some(self.title.filter(|_| !is_collapsed), |section, title| {
                section.child(
                    div()
                        .px(space::S2)
                        .pb(space::S1)
                        .text_note()
                        .text_color(cx.theme().glass.ink_low)
                        .child(title),
                )
            })
            .children(self.items.into_iter().map(|mut item| {
                item.is_collapsed = is_collapsed;
                item
            }))
            .into_any_element()
    }
}

/// Smoked glass over the light. Collapses to a column of icons.
#[derive(IntoElement)]
pub struct Sidebar {
    label: SharedString,
    sections: Vec<NavSection>,
    footer: Option<NavSection>,
    is_collapsed: bool,
}

impl Sidebar {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            sections: Vec::new(),
            footer: None,
            is_collapsed: false,
        }
    }

    #[must_use]
    pub fn section(mut self, section: NavSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Destinations kept at the bottom, such as the settings.
    #[must_use]
    pub fn footer(mut self, footer: NavSection) -> Self {
        self.footer = Some(footer);
        self
    }

    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.is_collapsed = collapsed;
        self
    }
}

impl RenderOnce for Sidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = window
            .use_keyed_state("sidebar-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let theme = cx.theme();
        let is_collapsed = self.is_collapsed;
        let container = handle.clone();
        div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label(self.label)
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                let from = window.focused(cx);
                match event.keystroke.key.as_str() {
                    "down" => window.focus_next(cx),
                    "up" => window.focus_prev(cx),
                    _ => return,
                }
                cx.stop_propagation();
                if !container.contains_focused(window, cx)
                    && let Some(from) = from
                {
                    window.focus(&from, cx);
                }
            })
            .flex()
            .flex_none()
            .flex_col()
            .gap(space::S4)
            .h_full()
            .w(if is_collapsed {
                size::SIDEBAR_COLLAPSED
            } else {
                size::SIDEBAR
            })
            .py(space::S3)
            .px(if is_collapsed { px(6.) } else { space::S2 })
            .overflow_y_scroll()
            .smoke(theme)
            .border_r_1()
            .border_color(theme.glass.edge)
            .children(
                self.sections
                    .into_iter()
                    .map(|section| section.render(is_collapsed, cx)),
            )
            .children(
                self.footer
                    .map(|footer| div().mt_auto().child(footer.render(is_collapsed, cx))),
            )
    }
}
