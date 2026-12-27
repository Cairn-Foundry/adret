//! The button that copies a text.

use gpui::{
    App, ClipboardItem, ElementId, IntoElement, RenderOnce, SharedString, Task, Window, prelude::*,
};

use crate::{
    components::button::{Button, ButtonSize, ButtonVariant, IconButton},
    icon::IconName,
    labels::Labels,
    metrics::motion,
};

#[derive(Default)]
struct CopyState {
    is_copied: bool,
    /// Dropped by the next copy, which starts the wait again.
    reset: Option<Task<()>>,
}

/// Copies a text, and says so on the button itself for a moment.
#[derive(IntoElement)]
pub struct CopyButton {
    id: ElementId,
    text: SharedString,
    label: Option<SharedString>,
    size: ButtonSize,
    is_on_glass: bool,
}

impl CopyButton {
    /// An icon alone. `text` is what goes to the clipboard.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            label: None,
            size: ButtonSize::default(),
            is_on_glass: false,
        }
    }

    /// Say what is copied, next to the icon.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// For a button on the title bar, the sidebar or a floating surface.
    #[must_use]
    pub fn on_glass(mut self) -> Self {
        self.is_on_glass = true;
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "copy"), cx, |_, _| CopyState::default());
        let is_copied = state.read(cx).is_copied;
        let labels = Labels::get(cx);
        let (icon, word) = if is_copied {
            (IconName::Check, labels.copied.clone())
        } else {
            (IconName::Copy, labels.copy.clone())
        };
        let text = self.text;
        let copy = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            state.update(cx, |state, cx| {
                state.is_copied = true;
                state.reset = Some(cx.spawn(async move |state, cx| {
                    cx.background_executor().timer(motion::CONFIRMATION).await;
                    // The button may be gone by now.
                    let _ = state.update(cx, |state, cx| {
                        state.is_copied = false;
                        cx.notify();
                    });
                }));
                cx.notify();
            });
        };
        match self.label {
            Some(label) => {
                let label = if is_copied { word } else { label };
                Button::new(self.id, label)
                    .icon(icon)
                    .size(self.size)
                    .when(self.is_on_glass, Button::on_glass)
                    .on_click(copy)
                    .into_any_element()
            }
            None => IconButton::new(self.id, icon, word)
                .variant(ButtonVariant::Ghost)
                .size(self.size)
                .when(self.is_on_glass, IconButton::on_glass)
                .on_click(copy)
                .into_any_element(),
        }
    }
}
