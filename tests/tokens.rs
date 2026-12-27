//! `design/tokens.json` is the reference: the constants of the crate must not drift from it.

use std::sync::LazyLock;

use adret::prelude::*;
use gpui::{Hsla, Pixels, Rgba, px};
use serde_json::Value;

static TOKENS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../design/tokens.json")).expect("the tokens are valid JSON")
});

/// The value at a dotted path. The light value is used only where the token has one.
fn token(path: &str, mode: Mode) -> &'static Value {
    let token = path
        .split('.')
        .fold(&*TOKENS, |node, key| match node.get(key) {
            Some(child) => child,
            None => panic!("no token at {path}"),
        });
    let light = &token["$extensions"]["adret.light"];
    if mode == Mode::Light && !light.is_null() {
        light
    } else {
        &token["$value"]
    }
}

/// Red, green and blue out of 255, then the alpha in percent.
fn parse_color(value: &str) -> [u32; 4] {
    if let Some(hex) = value.strip_prefix('#') {
        let hex = u32::from_str_radix(hex, 16).expect("a hexadecimal colour");
        return [hex >> 16, hex >> 8 & 0xff, hex & 0xff, 100];
    }
    let parts: Vec<f32> = value
        .trim_start_matches("rgba(")
        .trim_end_matches(')')
        .split(',')
        .map(|part| part.trim().parse().expect("a number"))
        .collect();
    let [red, green, blue, alpha] = parts[..] else {
        panic!("{value} is not a colour");
    };
    [red, green, blue, alpha * 100.].map(|part| part.round() as u32)
}

fn channels(color: Hsla) -> [u32; 4] {
    let Rgba { r, g, b, a } = color.into();
    [r * 255., g * 255., b * 255., a * 100.].map(|part| part.round() as u32)
}

fn expect_color(path: &str, mode: Mode, actual: Hsla) {
    let expected = token(path, mode).as_str().expect("a colour");
    assert_eq!(channels(actual), parse_color(expected), "{path}, {mode:?}");
}

fn expect_length(path: &str, actual: Pixels) {
    let expected = token(path, Mode::Dark).as_str().expect("a length");
    let expected = expected.trim_end_matches("px").parse().expect("a number");
    assert_eq!(actual, px(expected), "{path}");
}

#[test]
fn colours_match_the_design_tokens() {
    for mode in [Mode::Dark, Mode::Light] {
        for light in Light::built_in() {
            let light_key = light.name.to_lowercase();
            let theme = Theme::new(mode, light, Glass::Smoke);
            let (surface, ink, line) = (theme.surface, theme.ink, theme.line);
            let (glass, state, syntax) = (theme.glass, theme.state, theme.syntax);
            for (path, color) in [
                ("surface.window", surface.window),
                ("surface.sheet", surface.sheet),
                ("surface.well", surface.well),
                ("surface.raised", surface.raised),
                ("surface.raised-hover", surface.raised_hover),
                ("surface.raised-pressed", surface.raised_pressed),
                ("surface.control", surface.control),
                ("surface.control-hover", surface.control_hover),
                ("surface.control-pressed", surface.control_pressed),
                ("surface.disabled", surface.disabled),
                ("surface.inverse", surface.inverse),
                ("surface.inverse-hover", surface.inverse_hover),
                ("ink.high", ink.high),
                ("ink.mid", ink.mid),
                ("ink.low", ink.low),
                ("ink.disabled", ink.disabled),
                ("ink.inverse", ink.inverse),
                ("line.hair", line.hair),
                ("line.strong", line.strong),
                ("line.control", line.control),
                ("focus.ring", theme.focus.ring),
                ("focus.gap", theme.focus.gap),
                ("glass.smoke", glass.smoke),
                ("glass.smoke-float", glass.smoke_float),
                ("glass.edge", glass.edge),
                ("glass.hover", glass.hover),
                ("glass.ink-high", glass.ink_high),
                ("glass.ink-mid", glass.ink_mid),
                ("glass.ink-low", glass.ink_low),
                ("glass.ink-inverse", glass.ink_inverse),
                ("glass.line-control", glass.line_control),
                ("glass.focus-ring", glass.focus_ring),
                ("slope.ink-high", theme.slope.ink_high),
                ("slope.ink-mid", theme.slope.ink_mid),
                ("state.success.mark", state.success.mark),
                ("state.success.ink", state.success.ink),
                ("state.success.wash", state.success.wash),
                ("state.warning.mark", state.warning.mark),
                ("state.warning.ink", state.warning.ink),
                ("state.warning.wash", state.warning.wash),
                ("state.danger.mark", state.danger.mark),
                ("state.danger.ink", state.danger.ink),
                ("state.danger.wash", state.danger.wash),
                ("state.danger.solid", state.danger_solid),
                ("state.danger.solid-hover", state.danger_solid_hover),
                ("state.info.mark", state.info.mark),
                ("state.info.ink", state.info.ink),
                ("state.info.wash", state.info.wash),
                ("syntax.string", syntax.string),
                ("syntax.type", syntax.r#type),
                ("syntax.call", syntax.call),
                ("syntax.value", syntax.value),
                ("syntax.keyword", syntax.keyword),
                ("syntax.comment", syntax.comment),
                ("diff.added", theme.diff.added),
                ("diff.removed", theme.diff.removed),
                ("scrim", theme.scrim),
            ] {
                expect_color(path, mode, color);
            }
            for (name, color) in [
                ("peak", theme.light.peak),
                ("clear", theme.light.clear),
                ("marker", theme.light.marker),
                ("solid-lit", theme.light.solid_lit),
                ("solid", theme.light.solid),
                ("solid-float", theme.light.solid_float),
            ] {
                expect_color(&format!("light.{light_key}.{name}"), mode, color);
            }
        }
    }
}

#[test]
fn lengths_match_the_design_tokens() {
    for (path, length) in [
        ("space.half", space::HALF),
        ("space.1", space::S1),
        ("space.2", space::S2),
        ("space.3", space::S3),
        ("space.4", space::S4),
        ("space.6", space::S6),
        ("space.8", space::S8),
        ("space.12", space::S12),
        ("radius.mark", radius::MARK),
        ("radius.control", radius::CONTROL),
        ("radius.float", radius::FLOAT),
        ("radius.sheet", radius::SHEET),
        ("size.control-sm", size::CONTROL_SM),
        ("size.control", size::CONTROL),
        ("size.control-lg", size::CONTROL_LG),
        ("size.row", size::ROW),
        ("size.titlebar", size::TITLEBAR),
        ("size.titlebar-inset", size::TITLEBAR_INSET),
        ("size.sidebar", size::SIDEBAR),
        ("size.icon", size::ICON),
    ] {
        expect_length(path, length);
    }
}

#[test]
fn type_styles_match_the_design_tokens() {
    for (name, style) in [
        ("display", TypeStyle::DISPLAY),
        ("title", TypeStyle::TITLE),
        ("prose", TypeStyle::PROSE),
        ("body", TypeStyle::BODY),
        ("label", TypeStyle::LABEL),
        ("note", TypeStyle::NOTE),
        ("data", TypeStyle::DATA),
        ("code", TypeStyle::CODE),
    ] {
        expect_length(&format!("type.{name}.size"), style.size);
        expect_length(&format!("type.{name}.line"), style.line);
        let weight = token(&format!("type.{name}.weight"), Mode::Dark).as_f64();
        assert_eq!(Some(f64::from(style.weight.0)), weight, "{name}");
    }
}
