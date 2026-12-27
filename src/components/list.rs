//! The list and the dense table.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ClickEvent, CursorStyle, Div, ElementId, FontWeight, IntoElement,
    Pixels, RenderOnce, Role, SharedString, Stateful, Window, div, prelude::*, px,
};

use crate::{
    components::{
        ClickHandler, ValueHandler,
        roving::{group_focus, step},
        status::{Loader, StageMark},
    },
    icon::{Icon, IconName},
    metrics::{size, space},
    surface::inner_line,
    theme::ActiveTheme,
    typography::TextStyles,
};

/// One object per line. The title is cut when room is short, the reference never is.
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    title: SharedString,
    reference: Option<SharedString>,
    stage: Option<StageMark>,
    icon: Option<IconName>,
    note: Option<SharedString>,
    error: Option<SharedString>,
    is_selected: bool,
    is_disabled: bool,
    is_loading: bool,
    has_ring: bool,
    on_click: Option<ClickHandler>,
}

impl ListRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            reference: None,
            stage: None,
            icon: None,
            note: None,
            error: None,
            is_selected: false,
            is_disabled: false,
            is_loading: false,
            has_ring: false,
            on_click: None,
        }
    }

    #[must_use]
    pub fn reference(mut self, reference: impl Into<SharedString>) -> Self {
        self.reference = Some(reference.into());
        self
    }

    /// The stage it reached.
    #[must_use]
    pub fn stage(mut self, mark: StageMark) -> Self {
        self.stage = Some(mark);
        self
    }

    /// An icon instead of a stage mark.
    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A few words at the end of the row.
    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Replaces the note, and marks the row.
    #[must_use]
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Set by the [`List`] when the row is in one.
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

    /// Replaced by the [`List`] when the row is in one.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (surface, ink) = (theme.surface, theme.ink);
        let danger = theme.state.danger.ink;
        let (high, mid, low) = if self.is_disabled {
            (ink.disabled, ink.disabled, ink.disabled)
        } else {
            (ink.high, ink.mid, ink.low)
        };
        let has_error = self.error.is_some();
        let mark = if self.is_loading {
            Some(Loader::new().into_any_element())
        } else if has_error {
            Some(Icon::new(IconName::Danger).color(danger).into_any_element())
        } else if let Some(mark) = self.stage {
            Some(mark.into_any_element())
        } else {
            self.icon.map(|icon| Icon::new(icon).into_any_element())
        };
        div()
            .id(self.id)
            .role(Role::ListBoxOption)
            .aria_label(self.title.clone())
            .aria_selected(self.is_selected)
            .flex()
            .flex_none()
            .items_center()
            .gap(space::S2)
            .w_full()
            .h(size::CONTROL_LG)
            .px(space::S3)
            .border_b_1()
            .border_color(theme.line.hair)
            .whitespace_nowrap()
            .text_body()
            .text_color(high)
            .when(self.is_selected, |row| {
                row.bg(surface.control).font_weight(FontWeight::MEDIUM)
            })
            .when(!self.is_selected && !self.is_disabled, |row| {
                row.hover(|style| style.bg(surface.raised))
                    .active(|style| style.bg(surface.raised_pressed))
            })
            .when(self.is_disabled, |row| {
                row.cursor(CursorStyle::OperationNotAllowed)
            })
            .when(self.has_ring, |row| {
                row.shadow(vec![inner_line(theme.focus.ring, px(2.))])
            })
            .when_some(
                self.on_click.filter(|_| !self.is_disabled),
                |row, on_click| row.cursor_pointer().on_click(on_click),
            )
            .children(mark)
            .children(self.reference.map(|reference| {
                div()
                    .flex_none()
                    .text_data()
                    .text_color(low)
                    .child(reference)
            }))
            .child(div().flex_1().min_w_0().truncate().child(self.title))
            .children(self.error.or(self.note).map(|note| {
                div()
                    .flex_none()
                    .text_note()
                    .text_color(if has_error { danger } else { mid })
                    .child(note)
            }))
    }
}

/// The selected rows of a [`List`]: from the one where the selection started to the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSelection {
    pub anchor: usize,
    pub head: usize,
}

impl RowSelection {
    #[must_use]
    pub fn single(index: usize) -> Self {
        Self {
            anchor: index,
            head: index,
        }
    }

    #[must_use]
    pub fn contains(self, index: usize) -> bool {
        (self.anchor.min(self.head)..=self.anchor.max(self.head)).contains(&index)
    }

    fn moved(self, head: usize, extend: bool) -> Self {
        if extend {
            Self { head, ..self }
        } else {
            Self::single(head)
        }
    }
}

/// Rows with a keyboard: arrows to move, Shift to extend the selection, Enter to open.
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    label: SharedString,
    rows: Vec<ListRow>,
    selection: Option<RowSelection>,
    on_select: Option<ValueHandler<RowSelection>>,
    on_open: Option<ValueHandler<usize>>,
}

