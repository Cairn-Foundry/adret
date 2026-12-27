//! The choice of a shortcut, by pressing it.

use gpui::{
    App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Keystroke, Render,
    Role, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::{
    components::{
        button::{ButtonSize, ButtonVariant, IconButton},
        key_caps::KeyCaps,
        text_input::error_message,
    },
    icon::IconName,
    labels::Labels,
    metrics::{radius, size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// The new shortcut, or nothing when the user cleared it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEvent(pub Option<Keystroke>);

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f')
        .is_some_and(|number| number.parse::<u8>().is_ok())
}

/// A field that listens to the next keys. Escape gives up, Backspace clears, Tab leaves.
///
/// The shortcuts of the application do nothing while it listens. The application checks that the
/// new one is free, and says so with [`ShortcutRecorder::set_error`].
pub struct ShortcutRecorder {
    label: SharedString,
    keystroke: Option<Keystroke>,
    error: Option<SharedString>,
    allows_plain_keys: bool,
    is_disabled: bool,
    /// Receives the keys before the application. Set while the field listens.
    listening: Option<[Subscription; 2]>,
    focus_handle: FocusHandle,
}

impl EventEmitter<ShortcutEvent> for ShortcutRecorder {}

impl Focusable for ShortcutRecorder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ShortcutRecorder {
    /// `label` says what the shortcut does.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            label: label.into(),
            keystroke: None,
            error: None,
            allows_plain_keys: false,
            is_disabled: false,
            listening: None,
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }

    #[must_use]
    pub fn shortcut(mut self, keystroke: impl Into<Option<Keystroke>>) -> Self {
        self.keystroke = keystroke.into();
        self
    }

    /// Accept a key alone, such as a letter. By default it needs a modifier, unless it is a
    /// function key, because it would be triggered by typing.
    #[must_use]
    pub fn allow_plain_keys(mut self) -> Self {
        self.allows_plain_keys = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn keystroke(&self) -> Option<&Keystroke> {
        self.keystroke.as_ref()
    }

    /// Show a shortcut without emitting [`ShortcutEvent`].
    pub fn set_shortcut(&mut self, keystroke: Option<Keystroke>, cx: &mut Context<Self>) {
        self.keystroke = keystroke;
        self.error = None;
        cx.notify();
    }

    /// Say why the shortcut cannot be used, or stop saying it.
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    fn listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let recorder = cx.weak_entity();
        let own_window = window.window_handle();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == own_window {
                let received =
                    recorder.update(cx, |this, cx| this.on_keystroke(&event.keystroke, cx));
                // Tab still moves the focus.
                if received.unwrap_or(false) {
                    cx.stop_propagation();
                }
            }
        });
        let handle = self.focus_handle.clone();
        let left = cx.on_blur(&handle, window, |this, _, cx| this.stop(cx));
        self.listening = Some([keys, left]);
        self.error = None;
        window.focus(&handle, cx);
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.listening = None;
        cx.notify();
    }

    fn set(&mut self, keystroke: Option<Keystroke>, cx: &mut Context<Self>) {
        self.stop(cx);
        self.error = None;
        if self.keystroke != keystroke {
            self.keystroke = keystroke.clone();
            cx.emit(ShortcutEvent(keystroke));
        }
    }

    /// Whether the key was for this field.
    fn on_keystroke(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let modifiers = keystroke.modifiers;
        let is_plain = !modifiers.modified();
        match keystroke.key.as_str() {
            "tab" if is_plain || modifiers == gpui::Modifiers::shift() => {
                self.stop(cx);
                return false;
            }
            "escape" if is_plain => self.stop(cx),
            "backspace" | "delete" if is_plain => self.set(None, cx),
            _ if keystroke.is_modifier_key() => {}
            key => {
                let has_modifier = modifiers.control || modifiers.alt || modifiers.platform;
                if has_modifier || self.allows_plain_keys || is_function_key(key) {
                    // The character depends on the keyboard, and is no part of a shortcut.
                    let shortcut = Keystroke {
                        key_char: None,
                        ..keystroke.clone()
                    };
                    self.set(Some(shortcut), cx);
                }
            }
        }
        true
    }
}

impl Render for ShortcutRecorder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let labels = Labels::get(cx).clone();
        let is_listening = self.listening.is_some();
        let is_focused = self.focus_handle.is_focused(window);
        let ink = match (self.is_disabled, is_listening, &self.keystroke) {
            (true, _, _) => theme.ink.disabled,
            (false, false, Some(_)) => theme.ink.high,
            (false, true, _) | (false, false, None) => theme.ink.mid,
        };
        let line = if self.is_disabled {
            inner_line(theme.line.strong, px(1.))
        } else if is_focused || is_listening {
            inner_line(theme.focus.ring, px(2.))
        } else if self.error.is_some() {
            inner_line(theme.state.danger.mark, px(2.))
        } else {
            inner_line(theme.line.control, px(1.))
        };
        let content = match &self.keystroke {
            _ if is_listening => labels.shortcut_recording.into_any_element(),
            Some(keystroke) => KeyCaps::from_keystroke(keystroke).into_any_element(),
            None => labels.shortcut_none.into_any_element(),
        };
        let can_clear = self.keystroke.is_some() && !is_listening && !self.is_disabled;
        let field = div()
            .id("shortcut")
            .role(Role::Button)
            .aria_label(self.label.clone())
            .flex()
            .flex_1()
            .items_center()
            .min_w(px(140.))
            .h(size::CONTROL)
            .px(space::S2)
            .rounded(radius::CONTROL)
            .bg(if self.is_disabled {
                theme.surface.disabled
            } else {
                theme.surface.well
            })
            .shadow(vec![line])
            .text_body()
            .text_color(ink)
            .when(!self.is_disabled, |field| {
                field
                    .track_focus(&self.focus_handle)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        if this.listening.is_none() {
                            this.listen(window, cx);
                        }
                    }))
            })
            .child(content);
        div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(field)
                    .when(can_clear, |row| {
                        row.child(
                            IconButton::new("clear", IconName::Close, labels.clear)
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Small)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    window.focus(&this.focus_handle, cx);
                                    this.set(None, cx);
                                })),
                        )
                    }),
            )
            .children(
                self.error
                    .clone()
                    .map(|error| error_message(error).text_color(theme.state.danger.ink)),
            )
    }
}
