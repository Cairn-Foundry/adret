//! Lines of code and of diff.

use gpui::{
    App, Div, FontWeight, HighlightStyle, IntoElement, RenderOnce, SharedString, StyledText,
    Window, div, prelude::*, px,
};

use crate::{
    metrics::{radius, space},
    theme::{ActiveTheme, SyntaxColors, Theme},
    typography::{TextStyles, TypeStyle},
};

/// What a piece of code is. Map the scopes of your highlighter to these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Syntax {
    String,
    Type,
    Call,
    /// A number, a boolean or a constant.
    Value,
    Keyword,
    Comment,
}

impl Syntax {
    fn style(self, colors: &SyntaxColors) -> HighlightStyle {
        let color = match self {
            Self::String => colors.string,
            Self::Type => colors.r#type,
            Self::Call => colors.call,
            Self::Value => colors.value,
            Self::Keyword => colors.keyword,
            Self::Comment => colors.comment,
        };
        HighlightStyle {
            color: Some(color),
            font_weight: (self == Self::Keyword).then_some(FontWeight::BOLD),
            ..HighlightStyle::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LineChange {
    #[default]
    Unchanged,
    Added,
    Removed,
    /// The line of the cursor.
    Current,
}

/// A line of a [`CodeBlock`].
#[derive(Default)]
pub struct CodeLine {
    number: Option<usize>,
    change: LineChange,
    text: String,
    spans: Vec<(std::ops::Range<usize>, Syntax)>,
}

impl CodeLine {
    #[must_use]
    pub fn new(number: impl Into<Option<usize>>) -> Self {
        Self {
            number: number.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn change(mut self, change: LineChange) -> Self {
        self.change = change;
        self
    }

    /// Append code without a colour.
    #[must_use]
    pub fn plain(mut self, code: &str) -> Self {
        self.text.push_str(code);
        self
    }

    /// Append code with the colour of its kind.
    #[must_use]
    pub fn span(mut self, kind: Syntax, code: &str) -> Self {
        let start = self.text.len();
        self.text.push_str(code);
        self.spans.push((start..self.text.len(), kind));
        self
    }

    fn render(self, has_gutter: bool, theme: &Theme) -> Div {
        let (background, sign, sign_ink) = match self.change {
            LineChange::Unchanged => (None, "", theme.ink.low),
            LineChange::Added => (Some(theme.diff.added), "+", theme.state.success.ink),
            LineChange::Removed => (Some(theme.diff.removed), "-", theme.state.danger.ink),
            LineChange::Current => (Some(theme.surface.raised), "", theme.ink.low),
        };
        let highlights = self
            .spans
            .into_iter()
            .map(|(range, kind)| (range, kind.style(&theme.syntax)));
        div()
            .flex()
            .flex_none()
            .min_w_full()
            .min_h(TypeStyle::CODE.line)
            .whitespace_nowrap()
            .when_some(background, |line, color| line.bg(color))
            .map(|line| {
                if !has_gutter {
                    return line.pl(space::S3);
                }
                line.child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_end()
                        .w(px(52.))
                        .pr(space::S2)
                        .text_color(theme.ink.low)
                        .children(self.number.map(|number| number.to_string())),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(px(20.))
                        .text_color(sign_ink)
                        .child(sign),
                )
            })
            .child(
                div().pr(space::S4).child(
                    StyledText::new(SharedString::from(self.text)).with_highlights(highlights),
                ),
            )
    }
}

/// Code, in an editor or in a review. Lines are 20px high.
#[derive(IntoElement)]
pub struct CodeBlock {
    lines: Vec<CodeLine>,
    has_gutter: bool,
}

impl CodeBlock {
    pub fn new(lines: impl IntoIterator<Item = CodeLine>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            has_gutter: true,
        }
    }

    /// Leave out the line numbers and the signs of a diff, for an extract in a text.
    #[must_use]
    pub fn without_gutter(mut self) -> Self {
        self.has_gutter = false;
        self
    }
}

impl RenderOnce for CodeBlock {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let has_gutter = self.has_gutter;
        div()
            .id("code")
            .flex()
            .flex_col()
            .w_full()
            .py(space::S1)
            .rounded(radius::CONTROL)
            .overflow_x_scroll()
            .bg(theme.surface.sheet)
            .text_code()
            .text_color(theme.ink.high)
            .children(
                self.lines
                    .into_iter()
                    .map(|line| line.render(has_gutter, theme)),
            )
    }
}
