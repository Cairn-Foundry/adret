//! The card and the board column.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, CursorStyle, Div, ElementId, Global, IntoElement, Render,
    RenderOnce, Role, SharedString, Stateful, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ClickHandler, ValueHandler,
        button::{Button, ButtonSize, ButtonVariant, IconButton},
        label::Avatar,
        skeleton::skeleton_lines,
        status::{StageMark, StepCount, beat},
        text_input::error_message,
    },
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, space},
    surface::{FocusRing, inner_line},
    theme::ActiveTheme,
    typography::TextStyles,
};

/// Where the keyboard sends a picked card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveDirection {
    Up,
    Down,
    Left,
    Right,
}

impl MoveDirection {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// The card taken with Space. Global, because the card changes parent when it moves.
struct PickedCard {
    id: ElementId,
    needs_focus: bool,
}

impl Global for PickedCard {}

type DragSetup = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// An object that can be opened or moved. No border and no shadow at rest.
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    title: SharedString,
    reference: Option<SharedString>,
    flag: Option<(IconName, SharedString)>,
    label: Option<SharedString>,
    steps: Option<(usize, usize)>,
    person: Option<SharedString>,
    notice: Option<(IconName, SharedString)>,
    activity: Option<(IconName, SharedString, SharedString)>,
    error: Option<(SharedString, ClickHandler)>,
    is_selected: bool,
    is_disabled: bool,
    is_loading: bool,
    drag: Option<DragSetup>,
    on_click: Option<ClickHandler>,
    on_move: Option<ValueHandler<MoveDirection>>,
}

