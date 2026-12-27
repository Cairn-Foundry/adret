//! Colour tokens, resolved for a mode, a light and a glass setting.
//!
//! `design/tokens.json` is the reference: `tests/tokens.rs` compares every value.

use gpui::{App, BoxShadow, Global, Hsla, px, rgb};

use crate::{config::ColorOverrides, light::Light};

/// Brightness of the content sheet. The window chrome stays dark in both modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// How the window chrome is drawn over the light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Glass {
    /// A translucent smoke that lets the light through.
    #[default]
    Smoke,
    /// An opaque gradient, for users who ask for reduced transparency.
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceColors {
    /// Behind the light. Never visible alone.
    pub window: Hsla,
    /// The content sheet: board, list, editor. Always opaque.
    pub sheet: Hsla,
    /// Sunk into the sheet: fields, terminal, code blocks.
    pub well: Hsla,
    /// Laid on the sheet: cards, selectable rows.
    pub raised: Hsla,
    pub raised_hover: Hsla,
    pub raised_pressed: Hsla,
    /// Resting fill of a secondary button, a badge or a tag.
    pub control: Hsla,
    pub control_hover: Hsla,
    pub control_pressed: Hsla,
    pub disabled: Hsla,
    /// Fill of the primary action. One per view.
    pub inverse: Hsla,
    pub inverse_hover: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkColors {
    pub high: Hsla,
    pub mid: Hsla,
    /// Identifiers, counters, timestamps. The lowest readable level.
    pub low: Hsla,
    pub disabled: Hsla,
    /// Text on `surface.inverse`.
    pub inverse: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineColors {
    /// Decorative separations inside the sheet.
    pub hair: Hsla,
    /// Structural separations: a panel edge, a table header.
    pub strong: Hsla,
    /// Outline of every control, at 3:1 or more.
    pub control: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusColors {
    pub ring: Hsla,
    /// Gap between a control and its ring, so the ring shows on any background.
    pub gap: Hsla,
}

/// Colours used on the window chrome and on floating surfaces, equal in both modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassColors {
    pub smoke: Hsla,
    pub smoke_float: Hsla,
    pub edge: Hsla,
    pub hover: Hsla,
    pub ink_high: Hsla,
    pub ink_mid: Hsla,
    pub ink_low: Hsla,
    pub ink_inverse: Hsla,
    pub line_control: Hsla,
    pub focus_ring: Hsla,
}

/// Text laid directly on the light, in a view header.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlopeColors {
    pub ink_high: Hsla,
    pub ink_mid: Hsla,
}

/// The three tones of a state. Always paired with an icon and a word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateTone {
    /// Icon, bar or outline.
    pub mark: Hsla,
    /// Text.
    pub ink: Hsla,
    /// Background of a badge or a message.
    pub wash: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateColors {
    pub success: StateTone,
    pub warning: StateTone,
    pub danger: StateTone,
    pub info: StateTone,
    /// Fill of the destructive action in a confirmation dialog.
    pub danger_solid: Hsla,
    pub danger_solid_hover: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyntaxColors {
    pub string: Hsla,
    pub r#type: Hsla,
    pub call: Hsla,
    pub value: Hsla,
    /// Has no hue: keywords are told apart by a 700 weight.
    pub keyword: Hsla,
    pub comment: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffColors {
    pub added: Hsla,
    pub removed: Hsla,
}

/// The colours of the current light, resolved for the mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightColors {
    /// The brightest point of the image.
    pub peak: Hsla,
    /// Current item on glass, as if the smoke cleared there.
    pub clear: Hsla,
    /// The only hue allowed on the sheet: something alive, or progress. Never text.
    pub marker: Hsla,
    pub solid_lit: Hsla,
    pub solid: Hsla,
    /// Opaque background of floating surfaces.
    pub solid_float: Hsla,
}

/// Every colour of the system, resolved. Read it with [`ActiveTheme::theme`].
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    pub light_source: Light,
    pub glass_mode: Glass,
    pub surface: SurfaceColors,
    pub ink: InkColors,
    pub line: LineColors,
    pub focus: FocusColors,
    pub glass: GlassColors,
    pub slope: SlopeColors,
    pub state: StateColors,
    pub syntax: SyntaxColors,
    pub diff: DiffColors,
    pub light: LightColors,
    /// Veil behind a dialog. Never behind a menu or the command palette.
    pub scrim: Hsla,
}

impl Global for Theme {}

impl Theme {
    /// The colours of the system, without the changes of the application.
    #[must_use]
    pub fn new(mode: Mode, light_source: Light, glass_mode: Glass) -> Self {
        let palette = light_source.palette;
        let light = LightColors {
            peak: palette.peak,
            clear: palette.clear,
            marker: match mode {
                Mode::Dark => palette.marker_on_dark,
                Mode::Light => palette.marker_on_light,
            },
            solid_lit: palette.solid_lit,
            solid: palette.solid,
            solid_float: palette.solid_float,
        };
        let glass = glass_colors();
        let slope = SlopeColors {
            ink_high: hex(0xffffff),
            ink_mid: hex(0xeeeeee),
        };
        match mode {
            Mode::Dark => Self {
                mode,
                light_source,
                glass_mode,
                glass,
                slope,
                light,
                surface: SurfaceColors {
                    window: hex(0x000000),
                    sheet: hex(0x0b0b0b),
                    well: hex(0x050505),
                    raised: hex(0x171717),
                    raised_hover: hex(0x1f1f1f),
                    raised_pressed: hex(0x292929),
                    control: hex(0x212121),
                    control_hover: hex(0x2d2d2d),
                    control_pressed: hex(0x3a3a3a),
                    disabled: hex(0x121212),
                    inverse: hex(0xf2f2f2),
                    inverse_hover: hex(0xd6d6d6),
                },
                ink: InkColors {
                    high: hex(0xf2f2f2),
                    mid: hex(0xb4b4b4),
                    low: hex(0x919191),
                    disabled: hex(0x5c5c5c),
                    inverse: hex(0x0b0b0b),
                },
                line: LineColors {
                    hair: hex(0x1f1f1f),
                    strong: hex(0x363636),
                    control: hex(0x767676),
                },
                focus: FocusColors {
                    ring: hex(0xffffff),
                    gap: hex(0x000000),
                },
                state: StateColors {
                    success: tone(0x54bf5c, 0x87d38a, 0x0f2510),
                    warning: tone(0xcb9e07, 0xdcba64, 0x281e05),
                    danger: tone(0xff726b, 0xfea199, 0x341412),
                    info: tone(0x60aaf3, 0x8dc3fb, 0x112030),
                    danger_solid: hex(0xb42318),
                    danger_solid_hover: hex(0x962013),
                },
                syntax: SyntaxColors {
                    string: hex(0xa6ca93),
                    r#type: hex(0xd7ba7d),
                    call: hex(0x95c3eb),
                    value: hex(0xf2a89b),
                    keyword: hex(0xf2f2f2),
                    comment: hex(0x919191),
                },
                diff: DiffColors {
                    added: hex(0x0f2410),
                    removed: hex(0x2f110f),
                },
                scrim: black(0.60),
            },
            Mode::Light => Self {
                mode,
                light_source,
                glass_mode,
                glass,
                slope,
                light,
                surface: SurfaceColors {
                    window: hex(0x000000),
                    sheet: hex(0xf7f7f7),
                    well: hex(0xededed),
                    raised: hex(0xffffff),
                    raised_hover: hex(0xf1f1f1),
                    raised_pressed: hex(0xe4e4e4),
                    control: hex(0xe5e5e5),
                    control_hover: hex(0xd8d8d8),
                    control_pressed: hex(0xc9c9c9),
                    disabled: hex(0xefefef),
                    inverse: hex(0x161616),
                    inverse_hover: hex(0x383838),
                },
                ink: InkColors {
                    high: hex(0x131313),
                    mid: hex(0x474747),
                    low: hex(0x646464),
                    disabled: hex(0xa6a6a6),
                    inverse: hex(0xffffff),
                },
                line: LineColors {
                    hair: hex(0xe0e0e0),
                    strong: hex(0xc6c6c6),
                    control: hex(0x7c7c7c),
                },
                focus: FocusColors {
                    ring: hex(0x131313),
                    gap: hex(0xffffff),
                },
                state: StateColors {
                    success: tone(0x098926, 0x006818, 0xdff3df),
                    warning: tone(0x8d6d01, 0x6a5100, 0xf5ecd7),
                    danger: tone(0xc92f33, 0xa20118, 0xfee7e4),
                    info: tone(0x2a75ba, 0x005799, 0xe0effe),
                    danger_solid: hex(0xb42318),
                    danger_solid_hover: hex(0x962013),
                },
                syntax: SyntaxColors {
                    string: hex(0x3b5e25),
                    r#type: hex(0x694e01),
                    call: hex(0x26577d),
                    value: hex(0x803a30),
                    keyword: hex(0x131313),
                    comment: hex(0x646464),
                },
                diff: DiffColors {
                    added: hex(0xdbf5db),
                    removed: hex(0xfee4e1),
                },
                scrim: black(0.40),
            },
        }
    }

    /// Switch between dark and light, and redraw every window.
    pub fn set_mode(mode: Mode, cx: &mut App) {
        let current = cx.theme();
        Self::new(mode, current.light_source.clone(), current.glass_mode).activate(cx);
    }

    /// Change the light, and redraw every window.
    pub fn set_light(light: Light, cx: &mut App) {
        let current = cx.theme();
        Self::new(current.mode, light, current.glass_mode).activate(cx);
    }

    /// Choose between smoked and opaque chrome, and redraw every window.
    pub fn set_glass(glass: Glass, cx: &mut App) {
        let current = cx.theme();
        Self::new(current.mode, current.light_source.clone(), glass).activate(cx);
    }

    pub(crate) fn activate(mut self, cx: &mut App) {
        ColorOverrides::current(cx).apply(&mut self);
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// Shadow of a surface that floats above the sheet.
    #[must_use]
    pub fn shadow_float(&self) -> BoxShadow {
        let alpha = match self.mode {
            Mode::Dark => 0.55,
            Mode::Light => 0.28,
        };
        BoxShadow::new(px(0.), px(18.), black(alpha)).blur_radius(px(48.))
    }

    /// Shadow of a card while it is dragged.
    #[must_use]
    pub fn shadow_drag(&self) -> BoxShadow {
        let alpha = match self.mode {
            Mode::Dark => 0.60,
            Mode::Light => 0.20,
        };
        BoxShadow::new(px(0.), px(8.), black(alpha)).blur_radius(px(20.))
    }
}

/// Reads the current [`Theme`] from any GPUI context.
pub trait ActiveTheme {
    /// Panics if [`crate::init`] was not called.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

pub(crate) fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn black(alpha: f32) -> Hsla {
    gpui::black().alpha(alpha)
}

fn tone(mark: u32, ink: u32, wash: u32) -> StateTone {
    StateTone {
        mark: hex(mark),
        ink: hex(ink),
        wash: hex(wash),
    }
}

fn glass_colors() -> GlassColors {
    GlassColors {
        smoke: black(0.52),
        smoke_float: hex(0x060606).alpha(0.82),
        edge: gpui::white().alpha(0.08),
        hover: gpui::white().alpha(0.09),
        ink_high: hex(0xffffff),
        ink_mid: hex(0xcfcfcf),
        ink_low: hex(0xb9b9b9),
        ink_inverse: hex(0x0b0b0b),
        line_control: hex(0x9a9a9a),
        focus_ring: hex(0xffffff),
    }
}
