//! Formatted text, written in Markdown. Needs the `markdown` feature.

use std::{iter::Peekable, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText,
    IntoElement, RenderOnce, Role, SharedString, StrikethroughStyle, StyledText, UnderlineStyle,
    Window, div, prelude::*, px,
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::{
    components::{
        ValueHandler,
        button::ButtonSize,
        code::{CodeBlock, CodeLine},
        copy_button::CopyButton,
        roving::group_focus,
    },
    icon::{Icon, IconName},
    metrics::{radius, space},
    surface::inner_line,
    theme::{ActiveTheme, Theme},
    typography::{TextStyles, Typeface},
};

type Highlighter = Rc<dyn Fn(&str, &str) -> Vec<CodeLine>>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    is_bold: bool,
    is_italic: bool,
    is_struck: bool,
    is_code: bool,
    is_link: bool,
}

/// A line of text, with the ranges that have a style and those that lead somewhere.
#[derive(Debug, Default, PartialEq, Eq)]
struct Inline {
    text: String,
    styles: Vec<(Range<usize>, Style)>,
    links: Vec<(Range<usize>, SharedString)>,
}

impl Inline {
    fn push(&mut self, text: &str, style: Style) {
        let start = self.text.len();
        self.text.push_str(text);
        if style != Style::default() {
            self.styles.push((start..self.text.len(), style));
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Item {
    /// Whether it is done, in a list of tasks.
    checked: Option<bool>,
    blocks: Vec<Block>,
}

#[derive(Debug, PartialEq, Eq)]
enum Block {
    Paragraph(Inline),
    Heading(HeadingLevel, Inline),
    Code {
        language: String,
        code: String,
    },
    Quote(Vec<Block>),
    List {
        first: Option<u64>,
        items: Vec<Item>,
    },
    Table(Vec<Vec<Inline>>),
    Rule,
}

struct Reader<'a> {
    events: Peekable<Parser<'a>>,
}

impl<'a> Reader<'a> {
    fn read(source: &'a str) -> Vec<Block> {
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        let events = Parser::new_ext(source, options).peekable();
        Self { events }.blocks()
    }

    /// The blocks up to the end of the one that contains them, which is consumed.
    fn blocks(&mut self) -> Vec<Block> {
        let mut blocks = Vec::new();
        while let Some(event) = self.events.peek() {
            match event {
                Event::End(_) => {
                    self.events.next();
                    break;
                }
                Event::Start(tag) if !is_inline(tag) => {
                    if let Some(Event::Start(tag)) = self.events.next() {
                        blocks.extend(self.block(tag));
                    }
                }
                Event::Rule => {
                    self.events.next();
                    blocks.push(Block::Rule);
                }
                // The text of a tight list is not in a paragraph.
                _ => {
                    let mut inline = Inline::default();
                    self.inline_run(&mut inline);
                    if !inline.text.is_empty() {
                        blocks.push(Block::Paragraph(inline));
                    }
                }
            }
        }
        blocks
    }

    fn block(&mut self, tag: Tag<'a>) -> Vec<Block> {
        let block = match tag {
            Tag::Heading { level, .. } => Block::Heading(level, self.inline()),
            Tag::BlockQuote(_) => Block::Quote(self.blocks()),
            Tag::CodeBlock(kind) => Block::Code {
                language: match kind {
                    CodeBlockKind::Fenced(language) => language.to_string(),
                    CodeBlockKind::Indented => String::new(),
                },
                code: self.inline().text,
            },
            Tag::List(first) => Block::List {
                first,
                items: self.items(),
            },
            Tag::Table(_) => Block::Table(self.table()),
            Tag::Paragraph | Tag::HtmlBlock => Block::Paragraph(self.inline()),
            // Extensions that are not enabled: keep their content.
            _ => return self.blocks(),
        };
        vec![block]
    }

    fn items(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        while let Some(Event::Start(_)) = self.events.next() {
            // In a loose list, the mark is inside of the first paragraph.
            let mut checked = None;
            if let Some(Event::TaskListMarker(is_done)) = self.events.peek() {
                checked = Some(*is_done);
                self.events.next();
            }
            items.push(Item {
                checked,
                blocks: self.blocks(),
            });
        }
        items
    }

    /// The rows of a table, its header first.
    fn table(&mut self) -> Vec<Vec<Inline>> {
        let mut rows = Vec::new();
        while let Some(Event::Start(_)) = self.events.next() {
            let mut cells = Vec::new();
            while let Some(Event::Start(_)) = self.events.next() {
                cells.push(self.inline());
            }
            rows.push(cells);
        }
        rows
    }

    /// The text up to the end of its block, which is consumed.
    fn inline(&mut self) -> Inline {
        let mut inline = Inline::default();
        self.inline_run(&mut inline);
        self.events.next();
        inline
    }

    /// The text up to something that is not inline.
    fn inline_run(&mut self, inline: &mut Inline) {
        let mut style = Style::default();
        let mut outer = Vec::new();
        let mut link = None;
        loop {
            match self.events.peek() {
                None => return,
                Some(Event::Start(tag)) if !is_inline(tag) => return,
                Some(Event::End(tag)) if !is_inline_end(*tag) => return,
                Some(Event::Rule) => return,
                Some(_) => {}
            }
            let Some(event) = self.events.next() else {
                return;
            };
            match event {
                Event::Start(tag) => {
                    outer.push(style);
                    match tag {
                        Tag::Strong => style.is_bold = true,
                        Tag::Emphasis => style.is_italic = true,
                        Tag::Strikethrough => style.is_struck = true,
                        // An image is shown by its description, which leads to it.
                        Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                            style.is_link = true;
                            link = Some((inline.text.len(), dest_url.to_string()));
                        }
                        _ => {}
                    }
                }
                Event::End(tag) => {
                    style = outer.pop().unwrap_or_default();
                    if matches!(tag, TagEnd::Link | TagEnd::Image)
                        && let Some((start, url)) = link.take()
                        && start < inline.text.len()
                    {
                        inline.links.push((start..inline.text.len(), url.into()));
                    }
                }
                Event::Code(code) => {
                    let style = Style {
                        is_code: true,
                        ..style
                    };
                    inline.push(&code, style);
                }
                Event::SoftBreak => inline.push(" ", style),
                Event::HardBreak => inline.push("\n", style),
                Event::TaskListMarker(is_done) => {
                    inline.push(if is_done { "[x] " } else { "[ ] " }, style);
                }
                // HTML is shown as it is written, and never interpreted.
                Event::Text(text)
                | Event::Html(text)
                | Event::InlineHtml(text)
                | Event::InlineMath(text)
                | Event::DisplayMath(text)
                | Event::FootnoteReference(text) => inline.push(&text, style),
                Event::Rule => {}
            }
        }
    }
}

fn is_inline(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}

fn is_inline_end(tag: TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image
    )
}

