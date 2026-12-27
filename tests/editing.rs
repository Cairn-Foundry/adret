//! Fields, pickers and panels, driven from the keyboard.

mod support;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adret::prelude::*;
use gpui::{
    AppContext, Entity, IntoElement, TestAppContext, VisualTestContext, div, prelude::*, px,
};
use support::{Log, init, press, show};

fn text_of(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    input.read_with(cx, |input, _| input.text().to_string())
}

/// Show a field that has the focus.
fn focused_input(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut gpui::Context<TextInput>) -> TextInput,
) -> (Entity<TextInput>, &mut VisualTestContext) {
    init(cx);
    let input = cx.update(|cx| cx.new(build));
    let shown = input.clone();
    let cx = show(cx, move |_, _| shown.clone().into_any_element());
    press(cx, "tab");
    (input, cx)
}

fn logged(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> Log {
    let log = Log::default();
    let events = log.clone();
    cx.update(|_, cx| {
        cx.subscribe(input, move |_, event: &InputEvent, _| {
            if *event == InputEvent::Submitted {
                events.push("submitted");
            }
        })
        .detach();
    });
    log
}

#[gpui::test]
fn enter_submits_a_line_without_changing_it(cx: &mut TestAppContext) {
    let (input, cx) = focused_input(cx, |cx| TextInput::new("Name", cx));
    let log = logged(&input, cx);
    cx.simulate_input("Jane");
    press(cx, "enter");
    assert_eq!(log.take(), ["submitted"]);
    assert_eq!(text_of(&input, cx), "Jane");
}

#[gpui::test]
fn an_inline_edit_saves_gives_up_and_restores(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let edit = cx.update(|cx| cx.new(|cx| InlineEdit::new("Title", "Draft", cx)));
    cx.update(|cx| {
        let log = log.clone();
        cx.subscribe(&edit, move |_, InlineEditEvent(text), _| {
            log.push(text.to_string());
        })
        .detach();
    });
    let shown = edit.clone();
    let cx = show(cx, move |_, _| {
        div()
            .child(shown.clone())
            .child(Button::new("next", "Next"))
            .into_any_element()
    });
    // Leaving a field is only reported in the active window.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    press(cx, "tab enter");
    cx.simulate_input("Other");
    press(cx, "escape");
    assert!(log.take().is_empty(), "Escape gives up");

    press(cx, "enter");
    cx.simulate_input("Final");
    press(cx, "enter");
    assert_eq!(log.take(), ["Final"], "Enter saves once, not again on blur");

    press(cx, "enter");
    cx.simulate_input("Left");
    press(cx, "tab");
    assert_eq!(log.take(), ["Left"], "leaving the field saves");

    press(cx, "shift-tab enter backspace enter");
    assert!(log.take().is_empty(), "an empty text is not a new value");

    edit.update(cx, |edit, cx| edit.reject("Already used", cx));
    let text = edit.read_with(cx, |edit, _| edit.text().to_string());
    assert_eq!(text, "Final");
}

#[gpui::test]
fn a_password_is_neither_copied_nor_cut_until_revealed(cx: &mut TestAppContext) {
    let (input, cx) = focused_input(cx, |cx| TextInput::password("Password", cx));
    cx.simulate_input("s\u{e9}same 1");
    let (all, copy, cut) = if cfg!(target_os = "macos") {
        ("cmd-a", "cmd-c", "cmd-x")
    } else {
        ("ctrl-a", "ctrl-c", "ctrl-x")
    };
    press(cx, all);
    press(cx, copy);
    press(cx, cut);
    assert_eq!(text_of(&input, cx), "s\u{e9}same 1");
    assert!(cx.read_from_clipboard().is_none());

    press(cx, "right backspace");
    assert_eq!(text_of(&input, cx), "s\u{e9}same ");

    // The button that reveals comes next in the tab order.
    press(cx, "tab enter shift-tab");
    press(cx, all);
    press(cx, copy);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("s\u{e9}same "));
}

#[gpui::test]
fn a_number_steps_within_its_range(cx: &mut TestAppContext) {
    let (input, cx) = focused_input(cx, |cx| {
        TextInput::number("Size", cx)
            .value("1.5")
            .range(0., 2.)
            .step(0.25)
    });
    let number = |cx: &mut VisualTestContext| input.read_with(cx, |input, _| input.number_value());
    press(cx, "up");
    assert_eq!(text_of(&input, cx), "1.75");
    press(cx, "up up");
    assert_eq!(number(cx), Some(2.));
    cx.simulate_input("x9");
    assert_eq!(text_of(&input, cx), "2.009", "a letter is ignored");
    assert_eq!(number(cx), None, "out of the range");
}

