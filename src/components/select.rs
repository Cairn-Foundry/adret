//! The select and the combobox.

use gpui::{
    AnyElement, App, Axis, Bounds, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, Pixels, Role, SharedString, Subscription, Window, canvas,
    div, prelude::*, px,
};

use crate::{
    components::{
        label::Tag,
        menu::{floating_row, layer_below, row_end},
        roving::step,
        status::Loader,
        text_input::{Backspace, InputEvent, TextInput},
    },
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::{SurfaceStyles, inner_line},
    theme::ActiveTheme,
    typography::TextStyles,
};

const LIST_MAX_HEIGHT: Pixels = px(280.);

/// The index of the chosen option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectEvent(pub usize);

/// One choice in a short, known list. Above ten options, use a [`Combobox`].
pub struct Select {
    label: SharedString,
    placeholder: Option<SharedString>,
    options: Vec<SharedString>,
    icon: Option<IconName>,
    selected: Option<usize>,
    /// The keyboard position while the list is open.
    lit: Option<usize>,
    is_open: bool,
    was_dismissed_by_press: bool,
    is_disabled: bool,
    is_loading: bool,
    is_invalid: bool,
    width: Pixels,
    focus_handle: FocusHandle,
}

impl EventEmitter<SelectEvent> for Select {}

impl Focusable for Select {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Select {
    pub fn new(
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            placeholder: None,
            options: options.into_iter().map(Into::into).collect(),
            icon: None,
            selected: None,
            lit: None,
            is_open: false,
            was_dismissed_by_press: false,
            is_disabled: false,
            is_loading: false,
            is_invalid: false,
            width: Pixels::ZERO,
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }

    /// Shown while nothing is chosen, instead of [`Labels::choose`].
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = (index < self.options.len()).then_some(index);
        self
    }

    /// Shown in front of each option.
    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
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

    #[must_use]
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.is_invalid = invalid;
        self
    }

    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Choose an option without emitting [`SelectEvent`].
    pub fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.selected = index.filter(|index| *index < self.options.len());
        cx.notify();
    }

    /// Replace the options, and forget the choice.
    pub fn set_options(
        &mut self,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        self.options = options.into_iter().map(Into::into).collect();
        self.selected = None;
        self.lit = None;
        cx.notify();
    }

    fn is_usable(&self) -> bool {
        !self.is_disabled && !self.is_loading
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        if self.is_usable() && !self.options.is_empty() {
            self.is_open = true;
            self.lit = self.selected.or(Some(0));
            cx.notify();
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = Some(index);
        self.close(cx);
        cx.emit(SelectEvent(index));
    }

    fn starting_with(&self, prefix: &str) -> Option<usize> {
        let len = self.options.len();
        let first = self.lit.map_or(0, |lit| lit + 1);
        (0..len)
            .map(|offset| (first + offset) % len)
            .find(|index| self.options[*index].to_lowercase().starts_with(prefix))
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.modified() {
            return;
        }
        let key = stroke.key.as_str();
        if !self.is_open {
            if matches!(key, "up" | "down" | "enter" | "space") {
                self.open(cx);
                cx.stop_propagation();
            }
            return;
        }
        match key {
            "tab" => return self.close(cx),
            "escape" => self.close(cx),
            "enter" | "space" => {
                if let Some(lit) = self.lit {
                    self.choose(lit, cx);
                }
            }
            _ => {
                let target = step(key, Axis::Vertical, self.lit, self.options.len(), |_| true)
                    .or_else(|| (key.chars().count() == 1).then(|| self.starting_with(key))?);
                if let Some(target) = target {
                    self.lit = Some(target);
                    cx.notify();
                }
            }
        }
        cx.stop_propagation();
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let rows: Vec<AnyElement> = self
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let is_lit = self.lit == Some(index);
                let is_selected = self.selected == Some(index);
                floating_row(index, is_lit, false, &theme)
                    .role(Role::ListBoxOption)
                    .aria_label(option.clone())
                    .aria_selected(is_selected)
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.choose(index, cx)),
                    )
                    .children(self.icon.map(Icon::new))
                    .child(option.clone())
                    .when(is_selected, |row| {
                        row.child(row_end(is_lit, &theme).child(Icon::new(IconName::Check)))
                    })
                    .into_any_element()
            })
            .collect();
        floating_list(self.width, rows, cx)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close(cx)))
    }
}

fn floating_list(width: Pixels, rows: Vec<AnyElement>, cx: &App) -> gpui::Stateful<gpui::Div> {
    div()
        .id("list")
        .role(Role::ListBox)
        .flex()
        .flex_col()
        .w(width)
        .max_h(LIST_MAX_HEIGHT)
        .overflow_y_scroll()
        .p(space::S1)
        .floating(cx.theme())
        .children(rows)
}

