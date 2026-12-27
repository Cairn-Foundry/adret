//! The dropdown menu, the context menu and the popover.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, Bounds, ClickEvent, Context, CursorStyle, DismissEvent, Div, ElementId,
    Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, Pixels, Point, RenderOnce, Role, SharedString, Stateful, Subscription,
    WeakEntity, Window, anchored, canvas, deferred, div, prelude::*, px,
};

use crate::{
    FOCUS_CONTEXT, FocusNext, FocusPrevious,
    components::{
        ValueHandler,
        button::{Button, IconButton},
        key_caps::KeyCaps,
        roving::step,
    },
    icon::{Icon, IconName},
    metrics::{radius, size, space},
    surface::{FocusRing, SurfaceStyles},
    theme::{ActiveTheme, Theme},
    typography::TextStyles,
};

const WINDOW_MARGIN: Pixels = px(8.);
const LAYER_PRIORITY: usize = 1;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type EntriesBuilder = Rc<dyn Fn(&mut Window, &mut App) -> Vec<MenuEntry>>;
type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// An action in a menu.
pub struct MenuItem {
    label: SharedString,
    icon: Option<IconName>,
    keys: Option<KeyCaps>,
    note: Option<SharedString>,
    is_checked: bool,
    is_disabled: bool,
    keeps_open: bool,
    on_select: Option<Handler>,
    submenu: Option<EntriesBuilder>,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            keys: None,
            note: None,
            is_checked: false,
            is_disabled: false,
            keeps_open: false,
            on_select: None,
            submenu: None,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn keys(mut self, keys: KeyCaps) -> Self {
        self.keys = Some(keys);
        self
    }

    /// A few words at the end of the row, such as why the action is unavailable.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.is_checked = checked;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Stay open after a choice, for options that are checked one after the other.
    ///
    /// The entries are then built again, to show the new state.
    #[must_use]
    pub fn keeps_open(mut self) -> Self {
        self.keeps_open = true;
        self
    }

    /// Open another menu instead of running an action. One level is enough for most menus.
    #[must_use]
    pub fn submenu(
        mut self,
        entries: impl Fn(&mut Window, &mut App) -> Vec<MenuEntry> + 'static,
    ) -> Self {
        self.submenu = Some(Rc::new(entries));
        self
    }
}

/// A row of a menu.
pub enum MenuEntry {
    Item(MenuItem),
    Heading(SharedString),
    Separator,
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

/// A row of a floating list. Hover is discreet, the keyboard position is lit.
pub(crate) fn floating_row(
    id: impl Into<ElementId>,
    is_lit: bool,
    is_disabled: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let glass = theme.glass;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(space::S2)
        .w_full()
        .h(size::ROW)
        .px(space::S2)
        .rounded(radius::CONTROL)
        .text_label()
        .whitespace_nowrap()
        .text_color(glass.ink_high)
        .map(|row| {
            if is_disabled {
                row.opacity(0.6)
                    .text_color(glass.ink_low)
                    .cursor(CursorStyle::OperationNotAllowed)
            } else if is_lit {
                row.bg(theme.light.clear).cursor_pointer()
            } else {
                row.cursor_pointer().hover(|style| style.bg(glass.hover))
            }
        })
}

/// What sits at the end of a floating row.
pub(crate) fn row_end(is_lit: bool, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::S2)
        .ml_auto()
        .pl(space::S6)
        .text_color(if is_lit {
            theme.glass.ink_high
        } else {
            theme.glass.ink_low
        })
}

/// Lay `content` above everything, under the element that contains this layer.
///
/// The containing element must be `relative`.
pub(crate) fn layer_below(content: impl IntoElement) -> impl IntoElement {
    div().absolute().left_0().bottom_0().size_0().child(
        deferred(
            anchored()
                .snap_to_window_with_margin(WINDOW_MARGIN)
                .child(div().occlude().pt(space::S1).child(content)),
        )
        .priority(LAYER_PRIORITY),
    )
}

/// Lay a submenu next to the row that contains this layer. The row must be `relative`.
fn layer_beside(menu: Entity<Menu>) -> impl IntoElement {
    div().absolute().top_0().right_0().size_0().child(
        deferred(
            anchored()
                .snap_to_window_with_margin(WINDOW_MARGIN)
                .child(div().occlude().child(menu)),
        )
        .priority(LAYER_PRIORITY),
    )
}

struct Submenu {
    /// The row that opened it.
    index: usize,
    menu: Entity<Menu>,
    _dismissal: Subscription,
}

