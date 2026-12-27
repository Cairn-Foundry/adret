//! Every component of Adret, in a real window.
//!
//! `cargo run --example gallery` opens the window.
//! `cargo run --example gallery -- --snapshot <dir>` renders each page to a PNG instead.
//! A word after the directory only renders the files that have it in their name, such as `dark`.

mod pages;
mod samples;
mod snapshot;

use adret::prelude::*;
use gpui::{
    App, AppContext, Context, DismissEvent, Entity, IntoElement, Render, Subscription, Window,
    prelude::*,
};

use pages::{Page, State};

pub struct Gallery {
    page: Page,
    state: State,
    is_sidebar_collapsed: bool,
    palette: Option<(Entity<CommandPalette>, Subscription)>,
    lights: Vec<Light>,
}

impl Gallery {
    pub fn new(page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            page,
            state: State::new(window, cx),
            is_sidebar_collapsed: false,
            palette: None,
            lights: Light::built_in()
                .into_iter()
                .chain([custom_light()])
                .collect(),
        }
    }

    fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        let gallery = cx.entity();
        let pages = Page::ALL.map(|page| {
            let gallery = gallery.clone();
            Command::new(page.icon(), page.title(), move |_, cx| {
                gallery.update(cx, |gallery, cx| gallery.go_to(page, cx));
            })
        });
        let tickets = pages::TICKETS.iter().map(|ticket| {
            Command::new(IconName::File, ticket.title, |_, _| {})
                .stage(StageMark::new(ticket.stage))
                .reference(ticket.reference)
        });
        let theme = Command::new(IconName::Glass, "Toggle the theme", |_, cx| {
            Theme::set_mode(cx.theme().mode.toggled(), cx);
        });
        let palette = CommandPalette::open(
            "Search or run a command",
            [
                CommandGroup::new("Tickets", tickets),
                CommandGroup::new("Commands", pages.into_iter().chain([theme])),
            ],
            window,
            cx,
        );
        let dismissal = cx.subscribe(&palette, |gallery, _, _: &DismissEvent, cx| {
            gallery.palette = None;
            cx.notify();
        });
        self.palette = Some((palette, dismissal));
        cx.notify();
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> TitleBar {
        let theme = cx.theme();
        let is_light = theme.mode == Mode::Light;
        let is_opaque = theme.glass_mode == Glass::Opaque;
        TitleBar::new()
            .brand(StageMark::new(4).on_glass(), "Adret")
            .start(
                IconButton::new("sidebar", IconName::Sidebar, "Toggle the sidebar")
                    .toggled(!self.is_sidebar_collapsed)
                    .on_glass()
                    .on_click(cx.listener(|gallery, _, _, cx| {
                        gallery.is_sidebar_collapsed = !gallery.is_sidebar_collapsed;
                        cx.notify();
                    })),
            )
            .center(
                SearchTrigger::new("search", "Search or run a command")
                    .keys(KeyCaps::chord("K"))
                    .on_click(cx.listener(|gallery, _, window, cx| {
                        gallery.open_palette(window, cx);
                    })),
            )
            .end(
                SegmentedControl::new("glass", "Glass", ["Smoke", "Opaque"], is_opaque.into())
                    .on_glass()
                    .on_change(|index, _, cx| {
                        Theme::set_glass([Glass::Smoke, Glass::Opaque][index], cx);
                    }),
            )
            .end(
                SegmentedControl::new("mode", "Theme", ["Dark", "Light"], is_light.into())
                    .on_glass()
                    .on_change(|index, _, cx| {
                        Theme::set_mode([Mode::Dark, Mode::Light][index], cx);
                    }),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let current = cx.theme().light_source.name.clone();
        let pages = Page::ALL.map(|page| {
            NavItem::new(page.title(), page.icon(), page.title())
                .current(page == self.page)
                .on_click(cx.listener(move |gallery, _, _, cx| gallery.go_to(page, cx)))
        });
        let lights = self.lights.iter().cloned().map(|light| {
            let name = light.name.clone();
            NavItem::new(name.clone(), IconName::Swatch, name.clone())
                .note(if name == current { "Lit" } else { "" })
                .on_click(move |_, _, cx| Theme::set_light(light.clone(), cx))
        });
        Sidebar::new("Gallery")
            .collapsed(self.is_sidebar_collapsed)
            .section(NavSection::new(pages).title("Components"))
            .footer(NavSection::new(lights).title("Light"))
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.state.render(self.page, window, cx);
        let shell = Shell::new(content)
            .title_bar(self.title_bar(cx))
            .sidebar(self.sidebar(cx));
        let shell = match self.page {
            Page::Editor => shell.status_bar(
                StatusBar::new()
                    .start(StatusItem::new("branch", "main").icon(IconName::Branch))
                    .start(StatusItem::new("problems", "No problems").icon(IconName::Success))
                    .end(StatusItem::new("position", "Ln 18, Col 9")),
            ),
            page => shell.header(self.state.header(page, cx)),
        };
        gpui::div()
            .size_full()
            .on_key_down(
                cx.listener(|gallery, event: &gpui::KeyDownEvent, window, cx| {
                    let stroke = &event.keystroke;
                    if stroke.key == "k" && stroke.modifiers.secondary(cx) {
                        gallery.open_palette(window, cx);
                    }
                }),
            )
            .child(shell)
            .children(self.palette.as_ref().map(|(palette, _)| palette.clone()))
    }
}

/// A light made from a brand colour, as an application would do it.
fn custom_light() -> Light {
    Light::from_color("Ocean", gpui::rgb(0x2563eb))
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() == Some("--snapshot") {
        let directory = arguments.next().expect("--snapshot takes a directory");
        let filter = arguments.next().unwrap_or_default();
        snapshot::render_all(directory.as_ref(), &filter)
            .expect("the snapshots could not be rendered");
        return;
    }
    gpui_platform::application().run(|cx: &mut App| {
        adret::init(cx, Config::new()).expect("the embedded fonts could not be loaded");
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = adret::window_options("Adret", cx);
        cx.open_window(options, |window, cx| {
            cx.new(|cx| Gallery::new(Page::Board, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
