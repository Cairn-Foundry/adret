//! Spacing, radii, sizes and motion.

/// Gaps on a 4px grid. Take the smallest step that clearly separates two elements.
pub mod space {
    use gpui::{Pixels, px};

    pub const HALF: Pixels = px(2.);
    pub const S1: Pixels = px(4.);
    pub const S2: Pixels = px(8.);
    pub const S3: Pixels = px(12.);
    pub const S4: Pixels = px(16.);
    pub const S6: Pixels = px(24.);
    pub const S8: Pixels = px(32.);
    pub const S12: Pixels = px(48.);
}

/// Corner radii. The smaller the element, the smaller its radius.
pub mod radius {
    use gpui::{Pixels, px};

    pub const MARK: Pixels = px(2.);
    pub const CONTROL: Pixels = px(5.);
    pub const FLOAT: Pixels = px(8.);
    /// Used once per window, on the top left corner of the sheet.
    pub const SHEET: Pixels = px(14.);
}

/// Fixed dimensions. No target is smaller than 24px.
pub mod size {
    use gpui::{Pixels, px};

    pub const CONTROL_SM: Pixels = px(24.);
    pub const CONTROL: Pixels = px(28.);
    pub const CONTROL_LG: Pixels = px(32.);
    pub const ROW: Pixels = px(28.);
    pub const TITLEBAR: Pixels = px(44.);
    /// Room kept for the window buttons: left on macOS, right elsewhere.
    pub const TITLEBAR_INSET: Pixels = px(76.);
    pub const SIDEBAR: Pixels = px(232.);
    pub const SIDEBAR_COLLAPSED: Pixels = px(44.);
    pub const STATUS_BAR: Pixels = px(26.);
    pub const ICON: Pixels = px(16.);
}

/// Durations. Living elements beat between two states, nothing moves continuously.
pub mod motion {
    use std::time::Duration;

    pub const BEAT: Duration = Duration::from_millis(1200);
    pub const TOOLTIP_DELAY: Duration = Duration::from_millis(400);
    pub const TOAST: Duration = Duration::from_secs(6);
    /// How long a button says that it did its work.
    pub const CONFIRMATION: Duration = Duration::from_millis(1500);
}
