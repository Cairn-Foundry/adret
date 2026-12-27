//! The light behind the window: its colours and its image, built in or made from any colour.

use std::{
    collections::HashMap,
    f32::consts::TAU,
    io::Cursor,
    sync::{Arc, LazyLock},
};

use gpui::{Hsla, Image, ImageFormat, Rgba, SharedString};

use crate::theme::hex;

const SPRUCE_PNG: &[u8] = include_bytes!("../assets/light/spruce.png");

/// Contrast of white text on the brightest point of the image.
const PEAK_CONTRAST: f32 = 6.25;
/// Contrast of white text on the current item of the navigation.
const CLEAR_CONTRAST: f32 = 7.6;
/// Above this, the most vivid colours would tire the eye on a whole window.
const MAX_CHROMA: f32 = 0.165;

/// The colours of a [`Light`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightPalette {
    /// The brightest point of the image. White text on it needs a contrast of 6:1.
    pub peak: Hsla,
    /// Current item on glass, as if the smoke cleared there.
    pub clear: Hsla,
    /// Something alive, or progress, on the dark sheet.
    pub marker_on_dark: Hsla,
    /// Something alive, or progress, on the light sheet.
    pub marker_on_light: Hsla,
    /// Top of the opaque chrome.
    pub solid_lit: Hsla,
    /// Bottom of the opaque chrome.
    pub solid: Hsla,
    /// Opaque background of floating surfaces.
    pub solid_float: Hsla,
}

impl LightPalette {
    /// Derive every colour from the hue and the vividness of one. Its lightness is not used:
    /// the lightness of each role is what keeps the text readable.
    #[must_use]
    pub fn from_color(color: impl Into<Hsla>) -> Self {
        let source = Oklch::from(color.into());
        let chroma = source.chroma.min(MAX_CHROMA);
        let shade = |lightness, chroma| Oklch {
            lightness,
            chroma,
            hue: source.hue,
        };
        Self {
            peak: shade(0., chroma).with_white_contrast(PEAK_CONTRAST),
            clear: shade(0., chroma).with_white_contrast(CLEAR_CONTRAST),
            marker_on_dark: shade(0.74, chroma).into(),
            marker_on_light: shade(0.56, chroma).into(),
            solid_lit: shade(0.30, chroma.min(0.075)).into(),
            solid: shade(0.205, chroma.min(0.045)).into(),
            solid_float: shade(0.19, chroma * 0.125).into(),
        }
    }

    fn from_hex(values: [u32; 7]) -> Self {
        let [
            peak,
            clear,
            marker_on_dark,
            marker_on_light,
            solid_lit,
            solid,
            solid_float,
        ] = values.map(hex);
        Self {
            peak,
            clear,
            marker_on_dark,
            marker_on_light,
            solid_lit,
            solid,
            solid_float,
        }
    }
}

/// The light that fills a window. One hue per window, never two.
///
/// Take a built-in one, or make your own:
///
/// ```
/// use adret::prelude::*;
///
/// let brand = Light::from_color("Ocean", gpui::rgb(0x2563eb));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub name: SharedString,
    pub palette: LightPalette,
    pub image: Arc<Image>,
}

impl Light {
    /// Full control. `image` is stretched to the window, dark enough for white text to be
    /// readable on it.
    pub fn new(name: impl Into<SharedString>, palette: LightPalette, image: Arc<Image>) -> Self {
        Self {
            name: name.into(),
            palette,
            image,
        }
    }

    /// A light with the hue of a brand colour. Readable whatever the colour, and grey for a grey.
    ///
    /// This redraws an image: keep the result instead of calling it at each render.
    pub fn from_color(name: impl Into<SharedString>, color: impl Into<Hsla>) -> Self {
        let palette = LightPalette::from_color(color);
        Self::new(name, palette, png(&recolored_image(palette.peak)))
    }

    /// The four lights of the system.
    #[must_use]
    pub fn built_in() -> [Self; 4] {
        [
            Self::spruce(),
            Self::ember(),
            Self::heather(),
            Self::lichen(),
        ]
    }

