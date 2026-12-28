//! Adret, a design system for GPUI applications.
//!
//! Call [`init`] once, then build the interface with the elements of [`prelude`]:
//!
//! ```no_run
//! use adret::prelude::*;
//! use gpui::{App, Context, IntoElement, Render, Window, prelude::*};
//!
//! struct Home;
//!
//! impl Render for Home {
//!     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
//!         Button::new("create", "Create").variant(ButtonVariant::Primary)
//!     }
//! }
//!
//! fn start(cx: &mut App) -> gpui::Result<()> {
//!     adret::init(cx, Config::new().light(Light::spruce()))?;
//!     let options = adret::window_options("Example", cx);
//!     cx.open_window(options, |_, cx| cx.new(|_| Home)).detach_and_log_err(cx);
//!     Ok(())
//! }
//! ```
//!
//! [`Config`] holds what changes from one application to another: the light, the colours, the
//! fonts and the words.

pub mod components;
mod config;
pub mod icon;
pub mod labels;
pub mod light;
pub mod metrics;
pub mod prelude;
pub mod surface;
mod text_buffer;
pub mod theme;
pub mod typography;

pub use components::window::window_options;
pub use config::Config;

use gpui::{App, KeyBinding, Result, actions};

use theme::Theme;

actions!(adret, [FocusNext, FocusPrevious]);

/// The key context in which Tab moves the focus. Set by the shell and by dialogs.
pub(crate) const FOCUS_CONTEXT: &str = "Adret";

/// Load the fonts, set the theme and bind the keys. Call it once, before opening a window.
///
/// # Errors
///
/// Fails when the platform rejects a font file. The rest is ready even then: an application can
/// report the error and go on with the fonts of the system.
pub fn init(cx: &mut App, config: Config) -> Result<()> {
    cx.set_global(config.labels);
    cx.set_global(config.colors);
    cx.set_global(config.week_start);
    Theme::new(config.mode, config.light, config.glass).activate(cx);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some(FOCUS_CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(FOCUS_CONTEXT)),
    ]);
    components::text_input::bind_keys(cx);
    config.fonts.load(cx)
}
