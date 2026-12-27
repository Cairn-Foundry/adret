//! What the tests that drive a window share.

use std::{cell::RefCell, rc::Rc};

use adret::prelude::*;
use gpui::{
    AnyElement, App, Context, IntoElement, KeyUpEvent, Keystroke, OperatingSystem, Render,
    TestAppContext, VisualTestContext, Window,
};

type View = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Host(View);

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Shell::new((self.0)(window, cx))
    }
}

/// What the components reported, in order.
#[derive(Clone, Default)]
pub struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    pub fn push(&self, entry: impl Into<String>) {
        self.0.borrow_mut().push(entry.into());
    }

    pub fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

pub fn init(cx: &mut TestAppContext) {
    cx.update(|cx| adret::init(cx, Config::new()))
        .expect("the fonts load");
}

/// Show a view in a window, once [`init`] was called.
pub fn show(
    cx: &mut TestAppContext,
    view: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.add_window_view(|_, _| Host(Box::new(view))).1
}

/// Press and release each key: a button answers to the release.
pub fn press(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        let keystroke = Keystroke::parse_with_os(key, OperatingSystem::Mac).expect("a valid key");
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.run_until_parked();
    }
}