impl List {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        rows: impl IntoIterator<Item = ListRow>,
        selection: Option<RowSelection>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rows: rows.into_iter().collect(),
            selection,
            on_select: None,
            on_open: None,
        }
    }

    #[must_use]
    pub fn on_select(
        mut self,
        handler: impl Fn(RowSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called on Enter and on a double click.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let selection = self.selection;
        let available: Vec<bool> = self.rows.iter().map(|row| !row.is_disabled).collect();
        let (on_select, on_open) = (self.on_select, self.on_open);
        let (selected_by_key, opened_by_key) = (on_select.clone(), on_open.clone());
        div()
            .id(self.id)
            .role(Role::ListBox)
            .aria_label(self.label)
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let current = selection.map(|selection| selection.head);
                if key == "enter" {
                    if let (Some(on_open), Some(current)) = (&opened_by_key, current) {
                        cx.stop_propagation();
                        on_open(current, window, cx);
                    }
                    return;
                }
                let next = step(key, Axis::Vertical, current, available.len(), |index| {
                    available[index]
                });
                if let (Some(on_select), Some(next)) = (&selected_by_key, next) {
                    cx.stop_propagation();
                    let extend = event.keystroke.modifiers.shift;
                    let selection = selection
                        .unwrap_or(RowSelection::single(next))
                        .moved(next, extend);
                    on_select(selection, window, cx);
                }
            })
            .flex()
            .flex_col()
            .w_full()
            .children(self.rows.into_iter().enumerate().map(|(index, mut row)| {
                row.is_selected = selection.is_some_and(|selection| selection.contains(index));
                row.has_ring = has_ring && index == selection.map_or(0, |selection| selection.head);
                let (on_select, on_open) = (on_select.clone(), on_open.clone());
                row.on_click(move |event, window, cx| {
                    if let Some(on_open) = &on_open
                        && event.click_count() == 2
                    {
                        return on_open(index, window, cx);
                    }
                    if let Some(on_select) = &on_select {
                        let selection = selection
                            .unwrap_or(RowSelection::single(index))
                            .moved(index, event.modifiers().shift);
                        on_select(selection, window, cx);
                    }
                })
            }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortDirection {
    Ascending,
    Descending,
}

/// A column of a [`DataTable`].
pub struct Column {
    title: SharedString,
    width: Option<Pixels>,
    is_numeric: bool,
    is_data: bool,
    is_sortable: bool,
}

impl Column {
    /// A column that shares the free room, unless it has a width.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            width: None,
            is_numeric: false,
            is_data: false,
            is_sortable: false,
        }
    }

    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Numbers: right-aligned, in the data typeface.
    #[must_use]
    pub fn numeric(mut self) -> Self {
        self.is_numeric = true;
        self.is_data = true;
        self
    }

    /// Identifiers: in the data typeface.
    #[must_use]
    pub fn data(mut self) -> Self {
        self.is_data = true;
        self
    }

    #[must_use]
    pub fn sortable(mut self) -> Self {
        self.is_sortable = true;
        self
    }

    fn cell<E: Styled>(&self, cell: E) -> E {
        let cell = match self.width {
            Some(width) => cell.flex_none().w(width),
            None => cell.flex_1().min_w_0(),
        };
        let cell = cell
            .flex()
            .items_center()
            .h(size::ROW)
            .px(space::S2)
            .whitespace_nowrap()
            .overflow_hidden();
        if self.is_numeric {
            cell.justify_end()
        } else {
            cell
        }
    }
}

type SortHandler = Rc<dyn Fn(usize, SortDirection, &mut Window, &mut App)>;

/// Compares objects. The arrows move between cells, Enter opens the row.
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    label: SharedString,
    columns: Vec<Column>,
    rows: Vec<Vec<AnyElement>>,
    sort: Option<(usize, SortDirection)>,
    selected: Option<usize>,
    on_sort: Option<SortHandler>,
    on_select: Option<ValueHandler<usize>>,
    on_open: Option<ValueHandler<usize>>,
}

