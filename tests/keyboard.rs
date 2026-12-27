//! Drives the components from the keyboard, as an application would receive it.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adret::prelude::*;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, KeyUpEvent, Keystroke,
    OperatingSystem, Render, TestAppContext, VisualTestContext, Window, div, prelude::*,
};

type View = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Host(View);

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Shell::new((self.0)(window, cx))
    }
}

/// What the components reported, in order.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn push(&self, entry: impl Into<String>) {
        self.0.borrow_mut().push(entry.into());
    }

    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

fn open(
    cx: &mut TestAppContext,
    view: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(|cx| adret::init(cx, Config::new()))
        .expect("the fonts load");
    cx.add_window_view(|_, _| Host(Box::new(view))).1
}

/// Press and release each key: a button answers to the release.
fn press(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        let keystroke = Keystroke::parse_with_os(key, OperatingSystem::Mac).expect("a valid key");
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

fn button(name: &'static str, log: &Log) -> Button {
    let log = log.clone();
    Button::new(name, name).on_click(move |_, _, _| log.push(name))
}

#[gpui::test]
fn tab_reaches_the_first_control_when_nothing_is_focused(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, {
        let log = log.clone();
        move |_, _| {
            div()
                .child(button("first", &log))
                .child(button("second", &log))
                .into_any_element()
        }
    });
    press(cx, "tab enter tab space shift-tab enter");
    assert_eq!(log.take(), ["first", "second", "first"]);
}

#[gpui::test]
fn tab_works_again_after_the_focused_control_disappears(cx: &mut TestAppContext) {
    let log = Log::default();
    let is_shown = Rc::new(Cell::new(true));
    let cx = open(cx, {
        let (log, is_shown) = (log.clone(), is_shown.clone());
        move |_, _| {
            let is_shown = is_shown.clone();
            div()
                .when(is_shown.get(), |row| {
                    row.child(Button::new("hide", "Hide").on_click(move |_, window, _| {
                        is_shown.set(false);
                        window.refresh();
                    }))
                })
                .child(button("other", &log))
                .into_any_element()
        }
    });
    press(cx, "tab enter");
    cx.run_until_parked();
    press(cx, "tab enter");
    assert_eq!(log.take(), ["other"]);
}

#[gpui::test]
fn a_disabled_or_loading_button_does_not_answer(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, {
        let log = log.clone();
        move |_, _| {
            div()
                .child(button("disabled", &log).disabled(true))
                .child(button("loading", &log).loading(true))
                .child(button("ready", &log))
                .into_any_element()
        }
    });
    press(cx, "tab enter tab enter tab enter");
    let clicks = log.take();
    assert!(!clicks.is_empty());
    assert!(clicks.iter().all(|click| click == "ready"), "{clicks:?}");
}

fn dialog_view(is_open: Rc<Cell<bool>>, log: Log) -> impl Fn(&mut Window, &mut App) -> AnyElement {
    move |_, _| {
        let (opened, cancelled) = (is_open.clone(), is_open.clone());
        let cancel_log = log.clone();
        let dialog = is_open.get().then(|| {
            Dialog::new("dialog", "Delete?", move |window, _| {
                cancel_log.push("cancelled");
                cancelled.set(false);
                window.refresh();
            })
            .without_close_button()
            .action(button("keep", &log))
            .action(button("delete", &log))
        });
        let open_log = log.clone();
        div()
            .child(button("before", &log))
            .child(Button::new("open", "Open").on_click(move |_, window, _| {
                open_log.push("open");
                opened.set(true);
                window.refresh();
            }))
            .children(dialog)
            .into_any_element()
    }
}

#[gpui::test]
fn a_dialog_keeps_the_focus_then_gives_it_back(cx: &mut TestAppContext) {
    let log = Log::default();
    let is_open = Rc::new(Cell::new(false));
    let cx = open(cx, dialog_view(is_open.clone(), log.clone()));
    press(cx, "tab tab enter");
    cx.run_until_parked();
    assert_eq!(log.take(), ["open"]);

    cx.update(|window, cx| window.simulate_next_frame(cx));
    press(cx, "enter");
    assert_eq!(log.take(), ["keep"], "the first action has the focus");

    for _ in 0..5 {
        press(cx, "tab enter");
    }
    let inside = log.take();
    assert_eq!(inside.len(), 5);
    assert!(
        inside.iter().all(|name| name == "keep" || name == "delete"),
        "{inside:?}"
    );

    press(cx, "escape");
    cx.run_until_parked();
    assert!(!is_open.get());
    assert_eq!(log.take(), ["cancelled"]);
    press(cx, "enter");
    assert_eq!(log.take(), ["open"]);
}

#[gpui::test]
fn a_menu_skips_disabled_items_and_closes_on_escape(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            DropdownMenu::new(
                "menu",
                "Actions",
                Button::new("open", "Open"),
                move |_, _| {
                    let item = |name: &'static str| {
                        let log = log.clone();
                        MenuItem::new(name).on_select(move |_, _| log.push(name))
                    };
                    vec![
                        item("rename").into(),
                        item("assign").disabled(true).into(),
                        MenuEntry::Separator,
                        item("delete").into(),
                    ]
                },
            )
            .into_any_element()
        }
    });
    press(cx, "tab enter");
    cx.run_until_parked();
    press(cx, "down enter");
    cx.run_until_parked();
    assert_eq!(log.take(), ["delete"]);

    press(cx, "enter");
    cx.run_until_parked();
    press(cx, "escape");
    cx.run_until_parked();
    assert!(log.take().is_empty());
}

