//! A message inside the page.

use gpui::{
    App, ClickEvent, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*,
};

use crate::{
    components::{
        ClickHandler,
        button::{Button, ButtonSize, ButtonVariant, IconButton},
        status::Tone,
    },
    icon::{Icon, IconName},
    labels::Labels,
    metrics::{radius, size, space},
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Something true about the page for as long as it is shown. What just happened is a toast.
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    tone: Tone,
    title: SharedString,
    message: Option<SharedString>,
    actions: Vec<Button>,
    on_dismiss: Option<ClickHandler>,
}

impl Banner {
    pub fn new(id: impl Into<ElementId>, tone: Tone, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            tone,
            title: title.into(),
            message: None,
            actions: Vec::new(),
            on_dismiss: None,
        }
    }

    #[must_use]
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// What solves it. Shown in the small size.
    #[must_use]
    pub fn action(mut self, action: Button) -> Self {
        self.actions.push(action.size(ButtonSize::Small));
        self
    }

    /// Add a button that hides the banner.
    #[must_use]
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.tone.colors(theme);
        let dismiss = Labels::get(cx).dismiss.clone();
        div()
            .id(self.id)
            .role(match self.tone {
                Tone::Danger | Tone::Warning => Role::Alert,
                Tone::Success | Tone::Info => Role::Status,
            })
            .aria_label(self.title.clone())
            .flex()
            .items_start()
            .gap(space::S2)
            .w_full()
            .py(space::S2)
            .pl(space::S3)
            .pr(space::S2)
            .rounded(radius::CONTROL)
            .bg(colors.wash)
            .text_color(colors.ink)
            // Each part is as high as the buttons, so that the first line is centred on them.
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(size::CONTROL_SM)
                    .child(Icon::new(self.tone.icon()).color(colors.mark)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_w_0()
                    .py(space::S1)
                    .gap(space::HALF)
                    .child(div().text_label().child(self.title))
                    .children(self.message.map(|message| div().text_note().child(message))),
            )
            .children(self.actions)
            .children(self.on_dismiss.map(|on_dismiss| {
                IconButton::new("dismiss", IconName::Close, dismiss)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .on_click(on_dismiss)
            }))
    }
}