/// The open list of a menu. It takes the focus, and gives it back when it closes.
pub struct Menu {
    label: SharedString,
    entries: Vec<MenuEntry>,
    /// Builds the entries again after an action that keeps the menu open.
    builder: Option<EntriesBuilder>,
    lit: Option<usize>,
    submenu: Option<Submenu>,
    parent: Option<WeakEntity<Self>>,
    bounds: Bounds<Pixels>,
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

impl EventEmitter<DismissEvent> for Menu {}

impl Focusable for Menu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Menu {
    /// Open a menu with the first action lit, and move the focus to it.
    pub fn open(
        label: impl Into<SharedString>,
        entries: Vec<MenuEntry>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let previous_focus = window.focused(cx);
        let menu = cx.new(|cx| {
            let mut menu = Self {
                label: label.into(),
                entries,
                builder: None,
                lit: None,
                submenu: None,
                parent: None,
                bounds: Bounds::default(),
                focus_handle: cx.focus_handle(),
                previous_focus,
            };
            menu.lit = menu.step("home");
            menu
        });
        let handle = menu.focus_handle(cx);
        window.focus(&handle, cx);
        menu
    }

    fn open_with(
        label: SharedString,
        builder: &EntriesBuilder,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let entries = builder(window, cx);
        let menu = Self::open(label, entries, window, cx);
        menu.update(cx, |menu, _| menu.builder = Some(builder.clone()));
        menu
    }

    fn open_submenu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .submenu
            .as_ref()
            .is_some_and(|open| open.index == index)
        {
            return;
        }
        let MenuEntry::Item(MenuItem {
            label,
            submenu: Some(builder),
            is_disabled: false,
            ..
        }) = &self.entries[index]
        else {
            return;
        };
        let (label, builder) = (label.clone(), builder.clone());
        // The submenu gives the focus back to this menu, not to a sibling that closes.
        window.focus(&self.focus_handle, cx);
        let menu = Self::open_with(label, &builder, window, cx);
        let parent = cx.weak_entity();
        menu.update(cx, |menu, _| menu.parent = Some(parent));
        let dismissal = cx.subscribe(&menu, |this, menu, _: &DismissEvent, cx| {
            if this.submenu.as_ref().is_some_and(|open| open.menu == menu) {
                this.submenu = None;
                cx.notify();
            }
        });
        self.lit = Some(index);
        self.submenu = Some(Submenu {
            index,
            menu,
            _dismissal: dismissal,
        });
        cx.notify();
    }

    /// Whether a position is on this menu or on one that it opened.
    fn covers(&self, position: Point<Pixels>, cx: &App) -> bool {
        self.bounds.contains(&position)
            || self
                .submenu
                .as_ref()
                .is_some_and(|open| open.menu.read(cx).covers(position, cx))
    }

    fn is_available(&self, index: usize) -> bool {
        matches!(&self.entries[index], MenuEntry::Item(item) if !item.is_disabled)
    }

    fn step(&self, key: &str) -> Option<usize> {
        step(key, Axis::Vertical, self.lit, self.entries.len(), |index| {
            self.is_available(index)
        })
    }

