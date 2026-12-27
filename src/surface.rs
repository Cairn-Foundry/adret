//! The light, the glass over it, and the outlines and focus rings of controls.

use std::sync::Arc;

use gpui::{
    App, Bounds, BoxShadow, Corners, Hsla, InteractiveElement, IntoElement, Pixels, RenderImage,
    RenderOnce, Styled, Window, canvas, linear_color_stop, linear_gradient, point, px, size,
};

use crate::{
    light::grain_image,
    metrics::radius,
    theme::{ActiveTheme, Glass, Theme},
};

const RING_WIDTH: Pixels = px(2.);
const GRAIN_TILE: f32 = 192.;

/// A line drawn inside the bounds, which takes no room in the layout.
#[must_use]
pub fn inner_line(color: Hsla, width: Pixels) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color)
        .spread_radius(width)
        .inset()
}

/// A line drawn outside the bounds, which takes no room in the layout.
#[must_use]
pub(crate) fn outer_line(color: Hsla, width: Pixels) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color).spread_radius(width)
}

/// The keyboard focus ring on the sheet: a 2px gap, then a 2px ring.
#[must_use]
pub(crate) fn sheet_ring(theme: &Theme) -> Vec<BoxShadow> {
    // Shadows are painted in order, so the gap covers the inner half of the ring.
    vec![
        outer_line(theme.focus.ring, RING_WIDTH * 2.),
        outer_line(theme.focus.gap, RING_WIDTH),
    ]
}

/// Surfaces of the system.
pub trait SurfaceStyles: Styled {
    /// Smoked glass for the window chrome, laid on the light.
    fn smoke(self, theme: &Theme) -> Self {
        match theme.glass_mode {
            Glass::Smoke => self.bg(theme.glass.smoke),
            Glass::Opaque => self.bg(linear_gradient(
                180.,
                linear_color_stop(theme.light.solid_lit, 0.),
                linear_color_stop(theme.light.solid, 1.),
            )),
        }
        .text_color(theme.glass.ink_mid)
    }

    /// A menu, a popover, a toast or the palette. Dark in both modes.
    ///
    /// GPUI cannot blur what is behind an element inside the window, so this uses the opaque
    /// fallback of the glass: translucent smoke without blur would let text show through.
    fn floating(self, theme: &Theme) -> Self {
        self.bg(theme.light.solid_float)
            .text_color(theme.glass.ink_high)
            .rounded(radius::FLOAT)
            .shadow(vec![
                theme.shadow_float(),
                inner_line(theme.glass.edge, px(1.)),
            ])
    }
}

impl<T: Styled> SurfaceStyles for T {}

/// Keyboard focus rings. Never tinted, and never shown after a click.
pub trait FocusRing: InteractiveElement + Styled {
    /// Ring for a control on the sheet. `resting` is the shadow the control keeps under the ring.
    fn focus_ring(self, theme: &Theme, resting: Option<BoxShadow>) -> Self {
        let mut shadows = sheet_ring(theme);
        shadows.extend(resting);
        self.focus_visible(move |style| style.shadow(shadows))
    }

    /// Ring drawn inside the bounds, for rows, tabs and items on glass.
    fn focus_ring_inside(self, color: Hsla) -> Self {
        self.focus_visible(move |style| style.shadow(vec![inner_line(color, RING_WIDTH)]))
    }
}

impl<T: InteractiveElement + Styled> FocusRing for T {}

/// The current light, as an image that fills its parent.
///
/// The parent must be positioned (`relative` or `absolute`).
#[derive(IntoElement)]
pub struct LightFill {
    stretch: f32,
}

impl LightFill {
    #[must_use]
    pub fn new() -> Self {
        Self { stretch: 1. }
    }

    /// Show only the top of the light, as if the element were `stretch` times taller.
    #[must_use]
    pub fn stretch(mut self, stretch: f32) -> Self {
        self.stretch = stretch;
        self
    }
}

impl Default for LightFill {
    fn default() -> Self {
        Self::new()
    }
}

struct LightImages {
    texture: Option<Arc<RenderImage>>,
    grain: Option<Arc<RenderImage>>,
}

impl RenderOnce for LightFill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let texture = theme.light_source.image.clone();
        let backdrop = theme.surface.window;
        let stretch = self.stretch;
        canvas(
            move |_, window, cx| LightImages {
                texture: texture.use_render_image(window, cx),
                grain: grain_image().use_render_image(window, cx),
            },
            move |bounds, images, window, _| {
                let mut image_bounds = bounds;
                image_bounds.size.height = bounds.size.height * stretch;
                if let Some(texture) = images.texture {
                    paint(window, bounds, image_bounds, texture);
                }
                // The grain hides banding in the dark tones, so it stays at its natural size.
                if let Some(grain) = images.grain {
                    for tile in grain_tiles(bounds) {
                        paint(window, bounds, tile, grain.clone());
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .bg(backdrop)
    }
}

fn paint(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    image_bounds: Bounds<Pixels>,
    image: Arc<RenderImage>,
) {
    // Painting fails only when the texture atlas is full: the light is then missing for a frame.
    let _ = window.paint_image(bounds, image_bounds, Corners::default(), image, 0, false);
}

fn grain_tiles(bounds: Bounds<Pixels>) -> impl Iterator<Item = Bounds<Pixels>> {
    let columns = (f32::from(bounds.size.width) / GRAIN_TILE).ceil() as usize;
    let rows = (f32::from(bounds.size.height) / GRAIN_TILE).ceil() as usize;
    (0..rows).flat_map(move |row| {
        (0..columns).map(move |column| {
            let offset = point(px(column as f32 * GRAIN_TILE), px(row as f32 * GRAIN_TILE));
            Bounds::new(bounds.origin + offset, size(px(GRAIN_TILE), px(GRAIN_TILE)))
        })
    })
}