impl Card {
    /// `id` must stay the same when the card moves to another column.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            reference: None,
            flag: None,
            label: None,
            steps: None,
            person: None,
            notice: None,
            activity: None,
            error: None,
            is_selected: false,
            is_disabled: false,
            is_loading: false,
            drag: None,
            on_click: None,
            on_move: None,
        }
    }

    #[must_use]
    pub fn reference(mut self, reference: impl Into<SharedString>) -> Self {
        self.reference = Some(reference.into());
        self
    }

    /// What stands out about it: a bug, a high priority.
    #[must_use]
    pub fn flag(mut self, icon: IconName, word: impl Into<SharedString>) -> Self {
        self.flag = Some((icon, word.into()));
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What is done out of what there is to do.
    #[must_use]
    pub fn steps(mut self, done: usize, total: usize) -> Self {
        self.steps = Some((done, total));
        self
    }

    /// The person in charge, shown by their initial.
    #[must_use]
    pub fn person(mut self, name: impl Into<SharedString>) -> Self {
        self.person = Some(name.into());
        self
    }

    /// What holds it back. Takes the place of the person.
    #[must_use]
    pub fn notice(mut self, icon: IconName, text: impl Into<SharedString>) -> Self {
        self.notice = Some((icon, text.into()));
        self
    }

    /// Something is working on it right now. The only colour on the sheet.
    #[must_use]
    pub fn activity(
        mut self,
        icon: IconName,
        what: impl Into<SharedString>,
        elapsed: impl Into<SharedString>,
    ) -> Self {
        self.activity = Some((icon, what.into(), elapsed.into()));
        self
    }

    #[must_use]
    pub fn error(
        mut self,
        message: impl Into<SharedString>,
        on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.error = Some((message.into(), Box::new(on_retry)));
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.is_selected = selected;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.is_loading = loading;
        self
    }

    /// Let the mouse drag the card. A [`BoardColumn`] that accepts `T` receives `payload`.
    #[must_use]
    pub fn draggable<T: 'static>(mut self, payload: T) -> Self {
        let preview = CardPreview {
            title: self.title.clone(),
            reference: self.reference.clone(),
        };
        self.drag = Some(Box::new(move |card| {
            card.on_drag(payload, move |_, _, _, cx| cx.new(|_| preview.clone()))
        }));
        self
    }

    /// Called on a click and on Enter.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Let Space pick the card, and the arrows move it until Space, Enter or Escape drops it.
    #[must_use]
    pub fn on_move(
        mut self,
        handler: impl Fn(MoveDirection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(handler));
        self
    }

    fn footer(&mut self, ink: gpui::Hsla) -> Option<Div> {
        let has_footer = self.label.is_some()
            || self.steps.is_some()
            || self.person.is_some()
            || self.notice.is_some();
        has_footer.then(|| {
            let end = match (self.notice.take(), self.person.take()) {
                (Some((icon, text)), _) => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(Icon::new(icon))
                        .child(text)
                        .into_any_element(),
                ),
                (None, Some(name)) => Some(Avatar::new(name).into_any_element()),
                (None, None) => None,
            };
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(space::S2)
                .gap_y(space::S1)
                .text_note()
                .text_color(ink)
                .children(self.label.take())
                .children(self.steps.map(|(done, total)| StepCount::new(done, total)))
                .children(end.map(|end| div().ml_auto().child(end)))
        })
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_picked = follow_picked_card(&self.id, &handle, window, cx);
        let theme = cx.theme();
        let (surface, ink) = (theme.surface, theme.ink);
        let (high, mid, low) = if self.is_disabled {
            (ink.disabled, ink.disabled, ink.disabled)
        } else {
            (ink.high, ink.mid, ink.low)
        };
        let is_interactive = !self.is_disabled && !self.is_loading;
        let line = self
            .error
            .is_some()
            .then(|| inner_line(theme.state.danger.mark, px(2.)));

        let card = div()
            .id(self.id.clone())
            .role(Role::Button)
            .aria_label(self.title.clone())
            .aria_selected(self.is_selected)
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .py(px(10.))
            .px(space::S3)
            .rounded(radius::CONTROL)
            .bg(if self.is_selected || is_picked {
                surface.raised_pressed
            } else {
                surface.raised
            })
            .text_body()
            .text_color(high)
            .when_some(line.clone(), |card, line| card.shadow(vec![line]))
            .when(is_picked, |card| card.shadow(vec![theme.shadow_drag()]))
            .when(self.is_disabled, |card| {
                card.cursor(CursorStyle::OperationNotAllowed)
            });
        if self.is_loading {
            return card.child(skeleton_lines(&[0.3, 0.9, 0.5], theme));
        }

        let reference = self.reference.take();
        let flag = self.flag.take();
        let footer = self.footer(mid);
        card.when(is_interactive, |card| {
            card.track_focus(&handle)
                .focus_ring(theme, line)
                .hover(|style| style.bg(surface.raised_hover))
        })
        .when_some(
            self.on_move.clone().filter(|_| is_interactive),
            |card, on_move| {
                let id = self.id.clone();
                let handle = handle.clone();
                // On the way down: once the event bubbles, GPUI has already noted that releasing
                // Space will click the card.
                card.capture_key_down(move |event, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if event.keystroke.modifiers.modified() || !handle.is_focused(window) {
                        return;
                    }
                    match (key, MoveDirection::from_key(key)) {
                        ("space", _) if !is_picked => {
                            cx.set_global(PickedCard {
                                id: id.clone(),
                                needs_focus: false,
                            });
                        }
                        ("space" | "enter" | "escape", _) if is_picked => {
                            cx.remove_global::<PickedCard>();
                        }
                        (_, Some(direction)) if is_picked => {
                            cx.set_global(PickedCard {
                                id: id.clone(),
                                needs_focus: true,
                            });
                            on_move(direction, window, cx);
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                    window.refresh();
                })
            },
        )
        .when_some(
            self.on_click.filter(|_| is_interactive),
            |card, on_click| card.cursor_pointer().on_click(on_click),
        )
        .map(|card| match self.drag.filter(|_| is_interactive) {
            Some(drag) => drag(card),
            None => card,
        })
        .when(reference.is_some() || flag.is_some(), |card| {
            card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S2)
                    .child(
                        div()
                            .flex_none()
                            .text_data()
                            .text_color(low)
                            .children(reference),
                    )
                    .children(flag.map(|(icon, word)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S1)
                            .text_note()
                            .text_color(mid)
                            .child(Icon::new(icon))
                            .child(word)
                    })),
            )
        })
        .child(
            div()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(self.title),
        )
        .children(footer)
        .children(self.activity.map(|(icon, what, elapsed)| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .mt(space::S1)
                .mx(-space::S3)
                .mb(px(-10.))
                .py(px(7.))
                .px(space::S3)
                .border_t_1()
                .border_color(theme.line.hair)
                .text_note()
                .child(beat(
                    // An animated element takes its colour when it is painted.
                    div().child(Icon::new(icon).active(true).color(theme.light.marker)),
                    "activity",
                ))
                .child(div().min_w_0().truncate().child(what))
                .child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .text_data()
                        .text_color(mid)
                        .child(elapsed),
                )
        }))
        .children(self.error.map(|(message, on_retry)| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(error_message(message).text_color(theme.state.danger.ink))
                .child(
                    Button::new("retry", Labels::get(cx).retry.clone())
                        .icon(IconName::Refresh)
                        .size(ButtonSize::Small)
                        .on_click(on_retry),
                )
        }))
    }
}

