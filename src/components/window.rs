//! The title bar and the status bar, and the shell that lays out a window.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, CursorStyle, Decorations, Div, ElementId, Entity,
    FocusHandle, IntoElement, MouseButton, Pixels, RenderOnce, ResizeEdge, Role, SharedString,
    Subscription, TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowDecorations,
    WindowOptions, div, point, prelude::*, px, size as gpui_size,
};

use crate::{
    FOCUS_CONTEXT, FocusNext, FocusPrevious,
    components::{
        ClickHandler,
        button::{ButtonSize, ButtonVariant, IconButton},
        dialog::CloseHandler,
        key_caps::KeyCaps,
        navigation::{Sidebar, Tabs},
        toast::ToastStack,
    },
    icon::{Icon, IconName},
    labels::Labels,
    metrics::{radius, size, space},
    surface::{FocusRing, LightFill, SurfaceStyles, inner_line},
    theme::{ActiveTheme, Glass},
    typography::TextStyles,
};

const IS_MACOS: bool = cfg!(target_os = "macos");
const RESIZE_EDGE: Pixels = px(5.);

/// Options for a window drawn by a [`Shell`]: no system title bar, and room for its buttons.
#[must_use]
pub fn window_options(title: impl Into<SharedString>, cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, gpui_size(px(1240.), px(800.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(gpui_size(px(720.), px(480.))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(15.))),
        }),
        app_owns_titlebar_drag: true,
        window_decorations: Some(WindowDecorations::Client),
        ..WindowOptions::default()
    }
}

/// 44px on every platform. Dragging it moves the window, a double click zooms it.
#[derive(IntoElement)]
pub struct TitleBar {
    brand: Option<(AnyElement, SharedString)>,
    start: Vec<AnyElement>,
    center: Option<AnyElement>,
    end: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
}

impl TitleBar {
    #[must_use]
    pub fn new() -> Self {
        Self {
            brand: None,
            start: Vec::new(),
            center: None,
            end: Vec::new(),
            on_close: None,
        }
    }

    /// Replaces what the close button does, for a window that is hidden rather than destroyed.
    ///
    /// Only the button drawn by the title bar calls it, on Windows and Linux. The system asks
    /// through [`Window::on_window_should_close`]: give both the same behaviour.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// The mark and the name of the application, above the sidebar.
    #[must_use]
    pub fn brand(mut self, mark: impl IntoElement, name: impl Into<SharedString>) -> Self {
        self.brand = Some((mark.into_any_element(), name.into()));
        self
    }

    /// Add a control after the brand, such as back and forward.
    #[must_use]
    pub fn start(mut self, control: impl IntoElement) -> Self {
        self.start.push(control.into_any_element());
        self
    }

    /// The control in the middle, usually a [`SearchTrigger`].
    #[must_use]
    pub fn center(mut self, control: impl IntoElement) -> Self {
        self.center = Some(control.into_any_element());
        self
    }

    /// Add a control at the end.
    #[must_use]
    pub fn end(mut self, control: impl IntoElement) -> Self {
        self.end.push(control.into_any_element());
        self
    }
}

