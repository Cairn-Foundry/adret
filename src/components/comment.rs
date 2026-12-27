//! What people say about something.

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::{
        button::{Button, ButtonSize, ButtonVariant, IconButton},
        label::{Avatar, Badge},
    },
    metrics::{radius, size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// A remark by one person. Its content is given as children.
#[derive(IntoElement)]
pub struct Comment {
    id: ElementId,
    author: SharedString,
    note: Option<SharedString>,
    actions: Vec<IconButton>,
    content: Vec<AnyElement>,
}

impl Comment {
    pub fn new(id: impl Into<ElementId>, author: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            author: author.into(),
            note: None,
            actions: Vec::new(),
            content: Vec::new(),
        }
    }

    /// A few words next to the name, such as the date.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    #[must_use]
    pub fn action(mut self, action: IconButton) -> Self {
        self.actions.push(action);
        self
    }
}

impl ParentElement for Comment {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Comment {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let actions = self
            .actions
            .into_iter()
            .map(|action| action.variant(ButtonVariant::Ghost).size(ButtonSize::Small));
        div()
            .id(self.id)
            .role(Role::Comment)
            .aria_label(self.author.clone())
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S1)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .min_h(size::CONTROL_SM)
                    .child(Avatar::new(self.author.clone()))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .text_color(theme.ink.high)
                            .child(self.author),
                    )
                    .children(self.note.map(|note| {
                        div()
                            .flex_none()
                            .text_note()
                            .text_color(theme.ink.low)
                            .child(note)
                    }))
                    .child(div().flex().ml_auto().children(actions)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    // Under the name, not under the avatar.
                    .pl(px(26.))
                    .text_body()
                    .text_color(theme.ink.high)
                    .children(self.content),
            )
    }
}

/// Comments about the same thing, then the way to answer.
#[derive(IntoElement)]
pub struct CommentThread {
    id: ElementId,
    label: SharedString,
    status: Option<Badge>,
    comments: Vec<Comment>,
    reply: Option<AnyElement>,
    actions: Vec<Button>,
}

impl CommentThread {
    /// `label` says what the comments are about.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status: None,
            comments: Vec::new(),
            reply: None,
            actions: Vec::new(),
        }
    }

    /// Whether it is settled, for example.
    #[must_use]
    pub fn status(mut self, status: Badge) -> Self {
        self.status = Some(status);
        self
    }

    #[must_use]
    pub fn comment(mut self, comment: Comment) -> Self {
        self.comments.push(comment);
        self
    }

    /// The field to answer, such as a [`Composer`](crate::components::chat::Composer).
    #[must_use]
    pub fn reply(mut self, reply: impl IntoElement) -> Self {
        self.reply = Some(reply.into_any_element());
        self
    }

    /// An action on the whole thread.
    #[must_use]
    pub fn action(mut self, action: Button) -> Self {
        self.actions.push(action);
        self
    }
}

impl RenderOnce for CommentThread {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .w_full()
            .rounded(radius::CONTROL)
            .shadow(vec![inner_line(theme.line.strong, px(1.))])
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .py(space::S2)
                    .px(space::S3)
                    .border_b_1()
                    .border_color(theme.line.hair)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .text_color(theme.ink.mid)
                            .child(self.label),
                    )
                    .children(self.status),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .p(space::S3)
                    .children(self.comments)
                    .children(self.reply)
                    .when(!self.actions.is_empty(), |body| {
                        let actions = self
                            .actions
                            .into_iter()
                            .map(|action| action.size(ButtonSize::Small));
                        body.child(div().flex().gap(space::S2).children(actions))
                    }),
            )
    }
}
