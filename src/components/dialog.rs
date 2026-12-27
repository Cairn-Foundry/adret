//! The dialog and the side panel.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, Pixels, RenderOnce, Role, SharedString,
    Subscription, Window, anchored, deferred, div, point, prelude::*, px,
};

use crate::{
    components::{
        button::{Button, ButtonSize},
        menu::trap_focus,
        window::close_button,
    },
    labels::Labels,
    metrics::{radius, size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

const DIALOG_PRIORITY: usize = 2;

pub(crate) type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The focus of a surface that takes it while it is shown, and gives it back afterwards.
pub(crate) struct FocusScope {
    pub handle: FocusHandle,
    previous: Option<FocusHandle>,
    release: Option<Subscription>,
}

impl FocusScope {
    /// The scope lives as long as the element that calls this is rendered.
    fn enter(
        id: &ElementId,
        initial: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> FocusHandle {
        let scope = window.use_keyed_state(id.clone(), cx, |window, cx| Self {
            handle: cx.focus_handle(),
            previous: window.focused(cx),
            release: None,
        });
        let handle = scope.read(cx).handle.clone();
        if scope.read(cx).release.is_none() {
            let release = window.observe_release(&scope, cx, |scope, window, cx| {
                // Only give the focus back if nothing else took it.
                if let Some(previous) = scope.previous.take()
                    && window
                        .focused(cx)
                        .is_none_or(|focused| scope.handle.contains(&focused, window))
                {
                    window.focus(&previous, cx);
                }
            });
            scope.update(cx, |scope, _| scope.release = Some(release));
            window.focus(&handle, cx);
            let container = handle.clone();
            // The controls enter the tab order only once this frame is drawn.
            window.on_next_frame(move |window, cx| {
                if !container.is_focused(window) {
                    return;
                }
                match initial {
                    Some(initial) => window.focus(&initial, cx),
                    None => window.focus_next(cx),
                }
            });
        }
        handle
    }
}

/// Interrupts for a decision. Opaque, because it has to be read.
///
/// Render it only while it is open, anywhere in the window. The focus goes to the first control
/// of the content, or to the first action: put the least risky one first.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    content: Vec<AnyElement>,
    actions: Vec<Button>,
    initial_focus: Option<FocusHandle>,
    width: Pixels,
    has_close_button: bool,
    on_cancel: CloseHandler,
}

impl Dialog {
    /// `on_cancel` is called on Escape and by the close button.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            content: Vec::new(),
            actions: Vec::new(),
            initial_focus: None,
            width: px(440.),
            has_close_button: true,
            on_cancel: Rc::new(on_cancel),
        }
    }

    /// Add an action to the footer. Its label says what will happen.
    #[must_use]
    pub fn action(mut self, action: Button) -> Self {
        self.actions.push(action);
        self
    }

    /// Choose the control that receives the focus when the dialog opens.
    #[must_use]
    pub fn initial_focus(mut self, handle: FocusHandle) -> Self {
        self.initial_focus = Some(handle);
        self
    }

    /// For a content that needs more room than a question. It never exceeds the window.
    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// For a destructive question, which is answered by one of its actions.
    #[must_use]
    pub fn without_close_button(mut self) -> Self {
        self.has_close_button = false;
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = FocusScope::enter(&self.id, self.initial_focus, window, cx);
        let theme = cx.theme();
        let viewport = window.viewport_size();
        let (escaped, closed) = (self.on_cancel.clone(), self.on_cancel);
        let surface = trap_focus(
            div()
                .id(self.id)
                .role(Role::Dialog)
                .aria_label(self.title.clone()),
            &handle,
        )
        .on_key_down(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                escaped(window, cx);
            }
        })
        .flex()
        .flex_col()
        .w(self.width)
        .max_w(viewport.width - space::S8)
        .max_h(viewport.height - space::S8)
        .bg(theme.surface.sheet)
        .text_body()
        .text_color(theme.ink.high)
        .rounded(radius::FLOAT)
        .shadow(vec![
            theme.shadow_float(),
            inner_line(theme.line.strong, px(1.)),
        ])
        .child(
            div()
                .flex()
                .flex_none()
                .items_start()
                .gap(space::S3)
                .pt(space::S4)
                .pl(space::S6)
                .pr(space::S3)
                .child(
                    div()
                        .flex_1()
                        .pt(space::HALF)
                        .text_title()
                        .child(self.title),
                )
                .when(self.has_close_button, |header| {
                    header.child(
                        // Last in the tab order: the focus starts on the content.
                        div().tab_group().tab_index(1).child(close_button(
                            Labels::get(cx).close.clone(),
                            ButtonSize::Default,
                            move |_, window, cx| closed(window, cx),
                        )),
                    )
                }),
        )
        .child(
            div()
                .id("content")
                .flex()
                .flex_1()
                .flex_col()
                .min_h_0()
                .overflow_y_scroll()
                .gap(space::S4)
                .pt(space::S2)
                .px(space::S6)
                .pb(space::S6)
                .text_color(theme.ink.mid)
                .children(self.content),
        )
        .when(!self.actions.is_empty(), |surface| {
            surface.child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(space::S2)
                    .py(space::S3)
                    .px(space::S6)
                    .border_t_1()
                    .border_color(theme.line.hair)
                    .children(self.actions),
            )
        });
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(viewport.width)
                    .h(viewport.height)
                    .bg(theme.scrim)
                    .child(surface),
            ),
        )
        .priority(DIALOG_PRIORITY)
    }
}