/// Whether a link may be given to the system without asking the application.
///
/// The text often comes from someone else, and other schemes can start a program.
fn is_safe_url(url: &str) -> bool {
    let url = url.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

/// A text written in Markdown, in the text style of the parent.
///
/// HTML is shown as text and images by their description. The text cannot be selected.
#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    on_link: ValueHandler<SharedString>,
    highlight: Option<Highlighter>,
}

impl Markdown {
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            on_link: Rc::new(|url, _, cx| {
                if is_safe_url(&url) {
                    cx.open_url(&url);
                }
            }),
            highlight: None,
        }
    }

    /// Decide what a link does. By default, web and mail addresses open outside of the
    /// application, and the other links do nothing.
    #[must_use]
    pub fn on_link(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_link = Rc::new(handler);
        self
    }

    /// Colour the code: receives the language, which may be empty, and the code.
    #[must_use]
    pub fn highlight(
        mut self,
        highlighter: impl Fn(&str, &str) -> Vec<CodeLine> + 'static,
    ) -> Self {
        self.highlight = Some(Rc::new(highlighter));
        self
    }
}

/// Draws the blocks, and numbers what needs an identifier.
struct Writer<'a> {
    id: ElementId,
    on_link: ValueHandler<SharedString>,
    highlight: Option<Highlighter>,
    count: usize,
    theme: Theme,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl Writer<'_> {
    fn next_id(&mut self) -> ElementId {
        self.count += 1;
        ElementId::from((self.id.clone(), self.count.to_string()))
    }

    fn inline(&mut self, inline: &Inline) -> AnyElement {
        let text = SharedString::from(&inline.text);
        let mut focused = None;
        let mut stops = Vec::new();
        for (index, (range, url)) in inline.links.iter().enumerate() {
            let id = self.next_id();
            let (handle, has_ring) = group_focus(&id, self.window, self.cx);
            if has_ring {
                focused = Some(index);
            }
            let (on_link, url) = (self.on_link.clone(), url.clone());
            // A part of a text cannot take the focus, so an element without a size does.
            stops.push(
                div()
                    .id(id)
                    .role(Role::Link)
                    .aria_label(SharedString::from(&inline.text[range.clone()]))
                    .track_focus(&handle)
                    .absolute()
                    .size(px(1.))
                    .on_click(move |_, window, cx| on_link(url.clone(), window, cx)),
            );
        }
        let theme = &self.theme;
        let focused = focused.map(|index| inline.links[index].0.clone());
        let highlights = inline.styles.iter().map(|(range, style)| {
            let has_focus = focused
                .as_ref()
                .is_some_and(|link| link.start <= range.start && range.end <= link.end);
            let highlight = HighlightStyle {
                font_weight: style.is_bold.then_some(FontWeight::SEMIBOLD),
                font_style: style.is_italic.then_some(FontStyle::Italic),
                background_color: if has_focus {
                    Some(theme.surface.inverse)
                } else {
                    style.is_code.then_some(theme.surface.control)
                },
                color: has_focus.then_some(theme.ink.inverse),
                underline: style.is_link.then_some(UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                }),
                strikethrough: style.is_struck.then_some(StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                }),
                ..HighlightStyle::default()
            };
            (range.clone(), highlight)
        });
        let data = Typeface::Data.family();
        let code = inline.styles.iter().filter(|(_, style)| style.is_code);
        let styled = StyledText::new(text)
            .with_highlights(highlights)
            .with_font_family_overrides(code.map(|(range, _)| (range.clone(), data.clone())));
        if inline.links.is_empty() {
            return styled.into_any_element();
        }
        let on_link = self.on_link.clone();
        let (ranges, urls): (Vec<_>, Vec<_>) = inline.links.iter().cloned().unzip();
        let id = self.next_id();
        div()
            .relative()
            .children(stops)
            .child(
                InteractiveText::new(id, styled).on_click(ranges, move |index, window, cx| {
                    on_link(urls[index].clone(), window, cx);
                }),
            )
            .into_any_element()
    }

    fn blocks(&mut self, blocks: &[Block]) -> Vec<AnyElement> {
        blocks.iter().map(|block| self.block(block)).collect()
    }

    fn code(&mut self, language: &str, code: &str) -> AnyElement {
        let code = code.trim_end_matches('\n');
        let lines = match &self.highlight {
            Some(highlight) => highlight(language, code),
            None => code
                .lines()
                .map(|line| CodeLine::new(None).plain(line))
                .collect(),
        };
        let id = self.next_id();
        div()
            .id(id)
            .relative()
            .w_full()
            .py(space::S1)
            .rounded(radius::CONTROL)
            .bg(self.theme.surface.sheet)
            // Not an inner line: the lines of code have a background, which would cover it.
            .border_1()
            .border_color(self.theme.line.strong)
            .child(CodeBlock::new(lines).without_gutter())
            .child(
                div()
                    .absolute()
                    .top(space::S1)
                    .right(space::S1)
                    .bg(self.theme.surface.sheet)
                    .rounded(radius::CONTROL)
                    .child(CopyButton::new("copy", code.to_owned()).size(ButtonSize::Small)),
            )
            .into_any_element()
    }

    fn list(&mut self, first: Option<u64>, items: &[Item]) -> AnyElement {
        let ink = self.theme.ink;
        let rows: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mark = match (item.checked, first) {
                    (Some(true), _) => Icon::new(IconName::Check).into_any_element(),
                    (Some(false), _) => div()
                        .size(px(12.))
                        .m(px(2.))
                        .rounded(radius::MARK)
                        .shadow(vec![inner_line(ink.mid, px(1.))])
                        .into_any_element(),
                    (None, Some(first)) => {
                        format!("{}.", first.saturating_add(index as u64)).into_any_element()
                    }
                    (None, None) => "\u{2022}".into_any_element(),
                };
                let line = self.window.line_height();
                div()
                    .flex()
                    .gap(space::S2)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_end()
                            .min_w(px(20.))
                            .h(line)
                            .text_color(ink.mid)
                            .child(mark),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .gap(space::S1)
                            .children(self.blocks(&item.blocks)),
                    )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .children(rows)
            .into_any_element()
    }

    fn table(&mut self, rows: &[Vec<Inline>]) -> AnyElement {
        let line = self.theme.line;
        let rows: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(index, cells)| {
                let is_header = index == 0;
                let cells: Vec<_> = cells
                    .iter()
                    .map(|cell| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .py(px(6.))
                            .px(space::S2)
                            .child(self.inline(cell))
                    })
                    .collect();
                div()
                    .flex()
                    .border_b_1()
                    .border_color(if is_header { line.strong } else { line.hair })
                    .when(is_header, |row| row.font_weight(FontWeight::SEMIBOLD))
                    .children(cells)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(rows)
            .into_any_element()
    }

    fn block(&mut self, block: &Block) -> AnyElement {
        match block {
            Block::Paragraph(inline) => self.inline(inline),
            Block::Heading(level, inline) => {
                let id = self.next_id();
                let text = self.inline(inline);
                div()
                    .id(id)
                    .role(Role::Heading)
                    .aria_level(*level as usize)
                    .pt(space::S2)
                    .map(|heading| match level {
                        HeadingLevel::H1 | HeadingLevel::H2 => heading.text_title(),
                        _ => heading.font_weight(FontWeight::SEMIBOLD),
                    })
                    .child(text)
                    .into_any_element()
            }
            Block::Code { language, code } => self.code(language, code),
            Block::Quote(blocks) => div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .pl(space::S3)
                .border_l_2()
                .border_color(self.theme.line.strong)
                .text_color(self.theme.ink.mid)
                .children(self.blocks(blocks))
                .into_any_element(),
            Block::List { first, items } => self.list(*first, items),
            Block::Table(rows) => self.table(rows),
            Block::Rule => div()
                .h(px(1.))
                .my(space::S1)
                .bg(self.theme.line.strong)
                .into_any_element(),
        }
    }
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The text is only read again when it changes, not at each frame.
        let parsed = window.use_keyed_state((self.id.clone(), "blocks"), cx, |_, _| {
            (SharedString::default(), Rc::new(Vec::new()))
        });
        let blocks = parsed.update(cx, |(source, blocks), _| {
            if *source != self.source {
                *source = self.source.clone();
                *blocks = Rc::new(Reader::read(&self.source));
            }
            blocks.clone()
        });
        let mut writer = Writer {
            id: self.id.clone(),
            on_link: self.on_link,
            highlight: self.highlight,
            count: 0,
            theme: cx.theme().clone(),
            window,
            cx,
        };
        let blocks = writer.blocks(&blocks);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .gap(space::S3)
            .children(blocks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(block: &Block) -> &str {
        match block {
            Block::Paragraph(inline) | Block::Heading(_, inline) => &inline.text,
            other => panic!("not a text: {other:?}"),
        }
    }

    #[test]
    fn nested_lists_keep_what_follows_them() {
        let blocks = Reader::read("- one\n  - inner\n- [x] two\n\nafter");
        let [Block::List { items, .. }, after] = blocks.as_slice() else {
            panic!("a list then a text: {blocks:?}");
        };
        assert_eq!(text(after), "after");
        let [one, two] = items.as_slice() else {
            panic!("two items: {items:?}");
        };
        assert_eq!(text(&one.blocks[0]), "one");
        assert!(matches!(&one.blocks[1], Block::List { items, .. } if items.len() == 1));
        assert_eq!((two.checked, text(&two.blocks[0])), (Some(true), "two"));
    }

    #[test]
    fn a_link_covers_its_text_whatever_the_style_inside() {
        let blocks = Reader::read("See [the **main** `page`](https://example.com) now");
        let [Block::Paragraph(inline)] = blocks.as_slice() else {
            panic!("one paragraph: {blocks:?}");
        };
        assert_eq!(inline.text, "See the main page now");
        let [(range, url)] = inline.links.as_slice() else {
            panic!("one link: {inline:?}");
        };
        assert_eq!(&inline.text[range.clone()], "the main page");
        assert_eq!(url.as_ref(), "https://example.com");
    }

    #[test]
    fn a_table_and_html_become_text() {
        let blocks = Reader::read("| a | b |\n|---|---|\n| 1 | 2 |\n\n<b>raw</b>");
        let [Block::Table(rows), html] = blocks.as_slice() else {
            panic!("a table then a text: {blocks:?}");
        };
        let cells: Vec<Vec<&str>> = rows
            .iter()
            .map(|row| row.iter().map(|cell| cell.text.as_str()).collect())
            .collect();
        assert_eq!(cells, [["a", "b"], ["1", "2"]]);
        assert_eq!(text(html), "<b>raw</b>");
    }

    #[test]
    fn only_web_and_mail_links_open_by_themselves() {
        assert!(is_safe_url("HTTPS://example.com"));
        assert!(is_safe_url("mailto:jane@example.com"));
        for url in ["file:///etc", "javascript:run()", "example.com", "app://x"] {
            assert!(!is_safe_url(url), "{url}");
        }
    }
}