#[gpui::test]
fn a_message_is_sent_by_enter_and_grows_by_shift_enter(cx: &mut TestAppContext) {
    let (input, cx) = focused_input(cx, |cx| {
        TextInput::area("Message", 1, cx)
            .max_rows(4)
            .submit_on_enter()
    });
    let log = logged(&input, cx);
    cx.simulate_input("one");
    press(cx, "shift-enter");
    cx.simulate_input("two");
    assert!(log.take().is_empty());
    press(cx, "enter");
    assert_eq!(log.take(), ["submitted"]);
    assert_eq!(text_of(&input, cx), "one\ntwo");
}

#[gpui::test]
fn a_colour_is_typed_or_picked_with_the_arrows(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let picker = cx.update(|cx| {
        let swatches = [
            ColorSwatch::new("Red", gpui::rgb(0xff0000)),
            ColorSwatch::new("Blue", gpui::rgb(0x0000ff)),
        ];
        cx.new(|cx| ColorPicker::new("Colour", swatches, cx))
    });
    cx.update(|cx| {
        let log = log.clone();
        cx.subscribe(&picker, move |_, ColorEvent(color), _| {
            log.push(format!("{:x}", u32::from(*color) >> 8));
        })
        .detach();
    });
    let shown = picker.clone();
    let cx = show(cx, move |_, _| shown.clone().into_any_element());
    press(cx, "tab right right");
    assert_eq!(log.take(), ["ff0000", "ff"]);

    press(cx, "tab");
    press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        },
    );
    cx.simulate_input("nope");
    press(cx, "enter");
    assert!(log.take().is_empty(), "an unreadable colour is not chosen");
    press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        },
    );
    cx.simulate_input("4ad");
    press(cx, "enter");
    assert_eq!(log.take(), ["44aadd"]);
}

#[gpui::test]
fn a_date_is_chosen_within_its_limits(cx: &mut TestAppContext) {
    init(cx);
    let day = |day| Date::new(2024, 2, day).expect("a day that exists");
    let log = Log::default();
    let picker = cx.update(|cx| {
        cx.new(|cx| {
            DatePicker::new("Due date", cx)
                .selected(day(27))
                .limits(day(10), Date::new(2024, 3, 2))
        })
    });
    cx.update(|cx| {
        let log = log.clone();
        cx.subscribe(&picker, move |_, DateEvent(date), cx| {
            log.push(date.map_or("none".into(), |date| date.format(cx).to_string()));
        })
        .detach();
    });
    let shown = picker.clone();
    let cx = show(cx, move |_, _| shown.clone().into_any_element());
    press(cx, "tab enter right right right enter");
    assert_eq!(log.take(), ["March 1, 2024"], "across a leap day");
    // The focus is back on the field, so Enter opens the calendar again.
    press(cx, "enter pagedown enter");
    assert_eq!(log.take(), ["March 2, 2024"], "stopped at the last day");
    press(cx, "enter pageup pageup escape");
    assert!(log.take().is_empty(), "Escape changes nothing");
}

#[gpui::test]
fn a_panel_is_resized_by_the_arrows_within_its_limits(cx: &mut TestAppContext) {
    init(cx);
    let width = Rc::new(Cell::new(px(200.)));
    let cx = show(cx, {
        let width = width.clone();
        move |_, _| {
            let width = width.clone();
            SplitView::new("split", "Files", width.get(), div(), div())
                .limits(px(190.), px(300.))
                .on_resize(move |size, window, _| {
                    width.set(size);
                    window.refresh();
                })
                .into_any_element()
        }
    });
    press(cx, "tab right");
    let wider = width.get();
    assert!(wider > px(200.));
    press(cx, "left left left left");
    assert_eq!(width.get(), px(190.));
}

#[gpui::test]
fn a_row_keeps_the_focus_while_it_moves(cx: &mut TestAppContext) {
    init(cx);
    let items = Rc::new(RefCell::new(vec!["a", "b", "c"]));
    let cx = show(cx, {
        let items = items.clone();
        move |_, _| {
            let rows: Vec<_> = items
                .borrow()
                .iter()
                .map(|item| ReorderableRow::new(*item, *item, div().child(*item)))
                .collect();
            let items = items.clone();
            ReorderableList::new("list", "Steps", rows, move |moved, window, _| {
                moved.apply(&mut items.borrow_mut());
                window.refresh();
            })
            .into_any_element()
        }
    });
    press(cx, "tab down down down");
    assert_eq!(*items.borrow(), ["b", "c", "a"]);
    press(cx, "up");
    assert_eq!(*items.borrow(), ["b", "a", "c"]);
}
