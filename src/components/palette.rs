//! The command palette.

use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, Axis, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, HighlightStyle, IntoElement, KeyDownEvent, Pixels, Render, Role,
    ScrollHandle, SharedString, StyledText, Subscription, UnderlineStyle, Window, anchored,
    deferred, div, point, prelude::*, px,
};

use crate::{
    components::{
        key_caps::{self, KeyCaps},
        roving::step,
        status::StageMark,
        text_input::{InputEvent, TextInput},
    },
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::SurfaceStyles,
    theme::ActiveTheme,
    typography::TextStyles,
};

const WIDTH: Pixels = px(600.);
const TOP: Pixels = px(76.);
const RESULTS_MAX_HEIGHT: Pixels = px(348.);
const MAX_RESULTS_PER_GROUP: usize = 6;
const PALETTE_PRIORITY: usize = 3;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

enum Mark {
    Icon(IconName),
    Stage(StageMark),
}

/// Something to open or to run from the palette.
pub struct Command {
    label: SharedString,
    mark: Mark,
    reference: Option<SharedString>,
    note: Option<SharedString>,
    keys: Option<KeyCaps>,
    checked: Option<bool>,
    on_select: Handler,
}

impl Command {
    pub fn new(
        icon: IconName,
        label: impl Into<SharedString>,
        on_select: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            mark: Mark::Icon(icon),
            reference: None,
            note: None,
            keys: None,
            checked: None,
            on_select: Rc::new(on_select),
        }
    }

    /// Make it an option that is turned on and off. The palette stays open, to choose several.
    #[must_use]
    pub fn checkable(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Show the stage it reached instead of the icon.
    #[must_use]
    pub fn stage(mut self, mark: StageMark) -> Self {
        self.mark = Mark::Stage(mark);
        self
    }

    /// The identifier of the item. It can be searched too.
    #[must_use]
    pub fn reference(mut self, reference: impl Into<SharedString>) -> Self {
        self.reference = Some(reference.into());
        self
    }

    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    #[must_use]
    pub fn keys(mut self, keys: KeyCaps) -> Self {
        self.keys = Some(keys);
        self
    }

    fn matches(&self, query: &str) -> bool {
        find_ignoring_case(&self.label, query).is_some()
            || self
                .reference
                .as_ref()
                .is_some_and(|reference| find_ignoring_case(reference, query).is_some())
    }
}

/// A titled group of commands.
pub struct CommandGroup {
    title: SharedString,
    commands: Vec<Command>,
}

impl CommandGroup {
    pub fn new(
        title: impl Into<SharedString>,
        commands: impl IntoIterator<Item = Command>,
    ) -> Self {
        Self {
            title: title.into(),
            commands: commands.into_iter().collect(),
        }
    }
}

/// Finds and runs everything from the keyboard.
///
/// Keep the entity returned by [`CommandPalette::open`] and render it anywhere in the window.
/// Drop it on [`DismissEvent`].
pub struct CommandPalette {
    input: Entity<TextInput>,
    groups: Vec<CommandGroup>,
    lit: usize,
    scroll: ScrollHandle,
    previous_focus: Option<FocusHandle>,
    _input_events: Subscription,
}

impl EventEmitter<DismissEvent> for CommandPalette {}

