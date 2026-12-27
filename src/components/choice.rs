//! The checkbox, the radio group, the switch and the segmented control.

use std::rc::Rc;

use gpui::{
    App, Axis, CursorStyle, Div, ElementId, IntoElement, Orientation, RenderOnce, Role,
    SharedString, Stateful, Toggled, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ValueHandler,
        roving::{group_focus, is_plain, step},
        status::Loader,
    },
    icon::{Icon, IconName},
    metrics::{radius, size, space},
    surface::{inner_line, sheet_ring},
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

/// The colours of a check box, a radio or a switch in its current state.
struct Mark {
    fill: Option<gpui::Hsla>,
    line: Option<gpui::BoxShadow>,
    ink: gpui::Hsla,
}

struct MarkState {
    is_on: bool,
    is_disabled: bool,
    is_invalid: bool,
    is_on_glass: bool,
}

impl Mark {
    fn new(state: &MarkState, theme: &Theme) -> Self {
        let (fill, line, ink) = match state {
            MarkState {
                is_disabled: true,
                is_on: true,
                ..
            } => (Some(theme.line.strong), None, theme.ink.disabled),
            MarkState {
                is_disabled: true, ..
            } => (
                Some(theme.surface.disabled),
                Some(inner_line(theme.line.strong, px(1.))),
                theme.ink.disabled,
            ),
            MarkState {
                is_on: true,
                is_on_glass: true,
                ..
            } => (Some(theme.glass.ink_high), None, theme.glass.ink_inverse),
            MarkState {
                is_on_glass: true, ..
            } => (
                None,
                Some(inner_line(theme.glass.line_control, px(1.))),
                theme.glass.ink_mid,
            ),
            MarkState { is_on: true, .. } => (Some(theme.surface.inverse), None, theme.ink.inverse),
            MarkState { .. } => (
                Some(theme.surface.well),
                Some(inner_line(theme.line.control, px(1.))),
                theme.ink.mid,
            ),
        };
        let line = if state.is_invalid && !state.is_disabled {
            Some(inner_line(theme.state.danger.mark, px(2.)))
        } else {
            line
        };
        Self { fill, line, ink }
    }

    fn apply(&self, element: Div, has_ring: bool, theme: &Theme) -> Div {
        let mut shadows = if has_ring {
            sheet_ring(theme)
        } else {
            Vec::new()
        };
        shadows.extend(self.line.clone());
        element
            .flex_none()
            .when_some(self.fill, |element, fill| element.bg(fill))
            .shadow(shadows)
    }
}

fn choice_row(id: impl Into<ElementId>, state: &MarkState, theme: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::S2)
        .min_h(px(24.))
        .text_label()
        .text_color(match (state.is_disabled, state.is_on_glass) {
            (true, _) => theme.ink.disabled,
            (false, true) => theme.glass.ink_high,
            (false, false) => theme.ink.high,
        })
        .cursor(if state.is_disabled {
            CursorStyle::OperationNotAllowed
        } else {
            CursorStyle::PointingHand
        })
}

macro_rules! choice_builders {
    () => {
        #[must_use]
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.is_disabled = disabled;
            self
        }

        #[must_use]
        pub fn invalid(mut self, invalid: bool) -> Self {
            self.is_invalid = invalid;
            self
        }

        /// For a choice inside a popover.
        #[must_use]
        pub fn on_glass(mut self) -> Self {
            self.is_on_glass = true;
            self
        }
    };
}

macro_rules! label_builder {
    () => {
        /// Do not write the label, when it is already next to the control, as in a setting row.
        /// Assistive technology still reads it.
        #[must_use]
        pub fn without_label(mut self) -> Self {
            self.is_label_hidden = true;
            self
        }
    };
}

