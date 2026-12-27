//! The toast, and the stack that shows them in the corner of a window.

use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, Context, Entity, Global, IntoElement, Render, Role, SharedString, Task, WeakEntity,
    Window, WindowId, deferred, div, prelude::*, px,
};

use crate::{
    components::{
        button::{ButtonSize, ButtonVariant, IconButton},
        status::Tone,
    },
    icon::{Icon, IconName},
    labels::Labels,
    metrics::{motion, radius, space},
    surface::{FocusRing, SurfaceStyles},
    theme::ActiveTheme,
    typography::TextStyles,
};

const MAX_TOASTS: usize = 3;
/// Above menus and dialogs, which use lower priorities.
const TOAST_PRIORITY: usize = 4;

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Confirms what just happened. Leaves after six seconds, unless it is an error.
pub struct Toast {
    tone: Tone,
    title: SharedString,
    message: Option<SharedString>,
    action: Option<(SharedString, ActionHandler)>,
}

impl Toast {
    pub fn new(tone: Tone, title: impl Into<SharedString>) -> Self {
        Self {
            tone,
            title: title.into(),
            message: None,
            action: None,
        }
    }

    #[must_use]
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// The only action, often Undo.
    #[must_use]
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Show the toast in this window. Does nothing if the window has no
    /// [`Shell`](crate::components::window::Shell).
    pub fn show(self, window: &Window, cx: &mut App) {
        let id = window.window_handle().window_id();
        let stack = cx
            .try_global::<ToastStacks>()
            .and_then(|stacks| stacks.0.get(&id))
            .and_then(WeakEntity::upgrade);
        if let Some(stack) = stack {
            stack.update(cx, |stack, cx| stack.push(self, cx));
        }
    }
}

#[derive(Default)]
struct ToastStacks(HashMap<WindowId, WeakEntity<ToastStack>>);

impl Global for ToastStacks {}

struct ShownToast {
    id: usize,
    toast: Toast,
    _expiry: Option<Task<()>>,
}

/// The toasts of a window. Drawn by the shell.
#[derive(Default)]
pub(crate) struct ToastStack {
    toasts: Vec<ShownToast>,
    next_id: usize,
}

impl ToastStack {
    pub fn for_window(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let id = window.window_handle().window_id();
        window
            .use_keyed_state("toasts", cx, |_, cx| {
                let stack = cx.new(|_| Self::default());
                let stacks = &mut cx.default_global::<ToastStacks>().0;
                stacks.retain(|_, stack| stack.is_upgradable());
                stacks.insert(id, stack.downgrade());
                stack
            })
            .read(cx)
            .clone()
    }

    fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        let expiry = (toast.tone != Tone::Danger).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(motion::TOAST).await;
                // The window may be closed by then.
                let _ = this.update(cx, |this, cx| this.dismiss(id, cx));
            })
        });
        if self.toasts.len() == MAX_TOASTS {
            self.toasts.remove(0);
        }
        self.toasts.push(ShownToast {
            id,
            toast,
            _expiry: expiry,
        });
        cx.notify();
    }

    fn dismiss(&mut self, id: usize, cx: &mut Context<Self>) {
        self.toasts.retain(|shown| shown.id != id);
        cx.notify();
    }
}

impl Render for ToastStack {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let dismiss_label = Labels::get(cx).dismiss.clone();
        let toasts: Vec<_> = self
            .toasts
            .iter()
            .map(|shown| {
                let id = shown.id;
                let toast = &shown.toast;
                let action = toast.action.clone().map(|(label, handler)| {
                    div()
                        .id("action")
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .tab_index(0)
                        .flex()
                        .items_center()
                        .h(px(24.))
                        .px(space::S2)
                        .mt(px(6.))
                        .ml(px(-8.))
                        .rounded(radius::CONTROL)
                        .text_label()
                        .underline()
                        .cursor_pointer()
                        .focus_ring_inside(theme.glass.focus_ring)
                        .hover(|style| style.bg(theme.glass.hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.dismiss(id, cx);
                            let handler = handler.clone();
                            window.defer(cx, move |window, cx| handler(window, cx));
                        }))
                        .child(label)
                });
                div()
                    .id(id)
                    .role(if toast.tone == Tone::Danger {
                        Role::Alert
                    } else {
                        Role::Status
                    })
                    .aria_label(toast.title.clone())
                    .occlude()
                    .flex()
                    .items_start()
                    .gap(space::S3)
                    .w(px(320.))
                    .p(space::S3)
                    .floating(&theme)
                    .child(div().mt(space::HALF).child(Icon::new(toast.tone.icon())))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .items_start()
                            .min_w_0()
                            .child(div().text_label().child(toast.title.clone()))
                            .children(toast.message.clone().map(|message| {
                                div()
                                    .text_note()
                                    .text_color(theme.glass.ink_mid)
                                    .child(message)
                            }))
                            .children(action),
                    )
                    .child(
                        div().flex_none().mt(px(-4.)).mr(px(-4.)).child(
                            IconButton::new("dismiss", IconName::Close, dismiss_label.clone())
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Small)
                                .on_glass()
                                .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
                        ),
                    )
            })
            .collect();
        deferred(
            div()
                .absolute()
                .right(space::S6)
                .bottom(space::S6)
                .flex()
                .flex_col()
                .gap(space::S2)
                .children(toasts),
        )
        .priority(TOAST_PRIORITY)
    }
}
