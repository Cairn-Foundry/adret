//! The button, the icon button and the button group.

use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, Div, ElementId, Hsla, IntoElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, Toggled, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ClickHandler,
        key_caps::KeyCaps,
        menu::{DropdownMenu, Trigger},
        status::Loader,
        tooltip::Tooltip,
    },
    icon::{Icon, IconName},
    metrics::{motion, radius, size, space},
    surface::{FocusRing, inner_line},
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// The main action. One per view.
    Primary,
    #[default]
    Secondary,
    Outline,
    Ghost,
    /// Opens the way to a deletion.
    Danger,
    /// Deletes. Only in a confirmation dialog.
    Destructive,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ButtonSize {
    Small,
    #[default]
    Default,
    Large,
}

impl ButtonSize {
    fn height(self) -> Pixels {
        match self {
            Self::Small => size::CONTROL_SM,
            Self::Default => size::CONTROL,
            Self::Large => size::CONTROL_LG,
        }
    }

    fn padding(self) -> Pixels {
        match self {
            Self::Small => space::S2,
            Self::Default => px(10.),
            Self::Large => px(14.),
        }
    }
}

/// Where a button sits in a group, which decides the corners it rounds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Position {
    #[default]
    Alone,
    First,
    Middle,
    Last,
}

struct Palette {
    fill: Option<Hsla>,
    hover: Hsla,
    pressed: Hsla,
    ink: Hsla,
    hover_ink: Hsla,
    outline: Option<Hsla>,
}

fn palette(variant: ButtonVariant, on_glass: bool, theme: &Theme) -> Palette {
    let (surface, ink, glass) = (theme.surface, theme.ink, theme.glass);
    if on_glass {
        return match variant {
            ButtonVariant::Primary => Palette {
                fill: Some(glass.ink_high),
                hover: glass.ink_mid,
                pressed: glass.ink_low,
                ink: glass.ink_inverse,
                hover_ink: glass.ink_inverse,
                outline: None,
            },
            _ => Palette {
                fill: None,
                hover: glass.hover,
                pressed: glass.hover,
                ink: glass.ink_mid,
                hover_ink: glass.ink_high,
                outline: (variant == ButtonVariant::Outline).then_some(glass.line_control),
            },
        };
    }
    match variant {
        ButtonVariant::Primary => Palette {
            fill: Some(surface.inverse),
            hover: surface.inverse_hover,
            pressed: ink.mid,
            ink: ink.inverse,
            hover_ink: ink.inverse,
            outline: None,
        },
        ButtonVariant::Secondary => Palette {
            fill: Some(surface.control),
            hover: surface.control_hover,
            pressed: surface.control_pressed,
            ink: ink.high,
            hover_ink: ink.high,
            outline: None,
        },
        ButtonVariant::Outline => Palette {
            fill: None,
            hover: surface.raised_hover,
            pressed: surface.raised_pressed,
            ink: ink.high,
            hover_ink: ink.high,
            outline: Some(theme.line.control),
        },
        ButtonVariant::Ghost => Palette {
            fill: None,
            hover: surface.raised_hover,
            pressed: surface.raised_pressed,
            ink: ink.mid,
            hover_ink: ink.high,
            outline: None,
        },
        ButtonVariant::Danger => Palette {
            fill: None,
            hover: theme.state.danger.wash,
            pressed: theme.state.danger.wash,
            ink: theme.state.danger.ink,
            hover_ink: theme.state.danger.ink,
            outline: Some(theme.state.danger.mark),
        },
        ButtonVariant::Destructive => Palette {
            fill: Some(theme.state.danger_solid),
            hover: theme.state.danger_solid_hover,
            pressed: theme.state.danger_solid_hover,
            ink: glass.ink_high,
            hover_ink: glass.ink_high,
            outline: None,
        },
    }
}

/// What a [`Button`] and an [`IconButton`] share.
struct ButtonFrame {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    position: Position,
    is_on_glass: bool,
    is_disabled: bool,
    is_loading: bool,
    on_click: Option<ClickHandler>,
}

