//! The list and the dense table.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ClickEvent, CursorStyle, Div, ElementId, Entity, FontWeight,
    IntoElement, Pixels, RenderOnce, Role, ScrollStrategy, SharedString, Stateful,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};

use crate::{
    components::{
        ClickHandler, ValueHandler,
        button::{ButtonSize, ButtonVariant, IconButton},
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
    actions: Vec<IconButton>,
    on_click: Option<ClickHandler>,
}

const HOVER_GROUP: &str = "row";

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
            actions: Vec::new(),
            on_click: None,
        }
    }

    /// A quick action at the end of the row, shown when the row is hovered or selected.
    ///
    /// Every action must also exist somewhere else, such as a menu.
    #[must_use]
    pub fn action(mut self, action: IconButton) -> Self {
        self.actions.push(action);
        self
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
            .group(HOVER_GROUP)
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
            .when(!self.actions.is_empty() && !self.is_disabled, |row| {
                let actions = self
                    .actions
                    .into_iter()
                    .map(|action| action.variant(ButtonVariant::Ghost).size(ButtonSize::Small));
                row.child(
                    div()
                        .flex()
                        .flex_none()
                        .when(!self.is_selected, |end| {
                            end.invisible()
                                .group_hover(HOVER_GROUP, |style| style.visible())
                        })
                        .children(actions),
                )
            })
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

/// What a [`List`] and a [`VirtualList`] share: a selection, and what to do with it.
#[derive(Clone, Default)]
struct Selecting {
    selection: Option<RowSelection>,
    on_select: Option<ValueHandler<RowSelection>>,
    on_open: Option<ValueHandler<usize>>,
}

impl Selecting {
    /// The container of the rows. `on_reach` is called with the row that the keyboard reaches.
    fn container(
        &self,
        id: ElementId,
        label: SharedString,
        count: usize,
        is_available: impl Fn(usize, &mut Window, &mut App) -> bool + 'static,
        on_reach: impl Fn(usize) + 'static,
    ) -> Stateful<Div> {
        let this = self.clone();
        div()
            .id(id)
            .role(Role::ListBox)
            .aria_label(label)
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let current = this.selection.map(|selection| selection.head);
                if key == "enter" {
                    if let (Some(on_open), Some(current)) = (&this.on_open, current) {
                        cx.stop_propagation();
                        on_open(current, window, cx);
                    }
                    return;
                }
                let next = step(key, Axis::Vertical, current, count, |index| {
                    is_available(index, window, cx)
                });
                if let (Some(on_select), Some(next)) = (&this.on_select, next) {
                    cx.stop_propagation();
                    on_reach(next);
                    let extend = event.keystroke.modifiers.shift;
                    let selection = this
                        .selection
                        .unwrap_or(RowSelection::single(next))
                        .moved(next, extend);
                    on_select(selection, window, cx);
                }
            })
            .flex()
            .flex_col()
            .w_full()
    }

    fn row(&self, mut row: ListRow, index: usize, has_ring: bool) -> ListRow {
        let this = self.clone();
        let selection = self.selection;
        row.is_selected = selection.is_some_and(|selection| selection.contains(index));
        row.has_ring = has_ring && index == selection.map_or(0, |selection| selection.head);
        row.on_click(move |event, window, cx| {
            if let Some(on_open) = &this.on_open
                && event.click_count() == 2
            {
                return on_open(index, window, cx);
            }
            if let Some(on_select) = &this.on_select {
                let selection = selection
                    .unwrap_or(RowSelection::single(index))
                    .moved(index, event.modifiers().shift);
                on_select(selection, window, cx);
            }
        })
    }
}

/// Rows with a keyboard: arrows to move, Shift to extend the selection, Enter to open.
///
/// Above a few hundred rows, use a [`VirtualList`].
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    label: SharedString,
    rows: Vec<ListRow>,
    headings: Vec<(usize, SharedString)>,
    selecting: Selecting,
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
            headings: Vec::new(),
            selecting: Selecting {
                selection,
                ..Selecting::default()
            },
        }
    }

    /// Start a titled group at this row. Call it in the order of the rows.
    #[must_use]
    pub fn heading(mut self, first_row: usize, title: impl Into<SharedString>) -> Self {
        self.headings.push((first_row, title.into()));
        self
    }

    #[must_use]
    pub fn on_select(
        mut self,
        handler: impl Fn(RowSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selecting.on_select = Some(Rc::new(handler));
        self
    }

    /// Called on Enter and on a double click.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.selecting.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let selecting = self.selecting;
        let available: Vec<bool> = self.rows.iter().map(|row| !row.is_disabled).collect();
        let mut headings = self.headings.into_iter().peekable();
        let ink = cx.theme().ink.mid;
        let mut elements: Vec<AnyElement> = Vec::new();
        for (index, row) in self.rows.into_iter().enumerate() {
            while let Some((_, title)) = headings.next_if(|(first, _)| *first <= index) {
                elements.push(
                    div()
                        .flex_none()
                        .px(space::S3)
                        .pt(space::S4)
                        .pb(space::S1)
                        .text_note()
                        .text_color(ink)
                        .child(title)
                        .into_any_element(),
                );
            }
            elements.push(selecting.row(row, index, has_ring).into_any_element());
        }
        selecting
            .container(
                self.id,
                self.label,
                available.len(),
                move |index, _, _| available[index],
                |_| {},
            )
            .track_focus(&handle)
            .children(elements)
    }
}

type RowBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> ListRow>;