impl Focusable for CommandPalette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl CommandPalette {
    /// Open the palette and move the focus to its field.
    pub fn open(
        placeholder: impl Into<SharedString>,
        groups: impl IntoIterator<Item = CommandGroup>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let placeholder = placeholder.into();
        let previous_focus = window.focused(cx);
        let groups = groups.into_iter().collect();
        let palette = cx.new(|cx| {
            let input = cx.new(|cx| {
                TextInput::new(placeholder.clone(), cx)
                    .placeholder(placeholder)
                    .bare()
                    .on_glass()
            });
            let events = cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| {
                if *event == InputEvent::Changed {
                    this.lit = 0;
                    this.scroll.scroll_to_top_of_item(0);
                    cx.notify();
                }
            });
            Self {
                input,
                groups,
                lit: 0,
                scroll: ScrollHandle::new(),
                previous_focus,
                _input_events: events,
            }
        });
        let handle = palette.focus_handle(cx);
        window.focus(&handle, cx);
        palette
    }

    /// The text field, to prefill the query.
    #[must_use]
    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    fn query(&self, cx: &App) -> String {
        self.input.read(cx).text().trim().to_owned()
    }

    fn results(&self, query: &str) -> Vec<(&SharedString, Vec<&Command>)> {
        self.groups
            .iter()
            .map(|group| {
                let commands = group
                    .commands
                    .iter()
                    .filter(|command| command.matches(query))
                    .take(MAX_RESULTS_PER_GROUP)
                    .collect::<Vec<_>>();
                (&group.title, commands)
            })
            .filter(|(_, commands)| !commands.is_empty())
            .collect()
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.focus_handle(cx).is_focused(window)
            && let Some(previous) = self.previous_focus.take()
        {
            window.focus(&previous, cx);
        }
        cx.emit(DismissEvent);
    }

    fn run(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let command = self
            .groups
            .iter_mut()
            .flat_map(|group| {
                let matches = group.commands.iter_mut();
                matches
                    .filter(|command| command.matches(&query))
                    .take(MAX_RESULTS_PER_GROUP)
            })
            .nth(index);
        let Some(command) = command else {
            return;
        };
        let handler = command.on_select.clone();
        if let Some(is_checked) = &mut command.checked {
            *is_checked = !*is_checked;
            self.lit = index;
            cx.notify();
        } else {
            self.dismiss(window, cx);
        }
        window.defer(cx, move |window, cx| handler(window, cx));
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.dismiss(window, cx),
            "enter" => self.run(self.lit, window, cx),
            key @ ("up" | "down") => {
                let query = self.query(cx);
                let results = self.results(&query);
                let count = results.iter().map(|(_, commands)| commands.len()).sum();
                if let Some(next) = step(key, Axis::Vertical, Some(self.lit), count, |_| true) {
                    let row = row_of(&results, next);
                    self.lit = next;
                    self.scroll.scroll_to_item(row);
                    cx.notify();
                }
            }
            // The field is the only control of the palette.
            "tab" => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    fn result_row(
        &self,
        index: usize,
        command: &Command,
        query: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let glass = theme.glass;
        let is_lit = index == self.lit;
        let (mark_ink, end_ink) = if is_lit {
            (glass.ink_high, glass.ink_high)
        } else {
            (glass.ink_mid, glass.ink_low)
        };
        div()
            .id(index)
            .role(Role::ListBoxOption)
            .aria_label(command.label.clone())
            .aria_selected(is_lit)
            .when_some(command.checked, |row, is_checked| {
                row.aria_toggled(is_checked.into())
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(space::S3)
            .h(size::CONTROL_LG)
            .px(space::S2)
            .rounded(radius::CONTROL)
            .cursor_pointer()
            .when(is_lit, |row| row.bg(theme.light.clear))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.lit != index {
                    this.lit = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.run(index, window, cx);
            }))
            .child(match &command.mark {
                Mark::Icon(icon) => Icon::new(*icon).color(mark_ink).into_any_element(),
                Mark::Stage(mark) => mark.clone().on_glass().into_any_element(),
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_label()
                    .text_color(glass.ink_high)
                    .child(highlighted(&command.label, query)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .text_note()
                    .text_color(end_ink)
                    .children(command.note.clone())
                    .children(
                        command.reference.as_ref().map(|reference| {
                            div().text_data().child(highlighted(reference, query))
                        }),
                    )
                    .children(command.keys.clone())
                    .when(command.checked == Some(true), |end| {
                        end.child(Icon::new(IconName::Check))
                    }),
            )
            .into_any_element()
    }
}

/// The position of a command among the scrolled rows, where each group starts with its title.
fn row_of(results: &[(&SharedString, Vec<&Command>)], index: usize) -> usize {
    let mut seen = 0;
    for (group, (_, commands)) in results.iter().enumerate() {
        seen += commands.len();
        if index < seen {
            return index + group + 1;
        }
    }
    index
}

/// The bytes of `text` that match `query`, whatever the case.
fn find_ignoring_case(text: &str, query: &str) -> Option<Range<usize>> {
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if query.is_empty() {
        return Some(0..0);
    }
    text.char_indices().find_map(|(start, _)| {
        let mut wanted = query.iter();
        for (offset, character) in text[start..].char_indices() {
            for lower in character.to_lowercase() {
                if wanted.next() != Some(&lower) {
                    return None;
                }
            }
            if wanted.as_slice().is_empty() {
                return Some(start..start + offset + character.len_utf8());
            }
        }
        None
    })
}

fn highlighted(text: &SharedString, query: &str) -> StyledText {
    let style = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        underline: Some(UnderlineStyle {
            thickness: px(1.),
            color: None,
            wavy: false,
        }),
        ..HighlightStyle::default()
    };
    let matched = find_ignoring_case(text, query).filter(|range| !range.is_empty());
    StyledText::new(text.clone()).with_highlights(matched.map(|range| (range, style)))
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let glass = theme.glass;
        let query = self.query(cx);
        let mut index = 0;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (title, commands) in self.results(&query) {
            rows.push(
                div()
                    .flex_none()
                    .pt(px(6.))
                    .px(space::S2)
                    .pb(space::S1)
                    .text_note()
                    .text_color(glass.ink_low)
                    .child(title.clone())
                    .into_any_element(),
            );
            for command in commands {
                rows.push(self.result_row(index, command, &query, cx));
                index += 1;
            }
        }
        let is_empty = rows.is_empty();
        let hint = |keys: KeyCaps, label: SharedString| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(keys)
                .child(label)
        };
        let labels = Labels::get(cx).clone();
        let viewport = window.viewport_size();
        let width = WIDTH.min(viewport.width - space::S8);
        let left = (viewport.width - width) / 2.;
        let surface = div()
            .id("palette")
            .role(Role::Dialog)
            .aria_label(labels.command_palette)
            .occlude()
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.dismiss(window, cx)))
            .flex()
            .flex_col()
            .w(width)
            .floating(&theme)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::S3)
                    .h(px(48.))
                    .px(space::S4)
                    .border_b_1()
                    .border_color(glass.edge)
                    .text_color(glass.ink_mid)
                    .text_prose()
                    .child(Icon::new(IconName::Search))
                    .child(self.input.clone()),
            )
            .child(
                div()
                    .id("results")
                    .role(Role::ListBox)
                    .flex()
                    .flex_col()
                    .max_h(RESULTS_MAX_HEIGHT)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(space::S2)
                    .children(rows)
                    .when(is_empty, |results| {
                        results.child(
                            div()
                                .py(space::S4)
                                .px(space::S2)
                                .text_body()
                                .text_color(glass.ink_mid)
                                .child(fill_in(&labels.no_match, &[("query", &query)])),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::S4)
                    .h(px(36.))
                    .px(space::S4)
                    .border_t_1()
                    .border_color(glass.edge)
                    .text_note()
                    .text_color(glass.ink_low)
                    .child(hint(
                        KeyCaps::new([key_caps::UP, key_caps::DOWN]),
                        labels.palette_move,
                    ))
                    .child(hint(KeyCaps::new([key_caps::ENTER]), labels.palette_open))
                    .child(hint(KeyCaps::new([key_caps::ESCAPE]), labels.palette_close)),
            );
        deferred(anchored().position(point(left, TOP)).child(surface)).priority(PALETTE_PRIORITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_original_bytes_whatever_the_case() {
        assert_eq!(find_ignoring_case("Global Fields", "fields"), Some(7..13));
        assert_eq!(find_ignoring_case("L'\u{c9}t\u{e9}", "\u{e9}T"), Some(2..5));
        assert_eq!(find_ignoring_case("Fields", "x"), None);
    }

    #[test]
    fn survives_characters_whose_lowercase_is_longer() {
        // The capital I with a dot lowercases to two characters.
        assert_eq!(find_ignoring_case("\u{130}stanbul", "st"), Some(2..4));
    }
}
