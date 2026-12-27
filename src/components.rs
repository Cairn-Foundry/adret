//! The components of the system.

pub mod agent;
pub mod banner;
pub mod button;
pub mod card;
pub mod chat;
pub mod chips;
pub mod choice;
pub mod code;
pub mod collapsible;
pub mod color_picker;
pub mod comment;
pub mod copy_button;
pub mod date_picker;
pub mod dialog;
pub mod inline_edit;
pub mod key_caps;
pub mod label;
pub mod link;
pub mod list;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod menu;
pub mod navigation;
pub mod palette;
pub mod reorder;
mod roving;
pub mod select;
pub mod settings;
pub mod shortcut_recorder;
pub mod skeleton;
pub mod split;
pub mod stats;
pub mod status;
pub mod tab_strip;
pub mod text_input;
pub mod toast;
pub mod tooltip;
pub mod tree;
pub mod window;

use std::rc::Rc;

use gpui::{App, ClickEvent, Window};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// Receives a value: the new state of a control, or the index of an item.
type ValueHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;
