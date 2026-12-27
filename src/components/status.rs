//! The stage mark, the step count, the process dot, the progress bar and the loader.

use gpui::{
    Animation, AnimationExt, AnyElement, App, Div, Hsla, IntoElement, Pixels, RenderOnce,
    SharedString, Window, div, prelude::*, px, relative,
};

use crate::{
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{motion, size, space},
    surface::inner_line,
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

/// The grid of the pile of stones, and the width of its top stone.
const GRID: f32 = 16.;
const TOP_WIDTH: f32 = 4.;
const STONES: usize = 4;
const MAX_STONES: usize = 6;
const BEAT_LOW: f32 = 0.4;

/// Two states per period, with no redraw in between.
pub(crate) fn beat<E>(element: E, id: &'static str) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    element
        .with_animation(
            id,
            Animation::new(motion::BEAT).repeat_synced().with_steps(2),
            |element, phase| element.opacity(if phase < 0.5 { 1. } else { BEAT_LOW }),
        )
        .into_any_element()
}

/// The stone at `index`, from the ground up, in a pile of `count`.
fn stone(index: usize, count: usize, scale: f32) -> Div {
    let pitch = GRID / count as f32;
    let narrowing = (GRID - TOP_WIDTH) / count.saturating_sub(1).max(1) as f32;
    let width = GRID - index as f32 * narrowing;
    div()
        .absolute()
        .left(px((GRID - width) / 2. * scale))
        .top(px((GRID - (index + 1) as f32 * pitch) * scale))
        .w(px(width * scale))
        .h(px(pitch * 0.75 * scale))
}

/// How far an item went: one more stone at each stage it passed.
///
/// Four stages unless [`StageMark::stages`] says otherwise.
#[derive(Clone, IntoElement)]
pub struct StageMark {
    placed: usize,
    stages: usize,
    live: bool,
    on_glass: bool,
    size: Pixels,
}

impl StageMark {
    #[must_use]
    pub fn new(placed: usize) -> Self {
        Self {
            placed,
            stages: STONES,
            live: false,
            on_glass: false,
            size: size::ICON,
        }
    }

    /// How many stages there are, from one to six: beyond, the stones cannot be told apart.
    #[must_use]
    pub fn stages(mut self, stages: usize) -> Self {
        self.stages = stages.clamp(1, MAX_STONES);
        self
    }

    /// Someone is working on this stage: the top stone beats, in the hue of the light.
    #[must_use]
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    #[must_use]
    pub fn on_glass(mut self) -> Self {
        self.on_glass = true;
        self
    }

    #[must_use]
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for StageMark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (empty, filled) = if self.on_glass {
            (theme.glass.ink_low, theme.glass.ink_high)
        } else {
            (theme.ink.low, theme.ink.mid)
        };
        let filled = if self.live {
            theme.light.marker
        } else {
            filled
        };
        let scale = self.size / size::ICON;
        div()
            .relative()
            .flex_none()
            .size(self.size)
            .children((0..self.stages).map(|index| {
                let stone = stone(index, self.stages, scale);
                if index >= self.placed {
                    stone
                        .border(px(scale))
                        .border_color(empty)
                        .into_any_element()
                } else if self.live && index + 1 == self.placed.min(self.stages) {
                    beat(stone.bg(filled), "stage-beat")
                } else {
                    stone.bg(filled).into_any_element()
                }
            }))
    }
}

/// Loading: stones land one by one. Never a spinning ring.
#[derive(IntoElement)]
pub struct Loader {
    size: Pixels,
    color: Option<Hsla>,
}

impl Loader {
    #[must_use]
    pub fn new() -> Self {
        Self {
            size: size::ICON,
            color: None,
        }
    }

    #[must_use]
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Default for Loader {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Loader {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let scale = self.size / size::ICON;
        let steps = STONES;
        div().relative().flex_none().size(self.size).with_animation(
            "loader",
            Animation::new(motion::BEAT)
                .repeat_synced()
                .with_steps(steps),
            move |element, phase| {
                let landing = (phase * steps as f32).round() as usize % steps;
                element.children((0..steps).map(|index| {
                    stone(index, steps, scale)
                        .bg(color)
                        .opacity(if index == landing { 0.25 } else { 1. })
                }))
            },
        )
    }
}

/// A state with its own shape, icon and colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    Success,
    Warning,
    Danger,
    Info,
}

impl Tone {
    #[must_use]
    pub fn icon(self) -> IconName {
        match self {
            Self::Success => IconName::Success,
            Self::Warning => IconName::Warning,
            Self::Danger => IconName::Danger,
            Self::Info => IconName::Info,
        }
    }

    #[must_use]
    pub fn colors(self, theme: &Theme) -> crate::theme::StateTone {
        match self {
            Self::Success => theme.state.success,
            Self::Warning => theme.state.warning,
            Self::Danger => theme.state.danger,
            Self::Info => theme.state.info,
        }
    }
}

/// The state of a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessState {
    /// Full square, in the hue of the light.
    Running,
    /// Empty square.
    Queued,
    /// Dash.
    Stopped,
    /// Disc.
    Finished,
    /// Diamond.
    Failed,
}

/// A process: a shape for its state, always followed by a word.
#[derive(IntoElement)]
pub struct StatusDot {
    state: ProcessState,
    label: SharedString,
}

impl StatusDot {
    pub fn new(state: ProcessState, label: impl Into<SharedString>) -> Self {
        Self {
            state,
            label: label.into(),
        }
    }
}

