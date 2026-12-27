//! A text that leads somewhere.

use gpui::{
    App, ClickEvent, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    components::ClickHandler,
    icon::{Icon, IconName},
    metrics::radius,
    surface::FocusRing,
    theme::ActiveTheme,
};

/// Goes to a place. To act on something, use a button.
///
/// The text style is the one of the parent.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    label: SharedString,
    is_external: bool,
    on_click: Option<ClickHandler>,
}

impl Link {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_external: false,
            on_click: None,
        }
    }

    /// Open this address outside of the application, which an icon announces.
    #[must_use]
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        let url = url.into();
        self.is_external = true;
        self.on_click(move |_, _, cx| cx.open_url(&url))
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Link {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (high, low) = (theme.ink.high, theme.ink.low);
        div()
            .id(self.id)
            .role(Role::Link)
            .aria_label(self.label.clone())
            .tab_index(0)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .rounded(radius::MARK)
            .text_color(high)
            .cursor_pointer()
            .focus_ring(theme, None)
            .child(
                div()
                    .border_b_1()
                    .border_color(low)
                    .hover(|style| style.border_color(high))
                    .child(self.label),
            )
            .when(self.is_external, |link| {
                link.child(Icon::new(IconName::External).size(px(12.)))
            })
            .when_some(self.on_click, |link, on_click| {
                link.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx);
                })
            })
    }
}
