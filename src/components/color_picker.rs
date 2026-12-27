//! The choice of a colour that belongs to the user, such as the one of a label.

use gpui::{
    App, Axis, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla, IntoElement,
    KeyDownEvent, Render, Rgba, Role, SharedString, Subscription, Window, div, prelude::*, px, rgb,
};

use crate::{
    components::{
        roving::{is_plain, step},
        text_input::{InputEvent, TextInput, error_message},
    },
    icon::{Icon, IconName},
    labels::Labels,
    metrics::{radius, size, space},
    surface::{inner_line, sheet_ring},
    theme::ActiveTheme,
};

/// A colour offered by a [`ColorPicker`], with its name.
#[derive(Debug, Clone)]
pub struct ColorSwatch {
    name: SharedString,
    color: Rgba,
}

impl ColorSwatch {
    pub fn new(name: impl Into<SharedString>, color: impl Into<Rgba>) -> Self {
        Self {
            name: name.into(),
            color: color.into(),
        }
    }
}

/// The colour chosen in a [`ColorPicker`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorEvent(pub Rgba);

/// Read `#RRGGBB` or `#RGB`, with or without its sign.
fn parse_hex(text: &str) -> Option<Rgba> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(rgb(value)),
        // Each digit counts twice: 0x4ad stands for 0x44aadd.
        3 => {
            let [red, green, blue] = [value >> 8, value >> 4 & 0xf, value & 0xf].map(|c| c * 0x11);
            Some(rgb(red << 16 | green << 8 | blue))
        }
        _ => None,
    }
}