/// Independent choices, or an explicit agreement.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    state: Toggled,
    is_label_hidden: bool,
    is_disabled: bool,
    is_invalid: bool,
    is_on_glass: bool,
    on_change: Option<ValueHandler<bool>>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: if checked {
                Toggled::True
            } else {
                Toggled::False
            },
            is_label_hidden: false,
            is_disabled: false,
            is_invalid: false,
            is_on_glass: false,
            on_change: None,
        }
    }

    /// Some items of the group are checked, but not all.
    #[must_use]
    pub fn mixed(mut self) -> Self {
        self.state = Toggled::Mixed;
        self
    }

    /// Called with the new value. A mixed box becomes checked.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    choice_builders!();
    label_builder!();
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let theme = cx.theme();
        let state = MarkState {
            is_on: self.state != Toggled::False,
            is_disabled: self.is_disabled,
            is_invalid: self.is_invalid,
            is_on_glass: self.is_on_glass,
        };
        let mark = Mark::new(&state, theme);
        let next = self.state != Toggled::True;
        choice_row(self.id, &state, theme)
            .role(Role::CheckBox)
            .aria_label(self.label.clone())
            .aria_toggled(self.state)
            .when(!self.is_disabled, |row| row.track_focus(&handle))
            .when_some(
                self.on_change.filter(|_| !self.is_disabled),
                |row, on_change| row.on_click(move |_, window, cx| on_change(next, window, cx)),
            )
            .child(
                mark.apply(div(), has_ring, theme)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(size::ICON)
                    .rounded(radius::MARK)
                    .map(|cell| match self.state {
                        Toggled::False => cell,
                        Toggled::True => {
                            cell.child(Icon::new(IconName::Check).size(px(12.)).color(mark.ink))
                        }
                        Toggled::Mixed => cell.child(div().w(px(8.)).h(px(2.)).bg(mark.ink)),
                    }),
            )
            .when(!self.is_label_hidden, |row| row.child(self.label))
    }
}

/// A setting that applies at once, without a save button. A shutter, not a pill.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    is_on: bool,
    is_loading: bool,
    is_label_hidden: bool,
    is_disabled: bool,
    is_invalid: bool,
    is_on_glass: bool,
    on_change: Option<ValueHandler<bool>>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_on: on,
            is_loading: false,
            is_label_hidden: false,
            is_disabled: false,
            is_invalid: false,
            is_on_glass: false,
            on_change: None,
        }
    }

    /// The setting is being applied.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.is_loading = loading;
        self
    }

    /// Called with the new value.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    choice_builders!();
    label_builder!();
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let theme = cx.theme();
        let state = MarkState {
            is_on: self.is_on,
            is_disabled: self.is_disabled,
            is_invalid: self.is_invalid,
            is_on_glass: self.is_on_glass,
        };
        let mark = Mark::new(&state, theme);
        let loader_ink = theme.ink.mid;
        let next = !self.is_on;
        choice_row(self.id, &state, theme)
            .role(Role::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if self.is_on {
                Toggled::True
            } else {
                Toggled::False
            })
            .when(!self.is_disabled, |row| row.track_focus(&handle))
            .when_some(
                self.on_change.filter(|_| !self.is_disabled),
                |row, on_change| row.on_click(move |_, window, cx| on_change(next, window, cx)),
            )
            .child(
                mark.apply(div(), has_ring, theme)
                    .flex()
                    .w(px(30.))
                    .h(px(16.))
                    .p(px(3.))
                    .rounded(px(4.))
                    .when(self.is_on, |track| track.justify_end())
                    .child(div().size(px(10.)).rounded(radius::MARK).bg(mark.ink)),
            )
            .when(!self.is_label_hidden, |row| row.child(self.label))
            .when(self.is_loading, |row| {
                row.child(Loader::new().color(loader_ink))
            })
    }
}

/// An option of a radio group, a segmented control or tabs.
pub struct ChoiceOption {
    pub(crate) label: SharedString,
    pub(crate) icon: Option<IconName>,
    pub(crate) is_disabled: bool,
}

impl ChoiceOption {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            is_disabled: false,
        }
    }

    /// Ignored by a radio group.
    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }
}

impl<T: Into<SharedString>> From<T> for ChoiceOption {
    fn from(label: T) -> Self {
        Self::new(label)
    }
}

/// The container shared by exclusive choices: one tab stop, and the arrows change the choice.
pub(crate) fn exclusive_group(
    id: ElementId,
    label: SharedString,
    axis: Axis,
    options: &[ChoiceOption],
    selected: Option<usize>,
    on_change: Option<ValueHandler<usize>>,
    handle: &gpui::FocusHandle,
) -> Stateful<Div> {
    let available: Vec<bool> = options.iter().map(|option| !option.is_disabled).collect();
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label)
        .aria_orientation(match axis {
            Axis::Horizontal => Orientation::Horizontal,
            Axis::Vertical => Orientation::Vertical,
        })
        .track_focus(handle)
        .flex()
        .when_some(on_change, |group, on_change| {
            group.on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let next = step(key, axis, selected, available.len(), |index| {
                    available[index]
                });
                if let Some(next) = next.filter(|_| is_plain(event)) {
                    cx.stop_propagation();
                    on_change(next, window, cx);
                }
            })
        })
}

/// One choice, when comparing the options matters. Otherwise use a select.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    label: SharedString,
    options: Vec<ChoiceOption>,
    selected: Option<usize>,
    is_disabled: bool,
    is_invalid: bool,
    is_on_glass: bool,
    on_change: Option<ValueHandler<usize>>,
}