    fn starting_with(&self, prefix: &str) -> Option<usize> {
        let first = self.lit.map_or(0, |lit| lit + 1);
        let len = self.entries.len();
        (0..len)
            .map(|offset| (first + offset) % len)
            .find(|index| match &self.entries[*index] {
                MenuEntry::Item(item) if !item.is_disabled => {
                    item.label.to_lowercase().starts_with(prefix)
                }
                _ => false,
            })
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_handle.contains_focused(window, cx)
            && let Some(previous) = self.previous_focus.take()
        {
            window.focus(&previous, cx);
        }
        cx.emit(DismissEvent);
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let MenuEntry::Item(item) = &self.entries[index] else {
            return;
        };
        if item.is_disabled {
            return;
        }
        if item.submenu.is_some() {
            return self.open_submenu(index, window, cx);
        }
        let handler = item.on_select.clone();
        if item.keeps_open {
            self.lit = Some(index);
            let (menu, builder) = (cx.entity(), self.builder.clone());
            window.defer(cx, move |window, cx| {
                if let Some(handler) = handler {
                    handler(window, cx);
                }
                if let Some(builder) = builder {
                    let entries = builder(window, cx);
                    menu.update(cx, |menu, cx| {
                        menu.lit = menu.lit.filter(|lit| *lit < entries.len());
                        menu.entries = entries;
                        cx.notify();
                    });
                }
            });
            return cx.notify();
        }
        self.dismiss(window, cx);
        let mut parent = self.parent.clone();
        // The handler may open a dialog or read this menu, so it runs once this update ends.
        window.defer(cx, move |window, cx| {
            while let Some(menu) = parent.take().and_then(|menu| menu.upgrade()) {
                parent = menu.update(cx, |menu, cx| {
                    menu.dismiss(window, cx);
                    menu.parent.clone()
                });
            }
            if let Some(handler) = handler {
                handler(window, cx);
            }
        });
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.control || stroke.modifiers.platform || stroke.modifiers.alt {
            return;
        }
        match stroke.key.as_str() {
            "escape" | "tab" => self.dismiss(window, cx),
            "enter" | "space" => {
                if let Some(lit) = self.lit {
                    self.select(lit, window, cx);
                }
            }
            "right" => {
                if let Some(lit) = self.lit {
                    self.open_submenu(lit, window, cx);
                }
            }
            "left" if self.parent.is_some() => self.dismiss(window, cx),
            key => {
                let target = self
                    .step(key)
                    .or_else(|| (key.chars().count() == 1).then(|| self.starting_with(key))?);
                if let Some(target) = target {
                    self.lit = Some(target);
                    cx.notify();
                }
            }
        }
        cx.stop_propagation();
    }
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let has_icons = self
            .entries
            .iter()
            .any(|entry| matches!(entry, MenuEntry::Item(item) if item.icon.is_some()));
        let rows: Vec<AnyElement> = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                MenuEntry::Separator => div()
                    .h(px(1.))
                    .my(space::S1)
                    .bg(theme.glass.edge)
                    .into_any_element(),
                MenuEntry::Heading(label) => div()
                    .px(space::S2)
                    .pt(px(6.))
                    .pb(space::S1)
                    .text_note()
                    .text_color(theme.glass.ink_low)
                    .child(label.clone())
                    .into_any_element(),
                MenuEntry::Item(item) => {
                    let is_lit = self.lit == Some(index);
                    let icon_ink = if is_lit {
                        theme.glass.ink_high
                    } else {
                        theme.glass.ink_mid
                    };
                    let has_submenu = item.submenu.is_some();
                    let has_end = item.keys.is_some()
                        || item.note.is_some()
                        || item.is_checked
                        || has_submenu;
                    let submenu = self.submenu.as_ref().filter(|open| open.index == index);
                    floating_row(index, is_lit, item.is_disabled, &theme)
                        .relative()
                        .role(Role::MenuItem)
                        .aria_label(item.label.clone())
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.select(index, window, cx);
                        }))
                        .when(has_submenu, |row| {
                            row.aria_expanded(submenu.is_some()).on_hover(cx.listener(
                                move |this, is_hovered: &bool, window, cx| {
                                    if *is_hovered {
                                        this.open_submenu(index, window, cx);
                                    }
                                },
                            ))
                        })
                        .when(has_icons, |row| {
                            row.child(match item.icon {
                                Some(icon) => Icon::new(icon).color(icon_ink).into_any_element(),
                                None => div().size(size::ICON).into_any_element(),
                            })
                        })
                        .child(item.label.clone())
                        .when(has_end, |row| {
                            row.child(
                                row_end(is_lit, &theme)
                                    .children(item.note.clone())
                                    .children(item.keys.clone())
                                    .when(item.is_checked, |end| {
                                        end.child(Icon::new(IconName::Check))
                                    })
                                    .when(has_submenu, |end| {
                                        end.child(Icon::new(IconName::CaretRight))
                                    }),
                            )
                        })
                        .children(submenu.map(|open| layer_beside(open.menu.clone())))
                        .into_any_element()
                }
            })
            .collect();
        let menu = cx.entity();
        div()
            .id("menu")
            .role(Role::Menu)
            .aria_label(self.label.clone())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if !this.covers(event.position, cx) {
                    this.dismiss(window, cx);
                }
            }))
            .child(
                canvas(
                    move |bounds, _, cx| menu.update(cx, |menu, _| menu.bounds = bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .relative()
            .flex()
            .flex_col()
            .min_w(px(200.))
            .p(space::S1)
            .floating(&theme)
            .children(rows)
    }
}

/// The element that opens a floating surface.
pub enum Trigger {
    Button(Button),
    Icon(IconButton),
    /// Anything else, with the label that says what it opens.
    Element(SharedString, AnyElement),
}

impl From<Button> for Trigger {
    fn from(button: Button) -> Self {
        Self::Button(button)
    }
}

impl From<IconButton> for Trigger {
    fn from(button: IconButton) -> Self {
        Self::Icon(button)
    }
}

impl Trigger {
    /// Open from any element, such as an avatar or a badge.
    pub fn element(label: impl Into<SharedString>, element: impl IntoElement) -> Self {
        Self::Element(label.into(), element.into_any_element())
    }

    fn on_click(
        self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> AnyElement {
        match self {
            Self::Button(button) => button.on_click(handler).into_any_element(),
            Self::Icon(button) => button.on_click(handler).into_any_element(),
            Self::Element(label, element) => div()
                .id("trigger")
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .rounded(radius::CONTROL)
                .cursor_pointer()
                .focus_ring(cx.theme(), None)
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
                .child(element)
                .into_any_element(),
        }
    }
}

/// Whether a surface is open, kept between frames next to its trigger.
struct Host<T> {
    open: Option<T>,
    /// Set when the press that dismissed the surface was on the trigger itself: the click that
    /// follows must not open it again.
    was_dismissed_by_press: bool,
    dismissal: Option<Subscription>,
}

impl<T> Default for Host<T> {
    fn default() -> Self {
        Self {
            open: None,
            was_dismissed_by_press: false,
            dismissal: None,
        }
    }
}

fn hosted_trigger<T: 'static>(
    trigger: Trigger,
    host: &Entity<Host<T>>,
    open: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let pressed = host.clone();
    let clicked = host.clone();
    div()
        .capture_any_mouse_down(move |_, _, cx| {
            pressed.update(cx, |host, _| {
                host.was_dismissed_by_press = host.open.is_some();
            });
        })
        .child(trigger.on_click(
            move |event, window, cx| {
                let was_dismissed = clicked.update(cx, |host, _| {
                    std::mem::take(&mut host.was_dismissed_by_press)
                });
                if event.is_keyboard() || !was_dismissed {
                    open(window, cx);
                }
            },
            cx,
        ))
}

/// The actions of an object, opened by a button.
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    label: SharedString,
    trigger: Trigger,
    entries: EntriesBuilder,
}