/// A [`List`] that only builds the rows on screen, for thousands of them.
///
/// It scrolls by itself and fills its parent, which must have a height.
#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    label: SharedString,
    count: usize,
    row: RowBuilder,
    selecting: Selecting,
}

impl VirtualList {
    /// `row` builds the row at an index, each time it is on screen.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        count: usize,
        selection: Option<RowSelection>,
        row: impl Fn(usize, &mut Window, &mut App) -> ListRow + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count,
            row: Rc::new(row),
            selecting: Selecting {
                selection,
                ..Selecting::default()
            },
        }
    }

    #[must_use]
    pub fn on_select(
        mut self,
        handler: impl Fn(RowSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selecting.on_select = Some(Rc::new(handler));
        self
    }

    /// Called on Enter and on a double click.
    #[must_use]
    pub fn on_open(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.selecting.on_open = Some(Rc::new(handler));
        self
    }
}

/// Where a list of lazy rows is scrolled, kept between frames.
fn lazy_scroll(id: &ElementId, window: &mut Window, cx: &mut App) -> UniformListScrollHandle {
    window
        .use_keyed_state((id.clone(), "scroll"), cx, |_, _| {
            UniformListScrollHandle::new()
        })
        .read(cx)
        .clone()
}

impl RenderOnce for VirtualList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, has_ring) = group_focus(&self.id, window, cx);
        let scroll = lazy_scroll(&self.id, window, cx);
        let (reached, probe, row) = (scroll.clone(), self.row.clone(), self.row);
        let selecting = self.selecting;
        selecting
            .container(
                self.id,
                self.label,
                self.count,
                move |index, window, cx| !probe(index, window, cx).is_disabled,
                move |index| reached.scroll_to_item(index, ScrollStrategy::Nearest),
            )
            .track_focus(&handle)
            .size_full()
            .child(
                uniform_list("rows", self.count, move |range, window, cx| {
                    range
                        .map(|index| selecting.row(row(index, window, cx), index, has_ring))
                        .collect()
                })
                .track_scroll(&scroll)
                .size_full(),
            )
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
type CellsBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> Vec<AnyElement>>;

/// What the rows of a [`DataTable`] need to draw themselves.
#[derive(Clone)]
struct TableRows {
    columns: Rc<Vec<Column>>,
    /// The cell under the keyboard.
    cursor: Entity<(usize, usize)>,
    current: (usize, usize),
    has_ring: bool,
    selected: Option<usize>,
    on_select: Option<ValueHandler<usize>>,
    on_open: Option<ValueHandler<usize>>,
}

impl TableRows {
    fn row(&self, row: usize, cells: Vec<AnyElement>, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let surface = theme.surface;
        let is_selected = self.selected == Some(row);
        let (on_select, on_open) = (self.on_select.clone(), self.on_open.clone());
        let cells = self.columns.iter().zip(cells).enumerate();
        div()
            .id(row)
            .role(Role::Row)
            .aria_selected(is_selected)
            .flex()
            .flex_none()
            .w_full()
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
            .children(cells.map(|(index, (column, cell))| {
                let cursor = self.cursor.clone();
                column
                    .cell(div().id(index))
                    .role(Role::GridCell)
                    .when(column.is_data, TextStyles::text_data)
                    .when(self.has_ring && self.current == (row, index), |element| {
                        element.shadow(vec![inner_line(theme.focus.ring, px(2.))])
                    })
                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                        cursor.update(cx, |cursor, _| *cursor = (row, index));
                    })
                    .child(cell)
            }))
    }
}

/// Compares objects. The arrows move between cells, Enter opens the row.
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    label: SharedString,
    columns: Vec<Column>,
    rows: Vec<Vec<AnyElement>>,
    lazy_rows: Option<(usize, CellsBuilder)>,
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
            lazy_rows: None,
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

    /// Only build the rows on screen, for thousands of them. Replaces [`DataTable::row`].
    ///
    /// The rows then scroll under the header, and the table fills its parent, which must have a
    /// height.
    #[must_use]
    pub fn lazy_rows(
        mut self,
        count: usize,
        cells: impl Fn(usize, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
    ) -> Self {
        self.lazy_rows = Some((count, Rc::new(cells)));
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
        let scroll = lazy_scroll(&self.id, window, cx);
        let header = self.header(cx);
        let row_count = match &self.lazy_rows {
            Some((count, _)) => *count,
            None => self.rows.len(),
        };
        let column_count = self.columns.len();
        // Rows may have been removed since the last frame.
        let current = {
            let (row, column) = *cursor.read(cx);
            (row.min(row_count.saturating_sub(1)), column)
        };
        let (selected_by_key, opened_by_key) = (self.on_select.clone(), self.on_open.clone());
        let (moved, reached) = (cursor.clone(), scroll.clone());
        let rows = TableRows {
            columns: Rc::new(self.columns),
            cursor,
            current,
            has_ring,
            selected: self.selected,
            on_select: self.on_select,
            on_open: self.on_open,
        };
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
                reached.scroll_to_item(next.0, ScrollStrategy::Nearest);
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
            .map(|table| match self.lazy_rows {
                Some((count, cells)) => table.size_full().child(
                    uniform_list("rows", count, move |range, window, cx| {
                        range
                            .map(|index| {
                                let cells = cells(index, window, cx);
                                rows.row(index, cells, cx)
                            })
                            .collect()
                    })
                    .track_scroll(&scroll)
                    .flex_1()
                    .min_h_0(),
                ),
                None => {
                    let built = self.rows.into_iter().enumerate();
                    table.children(built.map(|(index, cells)| rows.row(index, cells, cx)))
                }
            })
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
