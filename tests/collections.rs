//! Menus, tabs and lists, driven from the keyboard and the mouse.

mod support;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adret::prelude::*;
use gpui::{AppContext, IntoElement, TestAppContext, div, prelude::*, px};
use support::{Log, init, press, show};

#[gpui::test]
fn a_submenu_runs_its_action_and_closes_the_whole_menu(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let cx = show(cx, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            DropdownMenu::new(
                "menu",
                "Actions",
                Button::new("open", "Open"),
                move |_, _| {
                    let (first, inner) = (log.clone(), log.clone());
                    vec![
                        MenuItem::new("Rename")
                            .on_select(move |_, _| first.push("rename"))
                            .into(),
                        MenuItem::new("Move to")
                            .submenu(move |_, _| {
                                ["Inbox", "Archive"]
                                    .map(|name| {
                                        let log = inner.clone();
                                        MenuItem::new(name)
                                            .on_select(move |_, _| log.push(name))
                                            .into()
                                    })
                                    .into()
                            })
                            .into(),
                    ]
                },
            )
            .into_any_element()
        }
    });
    // Left comes back to the first menu, where the arrows still work.
    press(cx, "tab enter down right left up enter");
    assert_eq!(log.take(), ["rename"]);
    press(cx, "enter down right down enter");
    assert_eq!(log.take(), ["Archive"]);
    // Both menus are closed and the button has the focus: Enter opens the first one again.
    press(cx, "enter enter");
    assert_eq!(log.take(), ["rename"]);
}

#[gpui::test]
fn a_menu_of_options_stays_open_and_shows_the_new_state(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let is_on = Rc::new(Cell::new(false));
    let cx = show(cx, {
        let (log, is_on) = (log.clone(), is_on.clone());
        move |_, _| {
            let (log, is_on) = (log.clone(), is_on.clone());
            DropdownMenu::new(
                "menu",
                "Columns",
                Button::new("open", "Open"),
                move |_, _| {
                    log.push(format!("built {}", is_on.get()));
                    let is_on = is_on.clone();
                    vec![
                        MenuItem::new("Date")
                            .checked(is_on.get())
                            .keeps_open()
                            .on_select(move |_, _| is_on.set(!is_on.get()))
                            .into(),
                    ]
                },
            )
            .into_any_element()
        }
    });
    press(cx, "tab enter enter enter");
    assert_eq!(log.take(), ["built false", "built true", "built false"]);
}

#[gpui::test]
fn a_combobox_collects_several_options(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let picker = cx.update(|cx| {
        cx.new(|cx| Combobox::new("Labels", ["red", "green", "blue"], cx).multiple(["blue"]))
    });
    cx.update(|cx| {
        let log = log.clone();
        cx.subscribe(&picker, move |_, event: &ComboboxEvent, _| {
            log.push(match event {
                ComboboxEvent::Chosen(name) => format!("+{name}"),
                ComboboxEvent::Removed(name) => format!("-{name}"),
                ComboboxEvent::Created(name) => format!("*{name}"),
            });
        })
        .detach();
    });
    let shown = picker.clone();
    let cx = show(cx, move |_, _| shown.clone().into_any_element());
    // The tag that is already there comes first in the tab order.
    press(cx, "tab tab down enter down enter");
    assert_eq!(log.take(), ["+red", "+green"], "the list stays open");
    press(cx, "enter");
    assert_eq!(log.take(), ["-green"], "a chosen option is taken out");
    cx.simulate_input("x");
    press(cx, "backspace");
    assert!(log.take().is_empty(), "Backspace first erases the text");
    press(cx, "backspace");
    assert_eq!(log.take(), ["-red"]);
}

fn strip(
    names: Rc<RefCell<Vec<&'static str>>>,
    selected: Rc<Cell<usize>>,
) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyElement {
    move |_, _| {
        let tabs: Vec<_> = names
            .borrow()
            .iter()
            .map(|name| StripTab::new(*name, *name).pinned(*name == "pinned"))
            .collect();
        let (changed, closed, moved) = (selected.clone(), names.clone(), names.clone());
        let followed = selected.clone();
        TabStrip::new("tabs", "Files", tabs, selected.get())
            .on_change(move |index, window, _| {
                changed.set(index);
                window.refresh();
            })
            .on_close(move |index, window, _| {
                closed.borrow_mut().remove(index);
                window.refresh();
            })
            .on_move(move |item, window, _| {
                item.apply(&mut moved.borrow_mut());
                followed.set(item.to);
                window.refresh();
            })
            .into_any_element()
    }
}

#[gpui::test]
fn tabs_are_chosen_moved_and_closed_from_the_keyboard(cx: &mut TestAppContext) {
    init(cx);
    let names = Rc::new(RefCell::new(vec!["pinned", "b", "c"]));
    let selected = Rc::new(Cell::new(0));
    let cx = show(cx, strip(names.clone(), selected.clone()));
    press(cx, "tab delete");
    assert_eq!(names.borrow().len(), 3, "a pinned tab does not close");
    press(cx, "right alt-right alt-right");
    assert_eq!(*names.borrow(), ["pinned", "c", "b"]);
    assert_eq!(selected.get(), 2);
    press(cx, "left delete");
    assert_eq!(*names.borrow(), ["pinned", "b"]);
}

#[gpui::test]
fn a_long_list_builds_few_rows_and_skips_disabled_ones(cx: &mut TestAppContext) {
    init(cx);
    let selection = Rc::new(Cell::new(None::<RowSelection>));
    let built = Rc::new(Cell::new(0_usize));
    let cx = show(cx, {
        let (selection, built) = (selection.clone(), built.clone());
        move |_, _| {
            let (selected, built) = (selection.clone(), built.clone());
            let list = VirtualList::new(
                "list",
                "Rows",
                10_000,
                selection.get(),
                move |index, _, _| {
                    built.set(built.get() + 1);
                    ListRow::new(index, format!("Row {index}")).disabled(index == 1)
                },
            )
            .on_select(move |selection, window, _| {
                selected.set(Some(selection));
                window.refresh();
            });
            div().w(px(300.)).h(px(200.)).child(list).into_any_element()
        }
    });
    let first_frames = built.get();
    assert!((1..1_000).contains(&first_frames), "{first_frames} rows");
    press(cx, "tab down down");
    assert_eq!(selection.get(), Some(RowSelection::single(2)));
    press(cx, "end");
    assert_eq!(selection.get(), Some(RowSelection::single(9_999)));
}

#[gpui::test]
fn the_action_of_a_selected_row_is_reached_with_tab(cx: &mut TestAppContext) {
    init(cx);
    let log = Log::default();
    let cx = show(cx, {
        let log = log.clone();
        move |_, _| {
            let rows = (0..2_usize).map(|index| {
                let log = log.clone();
                ListRow::new(index, format!("Row {index}")).action(
                    IconButton::new("archive", IconName::Close, "Archive")
                        .on_click(move |_, _, _| log.push(format!("archive {index}"))),
                )
            });
            let selected = log.clone();
            List::new("list", "Rows", rows, Some(RowSelection::single(1)))
                .on_select(move |_, _, _| selected.push("selected"))
                .into_any_element()
        }
    });
    press(cx, "tab tab enter");
    assert_eq!(log.take(), ["archive 1"]);
}
