//! Renders the gallery without a window, to check it by eye or to compare two versions.

use std::{error::Error, path::Path, sync::Arc, time::Duration};

use adret::prelude::*;
use gpui::{
    AppContext, HeadlessAppContext, InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, point, px, size as gpui_size,
};

use crate::{Gallery, pages::Page};

const WIDTH: f32 = 1240.;
const HEIGHT: f32 = 820.;
/// For the pages that scroll at the usual height.
const TALL_HEIGHT: f32 = 1160.;

/// What a click opens, and where to click in a window of the size above.
const CLICKS: [(&str, Page, Point<Pixels>); 11] = [
    ("calendar", Page::Fields, point(px(988.), px(212.))),
    ("inline-edit", Page::Fields, point(px(340.), px(697.))),
    ("split-button", Page::Figures, point(px(823.), px(373.))),
    ("person", Page::Figures, point(px(769.), px(448.))),
    ("palette", Page::Board, point(px(627.), px(22.))),
    ("menu", Page::Floating, point(px(308.), px(222.))),
    ("popover", Page::Floating, point(px(320.), px(304.))),
    ("dialog", Page::Floating, point(px(313.), px(384.))),
    ("deletion", Page::Floating, point(px(417.), px(384.))),
    ("toast", Page::Floating, point(px(1168.), px(220.))),
    ("select", Page::Inputs, point(px(987.), px(212.))),
];

/// Render the files whose name contains `filter`, such as `dark` or `board`.
pub fn render_all(directory: &Path, filter: &str) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(directory)?;
    for mode in [Mode::Dark, Mode::Light] {
        let pages = Page::ALL.map(|page| (page.title().to_owned(), page, None));
        let clicks = CLICKS.map(|(name, page, at)| (format!("open-{name}"), page, Some(at)));
        for (name, page, click) in pages.into_iter().chain(clicks) {
            let name = format!("{name}-{mode:?}.png").to_lowercase();
            if name.contains(filter) {
                render(page, mode, click, &directory.join(name))?;
            }
        }
    }
    Ok(())
}

fn render(
    page: Page,
    mode: Mode,
    click: Option<Point<Pixels>>,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let light = match page {
        Page::Agents => Light::ember(),
        Page::Editor => Light::heather(),
        Page::Data => Light::lichen(),
        Page::Inputs => crate::custom_light(),
        _ => Light::spruce(),
    };
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.update(|cx| adret::init(cx, Config::new().light(light).mode(mode)))?;
    let height = match page {
        Page::Collections | Page::Conversation => TALL_HEIGHT,
        _ => HEIGHT,
    };
    let window = cx.open_window(gpui_size(px(WIDTH), px(height)), |window, cx| {
        cx.new(|cx| Gallery::new(page, window, cx))
    })?;
    cx.run_until_parked();
    if let Some(position) = click {
        cx.update_window(window.into(), |_, window, cx| {
            let down = MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count: 1,
                ..MouseDownEvent::default()
            };
            let up = MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count: 1,
                ..MouseUpEvent::default()
            };
            window.dispatch_event(down.to_platform_input(), cx);
            window.dispatch_event(up.to_platform_input(), cx);
        })?;
        cx.run_until_parked();
        // A dialog focuses its first control on the frame that follows.
        cx.update_window(window.into(), |_, window, cx| {
            window.simulate_next_frame(cx);
        })?;
        cx.run_until_parked();
    }
    cx.advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.capture_screenshot(window.into())?.save(path)?;
    println!("{}", path.display());
    Ok(())
}
