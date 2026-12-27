//! The pages about choosing, arranging, talking and measuring. All the data is made up.

use adret::prelude::*;
use gpui::{
    AnyElement, App, AppContext, ElementId, Entity, IntoElement, Keystroke, Pixels, Window, div,
    prelude::*, px, relative, rgb,
};

use crate::pages::{Cx, TICKETS, column, row, section, sheet};

const FILTERS: [&str; 4] = ["Open", "Mine", "Recent", "Archived"];

pub struct Samples {
    password: Entity<TextInput>,
    amount: Entity<TextInput>,
    notes: Entity<TextInput>,
    due: Entity<DatePicker>,
    start: Entity<DatePicker>,
    locked_date: Entity<DatePicker>,
    color: Entity<ColorPicker>,
    reviewers: Entity<Combobox>,
    title: Entity<InlineEdit>,
    locked_title: Entity<InlineEdit>,
    shortcut: Entity<ShortcutRecorder>,
    empty_shortcut: Entity<ShortcutRecorder>,
    refused_shortcut: Entity<ShortcutRecorder>,
    message: Entity<TextInput>,
    next_message: Entity<TextInput>,
    reply: Entity<TextInput>,
    sent: Vec<gpui::SharedString>,
    filters: Vec<usize>,
    is_section_open: bool,
    has_banner: bool,
    sends_digest: bool,
    panel: Pixels,
    open_folders: Vec<ElementId>,
    file: Option<ElementId>,
    tabs: Vec<&'static str>,
    tab: usize,
    steps: Vec<&'static str>,
    line: Option<RowSelection>,
    entry: Option<usize>,
}

fn date(day: u32) -> Option<Date> {
    Date::new(2030, 5, day)
}

/// A handler that receives a value and changes the samples.
fn change<E: 'static, F: Fn(&mut Samples, E) + 'static>(
    cx: &Cx,
    apply: F,
) -> impl Fn(E, &mut Window, &mut App) + 'static + use<E, F> {
    let gallery = cx.entity();
    move |value, _, cx| {
        gallery.update(cx, |gallery, cx| {
            apply(gallery.state.samples_mut(), value);
            cx.notify();
        });
    }
}

impl Samples {
    pub fn new(cx: &mut Cx) -> Self {
        let swatches = [
            ("Slate", 0x64748b),
            ("Red", 0xdc2626),
            ("Amber", 0xd97706),
            ("Green", 0x16a34a),
            ("Blue", 0x2563eb),
            ("Violet", 0x7c3aed),
        ]
        .map(|(name, color)| ColorSwatch::new(name, rgb(color)));
        let shortcut = |keys: &'static str| Keystroke::parse(keys).ok();
        Self {
            password: cx.new(|cx| TextInput::password("Password", cx).value("correct horse")),
            amount: cx.new(|cx| {
                TextInput::number("Timeout", cx)
                    .value("30")
                    .suffix("seconds")
                    .range(0., 120.)
                    .step(5.)
            }),
            notes: cx.new(|cx| {
                TextInput::area("Notes", 2, cx)
                    .max_rows(4)
                    .value("One\nTwo\nThree\nFour\nFive\nThis field scrolls after four lines.")
            }),
            due: cx.new(|cx| {
                let picker = DatePicker::new("Due date", cx)
                    .selected(date(14))
                    .clearable();
                match date(8) {
                    Some(today) => picker.today(today),
                    None => picker,
                }
            }),
            start: cx.new(|cx| {
                DatePicker::new("Start", cx)
                    .placeholder("Choose a day")
                    .invalid(true)
            }),
            locked_date: cx.new(|cx| {
                DatePicker::new("Created", cx)
                    .selected(date(2))
                    .disabled(true)
            }),
            color: cx
                .new(|cx| ColorPicker::new("Colour", swatches, cx).selected(rgb(0x2563eb), cx)),
            reviewers: cx.new(|cx| {
                Combobox::new("Reviewers", ["Jane Doe", "John Roe", "Ada Poe"], cx)
                    .multiple(["Jane Doe", "Ada Poe"])
            }),
            title: cx.new(|cx| InlineEdit::new("Title", "Click this title to change it", cx)),
            locked_title: cx
                .new(|cx| InlineEdit::new("Title", "This one is locked", cx).disabled(true)),
            shortcut: cx
                .new(|cx| ShortcutRecorder::new("Search", cx).shortcut(shortcut("cmd-shift-k"))),
            empty_shortcut: cx.new(|cx| ShortcutRecorder::new("New window", cx)),
            refused_shortcut: cx.new(|cx| {
                let mut recorder =
                    ShortcutRecorder::new("Close", cx).shortcut(shortcut("cmd-shift-k"));
                recorder.set_error(Some("Already used by Search.".into()), cx);
                recorder
            }),
            message: cx.new(|cx| TextInput::composer("Write a message", cx)),
            next_message: cx
                .new(|cx| TextInput::composer("Write a message", cx).value("Then add a test.")),
            reply: cx.new(|cx| TextInput::composer("Reply", cx)),
            sent: Vec::new(),
            filters: vec![0, 2],
            is_section_open: true,
            has_banner: true,
            sends_digest: true,
            panel: px(180.),
            open_folders: vec!["src".into(), "src/views".into()],
            file: Some("src/views/list.rs".into()),
            tabs: vec!["pinned", "list.rs", "main.rs", "notes.md", "terminal"],
            tab: 1,
            steps: vec!["Install", "Build", "Test", "Deliver"],
            line: Some(RowSelection::single(1)),
            entry: Some(2),
        }
    }

