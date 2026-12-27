//! A conversation: its messages, and the field to write one.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, Focusable, IntoElement, RenderOnce, Role, SharedString,
    Window, div, prelude::*, px, relative,
};

use crate::{
    components::{
        Handler, ValueHandler,
        button::{ButtonSize, ButtonVariant, IconButton},
        label::Tag,
        status::{Loader, Tone},
        text_input::{Submit, TextInput, error_message},
    },
    icon::IconName,
    labels::Labels,
    metrics::{radius, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Something said by a person or by a program. Its content is given as children.
#[derive(IntoElement)]
pub struct ChatMessage {
    id: ElementId,
    author: SharedString,
    is_own: bool,
    is_live: bool,
    note: Option<SharedString>,
    error: Option<SharedString>,
    actions: Vec<IconButton>,
    content: Vec<AnyElement>,
}

impl ChatMessage {
    pub fn new(id: impl Into<ElementId>, author: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            author: author.into(),
            is_own: false,
            is_live: false,
            note: None,
            error: None,
            actions: Vec::new(),
            content: Vec::new(),
        }
    }

    /// Written by the user of the application: on the right, without a name.
    #[must_use]
    pub fn own(mut self) -> Self {
        self.is_own = true;
        self
    }

    /// Still being written.
    #[must_use]
    pub fn live(mut self, live: bool) -> Self {
        self.is_live = live;
        self
    }

    /// A few words next to the name, such as the time.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Why it was not sent, or why it stopped.
    #[must_use]
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// An action under the message, such as copying it.
    #[must_use]
    pub fn action(mut self, action: IconButton) -> Self {
        self.actions.push(action);
        self
    }
}

impl ParentElement for ChatMessage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.ink;
        let is_own = self.is_own;
        let header = (!is_own || self.note.is_some()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .when(!is_own, |header| {
                    header.child(div().text_label().child(self.author.clone()))
                })
                .children(
                    self.note
                        .map(|note| div().text_note().text_color(ink.low).child(note)),
                )
        });
        let body = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(space::S2)
            .text_prose()
            .text_color(ink.high)
            .map(|body| {
                if is_own {
                    body.max_w(relative(0.8))
                        .py(space::S2)
                        .px(space::S3)
                        .rounded(radius::CONTROL)
                        .bg(theme.surface.control)
                } else {
                    body.w_full()
                }
            })
            .children(self.content)
            .when(self.is_live, |body| {
                body.child(Loader::new().color(theme.light.marker))
            });
        let danger = Tone::Danger.colors(theme).ink;
        div()
            .id(self.id)
            .role(Role::Article)
            .aria_label(self.author)
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S1)
            .when(is_own, |message| message.items_end())
            .children(header)
            .child(body)
            .children(
                self.error
                    .map(|error| error_message(error).text_color(danger)),
            )
            .when(!self.actions.is_empty(), |message| {
                let actions = self
                    .actions
                    .into_iter()
                    .map(|action| action.variant(ButtonVariant::Ghost).size(ButtonSize::Small));
                message.child(div().flex().ml(px(-4.)).children(actions))
            })
    }
}

/// Where a message is written. Enter sends it, Shift and Enter start a line.
///
/// Make its field with [`TextInput::composer`] and keep it in the view.
#[derive(IntoElement)]
pub struct Composer {
    id: ElementId,
    input: Entity<TextInput>,
    is_running: bool,
    attachments: Vec<Tag>,
    actions: Vec<IconButton>,
    on_send: Option<ValueHandler<SharedString>>,
    on_stop: Option<Handler>,
}

impl Composer {
    pub fn new(id: impl Into<ElementId>, input: &Entity<TextInput>) -> Self {
        Self {
            id: id.into(),
            input: input.clone(),
            is_running: false,
            attachments: Vec::new(),
            actions: Vec::new(),
            on_send: None,
            on_stop: None,
        }
    }

    /// An answer is being written: the field stays usable, but nothing is sent until it ends.
    #[must_use]
    pub fn running(mut self, running: bool) -> Self {
        self.is_running = running;
        self
    }

    /// Something sent with the message, such as a file.
    #[must_use]
    pub fn attachment(mut self, attachment: Tag) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// An action in front of the send button, such as attaching a file.
    #[must_use]
    pub fn action(mut self, action: IconButton) -> Self {
        self.actions.push(action);
        self
    }

    /// Called with the text, without the spaces around it. The field is already empty.
    #[must_use]
    pub fn on_send(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    /// Replace the send button by a stop button while an answer is being written.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Composer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let labels = Labels::get(cx).clone();
        let is_focused = self.input.focus_handle(cx).is_focused(window);
        let is_empty = self.input.read(cx).text().trim().is_empty() && self.attachments.is_empty();
        let has_attachments = !self.attachments.is_empty();
        let (input, is_running, on_send) = (self.input.clone(), self.is_running, self.on_send);
        let send: Handler = Rc::new(move |window, cx| {
            let text = input.read(cx).text().trim().to_owned();
            if is_running || (text.is_empty() && !has_attachments) {
                return;
            }
            if let Some(on_send) = &on_send {
                input.update(cx, |input, cx| input.set_text("", cx));
                on_send(text.into(), window, cx);
            }
        });
        let send_by_key = send.clone();
        let button = match self.on_stop.filter(|_| is_running) {
            Some(on_stop) => IconButton::new("stop", IconName::Stop, labels.stop)
                .on_click(move |_, window, cx| on_stop(window, cx)),
            None => IconButton::new("send", IconName::ArrowUp, labels.send)
                .variant(ButtonVariant::Primary)
                .disabled(is_empty || is_running)
                .on_click(move |_, window, cx| send(window, cx)),
        };
        let theme = cx.theme();
        let line = if is_focused {
            inner_line(theme.focus.ring, px(2.))
        } else {
            inner_line(theme.line.control, px(1.))
        };
        div()
            .id(self.id)
            .on_action(move |_: &Submit, window, cx| send_by_key(window, cx))
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S2)
            .p(space::S2)
            .rounded(radius::CONTROL)
            .bg(theme.surface.well)
            .shadow(vec![line])
            .when(has_attachments, |composer| {
                composer.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::S1)
                        .children(self.attachments),
                )
            })
            .child(
                div()
                    .px(space::S1)
                    .pt(space::S1)
                    .text_prose()
                    .child(self.input),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .children(
                        self.actions
                            .into_iter()
                            .map(|action| action.variant(ButtonVariant::Ghost)),
                    )
                    .child(div().ml_auto().child(button)),
            )
    }
}
