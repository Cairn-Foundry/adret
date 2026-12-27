//! The choice of a day in a calendar.

use gpui::{
    App, ClickEvent, Context, CursorStyle, Div, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, KeyDownEvent, MouseDownEvent, Render, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use crate::{
    components::{
        button::{Button, ButtonSize, ButtonVariant, IconButton},
        menu::{layer_below, trap_focus},
    },
    config::WeekStart,
    icon::{Icon, IconName},
    labels::{Labels, fill_in},
    metrics::{radius, size, space},
    surface::{SurfaceStyles, inner_line},
    theme::ActiveTheme,
    typography::TextStyles,
};

const DAYS_PER_WEEK: usize = 7;
/// Enough for any month, so that the calendar never changes height.
const WEEKS: usize = 6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Weekday {
    #[default]
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

/// A day of the Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u32,
    day: u32,
}

impl Date {
    /// `month` goes from 1 to 12. Nothing when the day does not exist.
    #[must_use]
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        let exists = (1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day);
        exists.then_some(Self { year, month, day })
    }

    #[must_use]
    pub fn year(self) -> i32 {
        self.year
    }

    #[must_use]
    pub fn month(self) -> u32 {
        self.month
    }

    #[must_use]
    pub fn day(self) -> u32 {
        self.day
    }

    /// The date written with the words of [`Labels`].
    #[must_use]
    pub fn format(self, cx: &App) -> SharedString {
        let labels = Labels::get(cx);
        let values = [
            ("day", &*self.day.to_string()),
            ("month", month_name(self.month, labels)),
            ("year", &*self.year.to_string()),
        ];
        fill_in(&labels.date, &values)
    }

    /// Days since 1970-01-01. The year starts in March, so that a leap day comes last.
    fn to_days(self) -> i64 {
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    fn from_days(days: i64) -> Self {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let month = (shifted_month + 2) % 12 + 1;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self {
            year: year as i32,
            month: month as u32,
            day: (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32,
        }
    }

    fn plus_days(self, days: i64) -> Self {
        Self::from_days(self.to_days() + days)
    }

    /// The same day in another month, or its last day when that month is shorter.
    fn plus_months(self, months: i32) -> Self {
        let index = self.year * 12 + self.month as i32 - 1 + months;
        let (year, month) = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
        Self {
            year,
            month,
            day: self.day.min(days_in_month(year, month)),
        }
    }

    /// From 0 for Monday to 6 for Sunday.
    fn weekday(self) -> usize {
        // 1970-01-01 was a Thursday.
        (self.to_days() + 3).rem_euclid(DAYS_PER_WEEK as i64) as usize
    }

    /// How far the day is from the start of its week.
    fn days_into_week(self, week_start: Weekday) -> usize {
        (self.weekday() + DAYS_PER_WEEK - week_start as usize) % DAYS_PER_WEEK
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn month_name(month: u32, labels: &Labels) -> &str {
    &labels.months[(month as usize - 1) % 12]
}

/// The day chosen in a [`DatePicker`], or nothing when the user cleared it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateEvent(pub Option<Date>);

/// A field that opens a calendar.
pub struct DatePicker {
    label: SharedString,
    placeholder: Option<SharedString>,
    selected: Option<Date>,
    today: Option<Date>,
    min: Option<Date>,
    max: Option<Date>,
    is_clearable: bool,
    is_disabled: bool,
    is_invalid: bool,
    /// The day under the keyboard, which is also the month on screen. Set while it is open.
    lit: Option<Date>,
    was_dismissed_by_press: bool,
    focus_handle: FocusHandle,
    surface_handle: FocusHandle,
    days_handle: FocusHandle,
}

impl EventEmitter<DateEvent> for DatePicker {}

impl Focusable for DatePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DatePicker {
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            label: label.into(),
            placeholder: None,
            selected: None,
            today: None,
            min: None,
            max: None,
            is_clearable: false,
            is_disabled: false,
            is_invalid: false,
            lit: None,
            was_dismissed_by_press: false,
            focus_handle: cx.focus_handle().tab_stop(true),
            surface_handle: cx.focus_handle(),
            days_handle: cx.focus_handle().tab_stop(true),
        }
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn selected(mut self, date: impl Into<Option<Date>>) -> Self {
        self.selected = date.into();
        self
    }

    /// Mark this day, open the calendar on it, and offer it as a shortcut.
    ///
    /// It comes from the application, because the standard library does not know the time zone of
    /// the user.
    #[must_use]
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// The first and last days that can be chosen.
    #[must_use]
    pub fn limits(mut self, min: impl Into<Option<Date>>, max: impl Into<Option<Date>>) -> Self {
        self.min = min.into();
        self.max = max.into();
        self
    }

    /// Let the user take the date away.
    #[must_use]
    pub fn clearable(mut self) -> Self {
        self.is_clearable = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    #[must_use]
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.is_invalid = invalid;
        self
    }

    #[must_use]
    pub fn date(&self) -> Option<Date> {
        self.selected
    }

    /// Show a day without emitting [`DateEvent`].
    pub fn set_selected(&mut self, date: Option<Date>, cx: &mut Context<Self>) {
        self.selected = date;
        cx.notify();
    }

    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.is_invalid = invalid;
        cx.notify();
    }

    fn is_allowed(&self, date: Date) -> bool {
        self.min.is_none_or(|min| date >= min) && self.max.is_none_or(|max| date <= max)
    }

    fn within_limits(&self, date: Date) -> Date {
        let date = self.min.map_or(date, |min| date.max(min));
        self.max.map_or(date, |max| date.min(max))
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.selected.or(self.today).or(self.min).or(self.max);
        // Without any date to start from, the calendar has to open somewhere.
        let start = start.unwrap_or(Date {
            year: 2000,
            month: 1,
            day: 1,
        });
        self.lit = Some(self.within_limits(start));
        window.focus(&self.days_handle, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.lit.take().is_some() {
            if self.surface_handle.contains_focused(window, cx) {
                window.focus(&self.focus_handle, cx);
            }
            cx.notify();
        }
    }

    fn choose(&mut self, date: Option<Date>, window: &mut Window, cx: &mut Context<Self>) {
        if date.is_some_and(|date| !self.is_allowed(date)) {
            return;
        }
        self.selected = date;
        self.close(window, cx);
        cx.emit(DateEvent(date));
    }

    fn move_to(&mut self, date: Date, cx: &mut Context<Self>) {
        self.lit = Some(self.within_limits(date));
        cx.notify();
    }

    fn on_days_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(lit) = self.lit else {
            return;
        };
        if event.keystroke.modifiers.modified() {
            return;
        }
        let into_week = lit.days_into_week(cx.global::<WeekStart>().0) as i64;
        match event.keystroke.key.as_str() {
            "left" => self.move_to(lit.plus_days(-1), cx),
            "right" => self.move_to(lit.plus_days(1), cx),
            "up" => self.move_to(lit.plus_days(-7), cx),
            "down" => self.move_to(lit.plus_days(7), cx),
            "home" => self.move_to(lit.plus_days(-into_week), cx),
            "end" => self.move_to(lit.plus_days(6 - into_week), cx),
            "pageup" => self.move_to(lit.plus_months(-1), cx),
            "pagedown" => self.move_to(lit.plus_months(1), cx),
            "enter" | "space" => self.choose(Some(lit), window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn month_header(&self, lit: Date, cx: &Context<Self>) -> Div {
        let labels = Labels::get(cx).clone();
        let title = fill_in(
            &labels.month_year,
            &[
                ("month", month_name(lit.month, &labels)),
                ("year", &lit.year.to_string()),
            ],
        );
        let arrow = |id: &'static str, icon, label, months: i32| {
            IconButton::new(id, icon, label)
                .on_glass()
                .size(ButtonSize::Small)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(lit) = this.lit {
                        this.move_to(lit.plus_months(months), cx);
                    }
                }))
        };
        div()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .px(space::S1)
                    .text_label()
                    .text_color(cx.theme().glass.ink_high)
                    .child(title),
            )
            .child(arrow(
                "previous",
                IconName::CaretLeft,
                labels.previous_month,
                -1,
            ))
            .child(arrow("next", IconName::CaretRight, labels.next_month, 1))
    }

    fn day(&self, date: Date, lit: Date, has_ring: bool, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let glass = theme.glass;
        let is_selected = self.selected == Some(date);
        let is_allowed = self.is_allowed(date);
        let is_in_month = date.month == lit.month;
        div()
            .id(("day", date.to_days() as u64))
            .role(Role::GridCell)
            .aria_label(date.format(cx))
            .aria_selected(is_selected)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size(size::CONTROL)
            .rounded(radius::CONTROL)
            .text_color(if is_in_month {
                glass.ink_high
            } else {
                glass.ink_low
            })
            .map(|cell| {
                if is_selected {
                    cell.bg(glass.ink_high)
                        .text_color(glass.ink_inverse)
                        .font_weight(FontWeight::MEDIUM)
                } else if is_allowed {
                    cell.hover(|style| style.bg(glass.hover))
                } else {
                    cell.opacity(0.45).line_through()
                }
            })
            .map(|cell| {
                if is_allowed {
                    cell.cursor_pointer().on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            this.choose(Some(date), window, cx);
                        },
                    ))
                } else {
                    cell.cursor(CursorStyle::OperationNotAllowed)
                }
            })
            .when(has_ring && date == lit && !is_selected, |cell| {
                cell.shadow(vec![inner_line(glass.focus_ring, px(2.))])
            })
            .when(has_ring && date == lit && is_selected, |cell| {
                cell.shadow(vec![
                    inner_line(glass.ink_inverse, px(3.)),
                    inner_line(glass.focus_ring, px(1.5)),
                ])
            })
            .child(date.day.to_string())
            .when(self.today == Some(date), |cell| {
                cell.child(div().absolute().bottom(px(3.)).w(px(10.)).h(px(2.)).bg(
                    if is_selected {
                        glass.ink_inverse
                    } else {
                        glass.ink_high
                    },
                ))
            })
    }

    fn calendar(&self, lit: Date, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let labels = Labels::get(cx).clone();
        let week_start = cx.global::<WeekStart>().0;
        let has_ring = self.days_handle.is_focused(window) && window.last_input_was_keyboard();
        let first = Date { day: 1, ..lit };
        let origin = first.plus_days(-(first.days_into_week(week_start) as i64));
        let names = (0..DAYS_PER_WEEK).map(|offset| {
            div()
                .flex()
                .justify_center()
                .w(size::CONTROL)
                .child(labels.weekdays[(week_start as usize + offset) % DAYS_PER_WEEK].clone())
        });
        let weeks: Vec<Div> = (0..WEEKS)
            .map(|week| {
                div().flex().children((0..DAYS_PER_WEEK).map(|weekday| {
                    let date = origin.plus_days((week * DAYS_PER_WEEK + weekday) as i64);
                    self.day(date, lit, has_ring, cx)
                }))
            })
            .collect();
        let today = self.today.filter(|today| self.is_allowed(*today));
        let has_footer = today.is_some() || self.is_clearable;
        let action = |id: &'static str, label, date: Option<Date>| {
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .on_glass()
                .size(ButtonSize::Small)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.choose(date, window, cx);
                }))
        };
        trap_focus(
            div()
                .id("calendar")
                .role(Role::Dialog)
                .aria_label(self.label.clone()),
            &self.surface_handle,
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                this.close(window, cx);
            }
        }))
        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
            this.close(window, cx);
        }))
        .flex()
        .flex_col()
        .gap(space::S2)
        .p(space::S3)
        .floating(&theme)
        .child(self.month_header(lit, cx))
        .child(
            div()
                .flex()
                .text_note()
                .text_color(theme.glass.ink_low)
                .children(names),
        )
        .child(
            div()
                .id("days")
                .role(Role::Grid)
                .aria_label(self.label.clone())
                .track_focus(&self.days_handle)
                .on_key_down(cx.listener(Self::on_days_key))
                .flex()
                .flex_col()
                .text_label()
                .children(weeks),
        )
        .when(has_footer, |calendar| {
            calendar.child(
                div()
                    .flex()
                    .justify_between()
                    .children(today.map(|today| action("today", labels.today, Some(today))))
                    .when(self.is_clearable, |footer| {
                        footer.child(action("clear", labels.clear, None))
                    }),
            )
        })
    }
}

