//! The tree, the conversation, the chips and the shortcuts, driven from the keyboard.

mod support;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adret::prelude::*;
use gpui::{
    AppContext, ElementId, IntoElement, Keystroke, OperatingSystem, TestAppContext, div, prelude::*,
};
use support::{Log, init, press, show};

#[gpui::test]
fn the_arrows_walk_through_a_tree_and_fold_it(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let is_open = Rc::new(Cell::new(false));
    let selected = Rc::new(RefCell::new(None::<ElementId>));
    let cx = show(cx, {
        let (log, is_open, selected) = (log.clone(), is_open.clone(), selected.clone());
        move |_, _| {
            let files = [
                TreeNode::new("a", "a").disabled(true),
                TreeNode::new("b", "b"),
            ];
            let nodes = [
                TreeNode::new("folder", "folder").children(is_open.get(), files),
                TreeNode::new("last", "last"),
            ];
            let (log, is_open, chosen) = (log.clone(), is_open.clone(), selected.clone());
            Tree::new("tree", "Files", nodes, selected.borrow().clone())
                .on_select(move |id, window, _| {
                    *chosen.borrow_mut() = Some(id);
                    window.refresh();
                })
                .on_toggle(move |_, must_open, window, _| {
                    is_open.set(must_open);
                    window.refresh();
                })
                .on_open(move |id, _, _| log.push(id.to_string()))
                .into_any_element()
        }
    });
    let current = || selected.borrow().clone();
    press(cx, "tab down down");
    assert_eq!(current(), Some("last".into()), "a closed branch is skipped");
    press(cx, "up right");
    assert!(is_open.get());
    press(cx, "down");
    assert_eq!(current(), Some("b".into()), "a disabled item is skipped");
    press(cx, "enter");
    assert_eq!(log.take(), ["b"]);
    press(cx, "left");
    assert_eq!(current(), Some("folder".into()), "left goes to the parent");
    press(cx, "left");
    assert!(!is_open.get());
}

#[gpui::test]
fn a_message_is_sent_once_and_never_during_an_answer(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let is_running = Rc::new(Cell::new(false));
    let input = cx.update(|cx| cx.new(|cx| TextInput::composer("Message", cx)));
    let cx = show(cx, {
        let (log, is_running, input) = (log.clone(), is_running.clone(), input.clone());
        move |_, _| {
            let log = log.clone();
            Composer::new("composer", &input)
                .running(is_running.get())
                .on_send(move |text, _, _| log.push(text.to_string()))
                .into_any_element()
        }
    });
    press(cx, "tab");
    cx.simulate_input("one");
    press(cx, "shift-enter");
    cx.simulate_input("two");
    press(cx, "enter enter");
    assert_eq!(log.take(), ["one\ntwo"], "an empty message is not sent");

    is_running.set(true);
    cx.update(|window, _| window.refresh());
    cx.simulate_input("next");
    press(cx, "enter");
    assert!(log.take().is_empty());
    let kept = input.read_with(cx, |input, _| input.text().to_string());
    assert_eq!(kept, "next", "the draft waits for the end of the answer");
}

#[gpui::test]
fn chips_are_turned_on_one_by_one(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let cx = show(cx, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            let options = [
                ChoiceOption::new("a"),
                ChoiceOption::new("b").disabled(true),
                ChoiceOption::new("c"),
            ];
            ToggleChips::new("chips", "Filters", options, [0])
                .on_toggle(move |index, _, _| log.push(index.to_string()))
                .into_any_element()
        }
    });
    press(cx, "tab space right");
    assert_eq!(log.take(), ["0"], "moving does not turn anything on");
    press(cx, "enter");
    assert_eq!(log.take(), ["2"]);
}

#[gpui::test]
fn a_recorder_takes_the_keys_before_the_application(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let recorder = cx.update(|cx| cx.new(|cx| ShortcutRecorder::new("Search", cx)));
    cx.update(|cx| {
        let log = log.clone();
        cx.subscribe(&recorder, move |_, event: &ShortcutEvent, _| {
            log.push(match &event.0 {
                Some(keystroke) => keystroke.unparse(OperatingSystem::Mac),
                None => "none".to_owned(),
            });
        })
        .detach();
    });
    let cx = show(cx, {
        let (log, recorder) = (log.clone(), recorder.clone());
        move |_, _| {
            let log = log.clone();
            div()
                .on_key_down(move |event, _, _| log.push(format!("app {}", event.keystroke.key)))
                .child(recorder.clone())
                .into_any_element()
        }
    });
    press(cx, "tab enter");
    log.take();
    press(cx, "k");
    assert!(log.take().is_empty(), "a letter alone is refused, and kept");
    press(cx, "ctrl-alt-k");
    assert_eq!(log.take(), ["ctrl-alt-k"]);

    press(cx, "enter");
    log.take();
    press(cx, "escape");
    assert!(log.take().is_empty(), "Escape keeps the shortcut");
    let kept = recorder.read_with(cx, |recorder, _| recorder.keystroke().cloned());
    assert_eq!(
        kept.map(|keystroke| keystroke.modifiers),
        Keystroke::parse("ctrl-alt-k").ok().map(|k| k.modifiers)
    );

    press(cx, "enter");
    log.take();
    press(cx, "backspace");
    assert_eq!(log.take(), ["none"]);
    press(cx, "x");
    assert_eq!(log.take(), ["app x"], "the keys are free again");
}

#[cfg(feature = "markdown")]
#[gpui::test]
fn the_links_of_a_text_are_reached_with_tab(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let cx = show(cx, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            Markdown::new("text", "A [first](one) then a [second](two).")
                .on_link(move |url, _, _| log.push(url.to_string()))
                .into_any_element()
        }
    });
    press(cx, "tab enter tab enter");
    assert_eq!(log.take(), ["one", "two"]);
}
