//! The name of an icon button, and its shortcut.

use gpui::{AnyView, App, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};

use crate::{
    components::key_caps::KeyCaps,
    metrics::{radius, space},
    surface::SurfaceStyles,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Never the only place where something essential is said.
#[derive(Clone)]
pub struct Tooltip {
    label: SharedString,
    description: Option<SharedString>,
    keys: Option<KeyCaps>,
}

impl Tooltip {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            keys: None,
        }
    }

    /// A sentence or two under the label, on several lines if needed.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn keys(mut self, keys: impl Into<Option<KeyCaps>>) -> Self {
        self.keys = keys.into();
        self
    }

    /// The builder expected by GPUI's `.tooltip(..)`.
    pub fn build(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        move |_, cx| cx.new(|_| self.clone()).into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .max_w(px(320.))
            .px(space::S2)
            .text_note()
            .floating(theme)
            .rounded(radius::CONTROL)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .py(px(5.))
                    .child(div().min_w_0().child(self.label.clone()))
                    .children(self.keys.clone()),
            )
            .children(self.description.clone().map(|description| {
                div()
                    .w(px(240.))
                    .pb(space::S2)
                    .text_color(theme.glass.ink_mid)
                    .child(description)
            }))
    }
}