impl ButtonFrame {
    fn new(id: ElementId, label: SharedString) -> Self {
        Self {
            id,
            label,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            position: Position::default(),
            is_on_glass: false,
            is_disabled: false,
            is_loading: false,
            on_click: None,
        }
    }

    fn render(self, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let colors = palette(self.variant, self.is_on_glass, theme);
        let is_flat = self.variant == ButtonVariant::Ghost || self.is_on_glass;
        let frame = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(self.size.height())
            .whitespace_nowrap()
            .text_label()
            .map(|frame| match self.position {
                Position::Alone => frame.rounded(radius::CONTROL),
                Position::First => frame.rounded_l(radius::CONTROL),
                Position::Middle => frame,
                Position::Last => frame.rounded_r(radius::CONTROL),
            });

        if self.is_disabled {
            return frame
                .cursor(CursorStyle::OperationNotAllowed)
                .text_color(if self.is_on_glass {
                    theme.glass.ink_low.opacity(0.55)
                } else {
                    theme.ink.disabled
                })
                .when(!is_flat, |frame| frame.bg(theme.surface.disabled));
        }

        let line = colors.outline.map(|color| inner_line(color, px(1.)));
        frame
            .tab_index(0)
            .text_color(colors.ink)
            .when_some(colors.fill, |frame, fill| frame.bg(fill))
            .when_some(line.clone(), |frame, line| frame.shadow(vec![line]))
            .map(|frame| {
                if self.is_on_glass && colors.fill.is_none() {
                    frame.focus_ring_inside(theme.glass.focus_ring)
                } else {
                    frame.focus_ring(theme, line)
                }
            })
            .map(|frame| {
                if self.is_loading {
                    return frame.cursor(CursorStyle::Arrow);
                }
                frame
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.hover).text_color(colors.hover_ink))
                    .active(|style| style.bg(colors.pressed).text_color(colors.hover_ink))
                    .when_some(self.on_click, |frame, on_click| {
                        frame.on_click(move |event, window, cx| {
                            // A click on a control does not also select the row or card under it.
                            cx.stop_propagation();
                            on_click(event, window, cx);
                        })
                    })
            })
    }
}

macro_rules! frame_builders {
    () => {
        #[must_use]
        pub fn variant(mut self, variant: ButtonVariant) -> Self {
            self.frame.variant = variant;
            self
        }

        #[must_use]
        pub fn size(mut self, size: ButtonSize) -> Self {
            self.frame.size = size;
            self
        }

        /// For a button on the title bar, the sidebar or a floating surface.
        #[must_use]
        pub fn on_glass(mut self) -> Self {
            self.frame.is_on_glass = true;
            self
        }

        #[must_use]
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.frame.is_disabled = disabled;
            self
        }

        /// Replace the content by a loader, without changing the width, and ignore clicks.
        #[must_use]
        pub fn loading(mut self, loading: bool) -> Self {
            self.frame.is_loading = loading;
            self
        }

        /// Called on a click, and on Enter or Space when the button has the focus.
        #[must_use]
        pub fn on_click(
            mut self,
            handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.frame.on_click = Some(Box::new(handler));
            self
        }
    };
}

/// Triggers an action. Never coloured, except to delete.
#[derive(IntoElement)]
pub struct Button {
    frame: ButtonFrame,
    icon: Option<IconName>,
    trailing_icon: Option<IconName>,
    keys: Option<KeyCaps>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            frame: ButtonFrame::new(id.into(), label.into()),
            icon: None,
            trailing_icon: None,
            keys: None,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn trailing_icon(mut self, icon: IconName) -> Self {
        self.trailing_icon = Some(icon);
        self
    }

    #[must_use]
    pub fn keys(mut self, keys: KeyCaps) -> Self {
        self.keys = Some(keys);
        self
    }

    frame_builders!();
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_loading = self.frame.is_loading;
        let content = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .when(is_loading, |content| content.opacity(0.))
            .children(self.icon.map(Icon::new))
            .child(self.frame.label.clone())
            .children(self.trailing_icon.map(Icon::new))
            .children(self.keys);
        let padding = self.frame.size.padding();
        self.frame
            .render(cx)
            .px(padding)
            .child(content)
            .when(is_loading, |button| button.child(centered_loader()))
    }
}

