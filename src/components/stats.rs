//! Figures to read at a glance.

use gpui::{
    App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px, relative,
};

use crate::{
    components::status::Tone,
    icon::Icon,
    metrics::{radius, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// One figure, what it counts, and how it changed.
#[derive(IntoElement)]
pub struct StatTile {
    label: SharedString,
    value: SharedString,
    note: Option<SharedString>,
    change: Option<(Tone, SharedString)>,
}

impl StatTile {
    /// `value` is already written for the user, with its unit.
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            note: None,
            change: None,
        }
    }

    /// What the figure covers, such as a period.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The difference with before, and whether it is good news.
    #[must_use]
    pub fn change(mut self, tone: Tone, change: impl Into<SharedString>) -> Self {
        self.change = Some((tone, change.into()));
        self
    }
}

impl RenderOnce for StatTile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w(px(140.))
            .gap(space::S1)
            .p(space::S4)
            .rounded(radius::CONTROL)
            .shadow(vec![inner_line(theme.line.strong, px(1.))])
            .child(
                div()
                    .text_label()
                    .text_color(theme.ink.mid)
                    .child(self.label),
            )
            .child(
                div()
                    .text_title()
                    .text_color(theme.ink.high)
                    .child(self.value),
            )
            .children(self.change.map(|(tone, change)| {
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .text_note()
                    .text_color(tone.colors(theme).ink)
                    .child(Icon::new(tone.icon()).size(px(12.)))
                    .child(change)
            }))
            .children(
                self.note
                    .map(|note| div().text_note().text_color(theme.ink.low).child(note)),
            )
    }
}

/// A line of [`RankedBars`].
pub struct RankedBar {
    label: SharedString,
    amount: f64,
    value: SharedString,
}

impl RankedBar {
    /// `amount` gives the length and the rank, `value` is what the user reads.
    pub fn new(
        label: impl Into<SharedString>,
        amount: f64,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            label: label.into(),
            amount: amount.max(0.),
            value: value.into(),
        }
    }
}

/// Amounts compared with each other, the largest first.
#[derive(IntoElement)]
pub struct RankedBars {
    label: SharedString,
    bars: Vec<RankedBar>,
}

impl RankedBars {
    pub fn new(label: impl Into<SharedString>, bars: impl IntoIterator<Item = RankedBar>) -> Self {
        let mut bars: Vec<RankedBar> = bars.into_iter().collect();
        bars.sort_by(|a, b| b.amount.total_cmp(&a.amount));
        Self {
            label: label.into(),
            bars,
        }
    }
}

impl RenderOnce for RankedBars {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let largest = self.bars.first().map_or(0., |bar| bar.amount);
        div()
            .id("bars")
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S3)
            .children(self.bars.into_iter().enumerate().map(|(index, bar)| {
                let share = if largest > 0. {
                    (bar.amount / largest) as f32
                } else {
                    0.
                };
                div()
                    .id(index)
                    .role(Role::ListItem)
                    .aria_label(bar.label.clone())
                    .aria_value(bar.value.clone())
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(space::S3)
                            .text_note()
                            .text_color(theme.ink.high)
                            .child(div().min_w_0().truncate().child(bar.label))
                            .child(div().flex_none().text_data().child(bar.value)),
                    )
                    .child(
                        div()
                            .h(px(6.))
                            .w_full()
                            .rounded(px(1.))
                            .bg(theme.surface.raised_pressed)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(share))
                                    .rounded(px(1.))
                                    .bg(theme.ink.mid),
                            ),
                    )
            }))
    }
}