impl DropdownMenu {
    /// `entries` is called each time the menu opens.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        trigger: impl Into<Trigger>,
        entries: impl Fn(&mut Window, &mut App) -> Vec<MenuEntry> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trigger: trigger.into(),
            entries: Rc::new(entries),
        }
    }

    pub(super) fn trigger_mut(&mut self) -> &mut Trigger {
        &mut self.trigger
    }
}

fn show_menu(host: &Entity<Host<Entity<Menu>>>, menu: Entity<Menu>, cx: &mut App) {
    host.update(cx, |host, cx| {
        host.dismissal = Some(cx.subscribe(&menu, |host, _, _: &DismissEvent, cx| {
            host.open = None;
            cx.notify();
        }));
        host.open = Some(menu);
        cx.notify();
    });
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let host = window.use_keyed_state(self.id.clone(), cx, |_, _| Host::default());
        let menu = host.read(cx).open.clone();
        let opened = host.clone();
        let (label, entries) = (self.label, self.entries);
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .child(hosted_trigger(
                self.trigger,
                &host,
                move |window, cx| {
                    let menu = Menu::open_with(label.clone(), &entries, window, cx);
                    show_menu(&opened, menu, cx);
                },
                cx,
            ))
            .children(menu.map(layer_below))
    }
}

/// The same menu, opened by a right click where the pointer is.
///
/// Every action it offers must also exist somewhere else.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    label: SharedString,
    child: AnyElement,
    entries: EntriesBuilder,
}