/// Remember the width of the control, so that its list can match it.
fn measure_width<V: 'static>(
    current: Pixels,
    cx: &Context<V>,
    store: fn(&mut V, Pixels),
) -> impl IntoElement + use<V> {
    let view = cx.entity();
    canvas(
        move |bounds: Bounds<Pixels>, _, cx| {
            if bounds.size.width != current {
                view.update(cx, |view, _| store(view, bounds.size.width));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_focused = self.focus_handle.is_focused(window);
        let value = self.selected.map(|index| self.options[index].clone());
        let ink = match (&value, self.is_disabled) {
            (_, true) => theme.ink.disabled,
            (Some(_), false) => theme.ink.high,
            (None, false) => theme.ink.low,
        };
        let line = if self.is_disabled {
            inner_line(theme.line.strong, px(1.))
        } else if is_focused {
            inner_line(theme.focus.ring, px(2.))
        } else if self.is_invalid {
            inner_line(theme.state.danger.mark, px(2.))
        } else {
            inner_line(theme.line.control, px(1.))
        };
        let end_ink = if self.is_disabled {
            theme.ink.disabled
        } else {
            theme.ink.mid
        };
        let list = self.is_open.then(|| layer_below(self.list(cx)));
        let text = value
            .clone()
            .or_else(|| self.placeholder.clone())
            .unwrap_or_else(|| Labels::get(cx).choose.clone());

        div()
            .relative()
            .w_full()
            .child(measure_width(self.width, cx, |this, width| {
                this.width = width;
            }))
            .child(
                div()
                    .id("select")
                    .role(Role::ComboBox)
                    .aria_label(self.label.clone())
                    .aria_expanded(self.is_open)
                    .when_some(value.clone(), |control, value| control.aria_value(value))
                    .when(self.is_usable(), |control| {
                        control
                            .track_focus(&self.focus_handle)
                            .cursor_pointer()
                            .on_key_down(cx.listener(Self::on_key_down))
                            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                                this.was_dismissed_by_press = this.is_open;
                            }))
                            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                let was_dismissed =
                                    std::mem::take(&mut this.was_dismissed_by_press);
                                // Enter and Space are handled with the other keys.
                                if !event.is_keyboard() && !was_dismissed {
                                    this.open(cx);
                                }
                            }))
                    })
                    .when(self.is_disabled, |control| control.cursor_not_allowed())
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .h(size::CONTROL)
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(if self.is_disabled {
                        theme.surface.disabled
                    } else {
                        theme.surface.well
                    })
                    .shadow(vec![line])
                    .text_body()
                    .text_color(ink)
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .child(if self.is_loading {
                        Loader::new().color(end_ink).into_any_element()
                    } else {
                        Icon::new(IconName::CaretDown)
                            .color(end_ink)
                            .into_any_element()
                    }),
            )
            .children(list)
    }
}

/// What was chosen in a [`Combobox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComboboxEvent {
    Chosen(SharedString),
    /// The typed text matches no option, and the user asked to create it.
    Created(SharedString),
    /// Taken out of a selection of several options.
    Removed(SharedString),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Suggestion {
    Existing(SharedString),
    Create(SharedString),
}

/// One choice or several in a long list, with a filter and creation on the fly.
pub struct Combobox {
    input: Entity<TextInput>,
    options: Vec<SharedString>,
    /// The chosen options, when there can be several.
    selection: Option<Vec<SharedString>>,
    icon: Option<IconName>,
    can_create: bool,
    lit: usize,
    is_open: bool,
    width: Pixels,
    _input_events: Subscription,
}

impl EventEmitter<ComboboxEvent> for Combobox {}