impl Default for TitleBar {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether this window needs its own minimize, zoom and close buttons.
fn draws_window_buttons(window: &Window) -> bool {
    match std::env::consts::OS {
        "macos" => false,
        "linux" | "freebsd" => matches!(window.window_decorations(), Decorations::Client { .. }),
        _ => true,
    }
}

fn window_button(
    id: &'static str,
    icon: IconName,
    label: SharedString,
    area: WindowControlArea,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div().occlude().window_control_area(area).child(
        IconButton::new(id, icon, label)
            .size(ButtonSize::Small)
            .on_glass()
            .on_click(move |_, window, cx| action(window, cx)),
    )
}

fn window_buttons(
    on_close: Option<CloseHandler>,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let supported = window.window_controls();
    let labels = Labels::get(cx);
    div()
        .flex()
        .flex_none()
        .justify_end()
        .gap(space::HALF)
        .w(size::TITLEBAR_INSET)
        .when(supported.minimize, |buttons| {
            buttons.child(window_button(
                "minimize",
                IconName::Minus,
                labels.minimize.clone(),
                WindowControlArea::Min,
                |window, _| window.minimize_window(),
            ))
        })
        .when(supported.maximize, |buttons| {
            buttons.child(window_button(
                "zoom",
                IconName::Stop,
                labels.maximize.clone(),
                WindowControlArea::Max,
                |window, _| window.zoom_window(),
            ))
        })
        .child(window_button(
            "close",
            IconName::Close,
            labels.close.clone(),
            WindowControlArea::Close,
            move |window, cx| match &on_close {
                Some(on_close) => on_close(window, cx),
                None => window.remove_window(),
            },
        ))
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_pressed = window.use_keyed_state("title-bar-pressed", cx, |_, _| false);
        let (pressed, released, moved) = (is_pressed.clone(), is_pressed.clone(), is_pressed);
        let theme = cx.theme();
        let has_system_inset = IS_MACOS && !window.is_fullscreen();
        let inset = if has_system_inset {
            size::TITLEBAR_INSET
        } else {
            space::S3
        };
        // Controls block the mouse, so that pressing them never starts a window move.
        let control = |control: AnyElement| div().flex_none().occlude().child(control);
        div()
            .id("title-bar")
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                pressed.update(cx, |is_pressed, _| *is_pressed = true);
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                released.update(cx, |is_pressed, _| *is_pressed = false);
            })
            .on_mouse_move(move |event, window, cx| {
                let was_pressed = moved.update(cx, |is_pressed, _| std::mem::take(is_pressed));
                if was_pressed && event.pressed_button == Some(MouseButton::Left) {
                    window.start_window_move();
                }
            })
            .on_click(|event, window, _| {
                if event.click_count() == 2 {
                    if IS_MACOS {
                        window.titlebar_double_click();
                    } else {
                        window.zoom_window();
                    }
                }
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(space::S2)
            .w_full()
            .h(size::TITLEBAR)
            .pl(inset)
            .pr(space::S3)
            .smoke(theme)
            .when(theme.glass_mode == Glass::Opaque, |bar| {
                bar.bg(theme.light.solid_lit)
            })
            .border_b_1()
            .border_color(theme.glass.edge)
            .children(self.brand.map(|(mark, name)| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::S2)
                    .w(size::SIDEBAR - inset - px(1.))
                    .text_label()
                    .text_color(theme.glass.ink_high)
                    .child(mark)
                    .child(div().truncate().child(name))
            }))
            .children(self.start.into_iter().map(control))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .children(self.center.map(|center| {
                        div()
                            .occlude()
                            .w_full()
                            .max_w(px(380.))
                            .min_w_0()
                            .child(center)
                    })),
            )
            .children(self.end.into_iter().map(control))
            .when(draws_window_buttons(window), |bar| {
                bar.child(window_buttons(self.on_close, window, cx))
            })
    }
}

/// Looks like a search field, and opens the command palette.
#[derive(IntoElement)]
pub struct SearchTrigger {
    id: ElementId,
    label: SharedString,
    keys: Option<KeyCaps>,
    on_click: Option<ClickHandler>,
}

impl SearchTrigger {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            keys: None,
            on_click: None,
        }
    }

    #[must_use]
    pub fn keys(mut self, keys: KeyCaps) -> Self {
        self.keys = Some(keys);
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for SearchTrigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let glass = cx.theme().glass;
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .tab_index(0)
            .flex()
            .items_center()
            .gap(space::S2)
            .w_full()
            .h(size::CONTROL)
            .pl(space::S2)
            .pr(px(5.))
            .rounded(radius::CONTROL)
            .shadow(vec![inner_line(glass.line_control, px(1.))])
            .focus_ring_inside(glass.focus_ring)
            .cursor_pointer()
            .hover(|style| style.bg(glass.hover).text_color(glass.ink_high))
            .text_label()
            .text_color(glass.ink_mid)
            .when_some(self.on_click, |trigger, on_click| {
                trigger.on_click(on_click)
            })
            .child(Icon::new(IconName::Search))
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .children(self.keys)
    }
}

/// Progress in a view header: full cells are done, half cells are in review.
#[derive(IntoElement)]
pub struct Tally {
    label: SharedString,
    done: usize,
    in_review: usize,
    total: usize,
}

impl Tally {
    pub fn new(
        label: impl Into<SharedString>,
        done: usize,
        in_review: usize,
        total: usize,
    ) -> Self {
        Self {
            label: label.into(),
            done,
            in_review,
            total,
        }
    }
}

impl RenderOnce for Tally {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().slope.ink_high;
        let (done, reviewed) = (self.done, self.done + self.in_review);
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(space::S2)
            .child(div().text_label().text_color(ink).child(self.label))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(3.))
                    .children((0..self.total).map(move |index| {
                        let cell = div()
                            .flex()
                            .flex_col()
                            .justify_end()
                            .size(px(9.))
                            .rounded(px(1.));
                        if index < done {
                            cell.bg(ink)
                        } else {
                            cell.shadow(vec![inner_line(ink, px(1.))])
                                .when(index < reviewed, |cell| {
                                    cell.child(div().h(px(4.5)).w_full().bg(ink))
                                })
                        }
                    })),
            )
    }
}