impl ContextMenu {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        child: impl IntoElement,
        entries: impl Fn(&mut Window, &mut App) -> Vec<MenuEntry> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            child: child.into_any_element(),
            entries: Rc::new(entries),
        }
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let host = window.use_keyed_state(self.id.clone(), cx, |_, _| Host::default());
        let position =
            window.use_keyed_state((self.id.clone(), "position"), cx, |_, _| Point::default());
        let menu = host.read(cx).open.clone();
        let origin = *position.read(cx);
        let open: ValueHandler<Point<Pixels>> = {
            let (label, entries) = (self.label, self.entries);
            Rc::new(move |at, window, cx| {
                let menu = Menu::open_with(label.clone(), &entries, window, cx);
                position.update(cx, |position, _| *position = at);
                show_menu(&host, menu, cx);
            })
        };
        let open_at_keyboard = open.clone();
        div()
            .id(self.id)
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                open(event.position, window, cx);
            })
            .on_key_down(move |event, window, cx| {
                let stroke = &event.keystroke;
                if stroke.key == "f10" && stroke.modifiers.shift {
                    cx.stop_propagation();
                    let at = window.mouse_position();
                    open_at_keyboard(at, window, cx);
                }
            })
            .child(self.child)
            .children(menu.map(|menu| {
                deferred(
                    anchored()
                        .position(origin)
                        .snap_to_window_with_margin(WINDOW_MARGIN)
                        .child(div().occlude().child(menu)),
                )
                .priority(LAYER_PRIORITY)
            }))
    }
}

struct PopoverState {
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

/// A small form attached to a button. Changes apply at once.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    title: SharedString,
    trigger: Trigger,
    width: Pixels,
    content: ContentBuilder,
}

impl Popover {
    /// `content` is called at each frame while the popover is open.
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        trigger: impl Into<Trigger>,
        content: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            trigger: trigger.into(),
            width: px(260.),
            content: Rc::new(move |window, cx| content(window, cx).into_any_element()),
        }
    }

    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }
}

fn close_popover(host: &Entity<Host<PopoverState>>, window: &mut Window, cx: &mut App) {
    let Some(state) = host.update(cx, |host, cx| {
        cx.notify();
        host.open.take()
    }) else {
        return;
    };
    if state.focus_handle.contains_focused(window, cx)
        && let Some(previous) = state.previous_focus
    {
        window.focus(&previous, cx);
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let host: Entity<Host<PopoverState>> =
            window.use_keyed_state(self.id.clone(), cx, |_, _| Host::default());
        let focus_handle = host
            .read(cx)
            .open
            .as_ref()
            .map(|state| state.focus_handle.clone());
        let surface = focus_handle.map(|focus_handle| {
            let content = (self.content)(window, cx);
            let theme = cx.theme();
            let (escaped, left) = (host.clone(), host.clone());
            trap_focus(
                div()
                    .id("popover")
                    .role(Role::Dialog)
                    .aria_label(self.title.clone()),
                &focus_handle,
            )
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    close_popover(&escaped, window, cx);
                }
            })
            .on_mouse_down_out(move |_, window, cx| close_popover(&left, window, cx))
            .flex()
            .flex_col()
            .gap(space::S3)
            .w(self.width)
            .pt(space::S3)
            .px(space::S4)
            .pb(space::S4)
            .floating(theme)
            .child(div().text_label().child(self.title.clone()))
            .child(content)
        });
        let opened = host.clone();
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .child(hosted_trigger(
                self.trigger,
                &host,
                move |window, cx| {
                    let previous_focus = window.focused(cx);
                    let focus_handle = cx.focus_handle();
                    window.focus(&focus_handle, cx);
                    opened.update(cx, |host, cx| {
                        host.open = Some(PopoverState {
                            focus_handle,
                            previous_focus,
                        });
                        cx.notify();
                    });
                },
                cx,
            ))
            .children(surface.map(layer_below))
    }
}

/// Keep Tab inside `element` while it is open.
pub(crate) fn trap_focus(element: Stateful<Div>, handle: &FocusHandle) -> Stateful<Div> {
    let (next, previous) = (handle.clone(), handle.clone());
    element
        .key_context(FOCUS_CONTEXT)
        .track_focus(handle)
        .tab_group()
        .on_action(move |_: &FocusNext, window, cx| {
            window.focus_next(cx);
            if !next.contains_focused(window, cx) {
                window.focus(&next, cx);
                window.focus_next(cx);
            }
        })
        .on_action(move |_: &FocusPrevious, window, cx| {
            window.focus_prev(cx);
            if previous.is_focused(window) || !previous.contains_focused(window, cx) {
                focus_last_in(&previous, window, cx);
            }
        })
}

fn focus_last_in(container: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus(container, cx);
    window.focus_next(cx);
    let first = window.focused(cx);
    let mut last = first.clone();
    loop {
        window.focus_next(cx);
        let current = window.focused(cx);
        if current == first || !container.contains_focused(window, cx) {
            break;
        }
        last = current;
    }
    if let Some(last) = last {
        window.focus(&last, cx);
    }
}