    pub fn fields(&self, cx: &mut Cx) -> AnyElement {
        let chips = FILTERS
            .iter()
            .enumerate()
            .map(|(index, name)| ChoiceOption::new(*name).disabled(index == 3));
        let chips = ToggleChips::new("filters", "Filters", chips, self.filters.iter().copied())
            .on_toggle(change(cx, |samples, index: usize| {
                match samples.filters.iter().position(|on| *on == index) {
                    Some(position) => {
                        samples.filters.remove(position);
                    }
                    None => samples.filters.push(index),
                }
            }));
        sheet(
            vec![
                div().child(Field::new("Password", self.password.clone())),
                div().child(Field::new("Timeout", self.amount.clone()).help("From 0 to 120.")),
                div().child(Field::new("Notes", self.notes.clone())),
                div().child(Field::new("Reviewers", self.reviewers.clone())),
                section("Toggle chips", chips, cx),
                section(
                    "Inline edit",
                    column()
                        .gap(space::S1)
                        .text_body()
                        .child(self.title.clone())
                        .child(self.locked_title.clone()),
                    cx,
                ),
            ],
            vec![
                div().child(Field::new("Due date", self.due.clone())),
                div().child(
                    Field::new("Start", self.start.clone()).error(Some("Choose a day.".into())),
                ),
                div().child(Field::new("Created", self.locked_date.clone())),
                section("Colour", self.color.clone(), cx),
                section(
                    "Shortcuts",
                    column()
                        .child(self.shortcut.clone())
                        .child(self.empty_shortcut.clone())
                        .child(self.refused_shortcut.clone()),
                    cx,
                ),
            ],
        )
    }

    pub fn layout(&self, cx: &mut Cx) -> AnyElement {
        let settings = SettingGroup::new("Notifications")
            .description("What reaches you when the window is closed.")
            .action(Button::new("reset", "Reset").variant(ButtonVariant::Ghost))
            .child(
                SettingRow::new(
                    "Daily digest",
                    Switch::new("digest", "Daily digest", self.sends_digest)
                        .without_label()
                        .on_change(change(cx, |samples, on| samples.sends_digest = on)),
                )
                .hint("One message each morning."),
            )
            .child(
                SettingRow::new(
                    "Export folder",
                    Button::new("folder", "Choose").variant(ButtonVariant::Outline),
                )
                .error(Some("The folder is read-only.".into())),
            );
        let banners = column()
            .when(self.has_banner, |banners| {
                let dismiss = change(cx, |samples, (): ()| samples.has_banner = false);
                banners.child(
                    Banner::new("update", Tone::Info, "A new version is ready")
                        .message("It is installed at the next start.")
                        .action(Button::new("restart", "Restart"))
                        .on_dismiss(move |_, window, cx| dismiss((), window, cx)),
                )
            })
            .child(Banner::new("synced", Tone::Success, "Everything is synced"))
            .child(Banner::new(
                "behind",
                Tone::Warning,
                "4 changes are not saved",
            ))
            .child(
                Banner::new("offline", Tone::Danger, "The server does not answer")
                    .message("Changes are kept on this computer.")
                    .action(Button::new("retry", "Retry")),
            );
        let sections = column()
            .gap(space::S1)
            .child(
                Collapsible::new("details", "Details", self.is_section_open)
                    .count(3)
                    .note("Updated today")
                    .on_toggle(change(cx, |samples, open| samples.is_section_open = open))
                    .child("The content sits under the title."),
            )
            .child(Collapsible::new("history", "History", false).count(12));
        let pane = |name: &'static str| div().p(space::S3).text_note().child(name);
        let panes = div()
            .h(px(240.))
            .border_1()
            .border_color(cx.theme().line.strong)
            .child(
                SplitView::new(
                    "split",
                    "Width of the list",
                    self.panel,
                    pane("Drag the edge, or focus it and use the arrows"),
                    SplitView::new(
                        "inner",
                        "Height of the output",
                        px(80.),
                        pane("Output"),
                        pane("Content"),
                    )
                    .vertical()
                    .side(SplitSide::End),
                )
                .limits(px(120.), px(320.))
                .default_size(px(180.))
                .on_resize(change(cx, |samples, size| samples.panel = size)),
            );
        sheet(
            vec![
                div().child(settings),
                section("Collapsible sections", sections, cx),
                section("Resizable panels", panes, cx),
            ],
            vec![
                section("Banners", banners, cx),
                section(
                    "Skeletons",
                    row()
                        .flex_nowrap()
                        .items_start()
                        .child(Skeleton::circle(px(32.)))
                        .child(
                            column()
                                .flex_1()
                                .child(Skeleton::block(relative(0.4), px(16.)))
                                .child(Skeleton::text(3)),
                        ),
                    cx,
                ),
            ],
        )
    }