/// The only place where the light shows bare: the title, the progress and the tabs of a view.
///
/// Takes at most a fifth of the window. An editor has none.
#[derive(IntoElement)]
pub struct ViewHeader {
    title: SharedString,
    subtitle: Option<SharedString>,
    aside: Option<AnyElement>,
    tabs: Option<Tabs>,
}

impl ViewHeader {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            aside: None,
            tabs: None,
        }
    }

    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// What faces the title, usually a [`Tally`].
    #[must_use]
    pub fn aside(mut self, aside: impl IntoElement) -> Self {
        self.aside = Some(aside.into_any_element());
        self
    }

    #[must_use]
    pub fn tabs(mut self, tabs: Tabs) -> Self {
        self.tabs = Some(tabs);
        self
    }
}

impl RenderOnce for ViewHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let slope = cx.theme().slope;
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(space::S4)
            .pt(space::S6)
            .px(space::S6)
            .when(self.tabs.is_none(), |header| header.pb(space::S6))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(space::S6)
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                div()
                                    .text_display()
                                    .text_color(slope.ink_high)
                                    .truncate()
                                    .child(self.title),
                            )
                            .children(self.subtitle.map(|subtitle| {
                                div()
                                    .mt(space::S1)
                                    .text_body()
                                    .text_color(slope.ink_mid)
                                    .child(subtitle)
                            })),
                    )
                    .children(self.aside),
            )
            .children(self.tabs.map(|tabs| div().ml(-space::S2).child(tabs)))
    }
}

/// An element of the status bar.
#[derive(IntoElement)]
pub struct StatusItem {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    on_click: Option<ClickHandler>,
}

impl StatusItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            on_click: None,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for StatusItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let glass = cx.theme().glass;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h_full()
            .px(px(6.))
            .when_some(self.on_click, |item, on_click| {
                item.role(Role::Button)
                    .aria_label(self.label.clone())
                    .tab_index(0)
                    .cursor_pointer()
                    .focus_ring_inside(glass.focus_ring)
                    .hover(|style| style.bg(glass.hover).text_color(glass.ink_high))
                    .on_click(on_click)
            })
            .children(self.icon.map(|icon| Icon::new(icon).size(px(14.))))
            .child(self.label)
    }
}

/// The permanent context of an editor. No colour: a problem is an icon and a word.
#[derive(IntoElement, Default)]
pub struct StatusBar {
    start: Vec<StatusItem>,
    end: Vec<StatusItem>,
}

impl StatusBar {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn start(mut self, item: StatusItem) -> Self {
        self.start.push(item);
        self
    }

    #[must_use]
    pub fn end(mut self, item: StatusItem) -> Self {
        self.end.push(item);
        self
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .w_full()
            .h(size::STATUS_BAR)
            .px(px(6.))
            .smoke(theme)
            .border_t_1()
            .border_color(theme.glass.edge)
            .text_note()
            .child(div().flex().h_full().gap(space::S1).children(self.start))
            .child(div().flex().h_full().gap(space::S1).children(self.end))
    }
}

/// A whole window: the light, the chrome over it, and the opaque sheet for the content.
#[derive(IntoElement)]
pub struct Shell {
    title_bar: Option<TitleBar>,
    sidebar: Option<Sidebar>,
    header: Option<ViewHeader>,
    status_bar: Option<StatusBar>,
    content: AnyElement,
}

impl Shell {
    /// `content` fills the sheet. It scrolls only if it is itself scrollable.
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            title_bar: None,
            sidebar: None,
            header: None,
            status_bar: None,
            content: content.into_any_element(),
        }
    }

    #[must_use]
    pub fn title_bar(mut self, title_bar: TitleBar) -> Self {
        self.title_bar = Some(title_bar);
        self
    }

    #[must_use]
    pub fn sidebar(mut self, sidebar: Sidebar) -> Self {
        self.sidebar = Some(sidebar);
        self
    }

    #[must_use]
    pub fn header(mut self, header: ViewHeader) -> Self {
        self.header = Some(header);
        self
    }

    #[must_use]
    pub fn status_bar(mut self, status_bar: StatusBar) -> Self {
        self.status_bar = Some(status_bar);
        self
    }
}

/// Holds the focus when no control has it: without a focused element, GPUI sends the keys above
/// the shell, and neither Tab nor the shortcuts of the application would work.
struct ShellFocus {
    handle: FocusHandle,
    _focus_lost: Subscription,
}