    /// A deep green.
    #[must_use]
    pub fn spruce() -> Self {
        static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| png(SPRUCE_PNG));
        let palette = LightPalette::from_hex([
            0x036e53, 0x006047, 0x40c59b, 0x078968, 0x003728, 0x001d13, 0x0c1612,
        ]);
        Self::new("Spruce", palette, IMAGE.clone())
    }

    /// A burnt orange.
    #[must_use]
    pub fn ember() -> Self {
        static IMAGE: LazyLock<Arc<Image>> =
            LazyLock::new(|| png(include_bytes!("../assets/light/ember.png")));
        let palette = LightPalette::from_hex([
            0xa83e01, 0x943501, 0xfe8350, 0xc14802, 0x4c1e0b, 0x280f06, 0x1b110d,
        ]);
        Self::new("Ember", palette, IMAGE.clone())
    }

    /// A deep pink.
    #[must_use]
    pub fn heather() -> Self {
        static IMAGE: LazyLock<Arc<Image>> =
            LazyLock::new(|| png(include_bytes!("../assets/light/heather.png")));
        let palette = LightPalette::from_hex([
            0xab3066, 0x9c2059, 0xfb79aa, 0xbc4074, 0x4a1b2e, 0x270d17, 0x1b1014,
        ]);
        Self::new("Heather", palette, IMAGE.clone())
    }

    /// An olive green.
    #[must_use]
    pub fn lichen() -> Self {
        static IMAGE: LazyLock<Arc<Image>> =
            LazyLock::new(|| png(include_bytes!("../assets/light/lichen.png")));
        let palette = LightPalette::from_hex([
            0x5a6702, 0x4e5901, 0xa4b64f, 0x6e7e01, 0x2b3200, 0x151a01, 0x13150c,
        ]);
        Self::new("Lichen", palette, IMAGE.clone())
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::spruce()
    }
}

pub(crate) fn grain_image() -> Arc<Image> {
    static GRAIN: LazyLock<Arc<Image>> =
        LazyLock::new(|| png(include_bytes!("../assets/light/grain.png")));
    GRAIN.clone()
}

fn png(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

/// The Spruce image, with its brightest point brought to `peak` and the rest in proportion.
fn recolored_image(peak: Hsla) -> Vec<u8> {
    let from = Oklch::from(hex(0x036e53));
    let to = Oklch::from(peak);
    let lightness = to.lightness / from.lightness;
    let chroma = to.chroma / from.chroma;
    let mut image = image::load_from_memory_with_format(SPRUCE_PNG, image::ImageFormat::Png)
        .expect("the embedded light is a valid PNG")
        .into_rgb8();
    // The image is one ramp of colour: few distinct pixels, converted once each.
    let mut converted = HashMap::new();
    for pixel in image.pixels_mut() {
        pixel.0 = *converted.entry(pixel.0).or_insert_with(|| {
            let [r, g, b] = pixel.0.map(|channel| f32::from(channel) / 255.);
            let source = Oklch::from(Hsla::from(Rgba { r, g, b, a: 1. }));
            let Rgba { r, g, b, .. } = Hsla::from(Oklch {
                lightness: source.lightness * lightness,
                chroma: source.chroma * chroma,
                hue: to.hue,
            })
            .into();
            [r, g, b].map(|channel| (channel * 255.).round() as u8)
        });
    }
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("writing to memory cannot fail");
    bytes
}

/// A colour in OKLCH, where an equal lightness looks equal whatever the hue.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Oklch {
    lightness: f32,
    chroma: f32,
    /// In radians.
    hue: f32,
}