fn text_of(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    input.read_with(cx, |input, _| input.text().to_string())
}

#[gpui::test]
fn a_field_edits_whole_characters_and_undoes(cx: &mut TestAppContext) {
    let input = cx.update(|cx| cx.new(|cx| TextInput::new("Title", cx)));
    let cx = open(cx, {
        let input = input.clone();
        move |_, _| input.clone().into_any_element()
    });
    press(cx, "tab");
    // An accent that is its own character: one press of Backspace removes it with its letter.
    cx.simulate_input("cafe\u{301}");
    assert_eq!(text_of(&input, cx), "cafe\u{301}");
    press(cx, "backspace");
    assert_eq!(text_of(&input, cx), "caf");

    let (select_all, copy, paste, undo) = if cfg!(target_os = "macos") {
        ("cmd-a", "cmd-c", "cmd-v", "cmd-z")
    } else {
        ("ctrl-a", "ctrl-c", "ctrl-v", "ctrl-z")
    };
    press(cx, select_all);
    press(cx, copy);
    press(cx, "right");
    press(cx, paste);
    assert_eq!(text_of(&input, cx), "cafcaf");
    press(cx, undo);
    assert_eq!(text_of(&input, cx), "caf");
}

#[gpui::test]
fn the_palette_filters_runs_and_gives_the_focus_back(cx: &mut TestAppContext) {
    let log = Log::default();
    let palette = Rc::new(RefCell::new(None::<Entity<CommandPalette>>));
    let cx = open(cx, {
        let (log, palette) = (log.clone(), palette.clone());
        move |_, _| {
            div()
                .child(button("before", &log))
                .children(palette.borrow().clone())
                .into_any_element()
        }
    });
    press(cx, "tab");
    let command = |name: &'static str| {
        let log = log.clone();
        Command::new(IconName::File, name, move |_, _| log.push(name))
    };
    let groups = [
        CommandGroup::new("Files", [command("Open file"), command("Close file")]),
        CommandGroup::new("View", [command("Close view")]),
    ];
    cx.update(|window, cx| {
        let opened = CommandPalette::open("Search", groups, window, cx);
        *palette.borrow_mut() = Some(opened);
        window.refresh();
    });
    cx.run_until_parked();
    cx.simulate_input("CLOSE");
    press(cx, "down enter");
    *palette.borrow_mut() = None;
    cx.run_until_parked();
    assert_eq!(log.take(), ["Close view"]);
    press(cx, "enter");
    assert_eq!(log.take(), ["before"]);
}

#[gpui::test]
fn a_list_extends_its_selection_over_disabled_rows(cx: &mut TestAppContext) {
    let selection = Rc::new(Cell::new(None::<RowSelection>));
    let log = Log::default();
    let cx = open(cx, {
        let (selection, log) = (selection.clone(), log.clone());
        move |_, _| {
            let rows =
                (0..4_usize).map(|row| ListRow::new(row, format!("Row {row}")).disabled(row == 1));
            let (selected, log) = (selection.clone(), log.clone());
            List::new("list", "Rows", rows, selection.get())
                .on_select(move |selection, window, _| {
                    selected.set(Some(selection));
                    window.refresh();
                })
                .on_open(move |row, _, _| log.push(row.to_string()))
                .into_any_element()
        }
    });
    press(cx, "tab down");
    assert_eq!(selection.get(), Some(RowSelection::single(0)));
    press(cx, "shift-down");
    assert_eq!(selection.get(), Some(RowSelection { anchor: 0, head: 2 }));
    press(cx, "enter");
    assert_eq!(log.take(), ["2"]);
    press(cx, "up");
    assert_eq!(selection.get(), Some(RowSelection::single(0)));
}

#[gpui::test]
fn a_picked_card_keeps_the_focus_across_columns(cx: &mut TestAppContext) {
    let stage = Rc::new(Cell::new(0_usize));
    let log = Log::default();
    let cx = open(cx, {
        let (stage, log) = (stage.clone(), log.clone());
        move |_, _| {
            let columns = (0..3_usize).map(|index| {
                let column = BoardColumn::new(index, format!("Column {index}"), 0);
                if index != stage.get() {
                    return column;
                }
                let (stage, log) = (stage.clone(), log.clone());
                column.child(
                    Card::new("card", "Card")
                        .on_click(move |_, _, _| log.push("opened"))
                        .on_move(move |direction, window, _| {
                            match direction {
                                MoveDirection::Right => stage.set(stage.get() + 1),
                                MoveDirection::Left => stage.set(stage.get() - 1),
                                MoveDirection::Up | MoveDirection::Down => {}
                            }
                            window.refresh();
                        }),
                )
            });
            div()
                .flex()
                .children(columns.collect::<Vec<_>>())
                .into_any_element()
        }
    });
    press(cx, "tab right");
    assert_eq!(stage.get(), 0, "a card that is not picked does not move");
    press(cx, "space right");
    cx.run_until_parked();
    press(cx, "right");
    cx.run_until_parked();
    assert_eq!(stage.get(), 2);
    press(cx, "space left");
    assert_eq!(stage.get(), 2, "a dropped card does not move");
    assert!(log.take().is_empty(), "Space does not open the card");
    press(cx, "enter");
    assert_eq!(log.take(), ["opened"]);
}
