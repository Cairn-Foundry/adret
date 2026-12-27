//! The tabs that the user opens, closes and puts in order.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ElementId, IntoElement, Orientation, RenderOnce, Role, ScrollHandle,
    SharedString, Window, div, prelude::*, px,
};

use crate::{
    components::{
        Handler, ValueHandler,
        button::{ButtonSize, ButtonVariant, IconButton},
        reorder::{ItemMove, ReorderGroup},
        roving::{group_focus, is_plain, step},
        tooltip::Tooltip,
    },
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{motion, radius, size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

const HOVER_GROUP: &str = "tab";

/// A document, a session or a page in a [`TabStrip`].
pub struct StripTab {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    is_unsaved: bool,
    needs_attention: bool,
    is_pinned: bool,
    is_closable: bool,
}

impl StripTab {
    /// `id` must follow the document, not its position.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            is_unsaved: false,
            needs_attention: false,
            is_pinned: false,
            is_closable: true,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show a dot until the changes are saved.
    #[must_use]
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.is_unsaved = unsaved;
        self
    }

    /// Show a bell: something in this tab waits for the user.
    #[must_use]
    pub fn attention(mut self, attention: bool) -> Self {
        self.needs_attention = attention;
        self
    }

    /// Reduce the tab to its icon, and remove its close button. It needs an icon.
    ///
    /// The application keeps the pinned tabs first.
    #[must_use]
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.is_pinned = pinned;
        self
    }

    #[must_use]
    pub fn closable(mut self, closable: bool) -> Self {
        self.is_closable = closable;
        self
    }
}

/// Tabs that the user manages, on the sheet. For the fixed views of one object, use
/// [`crate::components::navigation::Tabs`].
///
/// The arrows change the tab, Alt and the arrows move it, Delete closes it.
#[derive(IntoElement)]
pub struct TabStrip {
    id: ElementId,
    label: SharedString,
    tabs: Vec<StripTab>,
    selected: usize,
    axis: Axis,
    on_change: Option<ValueHandler<usize>>,
    on_close: Option<ValueHandler<usize>>,
    on_move: Option<ValueHandler<ItemMove>>,
    on_add: Option<Handler>,
}

impl TabStrip {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        tabs: impl IntoIterator<Item = StripTab>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: tabs.into_iter().collect(),
            selected,
            axis: Axis::Horizontal,
            on_change: None,
            on_close: None,
            on_move: None,
            on_add: None,
        }
    }

    /// One tab per line, for a panel on the side.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }

    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Let the user close a tab: with its button, Delete or the middle button of the mouse.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Let the user move a tab. The selected tab moves with [`ItemMove::apply`] too: update its
    /// index.
    #[must_use]
    pub fn on_move(mut self, handler: impl Fn(ItemMove, &mut Window, &mut App) + 'static) -> Self {
        self.on_move = Some(Rc::new(handler));
        self
    }

    /// Add a button that opens a tab.
    #[must_use]
    pub fn on_add(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }
}

/// The end of a tab: what waits for the user, then the dot or the button that closes.
fn tab_end(
    tab: &StripTab,
    is_selected: bool,
    on_close: Option<impl Fn(&mut Window, &mut App) + 'static>,
    cx: &App,
) -> Vec<AnyElement> {
    let theme = cx.theme();
    let labels = Labels::get(cx);
    let mut end = Vec::new();
    if tab.needs_attention {
        let label = labels.tab_attention.clone();
        end.push(
            div()
                .id("attention")
                .role(Role::Status)
                .aria_label(label.clone())
                .text_color(theme.light.marker)
                .tooltip(Tooltip::new(label).build())
                .child(Icon::new(IconName::Bell).active(true))
                .into_any_element(),
        );
    }
    let has_button = on_close.is_some();
    if !tab.is_unsaved && !has_button {
        return end;
    }
    let dot = tab.is_unsaved.then(|| {
        div()
            .id("unsaved")
            .role(Role::Status)
            .aria_label(labels.tab_unsaved.clone())
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .when(has_button, |dot| {
                dot.group_hover(HOVER_GROUP, |style| style.invisible())
            })
            .child(div().size(px(8.)).rounded_full().bg(theme.ink.mid))
    });
    let button = on_close.map(|on_close| {
        let label = fill_in(&labels.close_tab, &[("name", &tab.label)]);
        div()
            // An invisible button is not a tab stop either.
            .when(!is_selected || tab.is_unsaved, |button| {
                button
                    .invisible()
                    .group_hover(HOVER_GROUP, |style| style.visible())
            })
            .child(
                IconButton::new("close", IconName::Close, label)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .on_click(move |_, window, cx| on_close(window, cx)),
            )
    });
    end.push(
        div()
            .relative()
            .flex_none()
            .size(size::CONTROL_SM)
            .children(dot)
            .children(button)
            .into_any_element(),
    );
    end
}