    fn tree(&self, cx: &mut Cx) -> Tree {
        let is_open = |id: &'static str| self.open_folders.contains(&ElementId::from(id));
        let file =
            |id: &'static str, name: &'static str| TreeNode::new(id, name).icon(IconName::File);
        let folder = |id: &'static str, name: &'static str, children: Vec<TreeNode>| {
            TreeNode::new(id, name)
                .icon(IconName::Folder)
                .children(is_open(id), children)
        };
        let views = vec![
            file("src/views/list.rs", "list.rs").note("Changed"),
            file("src/views/old.rs", "old.rs").disabled(true),
        ];
        let nodes = [
            folder(
                "src",
                "src",
                vec![
                    folder("src/views", "views", views),
                    file("src/main.rs", "main.rs"),
                ],
            ),
            folder("tests", "tests", vec![file("tests/list.rs", "list.rs")]),
            file("notes.md", "notes.md"),
        ];
        let gallery = cx.entity();
        Tree::new("files", "Files", nodes, self.file.clone())
            .on_select(change(cx, |samples, id| samples.file = Some(id)))
            .on_toggle(move |id, must_open, _, cx| {
                gallery.update(cx, |gallery, cx| {
                    let folders = &mut gallery.state.samples_mut().open_folders;
                    folders.retain(|open| *open != id);
                    if must_open {
                        folders.push(id);
                    }
                    cx.notify();
                });
            })
    }

