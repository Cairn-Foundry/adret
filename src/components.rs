//! The components of the system.

pub mod agent;
pub mod button;
pub mod card;
pub mod choice;
pub mod code;
pub mod dialog;
pub mod key_caps;
pub mod label;
pub mod list;
pub mod menu;
pub mod navigation;
pub mod palette;
mod roving;
pub mod select;
pub mod skeleton;
pub mod status;
pub mod text_input;
pub mod toast;
pub mod tooltip;
pub mod window;

use std::rc::Rc;

use gpui::{App, ClickEvent, Window};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// Receives a value: the new state of a control, or the index of an item.
type ValueHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;
