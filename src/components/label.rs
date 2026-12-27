//! The badge and the tag, and the avatar.

use gpui::{
    App, ClickEvent, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::{ClickHandler, status::Tone},
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, space},
    surface::{FocusRing, inner_line},
    theme::ActiveTheme,
    typography::TextStyles,
};

/// A state or a count. Not clickable, and always a word.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: Option<Tone>,
    icon: Option<IconName>,
    is_outlined: bool,
    is_data: bool,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: None,
            icon: None,
            is_outlined: false,
            is_data: false,
        }
    }

    /// A counter, in the data typeface.
    #[must_use]
    pub fn count(count: usize) -> Self {
        let mut badge = Self::new(count.to_string());
        badge.is_data = true;
        badge
    }

    /// Colour the badge as a state, with the icon of that state.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self.icon = Some(tone.icon());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// For what is no longer active.
    #[must_use]
    pub fn outlined(mut self) -> Self {
        self.is_outlined = true;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let badge = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::S1)
            .h(px(20.))
            .px(px(6.))
            .rounded(radius::MARK)
            .whitespace_nowrap()
            .map(|badge| {
                if self.is_data {
                    badge.text_data()
                } else {
                    badge.text_note()
                }
            });
        match (self.tone, self.is_outlined) {
            (Some(tone), _) => {
                let colors = tone.colors(theme);
                badge.bg(colors.wash).text_color(colors.ink)
            }
            (None, true) => badge
                .shadow(vec![inner_line(theme.line.control, px(1.))])
                .text_color(theme.ink.mid),
            (None, false) => badge.bg(theme.surface.control).text_color(theme.ink.high),
        }
        .children(self.icon.map(|icon| Icon::new(icon).size(px(14.))))
        .child(self.label)
    }
}

type RemoveHandler = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

/// A label chosen by the user. Its eyelet tells it from a badge.
#[derive(IntoElement)]
pub struct Tag {
    id: ElementId,
    label: SharedString,
    is_disabled: bool,
    on_click: Option<ClickHandler>,
    on_remove: Option<RemoveHandler>,
}

impl Tag {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_disabled: false,
            on_click: None,
            on_remove: None,
        }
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

    /// Add a remove button. Delete and Backspace also remove the focused tag.
    #[must_use]
    pub fn on_remove(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let surface = theme.surface;
        let ink = theme.ink;
        let is_interactive =
            !self.is_disabled && (self.on_click.is_some() || self.on_remove.is_some());
        let on_remove = self.on_remove.filter(|_| !self.is_disabled);
        let remove_label = fill_in(&Labels::get(cx).remove, &[("name", &self.label)]);
        div()
            .id(self.id)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(22.))
            .px(space::S2)
            .rounded(radius::MARK)
            .text_note()
            .whitespace_nowrap()
            .map(|tag| {
                if self.is_disabled {
                    tag.bg(surface.disabled).text_color(ink.disabled)
                } else {
                    tag.bg(surface.control).text_color(ink.high)
                }
            })
            .when(is_interactive, |tag| {
                tag.role(Role::Button)
                    .tab_index(0)
                    .focus_ring(theme, None)
                    .hover(|style| style.bg(surface.control_hover))
            })
            .when_some(
                self.on_click.filter(|_| !self.is_disabled),
                |tag, on_click| {
                    tag.cursor_pointer()
                        .active(|style| style.bg(surface.control_pressed))
                        .on_click(on_click)
                },
            )
            .when_some(on_remove.clone(), |tag, on_remove| {
                tag.on_key_down(move |event, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "delete" | "backspace") {
                        cx.stop_propagation();
                        on_remove(window, cx);
                    }
                })
            })
            .child(
                div()
                    .flex_none()
                    .size(px(6.))
                    .rounded(px(1.))
                    .bg(surface.sheet),
            )
            .child(self.label)
            .when_some(on_remove, |tag, on_remove| {
                tag.child(
                    div()
                        .id("remove")
                        .role(Role::Button)
                        .aria_label(remove_label)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .ml(px(-2.))
                        .mr(px(-5.))
                        .rounded(radius::MARK)
                        .text_color(ink.mid)
                        .cursor_pointer()
                        .hover(|style| style.bg(surface.control_pressed).text_color(ink.high))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            on_remove(window, cx);
                        })
                        .child(Icon::new(IconName::Close).size(px(12.))),
                )
            })
    }
}

/// A person, by their initial. People are round, agents are diamonds.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
}

impl Avatar {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into() }
    }
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let initial = self
            .name
            .chars()
            .next()
            .map(|first| first.to_uppercase().to_string())
            .unwrap_or_default();
        div()
            .id("avatar")
            .role(Role::Image)
            .aria_label(self.name)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(18.))
            .rounded_full()
            .bg(theme.ink.mid)
            .text_color(theme.surface.raised)
            .text_label()
            .text_size(px(10.))
            .line_height(px(10.))
            .child(initial)
    }
}