    fn tab_strip(&self, id: &'static str, cx: &mut Cx) -> TabStrip {
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|name| {
                let tab = StripTab::new(*name, *name);
                match *name {
                    "pinned" => tab.icon(IconName::Home).pinned(true),
                    "main.rs" => tab.icon(IconName::File).unsaved(true),
                    "terminal" => tab.icon(IconName::Terminal).attention(true),
                    _ => tab.icon(IconName::File),
                }
            })
            .collect();
        let add = change(cx, |samples, (): ()| {
            if !samples.tabs.contains(&"new") {
                samples.tabs.push("new");
            }
            samples.tab = samples.tabs.len() - 1;
        });
        TabStrip::new(id, "Open files", tabs, self.tab)
            .on_change(change(cx, |samples, index| samples.tab = index))
            .on_close(change(cx, |samples, index: usize| {
                samples.tabs.remove(index);
                if samples.tab >= index {
                    samples.tab = samples.tab.saturating_sub(1);
                }
            }))
            .on_move(change(cx, |samples, item: ItemMove| {
                let current = samples.tabs.get(samples.tab).copied();
                item.apply(&mut samples.tabs);
                let followed = samples.tabs.iter().position(|tab| Some(*tab) == current);
                samples.tab = followed.unwrap_or(0);
            }))
            .on_add(move |window, cx| add((), window, cx))
    }

    pub fn collections(&self, cx: &mut Cx) -> AnyElement {
        let steps = self
            .steps
            .iter()
            .map(|step| ReorderableRow::new(*step, *step, *step));
        let steps = ReorderableList::new(
            "steps",
            "Steps",
            steps,
            change(cx, |samples, item: ItemMove| item.apply(&mut samples.steps)),
        );
        let lines = VirtualList::new("lines", "Lines", 20_000, self.line, |index, _, _| {
            ListRow::new(index, format!("Line {}", index + 1))
                .icon(IconName::File)
                .action(IconButton::new("archive", IconName::Inbox, "Archive"))
        })
        .on_select(change(cx, |samples, line| samples.line = Some(line)));
        let entries = DataTable::new(
            "entries",
            "Entries",
            [
                Column::new("ID").data().width(px(80.)),
                Column::new("Name"),
                Column::new("Amount").numeric().width(px(90.)),
            ],
        )
        .lazy_rows(20_000, |index, _, _| {
            vec![
                (index + 1).to_string().into_any_element(),
                format!("Entry {}", index + 1).into_any_element(),
                (index * 7 % 100).to_string().into_any_element(),
            ]
        })
        .selected(self.entry)
        .on_select(change(cx, |samples, row| samples.entry = Some(row)));
        let grouped = TICKETS
            .iter()
            .take(4)
            .map(|ticket| ListRow::new(ticket.reference, ticket.title).reference(ticket.reference));
        let grouped = List::new("grouped", "Tickets", grouped, None)
            .heading(0, "Today")
            .heading(2, "Yesterday");
        sheet(
            vec![
                section("Tab strip", self.tab_strip("tabs", cx), cx),
                section(
                    "Vertical tab strip",
                    div()
                        .w(px(200.))
                        .child(self.tab_strip("vertical-tabs", cx).vertical()),
                    cx,
                ),
                section("Tree", self.tree(cx), cx),
            ],
            vec![
                section("Reorderable rows", steps, cx),
                section("Groups", grouped, cx),
                section("20 000 rows", div().h(px(130.)).child(lines), cx),
                section(
                    "20 000 rows, in a table",
                    div().h(px(150.)).child(entries),
                    cx,
                ),
            ],
        )
    }

    pub fn conversation(&self, cx: &mut Cx) -> AnyElement {
        let copy = |id: &'static str| IconButton::new(id, IconName::Copy, "Copy the message");
        let sent = self
            .sent
            .iter()
            .enumerate()
            .map(|(index, text)| ChatMessage::new(index, "You").own().child(text.clone()));
        let messages = column()
            .gap(space::S4)
            .child(
                ChatMessage::new("question", "You")
                    .own()
                    .note("10:24")
                    .child("Why is the list slow?"),
            )
            .child(
                ChatMessage::new("answer", "Assistant")
                    .note("10:25")
                    .child(answer())
                    .action(copy("copy"))
                    .action(IconButton::new("again", IconName::Refresh, "Answer again")),
            )
            .child(
                ChatMessage::new("refused", "You")
                    .own()
                    .error("Not sent. The network is down.")
                    .child("Fix it, please."),
            )
            .children(sent)
            .child(ChatMessage::new("live", "Assistant").live(true));
        let composers = column()
            .child(
                Composer::new("composer", &self.message)
                    .attachment(Tag::new("file", "list.rs").on_remove(|_, _| {}))
                    .action(IconButton::new("attach", IconName::Plus, "Attach a file"))
                    .on_send(change(cx, |samples, text| samples.sent.push(text))),
            )
            .child(
                Composer::new("running", &self.next_message)
                    .running(true)
                    .on_stop(|_, _| {}),
            );
        let thread = CommentThread::new("thread", "src/views/list.rs, line 42")
            .status(Badge::new("Resolved").tone(Tone::Success))
            .comment(
                Comment::new("first", "Jane Doe")
                    .note("Yesterday")
                    .action(IconButton::new("more", IconName::More, "More actions"))
                    .child("Should this keep the selection?"),
            )
            .comment(
                Comment::new("second", "John Roe")
                    .note("Today")
                    .child("Yes. It does now."),
            )
            .reply(Composer::new("reply", &self.reply).on_send(|_, _, _| {}))
            .action(Button::new("reopen", "Reopen"));
        sheet(
            vec![
                section("Messages", messages, cx),
                section("Composer", composers, cx),
            ],
            vec![
                section("Comment thread", thread, cx),
                #[cfg(feature = "markdown")]
                section("Markdown", markdown(), cx),
            ],
        )
    }

    pub fn figures(&self, cx: &mut Cx) -> AnyElement {
        let tiles = row()
            .items_stretch()
            .child(
                StatTile::new("Visits", "12 480")
                    .change(Tone::Success, "8% more")
                    .note("Last 7 days"),
            )
            .child(
                StatTile::new("Errors", "31")
                    .change(Tone::Danger, "12 more")
                    .note("Last 7 days"),
            )
            .child(StatTile::new("Median time", "240 ms").note("Unchanged"));
        let bars = RankedBars::new(
            "Pages",
            [
                RankedBar::new("Settings", 310., "310"),
                RankedBar::new("Home", 1240., "1 240"),
                RankedBar::new("Search", 820., "820"),
                RankedBar::new("Help", 0., "0"),
            ],
        );
        let options = |_: &mut Window, _: &mut App| -> Vec<MenuEntry> {
            vec![
                MenuItem::new("Show the labels")
                    .checked(true)
                    .keeps_open()
                    .into(),
                MenuItem::new("Move to")
                    .icon(IconName::Folder)
                    .submenu(|_, _| {
                        ["Inbox", "Archive"]
                            .map(|name| MenuItem::new(name).into())
                            .into()
                    })
                    .into(),
            ]
        };
        sheet(
            vec![
                section("Stat tiles", tiles, cx),
                section("Ranked bars", bars, cx),
                section(
                    "Work of unknown length",
                    Progress::indeterminate("Looking for updates"),
                    cx,
                ),
            ],
            vec![
                section(
                    "Copy",
                    row()
                        .child(CopyButton::new("copy", "example"))
                        .child(CopyButton::new("copy-label", "example").label("Copy the link")),
                    cx,
                ),
                section(
                    "Links",
                    row()
                        .text_body()
                        .child(Link::new("web", "Documentation").url("https://example.com"))
                        .child(Link::new("inside", "Open the settings").on_click(|_, _, _| {})),
                    cx,
                ),
                section(
                    "Split button, and a menu inside a menu",
                    row().child(
                        ButtonGroup::new("save", "Save")
                            .button(Button::new("save", "Save").variant(ButtonVariant::Primary))
                            .button(DropdownMenu::new(
                                "ways",
                                "Other ways to save",
                                IconButton::new("open", IconName::CaretDown, "Other ways to save")
                                    .variant(ButtonVariant::Primary),
                                options,
                            )),
                    ),
                    cx,
                ),
                section(
                    "Popover opened by any element",
                    row().child(
                        Popover::new(
                            "person",
                            "Jane Doe",
                            Trigger::element("Jane Doe", Avatar::new("Jane Doe")),
                            |_, _| div().child("This popover is 360px wide."),
                        )
                        .width(px(360.)),
                    ),
                    cx,
                ),
                section(
                    "Tooltip with a description",
                    row().child(
                        div()
                            .id("explained")
                            .text_body()
                            .tooltip(
                                Tooltip::new("Median time")
                                    .description(
                                        "Half of the requests are faster, and half are slower.",
                                    )
                                    .build(),
                            )
                            .child("Hover over this text"),
                    ),
                    cx,
                ),
            ],
        )
    }
}

