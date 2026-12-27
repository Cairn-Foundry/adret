//! The route of an agent, its requests and its tool calls.

use gpui::{
    AnyElement, App, Div, ElementId, Hsla, IntoElement, RenderOnce, Role, SharedString, Window,
    div, prelude::*, px,
};

use crate::{
    components::{
        button::Button,
        status::{Loader, beat},
    },
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::{FocusRing, inner_line},
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

const STOP: f32 = 10.;

/// Where an agent is on its route. The index is the current step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteState {
    NotStarted,
    Working(usize),
    /// Waiting for a decision.
    Waiting(usize),
    Failed(usize),
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopState {
    Done,
    Working,
    Waiting,
    Failed,
    ToCome,
}

impl RouteState {
    fn stop(self, index: usize) -> StopState {
        let (current, state) = match self {
            Self::NotStarted => return StopState::ToCome,
            Self::Done => return StopState::Done,
            Self::Working(current) => (current, StopState::Working),
            Self::Waiting(current) => (current, StopState::Waiting),
            Self::Failed(current) => (current, StopState::Failed),
        };
        match index.cmp(&current) {
            std::cmp::Ordering::Less => StopState::Done,
            std::cmp::Ordering::Equal => state,
            std::cmp::Ordering::Greater => StopState::ToCome,
        }
    }

    fn describe(self, steps: &[RouteStep], labels: &Labels) -> SharedString {
        let (template, index) = match self {
            Self::NotStarted => return labels.route_not_started.clone(),
            Self::Done => return labels.route_done.clone(),
            Self::Working(index) => (&labels.route_working, index),
            Self::Waiting(index) => (&labels.route_waiting, index),
            Self::Failed(index) => (&labels.route_failed, index),
        };
        let values = [
            ("step", (index + 1).to_string()),
            ("total", steps.len().to_string()),
            (
                "name",
                steps
                    .get(index)
                    .map(|step| step.name.to_string())
                    .unwrap_or_default(),
            ),
        ];
        fill_in(
            template,
            &values
                .each_ref()
                .map(|(name, value)| (*name, value.as_str())),
        )
    }
}

/// A step of a [`Route`].
pub struct RouteStep {
    name: SharedString,
    note: Option<SharedString>,
    duration: Option<SharedString>,
}

impl RouteStep {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            note: None,
            duration: None,
        }
    }

    /// Shown under the name, on a vertical route.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Shown at the end of the row, on a vertical route.
    #[must_use]
    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }
}

/// The way of an agent: one square per step, joined by a line.
#[derive(IntoElement)]
pub struct Route {
    steps: Vec<RouteStep>,
    state: RouteState,
    is_vertical: bool,
}

impl Route {
    pub fn new(steps: impl IntoIterator<Item = RouteStep>, state: RouteState) -> Self {
        Self {
            steps: steps.into_iter().collect(),
            state,
            is_vertical: false,
        }
    }

    /// For the detail of an agent, with the name of every step.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.is_vertical = true;
        self
    }
}

fn stop_mark(state: StopState, theme: &Theme) -> AnyElement {
    let square = div().flex_none().size(px(STOP));
    match state {
        StopState::Done => square.bg(theme.ink.mid).into_any_element(),
        StopState::Working => beat(square.bg(theme.light.marker), "stop"),
        StopState::Waiting => square
            .shadow(vec![inner_line(theme.state.warning.mark, px(3.))])
            .into_any_element(),
        StopState::Failed => square.bg(theme.state.danger.mark).into_any_element(),
        StopState::ToCome => square
            .shadow(vec![inner_line(theme.ink.low, px(1.5))])
            .into_any_element(),
    }
}

/// The line that leaves a stop. Darker once the stop is passed.
fn link_color(state: StopState, theme: &Theme) -> Hsla {
    if state == StopState::Done {
        theme.ink.mid
    } else {
        theme.line.strong
    }
}

