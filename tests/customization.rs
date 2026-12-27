//! What an application chooses at setup must hold while the user changes the theme.

use adret::prelude::*;
use gpui::{Hsla, TestAppContext, rgb};

const SHEET: u32 = 0x101418;

fn sheet() -> Hsla {
    rgb(SHEET).into()
}

/// One test for the whole setup: the fonts are global to the process.
#[gpui::test]
fn the_choices_of_an_application_survive_theme_changes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let config = Config::new()
            .light(Light::ember())
            .mode(Mode::Light)
            .glass(Glass::Opaque)
            .fonts(Fonts::default().ui("Helvetica"))
            .labels(Labels {
                close: "Fermer".into(),
                ..Labels::default()
            })
            .colors(|theme| {
                if theme.mode == Mode::Dark {
                    theme.surface.sheet = sheet();
                }
            });
        adret::init(cx, config).expect("the fonts load");

        assert_eq!(cx.theme().mode, Mode::Light);
        assert_eq!(cx.theme().glass_mode, Glass::Opaque);
        assert_ne!(cx.theme().surface.sheet, sheet());
        assert_eq!(Typeface::Ui.family(), "Helvetica");
        assert_eq!(Typeface::Data.family(), "Commit Mono");
        assert_eq!(Labels::get(cx).close, "Fermer");
        assert_eq!(Labels::get(cx).retry, "Retry");

        Theme::set_mode(Mode::Dark, cx);
        assert_eq!(cx.theme().surface.sheet, sheet());
        assert_eq!(cx.theme().light_source.name, "Ember");

        Theme::set_light(Light::from_color("Ocean", rgb(0x2563eb)), cx);
        assert_eq!(cx.theme().surface.sheet, sheet());
        assert_eq!(cx.theme().light_source.name, "Ocean");
        assert_eq!(cx.theme().glass_mode, Glass::Opaque);

        Theme::set_mode(Mode::Light, cx);
        assert_ne!(cx.theme().surface.sheet, sheet());
    });
}