#[cfg(feature = "markdown")]
fn answer() -> AnyElement {
    let text = "Each frame builds **every row**. Use `VirtualList`, which only builds those on \
                screen. See [the example](https://example.com).";
    Markdown::new("text", text).into_any_element()
}

#[cfg(not(feature = "markdown"))]
fn answer() -> AnyElement {
    "Each frame builds every row. Use VirtualList, which only builds those on screen."
        .into_any_element()
}

#[cfg(feature = "markdown")]
fn markdown() -> gpui::Div {
    let source = "# Release notes\n\
        Text with **bold**, *italic*, ~~removed~~, `code` and [a link](https://example.com).\n\n\
        - One\n  1. Nested\n  2. List\n- [x] Done\n- [ ] To do\n\n\
        > A quote, on\n> two lines.\n\n\
        ```rust\nlet answer = 42;\nprintln!(\"{answer}\");\n```\n\n\
        | Name | Value |\n|---|---|\n| Width | `240px` |\n| Height | auto |\n\n---\n\n\
        Raw <b>HTML</b> stays text.";
    div()
        .text_body()
        .child(Markdown::new("markdown", source).highlight(|_, code| {
            code.lines()
                .map(|line| match line.strip_prefix("let") {
                    Some(rest) => CodeLine::new(None).span(Syntax::Keyword, "let").plain(rest),
                    None => CodeLine::new(None).plain(line),
                })
                .collect()
        }))
}
