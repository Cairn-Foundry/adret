//! The rows of a settings screen.

use gpui::{
    AnyElement, App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px,
};

use crate::{
    components::{button::Button, text_input::error_message},
    metrics::space,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// One setting: what it does on the left, its control on the right.
#[derive(IntoElement)]
pub struct SettingRow {
    label: SharedString,
    control: AnyElement,
    hint: Option<SharedString>,
    error: Option<SharedString>,
}

impl SettingRow {
    /// Give the control the same name as the row: it is all that assistive technology reads.
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            control: control.into_any_element(),
            hint: None,
            error: None,
        }
    }

    /// What changes for the user, in one sentence.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Why the setting was not saved.
    #[must_use]
    pub fn error(mut self, error: impl Into<Option<SharedString>>) -> Self {
        self.error = error.into();
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(space::S6)
            .py(space::S3)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_w_0()
                    .gap(space::HALF)
                    .child(
                        div()
                            .text_label()
                            .text_color(theme.ink.high)
                            .child(self.label),
                    )
                    .children(
                        self.hint
                            .map(|hint| div().text_note().text_color(theme.ink.low).child(hint)),
                    )
                    .children(
                        self.error
                            .map(|error| error_message(error).text_color(theme.state.danger.ink)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .max_w(px(280.))
                    .justify_end()
                    .child(self.control),
            )
    }
}

/// Settings that belong together, separated by lines.
#[derive(IntoElement)]
pub struct SettingGroup {
    title: SharedString,
    description: Option<SharedString>,
    actions: Vec<Button>,
    rows: Vec<AnyElement>,
}

impl SettingGroup {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            actions: Vec::new(),
            rows: Vec::new(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A button next to the title, for what concerns the whole group.
    #[must_use]
    pub fn action(mut self, action: Button) -> Self {
        self.actions.push(action);
        self
    }
}

impl ParentElement for SettingGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for SettingGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id(self.title.clone())
            .role(Role::Group)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(space::S4)
                    .pb(space::S3)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .gap(space::HALF)
                            .child(div().text_title().child(self.title))
                            .children(self.description.map(|description| {
                                div()
                                    .text_body()
                                    .text_color(theme.ink.mid)
                                    .child(description)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(space::S2)
                            .children(self.actions),
                    ),
            )
            .children(
                self.rows
                    .into_iter()
                    .map(|row| div().border_t_1().border_color(theme.line.hair).child(row)),
            )
    }
}