impl ShellFocus {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            handle: cx.focus_handle(),
            _focus_lost: cx.on_focus_lost(window, |this, window, cx| {
                let (shell, lost) = (this.handle.clone(), window.focused(cx));
                // A dialog that closes gives the focus back first.
                window.defer(cx, move |window, cx| {
                    if window.focused(cx) == lost {
                        window.focus(&shell, cx);
                    }
                });
            }),
        }
    }
}

impl RenderOnce for Shell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let toasts: Entity<ToastStack> = ToastStack::for_window(window, cx);
        let focus = window.use_keyed_state("shell-focus", cx, ShellFocus::new);
        let focus = focus.read(cx).handle.clone();
        if window.focused(cx).is_none() {
            window.focus(&focus, cx);
        }
        let theme = cx.theme();
        let resize_edges = matches!(window.window_decorations(), Decorations::Client { .. })
            && !IS_MACOS
            && !window.is_maximized()
            && !window.is_fullscreen();
        div()
            .id("shell")
            .tab_group()
            .track_focus(&focus)
            .key_context(FOCUS_CONTEXT)
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .text_body()
            .text_color(theme.ink.high)
            .child(LightFill::new())
            .children(self.title_bar)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .children(self.sidebar)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .children(self.header)
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .flex_col()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .bg(theme.surface.sheet)
                                    .rounded_tl(radius::SHEET)
                                    .child(self.content),
                            ),
                    ),
            )
            .children(self.status_bar)
            .child(toasts)
            .when(resize_edges, |shell| shell.children(window_edges()))
    }
}

type EdgePlacement = fn(Div) -> Div;

/// Invisible handles around a window that the system does not decorate.
fn window_edges() -> impl Iterator<Item = Div> {
    use ResizeEdge as Edge;
    let edges: [(Edge, CursorStyle, EdgePlacement); 8] = [
        (Edge::Top, CursorStyle::ResizeUpDown, |edge| {
            edge.top_0().left_0().right_0().h(RESIZE_EDGE)
        }),
        (Edge::Bottom, CursorStyle::ResizeUpDown, |edge| {
            edge.bottom_0().left_0().right_0().h(RESIZE_EDGE)
        }),
        (Edge::Left, CursorStyle::ResizeLeftRight, |edge| {
            edge.left_0().top_0().bottom_0().w(RESIZE_EDGE)
        }),
        (Edge::Right, CursorStyle::ResizeLeftRight, |edge| {
            edge.right_0().top_0().bottom_0().w(RESIZE_EDGE)
        }),
        (Edge::TopLeft, CursorStyle::ResizeUpLeftDownRight, |edge| {
            edge.top_0().left_0().size(RESIZE_EDGE * 2.)
        }),
        (
            Edge::BottomRight,
            CursorStyle::ResizeUpLeftDownRight,
            |edge| edge.bottom_0().right_0().size(RESIZE_EDGE * 2.),
        ),
        (Edge::TopRight, CursorStyle::ResizeUpRightDownLeft, |edge| {
            edge.top_0().right_0().size(RESIZE_EDGE * 2.)
        }),
        (
            Edge::BottomLeft,
            CursorStyle::ResizeUpRightDownLeft,
            |edge| edge.bottom_0().left_0().size(RESIZE_EDGE * 2.),
        ),
    ];
    edges.into_iter().map(|(edge, cursor, place)| {
        place(div().absolute())
            .occlude()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            })
    })
}

/// A row of controls above the content of a view: filters, grouping, display options.
#[derive(IntoElement, Default)]
pub struct Toolbar {
    start: Vec<AnyElement>,
    end: Vec<AnyElement>,
}

impl Toolbar {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn start(mut self, control: impl IntoElement) -> Self {
        self.start.push(control.into_any_element());
        self
    }

    #[must_use]
    pub fn end(mut self, control: impl IntoElement) -> Self {
        self.end.push(control.into_any_element());
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = |controls: Vec<AnyElement>| {
            div()
                .flex()
                .items_center()
                .gap(space::S1)
                .children(controls)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .w_full()
            .py(space::S2)
            .pl(space::S6)
            .pr(space::S4)
            .border_b_1()
            .border_color(cx.theme().line.hair)
            .child(group(self.start))
            .child(group(self.end))
    }
}

/// The button that closes a panel or a dialog.
pub(crate) fn close_button(
    label: SharedString,
    size: ButtonSize,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> IconButton {
    IconButton::new("close", IconName::Close, label)
        .variant(ButtonVariant::Ghost)
        .size(size)
        .on_click(on_click)
}