impl Render for DatePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_focused = self.focus_handle.is_focused(window);
        let value = self.selected.map(|date| date.format(cx));
        let (ink, icon_ink) = match (&value, self.is_disabled) {
            (_, true) => (theme.ink.disabled, theme.ink.disabled),
            (Some(_), false) => (theme.ink.high, theme.ink.mid),
            (None, false) => (theme.ink.low, theme.ink.mid),
        };
        let line = if self.is_disabled {
            inner_line(theme.line.strong, px(1.))
        } else if is_focused {
            inner_line(theme.focus.ring, px(2.))
        } else if self.is_invalid {
            inner_line(theme.state.danger.mark, px(2.))
        } else {
            inner_line(theme.line.control, px(1.))
        };
        let text = value
            .clone()
            .or_else(|| self.placeholder.clone())
            .unwrap_or_else(|| Labels::get(cx).choose.clone());
        let calendar = self.lit.map(|lit| self.calendar(lit, window, cx));
        div()
            .relative()
            .w_full()
            .child(
                div()
                    .id("date")
                    .role(Role::DateInput)
                    .aria_label(self.label.clone())
                    .aria_expanded(self.lit.is_some())
                    .when_some(value, |field, value| field.aria_value(value))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .h(size::CONTROL)
                    .px(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(if self.is_disabled {
                        theme.surface.disabled
                    } else {
                        theme.surface.well
                    })
                    .shadow(vec![line])
                    .text_body()
                    .text_color(ink)
                    .map(|field| {
                        if self.is_disabled {
                            return field.cursor(CursorStyle::OperationNotAllowed);
                        }
                        field
                            .track_focus(&self.focus_handle)
                            .cursor_pointer()
                            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                                this.was_dismissed_by_press = this.lit.is_some();
                            }))
                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                                let was_dismissed =
                                    std::mem::take(&mut this.was_dismissed_by_press);
                                if event.is_keyboard() || !was_dismissed {
                                    this.open(window, cx);
                                }
                            }))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key == "down" {
                                    cx.stop_propagation();
                                    this.open(window, cx);
                                }
                            }))
                    })
                    .child(Icon::new(IconName::Calendar).color(icon_ink))
                    .child(div().flex_1().min_w_0().truncate().child(text)),
            )
            .children(calendar.map(layer_below))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> Date {
        Date::new(year, month, day).expect("a day that exists")
    }

    #[test]
    fn refuses_days_that_do_not_exist() {
        assert_eq!(Date::new(2023, 2, 29), None);
        assert_eq!(Date::new(1900, 2, 29), None);
        assert_eq!(Date::new(2024, 13, 1), None);
        assert_eq!(Date::new(2024, 4, 0), None);
        assert!(Date::new(2000, 2, 29).is_some());
    }

    #[test]
    fn counts_days_across_months_years_and_centuries() {
        assert_eq!(date(1970, 1, 1).to_days(), 0);
        assert_eq!(date(2024, 2, 28).plus_days(2), date(2024, 3, 1));
        assert_eq!(date(2023, 12, 31).plus_days(1), date(2024, 1, 1));
        assert_eq!(date(1970, 1, 1).plus_days(-1), date(1969, 12, 31));
        for days in (-800_000..800_000).step_by(97) {
            assert_eq!(Date::from_days(days).to_days(), days);
        }
    }

    #[test]
    fn a_shorter_month_keeps_its_last_day() {
        assert_eq!(date(2024, 1, 31).plus_months(1), date(2024, 2, 29));
        assert_eq!(date(2024, 1, 31).plus_months(-2), date(2023, 11, 30));
    }

    #[test]
    fn weeks_start_on_the_chosen_day() {
        // A Thursday.
        let day = date(2024, 2, 29);
        assert_eq!(day.days_into_week(Weekday::Monday), 3);
        assert_eq!(day.days_into_week(Weekday::Sunday), 4);
        assert_eq!(day.days_into_week(Weekday::Thursday), 0);
    }
}