/// The detail of an item, next to a list that stays usable.
#[derive(IntoElement)]
pub struct SidePanel {
    id: ElementId,
    label: SharedString,
    header: AnyElement,
    title: Option<SharedString>,
    width: Pixels,
    content: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
}

impl SidePanel {
    /// `reference` is the identifier of the item, shown in the header.
    pub fn new(id: impl Into<ElementId>, reference: impl Into<SharedString>) -> Self {
        let reference = reference.into();
        Self {
            id: id.into(),
            label: reference.clone(),
            header: div().text_data().child(reference).into_any_element(),
            title: None,
            width: px(300.),
            content: Vec::new(),
            on_close: None,
        }
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// Called by the close button, and on Escape while the focus is in the panel.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for SidePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for SidePanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let escaped = self.on_close.clone();
        div()
            .id(self.id)
            .role(Role::Complementary)
            .aria_label(self.label)
            .when_some(escaped, |panel, on_close| {
                panel.on_key_down(move |event, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        on_close(window, cx);
                    }
                })
            })
            .flex()
            .flex_none()
            .flex_col()
            .w(self.width)
            .h_full()
            .bg(theme.surface.sheet)
            .border_l_1()
            .border_color(theme.line.strong)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(size::TITLEBAR)
                    .pl(space::S4)
                    .pr(space::S2)
                    .border_b_1()
                    .border_color(theme.line.hair)
                    .child(self.header)
                    .children(self.on_close.map(|on_close| {
                        let label = Labels::get(cx).close_panel.clone();
                        close_button(label, ButtonSize::Small, move |_, window, cx| {
                            on_close(window, cx);
                        })
                    })),
            )
            .child(
                div()
                    .id("content")
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(space::S3)
                    .p(space::S4)
                    .children(self.title.map(|title| div().text_title().child(title)))
                    .children(self.content),
            )
    }
}

/// Named values, in two aligned columns.
#[derive(IntoElement, Default)]
pub struct Properties {
    rows: Vec<(SharedString, AnyElement)>,
}

impl Properties {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn row(mut self, name: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.rows.push((name.into(), value.into_any_element()));
        self
    }
}

impl RenderOnce for Properties {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().ink;
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .text_label()
            .children(self.rows.into_iter().map(|(name, value)| {
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(div().flex_none().w(px(84.)).text_color(ink.low).child(name))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .items_center()
                            .min_w_0()
                            .gap(px(6.))
                            .child(value),
                    )
            }))
    }
}