fn to_hex(color: Rgba) -> String {
    let [red, green, blue] = [color.r, color.g, color.b].map(|c| (c * 255.).round() as u8);
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// Whether white is easier to read than black on this colour.
fn is_dark(color: Rgba) -> bool {
    let [red, green, blue] = [color.r, color.g, color.b].map(|channel| channel.powf(2.2));
    0.2126 * red + 0.7152 * green + 0.0722 * blue < 0.18
}

/// A few swatches, and a field for any other colour.
pub struct ColorPicker {
    label: SharedString,
    swatches: Vec<ColorSwatch>,
    selected: Option<Rgba>,
    input: Entity<TextInput>,
    is_invalid: bool,
    is_on_glass: bool,
    focus_handle: FocusHandle,
    _input_events: Subscription,
}

impl EventEmitter<ColorEvent> for ColorPicker {}

impl Focusable for ColorPicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ColorPicker {
    pub fn new(
        label: impl Into<SharedString>,
        swatches: impl IntoIterator<Item = ColorSwatch>,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = Labels::get(cx).custom_color.clone();
        let input = cx.new(|cx| TextInput::new(name, cx).placeholder("#RRGGBB"));
        let events = cx.subscribe(&input, |this, _, event, cx| this.on_input(*event, cx));
        Self {
            label: label.into(),
            swatches: swatches.into_iter().collect(),
            selected: None,
            input,
            is_invalid: false,
            is_on_glass: false,
            focus_handle: cx.focus_handle().tab_stop(true),
            _input_events: events,
        }
    }

    /// For a picker in a popover.
    #[must_use]
    pub fn on_glass(mut self, cx: &mut Context<Self>) -> Self {
        self.is_on_glass = true;
        self.input.update(cx, |input, cx| {
            input.set_on_glass(true, cx);
        });
        self
    }

    #[must_use]
    pub fn selected(mut self, color: impl Into<Rgba>, cx: &mut Context<Self>) -> Self {
        self.set_selected(color, cx);
        self
    }

    /// Show a colour without emitting [`ColorEvent`].
    pub fn set_selected(&mut self, color: impl Into<Rgba>, cx: &mut Context<Self>) {
        let color = color.into();
        self.selected = Some(color);
        self.show_error(false, cx);
        self.input
            .update(cx, |input, cx| input.set_text(to_hex(color), cx));
    }

    #[must_use]
    pub fn color(&self) -> Option<Rgba> {
        self.selected
    }

    fn show_error(&mut self, is_invalid: bool, cx: &mut Context<Self>) {
        self.is_invalid = is_invalid;
        self.input
            .update(cx, |input, cx| input.set_invalid(is_invalid, cx));
        cx.notify();
    }

    fn choose(&mut self, color: Rgba, cx: &mut Context<Self>) {
        self.set_selected(color, cx);
        cx.emit(ColorEvent(color));
    }

    fn on_input(&mut self, event: InputEvent, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().clone();
        match (event, parse_hex(&text)) {
            (InputEvent::Submitted, Some(color)) => self.choose(color, cx),
            (InputEvent::Submitted, None) => self.show_error(true, cx),
            // Three digits are complete, but may also be the start of six: wait for Enter.
            (InputEvent::Changed, Some(color))
                if text.trim().trim_start_matches('#').len() == 6 =>
            {
                self.selected = Some(color);
                self.show_error(false, cx);
                cx.emit(ColorEvent(color));
            }
            (InputEvent::Changed, _) => self.show_error(false, cx),
        }
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = to_hex(self.selected?);
        self.swatches
            .iter()
            .position(|swatch| to_hex(swatch.color) == selected)
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let next = step(
            event.keystroke.key.as_str(),
            Axis::Horizontal,
            self.selected_index(),
            self.swatches.len(),
            |_| true,
        );
        if let Some(next) = next.filter(|_| is_plain(event)) {
            cx.stop_propagation();
            self.choose(self.swatches[next].color, cx);
        }
    }
}

impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let selected = self.selected_index();
        let has_ring = self.focus_handle.is_focused(window) && window.last_input_was_keyboard();
        let ringed = selected.unwrap_or(0);
        // Keeps a swatch visible when it has the colour of the surface under it.
        let (line, danger) = if self.is_on_glass {
            (theme.glass.line_control, theme.glass.ink_high)
        } else {
            (theme.line.control, theme.state.danger.ink)
        };
        let swatches = div()
            .id("swatches")
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(self.swatches.iter().enumerate().map(|(index, swatch)| {
                let is_selected = selected == Some(index);
                let color = swatch.color;
                let mut shadows = if has_ring && index == ringed {
                    sheet_ring(&theme)
                } else {
                    Vec::new()
                };
                shadows.push(inner_line(line, px(1.)));
                let check_ink = if is_dark(color) {
                    theme.glass.ink_high
                } else {
                    theme.glass.ink_inverse
                };
                div()
                    .id(index)
                    .role(Role::RadioButton)
                    .aria_label(swatch.name.clone())
                    .aria_selected(is_selected)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(size::CONTROL_SM)
                    .rounded(radius::CONTROL)
                    .bg(color)
                    .shadow(shadows)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(color, cx)))
                    .when(is_selected, |element| {
                        element.child(Icon::new(IconName::Check).color(check_ink))
                    })
            }));
        let preview = self.selected.map_or(gpui::transparent_black(), Hsla::from);
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .w_full()
            .child(swatches)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(
                        div()
                            .flex_none()
                            .size(size::CONTROL)
                            .rounded(radius::CONTROL)
                            .bg(preview)
                            .shadow(vec![inner_line(line, px(1.))]),
                    )
                    .child(self.input.clone()),
            )
            .when(self.is_invalid, |picker| {
                let message = Labels::get(cx).invalid_color.clone();
                picker.child(error_message(message).text_color(danger))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_ways_to_write_a_colour() {
        for text in ["#4AD", "4ad", " #44aadd "] {
            assert_eq!(parse_hex(text).map(to_hex).as_deref(), Some("#44AADD"));
        }
        for text in ["", "#", "#12", "#12345", "#1234567", "+12345", "ocean!"] {
            assert_eq!(parse_hex(text), None, "{text}");
        }
    }
}
