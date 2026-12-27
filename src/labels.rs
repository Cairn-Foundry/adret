//! Every word the components write by themselves, in English unless the application says otherwise.

use gpui::{App, Global, SharedString};

/// The texts that no component receives from the application.
///
/// Translate the ones you need, and keep the others:
///
/// ```
/// use adret::prelude::*;
///
/// let labels = Labels {
///     close: "Fermer".into(),
///     no_match: "Aucun résultat pour {query}.".into(),
///     ..Labels::default()
/// };
/// ```
///
/// The words in braces are replaced. They can be moved in the sentence, or left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub close: SharedString,
    pub close_panel: SharedString,
    pub minimize: SharedString,
    pub maximize: SharedString,
    pub clear: SharedString,
    pub dismiss: SharedString,
    pub retry: SharedString,
    /// Placeholder of a select without a choice.
    pub choose: SharedString,
    /// Placeholder of a combobox.
    pub search: SharedString,
    /// Offer of a combobox to create what was typed. Has `{name}`.
    pub create: SharedString,
    /// Button that removes a tag. Has `{name}`.
    pub remove: SharedString,
    /// Button that adds a card to a column. Has `{name}`.
    pub add_to: SharedString,
    /// Has `{value}`, a whole number.
    pub percent: SharedString,
    pub copy: SharedString,
    /// Takes the place of [`Labels::copy`] for a moment.
    pub copied: SharedString,
    /// Button that starts an inline edit. Has `{name}`.
    pub edit: SharedString,
    /// Grip that moves a row. Has `{name}`.
    pub reorder: SharedString,
    pub show_password: SharedString,
    pub hide_password: SharedString,
    pub send: SharedString,
    pub stop: SharedString,

    /// Button that closes a tab. Has `{name}`.
    pub close_tab: SharedString,
    pub new_tab: SharedString,
    pub tab_unsaved: SharedString,
    pub tab_attention: SharedString,

    pub custom_color: SharedString,
    pub invalid_color: SharedString,

    pub today: SharedString,
    pub previous_month: SharedString,
    pub next_month: SharedString,
    /// Has `{day}`, `{month}` and `{year}`.
    pub date: SharedString,
    /// The title of a calendar. Has `{month}` and `{year}`.
    pub month_year: SharedString,
    /// From January to December.
    pub months: [SharedString; 12],
    /// From Monday to Sunday, in two or three letters.
    pub weekdays: [SharedString; 7],

    /// A shortcut that has no keys yet.
    pub shortcut_none: SharedString,
    /// A shortcut that waits for its keys.
    pub shortcut_recording: SharedString,

    pub command_palette: SharedString,
    /// The palette found nothing. Has `{query}`.
    pub no_match: SharedString,
    /// What the arrows do in the palette.
    pub palette_move: SharedString,
    /// What Enter does in the palette.
    pub palette_open: SharedString,
    /// What Escape does in the palette.
    pub palette_close: SharedString,

    /// A tool call that has no result yet.
    pub running: SharedString,
    pub route_not_started: SharedString,
    pub route_done: SharedString,
    /// Has `{step}`, `{total}` and `{name}`, like the next two.
    pub route_working: SharedString,
    pub route_waiting: SharedString,
    pub route_failed: SharedString,

    pub key_escape: SharedString,
    pub key_delete: SharedString,
    pub key_control: SharedString,
    /// Shift, Alt and the system key have a sign on macOS, and these names elsewhere.
    pub key_shift: SharedString,
    pub key_alt: SharedString,
    pub key_system: SharedString,
    pub key_space: SharedString,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            close: "Close".into(),
            close_panel: "Close panel".into(),
            minimize: "Minimize".into(),
            maximize: "Maximize".into(),
            clear: "Clear".into(),
            dismiss: "Dismiss".into(),
            retry: "Retry".into(),
            choose: "Choose".into(),
            search: "Search".into(),
            create: "Create \"{name}\"".into(),
            remove: "Remove {name}".into(),
            add_to: "Add to {name}".into(),
            percent: "{value}%".into(),
            copy: "Copy".into(),
            copied: "Copied".into(),
            edit: "Edit {name}".into(),
            reorder: "Move {name}".into(),
            show_password: "Show the password".into(),
            hide_password: "Hide the password".into(),
            send: "Send".into(),
            stop: "Stop".into(),
            close_tab: "Close {name}".into(),
            new_tab: "New tab".into(),
            tab_unsaved: "Unsaved".into(),
            tab_attention: "Needs attention".into(),
            custom_color: "Custom color".into(),
            invalid_color: "Write the color as #RRGGBB.".into(),
            today: "Today".into(),
            previous_month: "Previous month".into(),
            next_month: "Next month".into(),
            date: "{month} {day}, {year}".into(),
            month_year: "{month} {year}".into(),
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]
            .map(Into::into),
            weekdays: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(Into::into),
            shortcut_none: "No shortcut".into(),
            shortcut_recording: "Press the keys".into(),
            command_palette: "Command palette".into(),
            no_match: "Nothing matches \"{query}\".".into(),
            palette_move: "Move".into(),
            palette_open: "Open".into(),
            palette_close: "Close".into(),
            running: "Running".into(),
            route_not_started: "Not started".into(),
            route_done: "Done".into(),
            route_working: "Working, step {step} of {total}, {name}".into(),
            route_waiting: "Waiting for you, step {step} of {total}, {name}".into(),
            route_failed: "Failed, step {step} of {total}, {name}".into(),
            key_escape: "Esc".into(),
            key_delete: "Del".into(),
            key_control: "Ctrl".into(),
            key_shift: "Shift".into(),
            key_alt: "Alt".into(),
            key_system: "Super".into(),
            key_space: "Space".into(),
        }
    }
}

impl Global for Labels {}

impl Labels {
    /// The current labels. Panics if [`crate::init`] was not called.
    #[must_use]
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Change the language, and redraw every window.
    ///
    /// A combobox keeps the placeholder it was created with.
    pub fn set(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }
}

/// Replace each `{name}` of the template by its value. A value is never searched for names, since
/// it often comes from the user.
pub(crate) fn fill_in(template: &str, values: &[(&str, &str)]) -> SharedString {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = rest.find('}').and_then(|end| {
            let (_, value) = values.iter().find(|(name, _)| *name == &rest[1..end])?;
            Some((end, value))
        });
        if let Some((end, value)) = found {
            filled.push_str(value);
            rest = &rest[end + 1..];
        } else {
            filled.push('{');
            rest = &rest[1..];
        }
    }
    filled.push_str(rest);
    filled.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_names_in_any_order() {
        let values = [("step", "2"), ("total", "5")];
        assert_eq!(fill_in("{step} of {total}", &values), "2 of 5");
        assert_eq!(fill_in("sur {total}, la {step}", &values), "sur 5, la 2");
    }

    #[test]
    fn leaves_braces_that_are_not_names() {
        assert_eq!(
            fill_in("{ {other} {name", &[("name", "x")]),
            "{ {other} {name"
        );
        assert_eq!(fill_in("{a}{b}", &[("a", "{b}"), ("b", "y")]), "{b}y");
    }
}