/// Whether this card is picked. Gives it the focus back after a move, and drops it when the
/// focus went elsewhere.
fn follow_picked_card(
    id: &ElementId,
    handle: &gpui::FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(picked) = cx
        .try_global::<PickedCard>()
        .filter(|picked| picked.id == *id)
    else {
        return false;
    };
    let needs_focus = picked.needs_focus;
    if handle.is_focused(window) {
        return true;
    }
    if needs_focus {
        cx.set_global(PickedCard {
            id: id.clone(),
            needs_focus: false,
        });
        window.focus(handle, cx);
        return true;
    }
    cx.remove_global::<PickedCard>();
    false
}

/// What follows the pointer while a card is dragged.
#[derive(Clone)]
struct CardPreview {
    title: SharedString,
    reference: Option<SharedString>,
}

impl Render for CardPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w(px(240.))
            .p(space::S3)
            .rounded(radius::CONTROL)
            .bg(theme.surface.raised)
            .text_label()
            .text_color(theme.ink.high)
            .shadow(vec![theme.shadow_drag()])
            .children(
                self.reference
                    .clone()
                    .map(|reference| div().text_data().text_color(theme.ink.low).child(reference)),
            )
            .child(self.title.clone())
    }
}

type DropSetup = Box<dyn FnOnce(Stateful<Div>, gpui::StyleRefinement) -> Stateful<Div>>;

/// A band of cards separated by a line, not a box.
#[derive(IntoElement)]
pub struct BoardColumn {
    id: ElementId,
    title: SharedString,
    stage: Option<StageMark>,
    count: usize,
    cards: Vec<AnyElement>,
    on_add: Option<ClickHandler>,
    drop: Option<DropSetup>,
}

impl BoardColumn {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            stage: None,
            count,
            cards: Vec::new(),
            on_add: None,
            drop: None,
        }
    }

    /// The stage its cards reached.
    #[must_use]
    pub fn stage(mut self, mark: StageMark) -> Self {
        self.stage = Some(mark);
        self
    }

    /// Show an add button in the header.
    #[must_use]
    pub fn on_add(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add = Some(Box::new(handler));
        self
    }

    /// Accept the cards that carry a `T`. The column takes a dashed outline under them.
    #[must_use]
    pub fn on_drop<T: 'static>(
        mut self,
        handler: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drop = Some(Box::new(move |column, target| {
            column
                .drag_over::<T>(move |_, _, _, _| target.clone())
                .on_drop(handler)
        }));
        self
    }
}

impl ParentElement for BoardColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.cards.extend(elements);
    }
}

impl RenderOnce for BoardColumn {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let add_label = fill_in(&Labels::get(cx).add_to, &[("name", &self.title)]);
        let target = gpui::StyleRefinement::default()
            .bg(theme.surface.well)
            .border_dashed()
            .border_color(theme.line.control);
        let column = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.title.clone())
            .relative()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .h_full()
            // Reserves the room of the dashed outline, so that nothing moves under a drag.
            .border_1()
            .border_color(gpui::transparent_black());
        let column = match self.drop {
            Some(drop) => drop(column, target),
            None => column,
        };
        column
            .child(
                div()
                    .absolute()
                    .top(px(-1.))
                    .bottom(px(-1.))
                    .right(px(-1.))
                    .w(px(1.))
                    .bg(theme.line.hair),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::S2)
                    .h(px(40.))
                    .pl(space::S3)
                    .pr(px(6.))
                    .text_label()
                    .children(self.stage)
                    .child(div().min_w_0().truncate().child(self.title))
                    .child(
                        div()
                            .text_data()
                            .text_color(theme.ink.low)
                            .child(self.count.to_string()),
                    )
                    .children(self.on_add.map(|on_add| {
                        div().ml_auto().child(
                            IconButton::new("add", IconName::Plus, add_label)
                                .variant(ButtonVariant::Ghost)
                                .on_click(on_add),
                        )
                    })),
            )
            .child(
                div()
                    .id("cards")
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(6.))
                    .pt(space::S1)
                    .px(space::S2)
                    .pb(space::S4)
                    .children(self.cards),
            )
    }
}
