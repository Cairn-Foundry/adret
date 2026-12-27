//! What an application chooses when it sets the design system up.

use std::rc::Rc;

use gpui::{App, Global};

use crate::{
    components::date_picker::Weekday,
    labels::Labels,
    light::Light,
    theme::{Glass, Mode, Theme},
    typography::Fonts,
};

/// The choices of an application, given to [`crate::init`]. Everything has a default.
///
/// ```
/// use adret::prelude::*;
/// use gpui::rgb;
///
/// let config = Config::new()
///     .light(Light::from_color("Ocean", rgb(0x2563eb)))
///     .mode(Mode::Light)
///     .labels(Labels {
///         close: "Fermer".into(),
///         ..Labels::default()
///     })
///     .colors(|theme| {
///         if theme.mode == Mode::Dark {
///             theme.surface.sheet = rgb(0x101418).into();
///         }
///     });
/// ```
#[derive(Clone, Default)]
pub struct Config {
    pub(crate) light: Light,
    pub(crate) mode: Mode,
    pub(crate) glass: Glass,
    pub(crate) labels: Labels,
    pub(crate) fonts: Fonts,
    pub(crate) colors: ColorOverrides,
    pub(crate) week_start: WeekStart,
}

impl Config {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The hue of the application.
    #[must_use]
    pub fn light(mut self, light: Light) -> Self {
        self.light = light;
        self
    }

    #[must_use]
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    #[must_use]
    pub fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
    }

    /// The words the components write by themselves.
    #[must_use]
    pub fn labels(mut self, labels: Labels) -> Self {
        self.labels = labels;
        self
    }

    #[must_use]
    pub fn fonts(mut self, fonts: Fonts) -> Self {
        self.fonts = fonts;
        self
    }

    /// Change any colour. Called each time the theme is resolved, so also when the user switches
    /// between dark and light: read `theme.mode` to tell them apart.
    #[must_use]
    pub fn colors(mut self, change: impl Fn(&mut Theme) + 'static) -> Self {
        self.colors = ColorOverrides(Some(Rc::new(change)));
        self
    }

    /// The first column of the calendars. Monday by default.
    #[must_use]
    pub fn week_start(mut self, day: Weekday) -> Self {
        self.week_start = WeekStart(day);
        self
    }
}

/// The first column of the calendars.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WeekStart(pub Weekday);

impl Global for WeekStart {}

type ThemeChange = Rc<dyn Fn(&mut Theme)>;

/// The colours changed by the application, applied over each resolved theme.
#[derive(Clone, Default)]
pub(crate) struct ColorOverrides(Option<ThemeChange>);

impl Global for ColorOverrides {}

impl ColorOverrides {
    pub fn apply(&self, theme: &mut Theme) {
        if let Some(change) = &self.0 {
            change(theme);
        }
    }

    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }
}
