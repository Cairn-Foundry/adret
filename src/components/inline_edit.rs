//! A text that becomes a field when it is clicked.

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render,
    Role, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::{
    components::{
        status::Loader,
        text_input::{InputEvent, TextInput, error_message},
    },
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::FocusRing,
    theme::ActiveTheme,
};

/// The user gave a new text. The component already shows it: call [`InlineEdit::reject`] when it
/// could not be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineEditEvent(pub SharedString);

struct Editing {
    input: Entity<TextInput>,
    _events: [Subscription; 2],
}

/// Renames in place: Enter or a click elsewhere saves, Escape gives up.
///
/// The text at rest has the style of the parent.
pub struct InlineEdit {
    label: SharedString,
    text: SharedString,
    /// What to show again when the application refuses the new text.
    previous: SharedString,
    editing: Option<Editing>,
    error: Option<SharedString>,
    is_disabled: bool,
    is_loading: bool,
    focus_handle: FocusHandle,
}

impl EventEmitter<InlineEditEvent> for InlineEdit {}

impl Focusable for InlineEdit {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl InlineEdit {
    /// `label` says what the text is, such as "Title".
    pub fn new(
        label: impl Into<SharedString>,
        text: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = text.into();
        Self {
            label: label.into(),
            previous: text.clone(),
            text,
            editing: None,
            error: None,
            is_disabled: false,
            is_loading: false,
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Show a text that changed somewhere else. An edit in progress goes on.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.error = None;
        cx.notify();
    }

    /// Show that the new text is being saved, and refuse other edits meanwhile.
    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        self.is_loading = loading;
        cx.notify();
    }

    /// Put the previous text back, and say why the new one was not saved.
    pub fn reject(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.text = self.previous.clone();
        self.error = Some(reason.into());
        self.is_loading = false;
        cx.notify();
    }

    /// Start the edit, as a click does. For a menu that offers to rename.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_disabled || self.is_loading || self.editing.is_some() {
            return;
        }
        let input = cx.new(|cx| {
            let mut input = TextInput::new(self.label.clone(), cx).value(self.text.clone());
            input.select_all(cx);
            input
        });
        let handle = input.focus_handle(cx);
        let submitted =
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if *event == InputEvent::Submitted {
                    this.save(cx);
                    window.focus(&this.focus_handle, cx);
                }
            });
        let left = cx.on_blur(&handle, window, |this, _, cx| this.save(cx));
        self.editing = Some(Editing {
            input,
            _events: [submitted, left],
        });
        self.error = None;
        window.focus(&handle, cx);
        cx.notify();
    }

    /// An empty text is a change of mind, not a new value.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        cx.notify();
        let text = editing.input.read(cx).text().trim().to_owned();
        if !text.is_empty() && self.text != text {
            self.previous = std::mem::replace(&mut self.text, text.into());
            cx.emit(InlineEditEvent(self.text.clone()));
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.editing.take().is_some() {
            cx.stop_propagation();
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }
}

impl Render for InlineEdit {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let content = match &self.editing {
            Some(editing) => div()
                .on_key_down(cx.listener(Self::on_key_down))
                .child(editing.input.clone())
                .into_any_element(),
            None => {
                let label = fill_in(&Labels::get(cx).edit, &[("name", &self.label)]);
                let is_usable = !self.is_disabled && !self.is_loading;
                div()
                    .id("text")
                    .role(Role::Button)
                    .aria_label(label)
                    .aria_value(self.text.clone())
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .min_h(size::CONTROL)
                    // The text stays where it is when the field takes its place.
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .focus_ring(&theme, None)
                    .when(!self.is_disabled, |text| {
                        text.track_focus(&self.focus_handle)
                    })
                    .when(is_usable, |text| {
                        text.cursor_text()
                            .hover(|style| style.bg(theme.surface.raised_hover))
                            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
                    })
                    .child(div().min_w_0().child(self.text.clone()))
                    .when(self.is_loading, |text| text.child(Loader::new()))
                    .into_any_element()
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w_full()
            .child(content)
            .children(self.error.clone().map(|error| {
                error_message(error)
                    .px(space::S2)
                    .text_color(theme.state.danger.ink)
            }))
    }
}