fn centered_loader() -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(Loader::new())
}

/// A known action, when space is short. The label names it in a tooltip.
#[derive(IntoElement)]
pub struct IconButton {
    frame: ButtonFrame,
    icon: IconName,
    toggled: Option<bool>,
    keys: Option<KeyCaps>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            frame: ButtonFrame::new(id.into(), label.into()),
            icon,
            toggled: None,
            keys: None,
        }
    }

    /// Make it a toggle. When on, the shaded face of the icon fills.
    #[must_use]
    pub fn toggled(mut self, toggled: bool) -> Self {
        self.toggled = Some(toggled);
        self
    }

    /// The shortcut shown in the tooltip.
    #[must_use]
    pub fn keys(mut self, keys: KeyCaps) -> Self {
        self.keys = Some(keys);
        self
    }

    frame_builders!();
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let is_on = self.toggled == Some(true);
        let on_colors = if self.frame.is_on_glass {
            (theme.glass.hover, theme.glass.ink_high)
        } else {
            (theme.surface.raised_pressed, theme.ink.high)
        };
        let is_loading = self.frame.is_loading;
        let is_disabled = self.frame.is_disabled;
        let width = self.frame.size.height();
        let tooltip = Tooltip::new(self.frame.label.clone()).keys(self.keys);
        self.frame
            .render(cx)
            .w(width)
            .when_some(self.toggled, |button, toggled| {
                button.aria_toggled(if toggled {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when(is_on && !is_disabled, |button| {
                button.bg(on_colors.0).text_color(on_colors.1)
            })
            .tooltip(tooltip.build())
            .tooltip_show_delay(motion::TOOLTIP_DELAY)
            .map(|button| {
                if is_loading {
                    button.child(Loader::new())
                } else {
                    button.child(Icon::new(self.icon).active(is_on))
                }
            })
    }
}

/// A member of a [`ButtonGroup`].
pub enum GroupedButton {
    Text(Button),
    Icon(IconButton),
    /// Next to an action, the menu of its variants: a split button.
    Menu(DropdownMenu),
}

impl From<DropdownMenu> for GroupedButton {
    fn from(menu: DropdownMenu) -> Self {
        Self::Menu(menu)
    }
}

impl From<Button> for GroupedButton {
    fn from(button: Button) -> Self {
        Self::Text(button)
    }
}

impl From<IconButton> for GroupedButton {
    fn from(button: IconButton) -> Self {
        Self::Icon(button)
    }
}

/// Related actions that share an outline: an action and its variants, or two directions.
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    label: SharedString,
    buttons: Vec<GroupedButton>,
}

impl ButtonGroup {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            buttons: Vec::new(),
        }
    }

    #[must_use]
    pub fn button(mut self, button: impl Into<GroupedButton>) -> Self {
        self.buttons.push(button.into());
        self
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let last = self.buttons.len().saturating_sub(1);
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .children(self.buttons.into_iter().enumerate().map(|(index, button)| {
                let position = match index {
                    _ if last == 0 => Position::Alone,
                    0 => Position::First,
                    _ if index == last => Position::Last,
                    _ => Position::Middle,
                };
                let place = |frame: &mut ButtonFrame| {
                    frame.position = position;
                    frame.variant
                };
                let (variant, element): (ButtonVariant, AnyElement) = match button {
                    GroupedButton::Text(mut button) => {
                        (place(&mut button.frame), button.into_any_element())
                    }
                    GroupedButton::Icon(mut button) => {
                        (place(&mut button.frame), button.into_any_element())
                    }
                    GroupedButton::Menu(mut menu) => {
                        let variant = match menu.trigger_mut() {
                            Trigger::Button(button) => place(&mut button.frame),
                            Trigger::Icon(button) => place(&mut button.frame),
                            Trigger::Element(..) => ButtonVariant::default(),
                        };
                        (variant, menu.into_any_element())
                    }
                };
                // Outlined neighbours overlap so that they share one line.
                let gap = match variant {
                    ButtonVariant::Outline | ButtonVariant::Danger => px(-1.),
                    _ => px(1.),
                };
                div().when(index > 0, |cell| cell.ml(gap)).child(element)
            }))
    }
}