impl DataTable {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        columns: impl IntoIterator<Item = Column>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: columns.into_iter().collect(),
            rows: Vec::new(),
            sort: None,
            selected: None,
            on_sort: None,
            on_select: None,
            on_open: None,
        }
    }

    /// Add a row, with one cell per column.
    #[must_use]
    pub fn row(mut self, cells: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.push(cells.into_iter().collect());
        self
    }

    /// How the rows are already sorted.
    #[must_use]
    pub fn sorted(mut self, column: usize, direction: SortDirection) -> Self {
        self.sort = Some((column, direction));
        self
    }

    #[must_use]
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = row;
        self
    }

    /// Called with a column and the direction to sort it in.
    #[must_use]
    pub fn on_sort(
        mut self,
        handler: impl Fn(usize, SortDirection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called on Enter and on a double click.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    fn header(&self, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let high = theme.ink.high;
        div()
            .id("header")
            .role(Role::Row)
            .flex()
            .flex_none()
            .border_b_1()
            .border_color(theme.line.strong)
            .text_note()
            .text_color(theme.ink.mid)
            .children(self.columns.iter().enumerate().map(|(index, column)| {
                let direction = self
                    .sort
                    .filter(|(sorted, _)| *sorted == index)
                    .map(|(_, direction)| direction);
                let next = match direction {
                    Some(SortDirection::Ascending) => SortDirection::Descending,
                    Some(SortDirection::Descending) | None => SortDirection::Ascending,
                };
                column
                    .cell(div().id(index))
                    .role(Role::ColumnHeader)
                    .aria_label(column.title.clone())
                    .gap(space::HALF)
                    .when_some(
                        self.on_sort.clone().filter(|_| column.is_sortable),
                        |cell, on_sort| {
                            cell.cursor_pointer()
                                .hover(|style| style.text_color(high))
                                .on_click(move |_, window, cx| on_sort(index, next, window, cx))
                        },
                    )
                    .child(column.title.clone())
                    .children(direction.map(|direction| {
                        Icon::new(match direction {
                            SortDirection::Ascending => IconName::ArrowUp,
                            SortDirection::Descending => IconName::ArrowDown,
                        })
                        .size(px(12.))
                    }))
            }))
    }
}

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let cursor =
            window.use_keyed_state((self.id.clone(), "cell"), cx, |_, _| (0_usize, 0_usize));
        let header = self.header(cx);
        let theme = cx.theme();
        let surface = theme.surface;
        let (row_count, column_count) = (self.rows.len(), self.columns.len());
        // Rows may have been removed since the last frame.
        let current = {
            let (row, column) = *cursor.read(cx);
            (row.min(row_count.saturating_sub(1)), column)
        };
        let (selected_by_key, opened_by_key) = (self.on_select.clone(), self.on_open.clone());
        let moved = cursor.clone();
        let columns = Rc::new(self.columns);
        div()
            .id(self.id)
            .role(Role::Grid)
            .aria_label(self.label)
            .track_focus(&handle)
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                if row_count == 0 {
                    return;
                }
                let (row, column) = current;
                if key == "enter" {
                    if let Some(on_open) = &opened_by_key {
                        cx.stop_propagation();
                        on_open(row, window, cx);
                    }
                    return;
                }
                let next = match key {
                    "up" => (row.saturating_sub(1), column),
                    "down" => ((row + 1).min(row_count - 1), column),
                    "left" => (row, column.saturating_sub(1)),
                    "right" => (row, (column + 1).min(column_count.saturating_sub(1))),
                    "home" => (row, 0),
                    "end" => (row, column_count.saturating_sub(1)),
                    _ => return,
                };
                cx.stop_propagation();
                moved.update(cx, |cursor, cx| {
                    *cursor = next;
                    cx.notify();
                });
                if let Some(on_select) = &selected_by_key
                    && next.0 != row
                {
                    on_select(next.0, window, cx);
                }
            })
            .flex()
            .flex_col()
            .w_full()
            .text_body()
            .child(header)
            .children(self.rows.into_iter().enumerate().map(|(row, cells)| {
                let is_selected = self.selected == Some(row);
                let (on_select, on_open) = (self.on_select.clone(), self.on_open.clone());
                let (columns, cursor) = (columns.clone(), cursor.clone());
                div()
                    .id(row)
                    .role(Role::Row)
                    .aria_selected(is_selected)
                    .flex()
                    .flex_none()
                    .border_b_1()
                    .border_color(theme.line.hair)
                    .when(is_selected, |element| element.bg(surface.raised_pressed))
                    .when(!is_selected, |element| {
                        element.hover(|style| style.bg(surface.raised))
                    })
                    .on_click(move |event, window, cx| {
                        let handler = if event.click_count() == 2 {
                            &on_open
                        } else {
                            &on_select
                        };
                        if let Some(handler) = handler {
                            handler(row, window, cx);
                        }
                    })
                    .children(cells.into_iter().take(column_count).enumerate().map(
                        move |(index, cell)| {
                            let cursor = cursor.clone();
                            columns[index]
                                .cell(div().id(index))
                                .role(Role::GridCell)
                                .when(columns[index].is_data, TextStyles::text_data)
                                .when(has_ring && current == (row, index), |element| {
                                    element.shadow(vec![inner_line(theme.focus.ring, px(2.))])
                                })
                                .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                                    cursor.update(cx, |cursor, _| *cursor = (row, index));
                                })
                                .child(cell)
                        },
                    ))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extending_keeps_the_anchor_in_both_directions() {
        let selection = RowSelection::single(3).moved(5, true).moved(1, true);
        assert_eq!(selection, RowSelection { anchor: 3, head: 1 });
        assert!(selection.contains(1) && selection.contains(3));
        assert!(!selection.contains(4));
        assert_eq!(selection.moved(2, false), RowSelection::single(2));
    }
}