impl RadioGroup {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<ChoiceOption>>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            is_disabled: false,
            is_invalid: false,
            is_on_glass: false,
            on_change: None,
        }
    }

    /// Called with the index of the chosen option.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    choice_builders!();
}

impl RenderOnce for RadioGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let theme = cx.theme();
        for option in &mut self.options {
            option.is_disabled |= self.is_disabled;
        }
        let ringed = self.selected.unwrap_or(0);
        exclusive_group(
            self.id,
            self.label,
            Axis::Vertical,
            &self.options,
            self.selected,
            self.on_change.clone(),
            &handle,
        )
        .flex_col()
        .gap(space::S1)
        .children(self.options.into_iter().enumerate().map(|(index, option)| {
            let is_selected = self.selected == Some(index);
            let state = MarkState {
                is_on: is_selected,
                is_disabled: option.is_disabled,
                is_invalid: self.is_invalid,
                is_on_glass: self.is_on_glass,
            };
            let mark = Mark::new(&state, theme);
            choice_row(index, &state, theme)
                .role(Role::RadioButton)
                .aria_label(option.label.clone())
                .aria_selected(is_selected)
                .when_some(
                    self.on_change.clone().filter(|_| !option.is_disabled),
                    |row, on_change| {
                        row.on_click(move |_, window, cx| on_change(index, window, cx))
                    },
                )
                .child(
                    mark.apply(div(), has_ring && index == ringed, theme)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(size::ICON)
                        .rounded_full()
                        .when(is_selected, |cell| {
                            cell.child(div().size(px(6.)).rounded_full().bg(mark.ink))
                        }),
                )
                .child(option.label)
        }))
    }
}

/// Another way to show the same data. Two to four options.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    label: SharedString,
    options: Vec<ChoiceOption>,
    selected: usize,
    is_on_glass: bool,
    on_change: Option<ValueHandler<usize>>,
}

impl SegmentedControl {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<ChoiceOption>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            is_on_glass: false,
            on_change: None,
        }
    }

    /// For a control on the title bar.
    #[must_use]
    pub fn on_glass(mut self) -> Self {
        self.is_on_glass = true;
        self
    }

    /// Called with the index of the chosen option.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let theme = cx.theme();
        let (surface, ink, glass) = (theme.surface, theme.ink, theme.glass);
        let line = if self.is_on_glass {
            glass.line_control
        } else {
            theme.line.control
        };
        let mut shadows = if has_ring {
            sheet_ring(theme)
        } else {
            Vec::new()
        };
        shadows.push(inner_line(line, px(1.)));
        exclusive_group(
            self.id,
            self.label,
            Axis::Horizontal,
            &self.options,
            Some(self.selected),
            self.on_change.clone(),
            &handle,
        )
        .flex_none()
        .p(space::HALF)
        .gap(space::HALF)
        .rounded(radius::CONTROL)
        .when(!self.is_on_glass, |group| group.bg(surface.well))
        .shadow(shadows)
        .text_label()
        .children(self.options.into_iter().enumerate().map(|(index, option)| {
            let is_selected = self.selected == index;
            let (fill, selected_ink, rest_ink, hover, hover_ink) = if self.is_on_glass {
                (
                    glass.ink_high,
                    glass.ink_inverse,
                    glass.ink_mid,
                    glass.hover,
                    glass.ink_high,
                )
            } else {
                (
                    surface.inverse,
                    ink.inverse,
                    ink.mid,
                    surface.raised_hover,
                    ink.high,
                )
            };
            div()
                .id(index)
                .role(Role::RadioButton)
                .aria_label(option.label.clone())
                .aria_selected(is_selected)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(size::CONTROL_SM)
                .px(px(10.))
                .rounded(px(3.))
                .map(|segment| {
                    if option.is_disabled {
                        segment
                            .text_color(ink.disabled)
                            .cursor(CursorStyle::OperationNotAllowed)
                    } else if is_selected {
                        segment.bg(fill).text_color(selected_ink)
                    } else {
                        segment
                            .text_color(rest_ink)
                            .cursor_pointer()
                            .hover(|style| style.bg(hover).text_color(hover_ink))
                    }
                })
                .when_some(
                    self.on_change.clone().filter(|_| !option.is_disabled),
                    |segment, on_change| {
                        segment.on_click(move |_, window, cx| on_change(index, window, cx))
                    },
                )
                .children(option.icon.map(|icon| Icon::new(icon).active(is_selected)))
                .child(option.label)
        }))
    }
}
