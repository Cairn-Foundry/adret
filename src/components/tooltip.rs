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
    keys: Option<KeyCaps>,
}

impl Tooltip {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            keys: None,
        }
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
        div()
            .flex()
            .items_center()
            .gap(space::S2)
            .h(px(26.))
            .px(space::S2)
            .text_note()
            .whitespace_nowrap()
            .floating(cx.theme())
            .rounded(radius::CONTROL)
            .child(self.label.clone())
            .children(self.keys.clone())
    }
}