impl Route {
    fn horizontal(self, theme: &Theme) -> Div {
        let last = self.steps.len().saturating_sub(1);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::HALF)
            .children((0..self.steps.len()).map(|index| {
                let state = self.state.stop(index);
                div()
                    .id(index)
                    .flex()
                    .items_center()
                    .gap(space::HALF)
                    .child(stop_mark(state, theme))
                    .when(index < last, |stop| {
                        stop.child(div().w(px(12.)).h(px(2.)).bg(link_color(state, theme)))
                    })
            }))
    }

    fn detailed(self, theme: &Theme) -> Div {
        let last = self.steps.len().saturating_sub(1);
        div().flex().flex_col().w_full().text_body().children(
            self.steps.into_iter().enumerate().map(|(index, step)| {
                let state = self.state.stop(index);
                div()
                    .id(index)
                    .flex()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .flex_col()
                            .items_center()
                            .w(size::ICON)
                            .pt(px(5.))
                            .gap(space::HALF)
                            .child(stop_mark(state, theme))
                            .when(index < last, |track| {
                                track.child(
                                    div()
                                        .flex_1()
                                        .mb(px(-3.))
                                        .w(px(2.))
                                        .bg(link_color(state, theme)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(index < last, |text| text.pb(px(10.)))
                            .when(state == StopState::ToCome, |text| {
                                text.text_color(theme.ink.low)
                            })
                            .child(step.name)
                            .children(step.note.map(|note| {
                                div().text_note().text_color(theme.ink.mid).child(note)
                            })),
                    )
                    .children(step.duration.map(|duration| {
                        div()
                            .flex_none()
                            .pt(space::HALF)
                            .text_data()
                            .text_color(theme.ink.low)
                            .child(duration)
                    }))
            }),
        )
    }
}

impl RenderOnce for Route {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.state.describe(&self.steps, Labels::get(cx));
        let theme = cx.theme();
        let is_vertical = self.is_vertical;
        let route = if is_vertical {
            self.detailed(theme)
        } else {
            self.horizontal(theme)
        };
        route.id("route").role(Role::Image).aria_label(label)
    }
}

/// An agent asks for a decision: the question, what it commits to, then the answers.
///
/// It never takes the focus. Once answered, show it as a [`ToolCall`].
#[derive(IntoElement)]
pub struct ApprovalRequest {
    question: SharedString,
    detail: Option<SharedString>,
    command: Option<SharedString>,
    answers: Vec<Button>,
}

impl ApprovalRequest {
    pub fn new(question: impl Into<SharedString>) -> Self {
        Self {
            question: question.into(),
            detail: None,
            command: None,
            answers: Vec::new(),
        }
    }

    /// What the decision commits to.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The exact command that would run.
    #[must_use]
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    #[must_use]
    pub fn answer(mut self, answer: Button) -> Self {
        self.answers.push(answer);
        self
    }
}

impl RenderOnce for ApprovalRequest {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("approval")
            .role(Role::Group)
            .aria_label(self.question.clone())
            .flex()
            .flex_col()
            .gap(space::S2)
            .w_full()
            .p(space::S3)
            .rounded(radius::CONTROL)
            .bg(theme.surface.raised)
            .child(div().text_label().child(self.question))
            .children(
                self.detail
                    .map(|detail| div().text_body().text_color(theme.ink.mid).child(detail)),
            )
            .children(self.command.map(|command| output(command, theme)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .mt(space::S1)
                    .children(self.answers),
            )
    }
}

fn output(text: SharedString, theme: &Theme) -> Div {
    div()
        .w_full()
        .p(space::S3)
        .rounded(radius::CONTROL)
        .bg(theme.surface.well)
        .text_data()
        .text_color(theme.ink.high)
        .child(text)
}

/// The end of a [`ToolCall`].
enum CallResult {
    Note(SharedString),
    Running,
    Failed(SharedString),
    Diff { added: usize, removed: usize },
}

/// An action of an agent: what it does, on what, and the result.
pub struct ToolCall {
    icon: IconName,
    target: SharedString,
    result: CallResult,
    output: Option<SharedString>,
}

impl ToolCall {
    pub fn new(
        icon: IconName,
        target: impl Into<SharedString>,
        result: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            target: target.into(),
            result: CallResult::Note(result.into()),
            output: None,
        }
    }

    pub fn running(target: impl Into<SharedString>) -> Self {
        Self {
            icon: IconName::Terminal,
            target: target.into(),
            result: CallResult::Running,
            output: None,
        }
    }

    pub fn failed(target: impl Into<SharedString>, result: impl Into<SharedString>) -> Self {
        Self {
            icon: IconName::Danger,
            target: target.into(),
            result: CallResult::Failed(result.into()),
            output: None,
        }
    }

    /// A file that was changed, and by how many lines.
    pub fn edited(path: impl Into<SharedString>, added: usize, removed: usize) -> Self {
        Self {
            icon: IconName::Edit,
            target: path.into(),
            result: CallResult::Diff { added, removed },
            output: None,
        }
    }

    /// The whole output, shown when the row is unfolded.
    #[must_use]
    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        self.output = Some(output.into());
        self
    }
}

