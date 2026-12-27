//! The icon set: 1.5px strokes on a 16px grid, with one face in the shade.

use gpui::{App, Hsla, IntoElement, Pixels, RenderOnce, Window, prelude::*, svg};

use crate::metrics::size;

macro_rules! icons {
    ($($variant:ident => $name:literal $(, $facet:ident)?;)*) => {
        /// The icons of the system, and those an application adds with [`IconName::custom`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum IconName {
            $($variant,)*
            Custom(CustomIcon),
        }

        impl IconName {
            /// The icons of the system.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The name used in the design reference.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                    Self::Custom(_) => "custom",
                }
            }

            fn rest_svg(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => {
                        include_bytes!(concat!("../assets/icons/", $name, ".svg"))
                    })*
                    Self::Custom(icon) => icon.rest,
                }
            }

            /// The active drawing, for icons that have a face to fill.
            fn active_svg(self) -> Option<&'static [u8]> {
                match self {
                    $(Self::$variant => icons!(@active $name $($facet)?),)*
                    Self::Custom(icon) => icon.active,
                }
            }
        }
    };
    (@active $name:literal facet) => {
        Some(include_bytes!(concat!("../assets/icons/", $name, "-active.svg")))
    };
    (@active $name:literal) => {
        None
    };
}

icons! {
    Home => "home", facet;
    Inbox => "inbox", facet;
    Roadmap => "roadmap", facet;
    Board => "board", facet;
    List => "list";
    Milestone => "milestone", facet;
    Search => "search", facet;
    Plus => "plus";
    Minus => "minus";
    Close => "close";
    Check => "check";
    CaretLeft => "caret-left";
    CaretRight => "caret-right";
    CaretDown => "caret-down";
    CaretUp => "caret-up";
    ArrowUp => "arrow-up";
    ArrowRight => "arrow-right";
    ArrowDown => "arrow-down";
    External => "external";
    Sort => "sort";
    Settings => "settings", facet;
    Filter => "filter", facet;
    Sliders => "sliders", facet;
    More => "more";
    Grip => "grip";
    Branch => "branch", facet;
    Merge => "merge", facet;
    Diff => "diff";
    Terminal => "terminal", facet;
    Code => "code";
    Tokens => "tokens";
    Command => "command";
    User => "user", facet;
    Agent => "agent", facet;
    Lock => "lock", facet;
    Bug => "bug", facet;
    Success => "success";
    Warning => "warning";
    Danger => "danger";
    Info => "info";
    Copy => "copy", facet;
    Swatch => "swatch", facet;
    Glass => "glass", facet;
    Type => "type";
    Ruler => "ruler", facet;
    Components => "components", facet;
    Project => "project", facet;
    File => "file", facet;
    Folder => "folder", facet;
    Columns => "columns", facet;
    Sidebar => "sidebar", facet;
    Tag => "tag", facet;
    Plug => "plug", facet;
    Play => "play", facet;
    Pause => "pause", facet;
    Stop => "stop";
    Trash => "trash", facet;
    Edit => "edit", facet;
    Link => "link";
    Calendar => "calendar", facet;
    Clock => "clock", facet;
    Eye => "eye", facet;
    Refresh => "refresh";
    Chat => "chat", facet;
    Bell => "bell", facet;
}

/// The drawings of an icon that belongs to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CustomIcon {
    rest: &'static [u8],
    active: Option<&'static [u8]>,
}

impl IconName {
    /// An icon of the application, from an SVG file on a 16px grid. Only its opacity is used: the
    /// colour comes from the text around it.
    ///
    /// ```ignore
    /// const ROCKET: IconName = IconName::custom(include_bytes!("rocket.svg"), None);
    /// ```
    ///
    /// `active` is the drawing used for the current item, with its shaded face filled.
    #[must_use]
    pub const fn custom(rest: &'static [u8], active: Option<&'static [u8]>) -> Self {
        Self::Custom(CustomIcon { rest, active })
    }
}

/// An icon, drawn in the text colour of its parent unless a colour is set.
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    active: bool,
    size: Pixels,
    color: Option<Hsla>,
}

impl Icon {
    #[must_use]
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            active: false,
            size: size::ICON,
            color: None,
        }
    }

    /// Fill the shaded face, so the active state does not depend on colour.
    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    #[must_use]
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl From<IconName> for Icon {
    fn from(name: IconName) -> Self {
        Self::new(name)
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let data = self
            .name
            .active_svg()
            .filter(|_| self.active)
            .unwrap_or_else(|| self.name.rest_svg());
        svg()
            .data(data)
            .size(self.size)
            .flex_none()
            .text_color(self.color.unwrap_or_else(|| window.text_style().color))
    }
}