impl Focusable for Combobox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Combobox {
    pub fn new(
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = Labels::get(cx).search.clone();
        let input = cx.new(|cx| TextInput::new(label, cx).placeholder(placeholder));
        let events = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if *event == InputEvent::Changed {
                this.is_open = true;
                this.lit = 0;
                cx.notify();
            }
        });
        Self {
            input,
            options: options.into_iter().map(Into::into).collect(),
            selection: None,
            icon: None,
            can_create: false,
            lit: 0,
            is_open: false,
            width: Pixels::ZERO,
            _input_events: events,
        }
    }

    /// Shown in front of each option.
    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Offer to create the typed text when no option has that name.
    #[must_use]
    pub fn creatable(mut self) -> Self {
        self.can_create = true;
        self
    }

    /// Choose several options, shown as tags. These ones are already chosen.
    ///
    /// The list stays open after a choice, and Backspace in an empty field removes the last tag.
    #[must_use]
    pub fn multiple(
        mut self,
        selection: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.selection = Some(selection.into_iter().map(Into::into).collect());
        self
    }

    /// The chosen options, when there can be several.
    #[must_use]
    pub fn selection(&self) -> &[SharedString] {
        self.selection.as_deref().unwrap_or_default()
    }

    fn remove(&mut self, text: &SharedString, cx: &mut Context<Self>) {
        if let Some(selection) = &mut self.selection {
            selection.retain(|chosen| chosen != text);
            cx.emit(ComboboxEvent::Removed(text.clone()));
            cx.notify();
        }
    }

    /// The text field, to change its placeholder or its state.
    #[must_use]
    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    /// Options that contain the query, those that start with it first.
    fn suggestions(&self, cx: &App) -> Vec<Suggestion> {
        let typed = self.input.read(cx).text().trim().to_owned();
        let query = typed.to_lowercase();
        let mut matches: Vec<(bool, &SharedString)> = self
            .options
            .iter()
            .filter_map(|option| {
                let name = option.to_lowercase();
                name.contains(&query)
                    .then(|| (!name.starts_with(&query), option))
            })
            .collect();
        matches.sort_by_key(|(is_inside, _)| *is_inside);
        let is_known = self
            .options
            .iter()
            .any(|option| option.to_lowercase() == query);
        let created = (self.can_create && !query.is_empty() && !is_known)
            .then(|| Suggestion::Create(typed.into()));
        matches
            .into_iter()
            .map(|(_, option)| Suggestion::Existing(option.clone()))
            .chain(created)
            .collect()
    }

    fn choose(&mut self, suggestion: Suggestion, cx: &mut Context<Self>) {
        let (text, event) = match suggestion {
            Suggestion::Existing(text) => (text.clone(), ComboboxEvent::Chosen(text)),
            Suggestion::Create(text) => (text.clone(), ComboboxEvent::Created(text)),
        };
        if self.selection().contains(&text) {
            return self.remove(&text, cx);
        }
        if let Some(selection) = &mut self.selection {
            selection.push(text.clone());
            if matches!(event, ComboboxEvent::Created(_)) {
                self.options.push(text);
            }
            let has_query = !self.input.read(cx).text().is_empty();
            self.input.update(cx, |input, cx| input.set_text("", cx));
            // The whole list is back, so the row that was lit is another option.
            if has_query {
                self.lit = 0;
            }
            cx.emit(event);
            return cx.notify();
        }
        self.input.update(cx, |input, cx| input.set_text(text, cx));
        self.is_open = false;
        cx.emit(event);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        match key {
            "up" | "down" if !self.is_open => {
                self.is_open = true;
                self.lit = 0;
            }
            "up" | "down" => {
                let len = self.suggestions(cx).len();
                if let Some(next) = step(key, Axis::Vertical, Some(self.lit), len, |_| true) {
                    self.lit = next;
                }
            }
            "enter" if self.is_open => {
                if let Some(suggestion) = self.suggestions(cx).into_iter().nth(self.lit) {
                    self.choose(suggestion, cx);
                }
            }
            "escape" if self.is_open => self.is_open = false,
            "tab" => {
                self.is_open = false;
                return cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Combobox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let suggestions = if self.is_open {
            self.suggestions(cx)
        } else {
            Vec::new()
        };
        let list = (!suggestions.is_empty()).then(|| {
            let theme = cx.theme().clone();
            let rows = suggestions
                .into_iter()
                .enumerate()
                .map(|(index, suggestion)| {
                    let is_lit = index == self.lit;
                    let is_chosen = matches!(
                        &suggestion,
                        Suggestion::Existing(name) if self.selection().contains(name)
                    );
                    let (icon, label) = match &suggestion {
                        Suggestion::Existing(name) => (self.icon, name.clone()),
                        Suggestion::Create(name) => (
                            Some(IconName::Plus),
                            fill_in(&Labels::get(cx).create, &[("name", name)]),
                        ),
                    };
                    floating_row(index, is_lit, false, &theme)
                        .role(Role::ListBoxOption)
                        .aria_label(label.clone())
                        .aria_selected(is_chosen)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.choose(suggestion.clone(), cx);
                        }))
                        .children(icon.map(Icon::new))
                        .child(label)
                        .when(is_chosen, |row| {
                            row.child(row_end(is_lit, &theme).child(Icon::new(IconName::Check)))
                        })
                        .into_any_element()
                })
                .collect();
            layer_below(
                floating_list(self.width, rows, cx).on_mouse_down_out(cx.listener(
                    |this, _, _, cx| {
                        this.is_open = false;
                        cx.notify();
                    },
                )),
            )
        });
        let tags: Vec<Tag> = self
            .selection()
            .iter()
            .map(|chosen| {
                let (picker, name) = (cx.entity(), chosen.clone());
                Tag::new(chosen.clone(), chosen.clone()).on_remove(move |_, cx| {
                    picker.update(cx, |this, cx| this.remove(&name, cx));
                })
            })
            .collect();
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .on_key_down(cx.listener(Self::on_key_down))
            // The field handles Backspace as an action, before the key reaches this element.
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                let input = this.input.read(cx);
                let is_typing = input.focus_handle(cx).is_focused(window);
                if is_typing
                    && input.text().is_empty()
                    && let Some(last) = this.selection().last().cloned()
                {
                    cx.stop_propagation();
                    this.remove(&last, cx);
                }
            }))
            .child(measure_width(self.width, cx, |this, width| {
                this.width = width;
            }))
            .when(!tags.is_empty(), |this| {
                this.child(div().flex().flex_wrap().gap(space::S1).children(tags))
            })
            .child(self.input.clone())
            .children(list)
    }
}