/// Consecutive tool calls, in one block.
#[derive(IntoElement)]
pub struct ToolCalls {
    id: ElementId,
    calls: Vec<ToolCall>,
}

impl ToolCalls {
    pub fn new(id: impl Into<ElementId>, calls: impl IntoIterator<Item = ToolCall>) -> Self {
        Self {
            id: id.into(),
            calls: calls.into_iter().collect(),
        }
    }
}

impl RenderOnce for ToolCalls {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let unfolded = window.use_keyed_state(self.id.clone(), cx, |_, _| Vec::<usize>::new());
        let open: Vec<usize> = unfolded.read(cx).clone();
        let running = &Labels::get(cx).running;
        let theme = cx.theme();
        let ink = theme.ink;
        let state = theme.state;
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .rounded(radius::CONTROL)
            .bg(theme.surface.raised)
            .overflow_hidden()
            .text_note()
            .text_color(ink.mid)
            .children(self.calls.into_iter().enumerate().map(|(index, call)| {
                let is_open = open.contains(&index);
                let (mark, end) = match call.result {
                    CallResult::Note(note) => (
                        Icon::new(call.icon).size(px(14.)).into_any_element(),
                        note.into_any_element(),
                    ),
                    CallResult::Running => (
                        Loader::new().size(px(14.)).into_any_element(),
                        running.clone().into_any_element(),
                    ),
                    CallResult::Failed(note) => (
                        Icon::new(call.icon)
                            .size(px(14.))
                            .color(state.danger.ink)
                            .into_any_element(),
                        div()
                            .text_color(state.danger.ink)
                            .child(note)
                            .into_any_element(),
                    ),
                    CallResult::Diff { added, removed } => (
                        Icon::new(call.icon).size(px(14.)).into_any_element(),
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_data()
                            .child(
                                div()
                                    .text_color(state.success.ink)
                                    .child(format!("+{added}")),
                            )
                            .child(
                                div()
                                    .text_color(state.danger.ink)
                                    .child(format!("-{removed}")),
                            )
                            .into_any_element(),
                    ),
                };
                let unfolded = unfolded.clone();
                let row = div()
                    .id(index)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .h(size::ROW)
                    .px(space::S2)
                    .when(call.output.is_some(), |row| {
                        row.role(Role::Button)
                            .aria_label(call.target.clone())
                            .aria_expanded(is_open)
                            .tab_index(0)
                            .cursor_pointer()
                            .focus_ring_inside(theme.focus.ring)
                            .hover(|style| style.bg(theme.surface.raised_hover))
                            .on_click(move |_, _, cx| {
                                unfolded.update(cx, |unfolded, cx| {
                                    if is_open {
                                        unfolded.retain(|open| *open != index);
                                    } else {
                                        unfolded.push(index);
                                    }
                                    cx.notify();
                                });
                            })
                    })
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_data()
                            .text_color(ink.high)
                            .child(call.target.clone()),
                    )
                    .child(div().flex_none().child(end));
                div().child(row).children(
                    call.output
                        .filter(|_| is_open)
                        .map(|text| div().px(space::S2).pb(space::S2).child(output(text, theme))),
                )
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_step_carries_the_state() {
        let state = RouteState::Failed(1);
        let stops: Vec<_> = (0..3).map(|index| state.stop(index)).collect();
        assert_eq!(
            stops,
            [StopState::Done, StopState::Failed, StopState::ToCome]
        );
        assert_eq!(RouteState::Done.stop(2), StopState::Done);
        assert_eq!(RouteState::NotStarted.stop(0), StopState::ToCome);
    }
}