impl Oklch {
    /// Linear red, green and blue. Out of 0..1 when the screen cannot show the colour.
    fn to_linear(self) -> [f32; 3] {
        let (a, b) = (self.chroma * self.hue.cos(), self.chroma * self.hue.sin());
        let l = (self.lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (self.lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (self.lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }

    /// The same colour, less vivid if the screen cannot show it.
    fn displayable(self) -> Self {
        let fits = |chroma| {
            Self { chroma, ..self }
                .to_linear()
                .iter()
                .all(|channel| (-0.000_5..=1.000_5).contains(channel))
        };
        if fits(self.chroma) {
            return self;
        }
        let chroma = bisect(0., self.chroma, fits);
        Self { chroma, ..self }
    }

    /// The lightest shade on which white text keeps this contrast.
    fn with_white_contrast(self, contrast: f32) -> Hsla {
        let shade = |lightness| Self { lightness, ..self }.displayable();
        let lightness = bisect(0., 1., |lightness| {
            let [r, g, b] = shade(lightness).to_linear();
            let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            1.05 / (luminance + 0.05) >= contrast
        });
        shade(lightness).into()
    }
}

/// The greatest value that passes, when everything below it passes too.
fn bisect(mut low: f32, mut high: f32, passes: impl Fn(f32) -> bool) -> f32 {
    for _ in 0..20 {
        let middle = f32::midpoint(low, high);
        if passes(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

impl From<Hsla> for Oklch {
    fn from(color: Hsla) -> Self {
        let Rgba { r, g, b, .. } = color.into();
        let [r, g, b] = [r, g, b].map(|channel| {
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Self {
            lightness: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            chroma: a.hypot(b),
            hue: b.atan2(a).rem_euclid(TAU),
        }
    }
}

impl From<Oklch> for Hsla {
    fn from(color: Oklch) -> Self {
        let [r, g, b] = color.displayable().to_linear().map(|channel| {
            let channel = channel.clamp(0., 1.);
            if channel <= 0.003_130_8 {
                channel * 12.92
            } else {
                1.055 * channel.powf(1. / 2.4) - 0.055
            }
        });
        Rgba { r, g, b, a: 1. }.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels(color: Hsla) -> [i32; 3] {
        let Rgba { r, g, b, .. } = color.into();
        [r, g, b].map(|channel| (channel * 255.).round() as i32)
    }

    fn distance(one: Hsla, other: Hsla) -> f32 {
        let (one, other) = (Oklch::from(one), Oklch::from(other));
        let a = one.chroma * one.hue.cos() - other.chroma * other.hue.cos();
        let b = one.chroma * one.hue.sin() - other.chroma * other.hue.sin();
        (one.lightness - other.lightness).hypot(a.hypot(b))
    }

    fn roles(palette: LightPalette) -> [Hsla; 7] {
        [
            palette.peak,
            palette.clear,
            palette.marker_on_dark,
            palette.marker_on_light,
            palette.solid_lit,
            palette.solid,
            palette.solid_float,
        ]
    }

    #[test]
    fn a_light_made_from_a_built_in_hue_matches_the_built_in_one() {
        for light in Light::built_in() {
            let made = LightPalette::from_color(light.palette.marker_on_dark);
            for (role, (made, drawn)) in roles(made)
                .into_iter()
                .zip(roles(light.palette))
                .enumerate()
            {
                // Half of the smallest difference the eye can see.
                assert!(
                    distance(made, drawn) < 0.01,
                    "{}, role {role}: {:?}, {:?}",
                    light.name,
                    channels(made),
                    channels(drawn),
                );
            }
        }
    }

    #[test]
    fn a_recolored_image_matches_the_drawn_one() {
        let ember = Light::ember();
        let pixels = |bytes: &[u8]| {
            image::load_from_memory(bytes)
                .expect("a valid image")
                .into_rgb8()
        };
        let made = pixels(&recolored_image(ember.palette.peak));
        let drawn = pixels(&ember.image.bytes);
        assert_eq!(made.dimensions(), drawn.dimensions());
        let total: u64 = made
            .iter()
            .zip(drawn.iter())
            .map(|(made, drawn)| u64::from(made.abs_diff(*drawn)))
            .sum();
        let average = total as f64 / made.len() as f64;
        assert!(average < 2., "{average} levels apart out of 255");
    }

    #[test]
    fn any_colour_gives_a_readable_light() {
        let contrast = |one: Hsla, other: Hsla| {
            let luminance = |color: Hsla| {
                let [r, g, b] = Oklch::from(color).to_linear();
                0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
            };
            let (one, other) = (luminance(one), luminance(other));
            one.max(other) / one.min(other)
        };
        let hues = (0..36).map(|step| gpui::hsla(step as f32 / 36., 1., 0.5, 1.));
        let extremes = [gpui::white(), gpui::black(), hex(0x808080), hex(0xffffcc)];
        for color in hues.chain(extremes) {
            let palette = LightPalette::from_color(color);
            let name = format!("{:?}", channels(color));
            assert!(contrast(palette.peak, gpui::white()) >= 6., "{name}");
            assert!(contrast(palette.clear, gpui::white()) >= 7., "{name}");
            let (dark, light) = (hex(0x0b0b0b), hex(0xf7f7f7));
            assert!(contrast(palette.marker_on_dark, dark) >= 3., "{name}");
            assert!(contrast(palette.marker_on_light, light) >= 3., "{name}");
        }
    }
}
