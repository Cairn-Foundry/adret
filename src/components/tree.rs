//! Items inside other items.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, CursorStyle, ElementId, IntoElement, Pixels, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ValueHandler,
        roving::{group_focus, is_plain, step},
    },
    icon::{Icon, IconName},
    metrics::{radius, size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

const INDENT: Pixels = px(16.);

type ToggleHandler = Rc<dyn Fn(ElementId, bool, &mut Window, &mut App)>;

/// An item of a [`Tree`], and those that it contains.
pub struct TreeNode {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    note: Option<SharedString>,
    content: Option<AnyElement>,
    is_disabled: bool,
    is_open: bool,
    children: Option<Vec<TreeNode>>,
}

impl TreeNode {
    /// `id` is what the handlers of the tree receive: unique in the whole tree, such as a path.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            note: None,
            content: None,
            is_disabled: false,
            is_open: false,
            children: None,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A few words at the end of the row, such as a count or a state.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Show this instead of the label, such as an
    /// [`InlineEdit`](crate::components::inline_edit::InlineEdit) while the item is renamed.
    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    /// Make it a branch, even when it is empty. The children of a closed branch can be left out.
    #[must_use]
    pub fn children(mut self, is_open: bool, children: impl IntoIterator<Item = Self>) -> Self {
        self.is_open = is_open;
        self.children = Some(children.into_iter().collect());
        self
    }
}

/// A node on screen, in the order of the rows.
struct Row {
    node: TreeNode,
    depth: usize,
    parent: Option<usize>,
}

fn flatten(nodes: Vec<TreeNode>, depth: usize, parent: Option<usize>, rows: &mut Vec<Row>) {
    for mut node in nodes {
        let children = node.children.as_mut().map(std::mem::take);
        let is_open = node.is_open;
        let index = rows.len();
        rows.push(Row {
            node,
            depth,
            parent,
        });
        if let Some(children) = children.filter(|_| is_open) {
            flatten(children, depth + 1, Some(index), rows);
        }
    }
}

/// What the keyboard needs to know about a row.
struct RowKeys {
    id: ElementId,
    /// Whether it is open, when it is a branch.
    branch: Option<bool>,
    parent: Option<usize>,
    is_disabled: bool,
}

/// Files, folders, pages. The arrows move, and also open and close the branches.
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    label: SharedString,
    nodes: Vec<TreeNode>,
    selected: Option<ElementId>,
    on_select: Option<ValueHandler<ElementId>>,
    on_open: Option<ValueHandler<ElementId>>,
    on_toggle: Option<ToggleHandler>,
}

