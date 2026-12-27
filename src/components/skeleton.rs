//! The empty state and the skeleton.

use gpui::{
    App, Div, IntoElement, Length, Pixels, RenderOnce, Role, SharedString, Window, div, prelude::*,
    px, relative,
};

use crate::{
    components::{button::Button, status::StageMark},
    icon::{Icon, IconName},
    metrics::{radius, space},
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

/// Says why it is empty, and offers the next step. One action at most.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: Option<IconName>,
    title: SharedString,
    message: SharedString,
    action: Option<Button>,
}

impl EmptyState {
    /// Nothing exists yet: a stage mark with no stone placed.
    pub fn new(title: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            title: title.into(),
            message: message.into(),
            action: None,
        }
    }

    /// Things exist, but a search or a filter hides them.
    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn action(mut self, action: Button) -> Self {
        self.action = Some(action);
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mark = match self.icon {
            Some(icon) => Icon::new(icon).size(px(32.)).into_any_element(),
            None => StageMark::new(0).size(px(48.)).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap(space::S2)
            .py(space::S8)
            .px(space::S4)
            .child(div().mb(space::S2).child(mark))
            .child(div().text_title().child(self.title))
            .child(
                div()
                    .max_w(px(260.))
                    .text_center()
                    .text_body()
                    .text_color(cx.theme().ink.mid)
                    .child(self.message),
            )
            .children(self.action.map(|action| div().mt(space::S2).child(action)))
    }
}

/// Bars whose widths are given as a share of the available room.
pub(crate) fn skeleton_lines(widths: &[f32], theme: &Theme) -> Div {
    let color = theme.surface.raised_pressed;
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(space::S2)
        .children(widths.iter().map(|width| {
            div()
                .h(px(10.))
                .w(relative(*width))
                .rounded(radius::MARK)
                .bg(color)
        }))
}

enum SkeletonShape {
    Block(Length, Pixels),
    Circle(Pixels),
    Text(usize),
}

/// One shape of a content to come, to compose the outline of a card or a page.
///
/// Say what is loading once, on the element that contains the shapes.
#[derive(IntoElement)]
pub struct Skeleton(SkeletonShape);

impl Skeleton {
    /// `width` is a length, or a share of the parent such as `relative(0.5)`.
    pub fn block(width: impl Into<Length>, height: Pixels) -> Self {
        Self(SkeletonShape::Block(width.into(), height))
    }

    #[must_use]
    pub fn circle(size: Pixels) -> Self {
        Self(SkeletonShape::Circle(size))
    }

    /// A paragraph, whose last line is shorter.
    #[must_use]
    pub fn text(lines: usize) -> Self {
        Self(SkeletonShape::Text(lines))
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = theme.surface.raised_pressed;
        match self.0 {
            SkeletonShape::Block(width, height) => div()
                .flex_none()
                .w(width)
                .h(height)
                .rounded(radius::MARK)
                .bg(color),
            SkeletonShape::Circle(size) => div().flex_none().size(size).rounded_full().bg(color),
            SkeletonShape::Text(lines) => {
                let widths: Vec<f32> = (1..=lines)
                    .map(|line| if line == lines { 0.6 } else { 1. })
                    .collect();
                skeleton_lines(&widths, theme)
            }
        }
    }
}

/// The shape of the rows to come. Still: no sweep and no pulse.
///
/// Show it only once the wait exceeds 300 ms.
#[derive(IntoElement)]
pub struct SkeletonRows {
    label: SharedString,
    rows: usize,
}

impl SkeletonRows {
    /// `label` is all that assistive technology reads, such as "Loading messages".
    pub fn new(label: impl Into<SharedString>, rows: usize) -> Self {
        Self {
            label: label.into(),
            rows,
        }
    }
}

impl RenderOnce for SkeletonRows {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        const WIDTHS: [f32; 4] = [0.8, 0.64, 0.72, 0.5];
        let color = cx.theme().surface.raised_pressed;
        let bar = move || div().h(px(10.)).rounded(radius::MARK).bg(color);
        div()
            .id("skeleton")
            .role(Role::Status)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S3)
            .children((0..self.rows).map(move |index| {
                div()
                    .flex()
                    .gap(space::S2)
                    .child(bar().flex_none().w(px(16.)))
                    .child(bar().flex_none().w(px(44.)))
                    .child(bar().w(relative(WIDTHS[index % WIDTHS.len()])))
            }))
    }
}
