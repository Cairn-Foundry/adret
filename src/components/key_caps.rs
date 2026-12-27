//! A shortcut, written with the keys of the current platform.

use gpui::{App, IntoElement, Keystroke, RenderOnce, SharedString, Window, div, prelude::*, px};

use crate::{
    labels::Labels,
    metrics::{radius, space},
    typography::TextStyles,
};

pub const ENTER: &str = "\u{21b5}";
pub const UP: &str = "\u{2191}";
pub const DOWN: &str = "\u{2193}";
/// Shown with [`Labels::key_escape`].
pub const ESCAPE: &str = "Esc";
/// Shown with [`Labels::key_delete`].
pub const DELETE: &str = "Del";
/// Shown with [`Labels::key_control`].
pub const CONTROL: &str = "Ctrl";

/// The main modifier: the command key on macOS, Ctrl elsewhere.
pub const MODIFIER: &str = if cfg!(target_os = "macos") {
    "\u{2318}"
} else {
    CONTROL
};

/// Shown with [`Labels::key_shift`], [`Labels::key_alt`], [`Labels::key_system`] and
/// [`Labels::key_space`].
const SHIFT: &str = "Shift";
const ALT: &str = "Alt";
const SYSTEM: &str = "Super";
const SPACE: &str = "Space";

/// The name of a key on the keyboards of the current language.
fn printed(key: SharedString, labels: &Labels) -> SharedString {
    match key.as_ref() {
        ESCAPE => labels.key_escape.clone(),
        DELETE => labels.key_delete.clone(),
        CONTROL => labels.key_control.clone(),
        SHIFT => labels.key_shift.clone(),
        ALT => labels.key_alt.clone(),
        SYSTEM => labels.key_system.clone(),
        SPACE => labels.key_space.clone(),
        _ => key,
    }
}

/// The sign of a key named by GPUI.
fn key_sign(key: &str) -> SharedString {
    match key {
        "enter" => ENTER.into(),
        "up" => UP.into(),
        "down" => DOWN.into(),
        "left" => "\u{2190}".into(),
        "right" => "\u{2192}".into(),
        "tab" => "\u{21e5}".into(),
        "backspace" => "\u{232b}".into(),
        "escape" => ESCAPE.into(),
        "delete" => DELETE.into(),
        "space" => SPACE.into(),
        key => key.to_uppercase().into(),
    }
}

/// One or several keys pressed together, in the text colour of the parent.
#[derive(Clone, IntoElement)]
pub struct KeyCaps {
    keys: Vec<SharedString>,
}

impl KeyCaps {
    pub fn new(keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            keys: keys.into_iter().map(Into::into).collect(),
        }
    }

    /// The platform modifier and a key.
    pub fn chord(key: impl Into<SharedString>) -> Self {
        Self {
            keys: vec![MODIFIER.into(), key.into()],
        }
    }

    /// The keys of a shortcut, in the usual order of the platform.
    #[must_use]
    pub fn from_keystroke(keystroke: &Keystroke) -> Self {
        let signs = if cfg!(target_os = "macos") {
            ["\u{2303}", "\u{2325}", "\u{21e7}", "\u{2318}"]
        } else {
            [CONTROL, ALT, SHIFT, SYSTEM]
        };
        let held = &keystroke.modifiers;
        let modifiers = [held.control, held.alt, held.shift, held.platform]
            .into_iter()
            .zip(signs)
            .filter(|(is_held, _)| *is_held)
            .map(|(_, sign)| sign.into());
        Self {
            keys: modifiers.chain([key_sign(&keystroke.key)]).collect(),
        }
    }
}

impl RenderOnce for KeyCaps {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let border = window.text_style().color;
        let labels = Labels::get(cx);
        div()
            .flex()
            .flex_none()
            .gap(space::HALF)
            .children(self.keys.into_iter().map(|key| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(18.))
                    .min_w(px(18.))
                    .px(space::S1)
                    .border_1()
                    .border_color(border)
                    .rounded(radius::MARK)
                    .opacity(0.92)
                    .text_data()
                    .text_size(px(11.))
                    .child(printed(key, labels))
            }))
    }
}