impl Tree {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        nodes: impl IntoIterator<Item = TreeNode>,
        selected: Option<ElementId>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            nodes: nodes.into_iter().collect(),
            selected,
            on_select: None,
            on_open: None,
            on_toggle: None,
        }
    }

    #[must_use]
    pub fn on_select(
        mut self,
        handler: impl Fn(ElementId, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called on Enter and on a double click, for an item that is not a branch.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(ElementId, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Called with a branch, and whether it must be open.
    #[must_use]
    pub fn on_toggle(
        mut self,
        handler: impl Fn(ElementId, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let mut rows = Vec::new();
        flatten(self.nodes, 0, None, &mut rows);
        let selected = self
            .selected
            .and_then(|id| rows.iter().position(|row| row.node.id == id));
        let keys: Vec<RowKeys> = rows
            .iter()
            .map(|row| RowKeys {
                id: row.node.id.clone(),
                branch: row.node.children.as_ref().map(|_| row.node.is_open),
                parent: row.parent,
                is_disabled: row.node.is_disabled,
            })
            .collect();
        let (on_select, on_open, on_toggle) = (self.on_select, self.on_open, self.on_toggle);
        let (selected_by_key, opened_by_key, toggled_by_key) =
            (on_select.clone(), on_open.clone(), on_toggle.clone());
        let theme = cx.theme();
        let (surface, ink) = (theme.surface, theme.ink);
        div()
            .id(self.id)
            .role(Role::Tree)
            .aria_label(self.label)
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                if !is_plain(event) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                let current = selected.map(|index| (index, &keys[index]));
                let toggle = |row: &RowKeys, window: &mut Window, cx: &mut App| {
                    if let (Some(on_toggle), Some(is_open)) = (&toggled_by_key, row.branch) {
                        on_toggle(row.id.clone(), !is_open, window, cx);
                    }
                };
                let next = match (key, current) {
                    ("right", Some((_, row))) if row.branch == Some(false) => {
                        cx.stop_propagation();
                        return toggle(row, window, cx);
                    }
                    ("left", Some((_, row))) if row.branch == Some(true) => {
                        cx.stop_propagation();
                        return toggle(row, window, cx);
                    }
                    ("enter", Some((_, row))) => {
                        cx.stop_propagation();
                        if row.branch.is_some() {
                            toggle(row, window, cx);
                        } else if let Some(on_open) = &opened_by_key {
                            on_open(row.id.clone(), window, cx);
                        }
                        return;
                    }
                    ("right", Some((index, _))) => keys
                        .get(index + 1)
                        .filter(|row| row.parent == Some(index) && !row.is_disabled)
                        .map(|_| index + 1),
                    ("left", Some((_, row))) => row.parent,
                    _ => step(key, Axis::Vertical, selected, keys.len(), |index| {
                        !keys[index].is_disabled
                    }),
                };
                if let (Some(on_select), Some(next)) = (&selected_by_key, next) {
                    cx.stop_propagation();
                    on_select(keys[next].id.clone(), window, cx);
                }
            })
            .flex()
            .flex_col()
            .w_full()
            .text_body()
            .children(rows.into_iter().enumerate().map(|(index, row)| {
                let Row { node, depth, .. } = row;
                let is_selected = selected == Some(index);
                let branch = node.children.is_some().then_some(node.is_open);
                let (id, on_select, on_open, on_toggle) = (
                    node.id.clone(),
                    on_select.clone(),
                    on_open.clone(),
                    on_toggle.clone(),
                );
                let toggled = (node.id.clone(), on_toggle.clone());
                let chevron = div()
                    .id("toggle")
                    .flex()
                    .flex_none()
                    .items_center()
                    .size(size::ICON)
                    .text_color(ink.mid)
                    .when_some(branch, |chevron, is_open| {
                        chevron
                            .child(Icon::new(if is_open {
                                IconName::CaretDown
                            } else {
                                IconName::CaretRight
                            }))
                            .when(!node.is_disabled, |chevron| {
                                chevron.on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    if let (id, Some(on_toggle)) = &toggled {
                                        on_toggle(id.clone(), !is_open, window, cx);
                                    }
                                })
                            })
                    });
                div()
                    .id(node.id)
                    .role(Role::TreeItem)
                    .aria_label(node.label.clone())
                    .aria_level(depth + 1)
                    .aria_selected(is_selected)
                    .when_some(branch, |row, is_open| row.aria_expanded(is_open))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .min_h(size::ROW)
                    .pl(space::S1 + INDENT * depth as f32)
                    .pr(space::S2)
                    .rounded(radius::CONTROL)
                    .whitespace_nowrap()
                    .map(|row| {
                        if node.is_disabled {
                            row.text_color(ink.disabled)
                                .cursor(CursorStyle::OperationNotAllowed)
                        } else if is_selected {
                            row.bg(surface.control).text_color(ink.high)
                        } else {
                            row.text_color(ink.high)
                                .hover(|style| style.bg(surface.raised_hover))
                        }
                    })
                    .when(is_selected && has_ring, |row| {
                        row.shadow(vec![inner_line(theme.focus.ring, px(2.))])
                    })
                    .when(!node.is_disabled, |row| {
                        row.cursor_pointer().on_click(move |event, window, cx| {
                            if event.click_count() == 2 {
                                match (branch, &on_toggle, &on_open) {
                                    (Some(is_open), Some(on_toggle), _) => {
                                        on_toggle(id.clone(), !is_open, window, cx);
                                    }
                                    (None, _, Some(on_open)) => on_open(id.clone(), window, cx),
                                    _ => {}
                                }
                            } else if let Some(on_select) = &on_select {
                                on_select(id.clone(), window, cx);
                            }
                        })
                    })
                    .child(chevron)
                    .children(node.icon.map(Icon::new))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(match node.content {
                                Some(content) => content,
                                None => node.label.into_any_element(),
                            }),
                    )
                    .children(node.note.map(|note| {
                        div()
                            .flex_none()
                            .text_note()
                            .text_color(ink.mid)
                            .child(note)
                    }))
            }))
    }
}
