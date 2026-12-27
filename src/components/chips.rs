//! Several choices among a few, all visible.

use std::rc::Rc;

use gpui::{
    App, Axis, CursorStyle, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::{
        ValueHandler,
        choice::ChoiceOption,
        roving::{group_focus, is_plain, step},
    },
    icon::{Icon, IconName},
    metrics::{radius, size, space},
    surface::{inner_line, sheet_ring},
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Options turned on and off one by one, such as the filters of a list.
///
/// The arrows move between them, Space and Enter turn one on or off.
#[derive(IntoElement)]
pub struct ToggleChips {
    id: ElementId,
    label: SharedString,
    options: Vec<ChoiceOption>,
    selected: Vec<usize>,
    on_toggle: Option<ValueHandler<usize>>,
}

impl ToggleChips {
    /// `selected` holds the indices of the options that are on.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<ChoiceOption>>,
        selected: impl IntoIterator<Item = usize>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: selected.into_iter().collect(),
            on_toggle: None,
        }
    }

    /// Called with the option to turn on or off.
    #[must_use]
    pub fn on_toggle(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ToggleChips {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let cursor = window.use_keyed_state((self.id.clone(), "chip"), cx, |_, _| 0_usize);
        let available: Vec<bool> = self.options.iter().map(|o| !o.is_disabled).collect();
        // Options may have been removed or disabled since the last frame.
        let current = Some(*cursor.read(cx))
            .filter(|index| available.get(*index) == Some(&true))
            .or_else(|| available.iter().position(|is_available| *is_available));
        let theme = cx.theme();
        let (surface, ink) = (theme.surface, theme.ink);
        let (moved, toggled_by_key) = (cursor.clone(), self.on_toggle.clone());
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                if !is_plain(event) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if matches!(key, "space" | "enter") {
                    if let (Some(on_toggle), Some(current)) = (&toggled_by_key, current) {
                        cx.stop_propagation();
                        on_toggle(current, window, cx);
                    }
                    return;
                }
                let next = step(key, Axis::Horizontal, current, available.len(), |index| {
                    available[index]
                });
                if let Some(next) = next {
                    cx.stop_propagation();
                    moved.update(cx, |cursor, cx| {
                        *cursor = next;
                        cx.notify();
                    });
                }
            })
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .text_label()
            .children(self.options.into_iter().enumerate().map(|(index, option)| {
                let is_on = self.selected.contains(&index);
                let mut shadows = if has_ring && current == Some(index) {
                    sheet_ring(theme)
                } else {
                    Vec::new()
                };
                if !is_on && !option.is_disabled {
                    shadows.push(inner_line(theme.line.control, px(1.)));
                }
                // The check takes the place of the icon, so the state is not told by colour alone.
                let icon = if is_on {
                    Some(IconName::Check)
                } else {
                    option.icon
                };
                div()
                    .id(index)
                    .role(Role::Button)
                    .aria_label(option.label.clone())
                    .aria_toggled(is_on.into())
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h(size::CONTROL_SM)
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .whitespace_nowrap()
                    .shadow(shadows)
                    .map(|chip| {
                        if option.is_disabled {
                            return chip
                                .bg(surface.disabled)
                                .text_color(ink.disabled)
                                .cursor(CursorStyle::OperationNotAllowed);
                        }
                        let (cursor, on_toggle) = (cursor.clone(), self.on_toggle.clone());
                        chip.cursor_pointer()
                            .map(|chip| {
                                if is_on {
                                    chip.bg(surface.inverse).text_color(ink.inverse)
                                } else {
                                    chip.text_color(ink.high)
                                        .hover(|style| style.bg(surface.raised_hover))
                                }
                            })
                            .on_click(move |_, window, cx| {
                                cursor.update(cx, |cursor, _| *cursor = index);
                                if let Some(on_toggle) = &on_toggle {
                                    on_toggle(index, window, cx);
                                }
                            })
                    })
                    .children(icon.map(Icon::new))
                    .child(option.label)
            }))
    }
}
