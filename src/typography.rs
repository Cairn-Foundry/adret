//! The two typefaces and the eight text styles.

use std::{borrow::Cow, sync::OnceLock};

use gpui::{App, FontWeight, Pixels, Result, SharedString, Styled, px};

/// Interface text.
const FONT_UI: SharedString = SharedString::new_static("Familjen Grotesk");
/// Data that can be copied.
const FONT_DATA: SharedString = SharedString::new_static("Commit Mono");

/// The families in use. Global to the process, because a text style is applied without a context.
static FAMILIES: OnceLock<[SharedString; 2]> = OnceLock::new();

/// The two typefaces of an application. The embedded ones by default.
///
/// Name a family installed on the system, or give its files with [`Fonts::file`]. The first call
/// to [`crate::init`] decides for the whole process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    ui: SharedString,
    data: SharedString,
    files: Vec<Cow<'static, [u8]>>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            ui: FONT_UI,
            data: FONT_DATA,
            files: Vec::new(),
        }
    }
}

impl Fonts {
    /// The family of the interface text. Needs the weights 400, 500 and 600.
    #[must_use]
    pub fn ui(mut self, family: impl Into<SharedString>) -> Self {
        self.ui = family.into();
        self
    }

    /// The family of data and code. Monospaced, with the weights 400 and 700.
    #[must_use]
    pub fn data(mut self, family: impl Into<SharedString>) -> Self {
        self.data = family.into();
        self
    }

    /// A TTF or OTF file to load, one per weight.
    #[must_use]
    pub fn file(mut self, bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        self.files.push(bytes.into());
        self
    }

    pub(crate) fn load(self, cx: &App) -> Result<()> {
        let mut files = self.files;
        files.extend(
            [
                include_bytes!("../assets/fonts/FamiljenGrotesk-Regular.ttf").as_slice(),
                include_bytes!("../assets/fonts/FamiljenGrotesk-Medium.ttf").as_slice(),
                include_bytes!("../assets/fonts/FamiljenGrotesk-SemiBold.ttf").as_slice(),
                include_bytes!("../assets/fonts/CommitMono-Regular.otf").as_slice(),
                include_bytes!("../assets/fonts/CommitMono-Bold.otf").as_slice(),
            ]
            .map(Cow::Borrowed),
        );
        cx.text_system().add_fonts(files)?;
        FAMILIES.get_or_init(|| [self.ui, self.data]);
        Ok(())
    }
}

/// Which of the two typefaces a text uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Typeface {
    /// Interface text.
    Ui,
    /// Data that can be copied: identifiers, versions, counters, shortcuts, code.
    Data,
}

impl Typeface {
    /// The font family chosen by the application.
    #[must_use]
    pub fn family(self) -> SharedString {
        let [ui, data] = FAMILIES.get().cloned().unwrap_or([FONT_UI, FONT_DATA]);
        match self {
            Self::Ui => ui,
            Self::Data => data,
        }
    }
}

/// A named text style: typeface, size, line height and weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeStyle {
    pub typeface: Typeface,
    pub size: Pixels,
    pub line: Pixels,
    pub weight: FontWeight,
}

impl TypeStyle {
    /// The title of a view, on the light.
    pub const DISPLAY: Self = Self::ui(34., 38., FontWeight::MEDIUM);
    pub const TITLE: Self = Self::ui(19., 26., FontWeight::SEMIBOLD);
    pub const PROSE: Self = Self::ui(15., 24., FontWeight::NORMAL);
    pub const BODY: Self = Self::ui(14., 20., FontWeight::NORMAL);
    /// Controls and short titles.
    pub const LABEL: Self = Self::ui(13., 16., FontWeight::MEDIUM);
    pub const NOTE: Self = Self::ui(12., 16., FontWeight::NORMAL);
    /// A value that can be copied. Never a label.
    pub const DATA: Self = Self::data(12., 16.);
    pub const CODE: Self = Self::data(13., 20.);

    const fn ui(size: f32, line: f32, weight: FontWeight) -> Self {
        Self {
            typeface: Typeface::Ui,
            size: px(size),
            line: px(line),
            weight,
        }
    }

    const fn data(size: f32, line: f32) -> Self {
        Self {
            typeface: Typeface::Data,
            size: px(size),
            line: px(line),
            weight: FontWeight::NORMAL,
        }
    }
}

/// Applies the text styles of the system to an element.
pub trait TextStyles: Styled {
    fn type_style(self, style: TypeStyle) -> Self {
        self.font_family(style.typeface.family())
            .text_size(style.size)
            .line_height(style.line)
            .font_weight(style.weight)
    }

    fn text_display(self) -> Self {
        self.type_style(TypeStyle::DISPLAY)
    }

    fn text_title(self) -> Self {
        self.type_style(TypeStyle::TITLE)
    }

    fn text_prose(self) -> Self {
        self.type_style(TypeStyle::PROSE)
    }

    fn text_body(self) -> Self {
        self.type_style(TypeStyle::BODY)
    }

    fn text_label(self) -> Self {
        self.type_style(TypeStyle::LABEL)
    }

    fn text_note(self) -> Self {
        self.type_style(TypeStyle::NOTE)
    }

    fn text_data(self) -> Self {
        self.type_style(TypeStyle::DATA)
    }

    fn text_code(self) -> Self {
        self.type_style(TypeStyle::CODE)
    }
}

impl<T: Styled> TextStyles for T {}