impl RenderOnce for TabStrip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let (axis, selected, count) = (self.axis, self.selected, self.tabs.len());
        let is_vertical = axis == Axis::Vertical;
        let scroll = window.use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| {
            (ScrollHandle::new(), None::<usize>)
        });
        let scroll_handle = scroll.update(cx, |(scroll, shown), _| {
            if *shown != Some(selected) {
                *shown = Some(selected);
                scroll.scroll_to_item(selected);
            }
            scroll.clone()
        });
        let group = self
            .on_move
            .clone()
            .map(|on_move| ReorderGroup::new(&self.id, axis, on_move, window, cx));
        let theme = cx.theme();
        let (surface, ink) = (theme.surface, theme.ink);

        let can_close: Vec<bool> = self
            .tabs
            .iter()
            .map(|tab| self.on_close.is_some() && tab.is_closable && !tab.is_pinned)
            .collect();
        let (changed, closed, moved) = (
            self.on_change.clone(),
            self.on_close.clone(),
            self.on_move.clone(),
        );
        let closable = can_close.clone();
        let add = self.on_add.map(|on_add| {
            div().flex_none().p(space::S1).child(
                IconButton::new("add", IconName::Plus, Labels::get(cx).new_tab.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .on_click(move |_, window, cx| on_add(window, cx)),
            )
        });
        let tabs = self.tabs.into_iter().enumerate().map(|(index, tab)| {
            let is_selected = index == selected;
            let on_change = self.on_change.clone();
            let close = self.on_close.clone().filter(|_| can_close[index]);
            let middle_close = close.clone();
            let end = tab_end(
                &tab,
                is_selected,
                close
                    .map(|close| move |window: &mut Window, cx: &mut App| close(index, window, cx)),
                cx,
            );
            let has_end = !end.is_empty();
            let is_reduced = tab.is_pinned && tab.icon.is_some();
            let element = div()
                .id(tab.id)
                .group(HOVER_GROUP)
                .role(Role::Tab)
                .aria_label(tab.label.clone())
                .aria_selected(is_selected)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .h(size::CONTROL_LG)
                .pl(space::S3)
                .pr(if has_end { space::S1 } else { space::S3 })
                .rounded(radius::CONTROL)
                .cursor_pointer()
                .map(|element| {
                    if is_vertical {
                        element.w_full()
                    } else {
                        element.max_w(px(220.))
                    }
                })
                .map(|element| {
                    if is_selected {
                        element.bg(surface.control).text_color(ink.high)
                    } else {
                        element
                            .text_color(ink.mid)
                            .hover(|style| style.bg(surface.raised_hover).text_color(ink.high))
                    }
                })
                .when(is_selected && has_ring, |element| {
                    element.shadow(vec![inner_line(theme.focus.ring, px(2.))])
                })
                .when_some(on_change, |element, on_change| {
                    element.on_click(move |_, window, cx| on_change(index, window, cx))
                })
                .when_some(middle_close, |element, close| {
                    element.on_aux_click(move |event, window, cx| {
                        if event.is_middle_click() {
                            cx.stop_propagation();
                            close(index, window, cx);
                        }
                    })
                })
                .children(tab.icon.map(|icon| Icon::new(icon).active(is_selected)))
                .map(|element| {
                    if is_reduced {
                        element
                            .tooltip(Tooltip::new(tab.label.clone()).build())
                            .tooltip_show_delay(motion::TOOLTIP_DELAY)
                    } else {
                        let label = div().flex_1().min_w_0().truncate();
                        element.child(label.child(tab.label.clone()))
                    }
                })
                .children(end);
            match &group {
                Some(group) => {
                    let element = group.draggable(element, index, tab.label);
                    group.target(element, index, theme.focus.ring)
                }
                None => element,
            }
        });
        let strip = div()
            .id("tabs")
            .role(Role::TabList)
            .aria_label(self.label)
            .aria_orientation(if is_vertical {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let modifiers = event.keystroke.modifiers;
                if modifiers.alt && modifiers.number_of_modifiers() == 1 {
                    if let Some(on_move) = &moved
                        && let Some(item) = ItemMove::from_key(event, axis, selected, count)
                    {
                        cx.stop_propagation();
                        on_move(item, window, cx);
                    }
                    return;
                }
                if !is_plain(event) {
                    return;
                }
                if matches!(key, "delete" | "backspace") {
                    if let Some(on_close) = &closed
                        && closable.get(selected) == Some(&true)
                    {
                        cx.stop_propagation();
                        on_close(selected, window, cx);
                    }
                    return;
                }
                let next = step(key, axis, Some(selected), count, |_| true);
                if let (Some(on_change), Some(next)) = (&changed, next) {
                    cx.stop_propagation();
                    on_change(next, window, cx);
                }
            })
            .track_scroll(&scroll_handle)
            .flex()
            .min_w_0()
            .min_h_0()
            .gap(space::HALF)
            .p(space::S1)
            .text_label()
            .map(|strip| {
                if is_vertical {
                    strip.flex_col().w_full().overflow_y_scroll()
                } else {
                    strip.overflow_x_scroll()
                }
            })
            .children(tabs);
        div()
            .id(self.id)
            .flex()
            .min_w_0()
            .min_h_0()
            .map(|container| {
                if is_vertical {
                    container.flex_col().size_full()
                } else {
                    container
                        .items_center()
                        .w_full()
                        .border_b_1()
                        .border_color(theme.line.hair)
                }
            })
            .child(strip)
            .children(add)
    }
}