impl RenderOnce for StatusDot {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let square = div().size(px(8.));
        let mark = match self.state {
            ProcessState::Running => square.bg(theme.light.marker).into_any_element(),
            ProcessState::Queued => square
                .shadow(vec![inner_line(theme.ink.low, px(1.5))])
                .into_any_element(),
            ProcessState::Stopped => square.h(px(2.)).bg(theme.ink.low).into_any_element(),
            ProcessState::Finished => square
                .rounded_full()
                .bg(theme.state.success.mark)
                .into_any_element(),
            // A div cannot be rotated: the agent icon is the same diamond.
            ProcessState::Failed => Icon::new(IconName::Agent)
                .active(true)
                .size(px(12.))
                .color(theme.state.danger.mark)
                .into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .size(px(8.))
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .child(self.label)
    }
}

/// What a progress bar reports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ProgressState {
    #[default]
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Amount {
    Ratio(f32),
    Count { done: usize, total: usize },
    Unknown,
}

/// Above this many items, counted progress falls back to a continuous bar.
const MAX_CELLS: usize = 30;

/// The cells of a progress without an amount, and how many of them are lit.
const UNKNOWN_CELLS: usize = 12;
const LIT_CELLS: usize = 3;

/// An amount: a bar, or one cell per item under thirty items.
#[derive(IntoElement)]
pub struct Progress {
    label: SharedString,
    amount: Amount,
    state: ProgressState,
}

impl Progress {
    /// `ratio` goes from 0 to 1.
    pub fn ratio(label: impl Into<SharedString>, ratio: f32) -> Self {
        Self {
            label: label.into(),
            amount: Amount::Ratio(ratio.clamp(0., 1.)),
            state: ProgressState::default(),
        }
    }

    pub fn count(label: impl Into<SharedString>, done: usize, total: usize) -> Self {
        Self {
            label: label.into(),
            amount: Amount::Count {
                done: done.min(total),
                total,
            },
            state: ProgressState::default(),
        }
    }

    /// Work whose length is unknown: a few lit cells advance step by step.
    pub fn indeterminate(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            amount: Amount::Unknown,
            state: ProgressState::default(),
        }
    }

    #[must_use]
    pub fn state(mut self, state: ProgressState) -> Self {
        self.state = state;
        self
    }
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let fill = match self.state {
            ProgressState::Running => theme.light.marker,
            ProgressState::Done => theme.ink.mid,
            ProgressState::Failed => theme.state.danger.mark,
        };
        let track = theme.surface.raised_pressed;
        let bar = |ratio: f32| {
            div()
                .h(px(6.))
                .w_full()
                .rounded(px(1.))
                .bg(track)
                .child(div().h_full().w(relative(ratio)).rounded(px(1.)).bg(fill))
        };
        let cells = move |total: usize, is_filled: &dyn Fn(usize) -> bool| {
            div()
                .flex()
                .gap(space::HALF)
                .h(px(6.))
                .children((0..total).map(|index| {
                    div()
                        .flex_1()
                        .rounded(px(1.))
                        .bg(if is_filled(index) { fill } else { track })
                }))
        };
        let (value, bar) = match self.amount {
            Amount::Ratio(ratio) => {
                let value = format!("{:.0}", ratio * 100.);
                let percent = fill_in(&Labels::get(cx).percent, &[("value", &value)]);
                (Some(percent), bar(ratio).into_any_element())
            }
            Amount::Count { done, total } => (
                Some(format!("{done}/{total}").into()),
                if (1..MAX_CELLS).contains(&total) {
                    cells(total, &|index| index < done).into_any_element()
                } else {
                    bar(done as f32 / total.max(1) as f32).into_any_element()
                },
            ),
            Amount::Unknown if self.state != ProgressState::Running => {
                (None, bar(1.).into_any_element())
            }
            Amount::Unknown => (
                None,
                div()
                    .with_animation(
                        "progress",
                        Animation::new(motion::BEAT)
                            .repeat_synced()
                            .with_steps(UNKNOWN_CELLS),
                        move |element, phase| {
                            let first = (phase * UNKNOWN_CELLS as f32).round() as usize;
                            element.child(cells(UNKNOWN_CELLS, &|index| {
                                (index + UNKNOWN_CELLS - first % UNKNOWN_CELLS) % UNKNOWN_CELLS
                                    < LIT_CELLS
                            }))
                        },
                    )
                    .into_any_element(),
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .text_note()
            .text_color(theme.ink.mid)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(self.label)
                    .children(value.map(|value: SharedString| div().text_data().child(value))),
            )
            .child(bar)
    }
}

/// Small squares, one per step to complete: tasks, checks, files.
#[derive(IntoElement)]
pub struct StepCount {
    done: usize,
    total: usize,
}

impl StepCount {
    #[must_use]
    pub fn new(done: usize, total: usize) -> Self {
        Self { done, total }
    }
}

impl RenderOnce for StepCount {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (done, filled, empty) = (self.done, theme.ink.mid, theme.ink.low);
        div()
            .flex()
            .items_center()
            .gap(space::HALF)
            .children((0..self.total).map(move |index| {
                let cell = div().size(px(6.)).rounded(px(1.));
                if index < done {
                    cell.bg(filled)
                } else {
                    cell.shadow(vec![inner_line(empty, px(1.))])
                }
            }))
    }
}
