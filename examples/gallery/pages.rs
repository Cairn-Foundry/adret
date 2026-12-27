//! The pages of the gallery. All the data is made up.

use adret::prelude::*;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, SharedString, Window, div,
    prelude::*, px,
};

use crate::{Gallery, samples::Samples};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Board,
    Actions,
    Inputs,
    Status,
    Floating,
    Data,
    Fields,
    Layout,
    Collections,
    Conversation,
    Figures,
    Agents,
    Editor,
    Icons,
}

impl Page {
    pub const ALL: [Self; 14] = [
        Self::Board,
        Self::Actions,
        Self::Inputs,
        Self::Status,
        Self::Floating,
        Self::Data,
        Self::Fields,
        Self::Layout,
        Self::Collections,
        Self::Conversation,
        Self::Figures,
        Self::Agents,
        Self::Editor,
        Self::Icons,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Board => "Board",
            Self::Actions => "Actions",
            Self::Inputs => "Inputs",
            Self::Status => "Status",
            Self::Floating => "Floating",
            Self::Data => "Data",
            Self::Fields => "Fields",
            Self::Layout => "Layout",
            Self::Collections => "Collections",
            Self::Conversation => "Conversation",
            Self::Figures => "Figures",
            Self::Agents => "Agents",
            Self::Editor => "Editor",
            Self::Icons => "Icons",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Board => IconName::Board,
            Self::Actions => IconName::Play,
            Self::Inputs => IconName::Edit,
            Self::Status => IconName::Clock,
            Self::Floating => IconName::Chat,
            Self::Data => IconName::Columns,
            Self::Fields => IconName::Calendar,
            Self::Layout => IconName::Sidebar,
            Self::Collections => IconName::Folder,
            Self::Conversation => IconName::Chat,
            Self::Figures => IconName::Ruler,
            Self::Agents => IconName::Agent,
            Self::Editor => IconName::File,
            Self::Icons => IconName::Components,
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Board => "Drag a card, or press Space on it and use the arrows.",
            Self::Actions => "Everything that triggers. No colour, except to delete.",
            Self::Inputs => "Fields sunk into the sheet, with an outline at 3:1.",
            Self::Status => "Read the shape first, the word next, the colour last.",
            Self::Floating => "What goes above the sheet.",
            Self::Data => "Opaque and quiet surfaces.",
            Self::Fields => "Dates, colours, numbers, secrets and shortcuts.",
            Self::Layout => "What holds the rest: settings, sections and panels.",
            Self::Collections => "Open, close, fold and put in order.",
            Self::Conversation => "Messages, comments and formatted text.",
            Self::Figures => "Read at a glance, then act.",
            Self::Agents => "The work of an agent, without drowning the reader.",
            Self::Editor => "",
            Self::Icons => "At rest, then active.",
        }
    }
}

#[derive(Clone)]
pub struct Ticket {
    pub reference: &'static str,
    pub title: &'static str,
    pub label: &'static str,
    /// The number of stones placed, which is also the index of the column.
    pub stage: usize,
    pub criteria: (usize, usize),
}

const fn ticket(
    reference: &'static str,
    title: &'static str,
    label: &'static str,
    stage: usize,
    criteria: (usize, usize),
) -> Ticket {
    Ticket {
        reference,
        title,
        label,
        stage,
        criteria,
    }
}

pub const TICKETS: [Ticket; 8] = [
    ticket("APP-61", "Attach files to a ticket", "tickets", 0, (0, 3)),
    ticket("APP-58", "Saved views for the board", "board", 0, (0, 2)),
    ticket(
        "APP-49",
        "Move between columns with the arrow keys",
        "board",
        1,
        (0, 3),
    ),
    ticket(
        "APP-46",
        "Archived tickets still count in the progress",
        "milestones",
        1,
        (0, 1),
    ),
    ticket(
        "APP-44",
        "Expose the tickets to other tools",
        "server",
        2,
        (3, 5),
    ),
    ticket(
        "APP-42",
        "Global registry for custom fields",
        "fields",
        2,
        (2, 4),
    ),
    ticket(
        "APP-41",
        "Edit the order of statuses in settings",
        "settings",
        2,
        (1, 3),
    ),
    ticket(
        "APP-39",
        "Assign several people to one ticket",
        "tickets",
        3,
        (3, 3),
    ),
];

const STAGES: [&str; 4] = ["Backlog", "Ready", "In progress", "In review"];

/// What travels with a dragged card.
#[derive(Clone)]
struct DraggedTicket(&'static str);

pub struct State {
    tickets: Vec<Ticket>,
    selected_ticket: Option<&'static str>,
    tab: usize,
    density: usize,
    is_checked: bool,
    is_synced: bool,
    choice: usize,
    has_dialog: bool,
    has_deletion: bool,
    row: Option<RowSelection>,
    table_row: Option<usize>,
    sort: SortDirection,
    tags: Vec<&'static str>,
    title: Entity<TextInput>,
    key: Entity<TextInput>,
    locked: Entity<TextInput>,
    description: Entity<TextInput>,
    filter: Entity<TextInput>,
    name: Entity<TextInput>,
    milestone: Entity<Select>,
    empty_milestone: Entity<Select>,
    labels: Entity<Combobox>,
    samples: Samples,
}

pub type Cx<'a> = Context<'a, Gallery>;

pub fn column() -> Div {
    div().flex().flex_col().gap(space::S3)
}

pub fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(space::S3)
}

pub fn section(title: &'static str, content: impl IntoElement, cx: &App) -> Div {
    column()
        .child(
            div()
                .text_note()
                .text_color(cx.theme().ink.low)
                .child(title),
        )
        .child(content)
}

/// Two columns of sections.
pub fn sheet(left: Vec<Div>, right: Vec<Div>) -> AnyElement {
    let side = |sections: Vec<Div>| {
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .gap(space::S6)
            .children(sections)
    };
    div()
        .id("page")
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .items_start()
                .gap(space::S12)
                .p(space::S6)
                .child(side(left))
                .child(side(right)),
        )
        .into_any_element()
}

impl State {
    pub fn new(_: &mut Window, cx: &mut Cx) -> Self {
        Self {
            tickets: TICKETS.to_vec(),
            selected_ticket: Some("APP-42"),
            tab: 0,
            density: 1,
            is_checked: true,
            is_synced: true,
            choice: 0,
            has_dialog: false,
            has_deletion: false,
            row: Some(RowSelection::single(1)),
            table_row: Some(2),
            sort: SortDirection::Ascending,
            tags: vec!["storage", "fields", "server"],
            title: cx.new(|cx| {
                TextInput::new("Ticket title", cx).placeholder("Short and specific")
            }),
            key: cx.new(|cx| {
                TextInput::new("Project key", cx)
                    .value("APP")
                    .icon(IconName::Project)
                    .invalid(true)
            }),
            locked: cx.new(|cx| {
                TextInput::new("Repository", cx)
                    .value("example")
                    .icon(IconName::Branch)
                    .disabled(true)
            }),
            description: cx.new(|cx| {
                TextInput::area("Description", 3, cx)
                    .placeholder("Describe the outcome")
                    .value("Fields are global. Renaming one updates every ticket that uses it, in every project of the workspace.")
            }),
            filter: cx.new(|cx| {
                TextInput::search("Filter tickets", cx).shortcut(KeyCaps::new(["/"]))
            }),
            name: cx.new(|cx| TextInput::new("Name", cx).placeholder("v1.4")),
            milestone: cx.new(|cx| {
                Select::new("Milestone", ["v1.2", "v1.3", "v2.0"], cx)
                    .icon(IconName::Milestone)
                    .selected(0)
            }),
            empty_milestone: cx.new(|cx| Select::new("Milestone", ["v1.2"], cx).invalid(true)),
            labels: cx.new(|cx| {
                let labels = ["board", "fields", "roadmap", "server", "status", "storage"];
                Combobox::new("Labels", labels, cx)
                    .icon(IconName::Tag)
                    .creatable()
            }),
            samples: Samples::new(cx),
        }
    }

    pub fn samples_mut(&mut self) -> &mut Samples {
        &mut self.samples
    }

    pub fn header(&self, page: Page, cx: &mut Cx) -> ViewHeader {
        let header = ViewHeader::new(page.title()).subtitle(page.subtitle());
        if page != Page::Board {
            return header;
        }
        let tabs = [
            ChoiceOption::new("Board").icon(IconName::Board),
            ChoiceOption::new("List").icon(IconName::List),
            ChoiceOption::new("Milestones").icon(IconName::Milestone),
        ];
        header
            .aside(Tally::new("14 of 22 tickets done, 2 in review", 14, 2, 22))
            .tabs(
                Tabs::new("views", "Views", tabs, self.tab).on_change(cx.processor(
                    |gallery, tab: usize, _, cx| {
                        gallery.state.tab = tab;
                        cx.notify();
                    },
                )),
            )
    }

    pub fn render(&mut self, page: Page, _: &mut Window, cx: &mut Cx) -> AnyElement {
        match page {
            Page::Board => self.board(cx),
            Page::Actions => self.actions(cx),
            Page::Inputs => self.inputs(cx),
            Page::Status => self.status(cx),
            Page::Floating => self.floating(cx),
            Page::Data => self.data(cx),
            Page::Fields => self.samples.fields(cx),
            Page::Layout => self.samples.layout(cx),
            Page::Collections => self.samples.collections(cx),
            Page::Conversation => self.samples.conversation(cx),
            Page::Figures => self.samples.figures(cx),
            Page::Agents => agents(cx),
            Page::Editor => editor(cx),
            Page::Icons => icons(cx),
        }
    }

    fn move_ticket(&mut self, reference: &str, stage: usize) {
        if let Some(ticket) = self
            .tickets
            .iter_mut()
            .find(|ticket| ticket.reference == reference)
        {
            ticket.stage = stage;
        }
    }

    fn board(&self, cx: &mut Cx) -> AnyElement {
        let columns = STAGES.iter().enumerate().map(|(stage, name)| {
            let tickets: Vec<&Ticket> = self
                .tickets
                .iter()
                .filter(|ticket| ticket.stage == stage)
                .collect();
            let count = tickets.len();
            let cards: Vec<Card> = tickets
                .into_iter()
                .map(|ticket| self.card(ticket, cx))
                .collect();
            BoardColumn::new(*name, *name, count)
                .stage(StageMark::new(stage).live(stage == 2))
                .on_add(|_, _, _| {})
                .on_drop(cx.listener(move |gallery, dragged: &DraggedTicket, _, cx| {
                    gallery.state.move_ticket(dragged.0, stage);
                    cx.notify();
                }))
                .children(cards)
        });
        let columns: Vec<_> = columns.collect();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                Toolbar::new()
                    .start(
                        Button::new("filter", "Filter")
                            .icon(IconName::Filter)
                            .variant(ButtonVariant::Ghost),
                    )
                    .start(
                        Button::new("group", "Group by status")
                            .icon(IconName::Columns)
                            .trailing_icon(IconName::CaretDown)
                            .variant(ButtonVariant::Ghost),
                    )
                    .end(
                        IconButton::new("display", IconName::Sliders, "Display options")
                            .variant(ButtonVariant::Ghost),
                    ),
            )
            .child(div().flex().flex_1().min_h_0().children(columns))
            .into_any_element()
    }

    fn card(&self, ticket: &Ticket, cx: &mut Cx) -> Card {
        let reference = ticket.reference;
        let stage = ticket.stage;
        let card = Card::new(reference, ticket.title)
            .reference(reference)
            .label(ticket.label)
            .steps(ticket.criteria.0, ticket.criteria.1)
            .selected(self.selected_ticket == Some(reference))
            .draggable(DraggedTicket(reference))
            .on_click(cx.listener(move |gallery, _, _, cx| {
                gallery.state.selected_ticket = Some(reference);
                cx.notify();
            }))
            .on_move(
                cx.processor(move |gallery, direction: MoveDirection, _, cx| {
                    let target = match direction {
                        MoveDirection::Left => stage.saturating_sub(1),
                        MoveDirection::Right => (stage + 1).min(STAGES.len() - 1),
                        MoveDirection::Up | MoveDirection::Down => stage,
                    };
                    gallery.state.move_ticket(reference, target);
                    cx.notify();
                }),
            );
        match reference {
            "APP-44" => card.flag(IconName::ArrowUp, "High").activity(
                IconName::Agent,
                "An agent is working",
                "12 min",
            ),
            "APP-46" => card.flag(IconName::Bug, "Bug"),
            "APP-41" => card.notice(IconName::Lock, "Blocked by APP-42"),
            "APP-42" | "APP-39" => card.person("Jane Doe"),
            _ => card,
        }
    }

    fn actions(&self, cx: &mut Cx) -> AnyElement {
        let variants = [
            ("Primary", ButtonVariant::Primary),
            ("Secondary", ButtonVariant::Secondary),
            ("Outline", ButtonVariant::Outline),
            ("Ghost", ButtonVariant::Ghost),
            ("Danger", ButtonVariant::Danger),
            ("Destructive", ButtonVariant::Destructive),
        ];
        let buttons = |state: &'static str, change: fn(Button) -> Button| {
            row().children(variants.map(|(name, variant)| {
                change(
                    Button::new(SharedString::from(format!("{state}-{name}")), name)
                        .variant(variant),
                )
            }))
        };
        let icon_variants = [
            ButtonVariant::Secondary,
            ButtonVariant::Outline,
            ButtonVariant::Ghost,
        ];
        let icon_buttons = |toggled: bool| {
            row().children(icon_variants.map(|variant| {
                IconButton::new(
                    SharedString::from(format!("{variant:?}-{toggled}")),
                    IconName::Filter,
                    "Filter",
                )
                .variant(variant)
                .toggled(toggled)
                .keys(KeyCaps::new(["F"]))
            }))
        };
        sheet(
            vec![
                section("Rest", buttons("rest", |button| button), cx),
                section(
                    "Disabled",
                    buttons("disabled", |button| button.disabled(true)),
                    cx,
                ),
                section(
                    "Loading",
                    buttons("loading", |button| button.loading(true)),
                    cx,
                ),
                section(
                    "Sizes and content",
                    row()
                        .child(Button::new("small", "Small").size(ButtonSize::Small))
                        .child(Button::new("default", "Default"))
                        .child(Button::new("large", "Large").size(ButtonSize::Large))
                        .child(
                            Button::new("new", "New ticket")
                                .icon(IconName::Plus)
                                .variant(ButtonVariant::Primary),
                        )
                        .child(
                            Button::new("keys", "Search")
                                .icon(IconName::Search)
                                .keys(KeyCaps::new(["/"]))
                                .variant(ButtonVariant::Outline),
                        ),
                    cx,
                ),
            ],
            vec![
                section("Icon buttons", icon_buttons(false), cx),
                section("Toggled", icon_buttons(true), cx),
                section(
                    "Groups",
                    row()
                        .child(
                            ButtonGroup::new("create", "Create")
                                .button(
                                    Button::new("new", "New ticket")
                                        .variant(ButtonVariant::Primary),
                                )
                                .button(
                                    IconButton::new("more", IconName::CaretDown, "More ways")
                                        .variant(ButtonVariant::Primary),
                                ),
                        )
                        .child(
                            ButtonGroup::new("edit", "Edit")
                                .button(Button::new("copy", "Copy").variant(ButtonVariant::Outline))
                                .button(Button::new("move", "Move").variant(ButtonVariant::Outline))
                                .button(
                                    Button::new("link", "Link").variant(ButtonVariant::Outline),
                                ),
                        ),
                    cx,
                ),
                section(
                    "Key caps",
                    row()
                        .text_color(cx.theme().ink.mid)
                        .child(KeyCaps::new(["F"]))
                        .child(KeyCaps::chord("K"))
                        .child(KeyCaps::new([
                            adret::components::key_caps::ENTER,
                            adret::components::key_caps::ESCAPE,
                            adret::components::key_caps::DELETE,
                        ])),
                    cx,
                ),
            ],
        )
    }

    fn inputs(&self, cx: &mut Cx) -> AnyElement {
        let choices = column()
            .gap(space::S1)
            .child(
                Checkbox::new("checked", "Show criteria", self.is_checked).on_change(cx.processor(
                    |gallery, checked: bool, _, cx| {
                        gallery.state.is_checked = checked;
                        cx.notify();
                    },
                )),
            )
            .child(Checkbox::new("mixed", "2 of 5 selected", false).mixed())
            .child(Checkbox::new("off", "Disabled", true).disabled(true))
            .child(Checkbox::new("invalid", "Accept the terms", false).invalid(true));
        let switches = column()
            .gap(space::S1)
            .child(
                Switch::new("sync", "Sync with the server", self.is_synced).on_change(
                    cx.processor(|gallery, on: bool, _, cx| {
                        gallery.state.is_synced = on;
                        cx.notify();
                    }),
                ),
            )
            .child(Switch::new("saving", "Applying", true).loading(true))
            .child(Switch::new("locked", "Disabled", false).disabled(true));
        sheet(
            vec![
                div().child(
                    Field::new("Ticket title", self.title.clone()).help("Shown on the board."),
                ),
                div().child(
                    Field::new("Project key", self.key.clone())
                        .error(Some("APP is already used.".into())),
                ),
                div().child(Field::new("Repository", self.locked.clone())),
                div().child(Field::new("Description", self.description.clone())),
                div().child(Field::new("Filter", self.filter.clone())),
            ],
            vec![
                div().child(Field::new("Milestone", self.milestone.clone())),
                div().child(
                    Field::new("Next milestone", self.empty_milestone.clone())
                        .error(Some("Choose a milestone.".into())),
                ),
                div().child(Field::new("Labels", self.labels.clone())),
                section("Checkboxes", choices, cx),
                section("Switches", switches, cx),
                section(
                    "Radio",
                    RadioGroup::new(
                        "start",
                        "Start",
                        [
                            ChoiceOption::new("Now"),
                            ChoiceOption::new("Next free slot"),
                            ChoiceOption::new("Never").disabled(true),
                        ],
                        Some(self.choice),
                    )
                    .on_change(cx.processor(|gallery, choice, _, cx| {
                        gallery.state.choice = choice;
                        cx.notify();
                    })),
                    cx,
                ),
                section(
                    "Segmented control",
                    row().child(
                        SegmentedControl::new(
                            "density",
                            "Density",
                            ["Compact", "Default", "Large"],
                            self.density,
                        )
                        .on_change(cx.processor(
                            |gallery, density, _, cx| {
                                gallery.state.density = density;
                                cx.notify();
                            },
                        )),
                    ),
                    cx,
                ),
            ],
        )
    }

    fn status(&self, cx: &mut Cx) -> AnyElement {
        let stages = ["Backlog", "Ready", "In progress", "In review", "Done"];
        let tags = self.tags.iter().map(|tag| {
            let tag = *tag;
            Tag::new(tag, tag).on_remove({
                let gallery = cx.entity();
                move |_, cx| {
                    gallery.update(cx, |gallery, cx| {
                        gallery.state.tags.retain(|kept| *kept != tag);
                        cx.notify();
                    });
                }
            })
        });
        let tags = row().children(tags.collect::<Vec<_>>());
        sheet(
            vec![
                section(
                    "Ticket status",
                    column()
                        .gap(space::S2)
                        .children(stages.iter().enumerate().map(|(stage, name)| {
                            row()
                                .gap(space::S2)
                                .text_label()
                                .child(StageMark::new(stage).live(stage == 2))
                                .child(*name)
                        })),
                    cx,
                ),
                section(
                    "Two to six stages",
                    row()
                        .gap(space::S4)
                        .children((2..=6).map(|count| StageMark::new(count - 1).stages(count))),
                    cx,
                ),
                section(
                    "Process",
                    column()
                        .gap(space::S2)
                        .text_label()
                        .child(StatusDot::new(ProcessState::Running, "Running"))
                        .child(StatusDot::new(ProcessState::Queued, "Queued"))
                        .child(StatusDot::new(ProcessState::Stopped, "Stopped"))
                        .child(StatusDot::new(ProcessState::Finished, "Finished"))
                        .child(StatusDot::new(ProcessState::Failed, "Failed")),
                    cx,
                ),
                section(
                    "Loading",
                    row()
                        .gap(space::S2)
                        .text_label()
                        .child(Loader::new())
                        .child("Loading tickets"),
                    cx,
                ),
            ],
            vec![
                section(
                    "Badges",
                    row()
                        .child(Badge::new("Draft"))
                        .child(Badge::new("Archived").outlined())
                        .child(Badge::count(14))
                        .child(Badge::new("Passed").tone(Tone::Success))
                        .child(Badge::new("Behind main").tone(Tone::Warning))
                        .child(Badge::new("Conflict").tone(Tone::Danger))
                        .child(Badge::new("Paused").tone(Tone::Info)),
                    cx,
                ),
                section("Tags", tags, cx),
                section(
                    "Progress",
                    column()
                        .child(Progress::ratio("Indexing", 0.64))
                        .child(Progress::ratio("Indexed", 1.).state(ProgressState::Done))
                        .child(
                            Progress::ratio("Stopped by an error", 0.38)
                                .state(ProgressState::Failed),
                        )
                        .child(Progress::count("Criteria met", 5, 8)),
                    cx,
                ),
                section("Avatar", Avatar::new("Jane Doe"), cx),
            ],
        )
    }

    fn floating(&self, cx: &mut Cx) -> AnyElement {
        let entries = |_: &mut Window, _: &mut App| -> Vec<MenuEntry> {
            vec![
                MenuItem::new("Rename")
                    .icon(IconName::Edit)
                    .keys(KeyCaps::new(["F2"]))
                    .into(),
                MenuItem::new("Copy reference")
                    .icon(IconName::Copy)
                    .keys(KeyCaps::chord("L"))
                    .on_select(|window, cx| {
                        Toast::new(Tone::Success, "Reference copied").show(window, cx);
                    })
                    .into(),
                MenuItem::new("Assign")
                    .icon(IconName::User)
                    .note("No people yet")
                    .disabled(true)
                    .into(),
                MenuEntry::Separator,
                MenuItem::new("Delete ticket").icon(IconName::Trash).into(),
            ]
        };
        let toasts = [
            (Tone::Success, "Ticket deleted", "APP-46 was removed."),
            (Tone::Info, "Sync paused", "It resumes with the network."),
            (Tone::Warning, "Branch behind main", "4 commits to pull."),
            (Tone::Danger, "Export failed", "The folder is read-only."),
        ];
        let gallery = cx.entity();
        let dialog = self.has_dialog.then(|| {
            let (cancel, create) = (gallery.clone(), gallery.clone());
            let close = |gallery: &Entity<Gallery>, cx: &mut App| {
                gallery.update(cx, |gallery, cx| {
                    gallery.state.has_dialog = false;
                    cx.notify();
                });
            };
            let dismissed = gallery.clone();
            Dialog::new("milestone", "New milestone", move |_, cx| {
                close(&dismissed, cx)
            })
            .child(Field::new("Name", self.name.clone()))
            .action(
                Button::new("cancel", "Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, cx| close(&cancel, cx)),
            )
            .action(
                Button::new("create", "Create milestone")
                    .variant(ButtonVariant::Primary)
                    .on_click(move |_, window, cx| {
                        close(&create, cx);
                        Toast::new(Tone::Success, "Milestone created").show(window, cx);
                    }),
            )
        });
        let deletion = self.has_deletion.then(|| {
            let close = |gallery: &Entity<Gallery>, cx: &mut App| {
                gallery.update(cx, |gallery, cx| {
                    gallery.state.has_deletion = false;
                    cx.notify();
                });
            };
            let (dismissed, keep, delete) = (gallery.clone(), gallery.clone(), gallery.clone());
            Dialog::new("delete", "Delete APP-46?", move |_, cx| {
                close(&dismissed, cx)
            })
            .without_close_button()
            .child("The ticket and its 2 comments will be removed. This cannot be undone.")
            .action(Button::new("keep", "Keep ticket").on_click(move |_, _, cx| close(&keep, cx)))
            .action(
                Button::new("delete", "Delete ticket")
                    .variant(ButtonVariant::Destructive)
                    .on_click(move |_, _, cx| close(&delete, cx)),
            )
        });
        let is_checked = self.is_checked;
        sheet(
            vec![
                section(
                    "Menus",
                    row()
                        .child(DropdownMenu::new(
                            "menu",
                            "Ticket actions",
                            Button::new("open", "Open menu").trailing_icon(IconName::CaretDown),
                            entries,
                        ))
                        .child(ContextMenu::new(
                            "context",
                            "Ticket actions",
                            div()
                                .flex()
                                .items_center()
                                .h(size::CONTROL_LG)
                                .px(space::S4)
                                .border_1()
                                .border_dashed()
                                .border_color(cx.theme().line.control)
                                .rounded(radius::CONTROL)
                                .text_label()
                                .child("Right-click here"),
                            entries,
                        )),
                    cx,
                ),
                section(
                    "Popover",
                    row().child(Popover::new(
                        "display",
                        "Display",
                        Button::new("open", "Display options").icon(IconName::Sliders),
                        move |_, _| {
                            let gallery = gallery.clone();
                            column()
                                .gap(space::S1)
                                .child(
                                    Checkbox::new("criteria", "Show criteria", is_checked)
                                        .on_glass()
                                        .on_change(move |checked, _, cx| {
                                            gallery.update(cx, |gallery, cx| {
                                                gallery.state.is_checked = checked;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(Switch::new("labels", "Show labels", true).on_glass())
                        },
                    )),
                    cx,
                ),
                section(
                    "Dialogs",
                    row()
                        .child(Button::new("form", "New milestone").on_click(cx.listener(
                            |gallery, _, _, cx| {
                                gallery.state.has_dialog = true;
                                cx.notify();
                            },
                        )))
                        .child(
                            Button::new("destroy", "Delete ticket")
                                .variant(ButtonVariant::Danger)
                                .on_click(cx.listener(|gallery, _, _, cx| {
                                    gallery.state.has_deletion = true;
                                    cx.notify();
                                })),
                        ),
                    cx,
                ),
                div().children(dialog).children(deletion),
            ],
            vec![
                section(
                    "Toasts",
                    row().children(toasts.map(|(tone, title, message)| {
                        Button::new(title, title).on_click(move |_, window, cx| {
                            Toast::new(tone, title)
                                .message(message)
                                .action("Undo", |_, _| {})
                                .show(window, cx);
                        })
                    })),
                    cx,
                ),
                section(
                    "Side panel",
                    div().h(px(260.)).child(
                        SidePanel::new("panel", "APP-42")
                            .title("Global registry for custom fields")
                            .on_close(|_, _| {})
                            .child(
                                Properties::new()
                                    .row("Status", StageMark::new(2).live(true))
                                    .row("Milestone", "v1.2")
                                    .row("Labels", Tag::new("fields", "fields")),
                            ),
                    ),
                    cx,
                ),
            ],
        )
    }

    fn data(&self, cx: &mut Cx) -> AnyElement {
        let rows = TICKETS.iter().take(5).map(|ticket| {
            ListRow::new(ticket.reference, ticket.title)
                .reference(ticket.reference)
                .stage(StageMark::new(ticket.stage).live(ticket.stage == 2))
                .note(STAGES[ticket.stage])
        });
        let extra = [
            ListRow::new("disabled", "Assign several people")
                .reference("APP-38")
                .stage(StageMark::new(3))
                .disabled(true),
            ListRow::new("loading", "Run pending migrations")
                .reference("APP-37")
                .loading(true)
                .note("Loading"),
            ListRow::new("error", "Archived tickets")
                .reference("APP-36")
                .error("Not saved"),
        ];
        let list = List::new("tickets", "Tickets", rows.chain(extra), self.row).on_select(
            cx.processor(|gallery, selection: RowSelection, _, cx| {
                gallery.state.row = Some(selection);
                cx.notify();
            }),
        );
        let mut sorted: Vec<&Ticket> = TICKETS.iter().take(5).collect();
        sorted.sort_by_key(|ticket| ticket.reference);
        if self.sort == SortDirection::Descending {
            sorted.reverse();
        }
        let table = sorted.into_iter().fold(
            DataTable::new(
                "table",
                "Tickets",
                [
                    Column::new("ID").data().width(px(80.)).sortable(),
                    Column::new("Status").width(px(120.)),
                    Column::new("Title"),
                    Column::new("Criteria").numeric().width(px(80.)),
                ],
            ),
            |table, ticket| {
                table.row([
                    ticket.reference.into_any_element(),
                    row()
                        .gap(px(6.))
                        .child(StageMark::new(ticket.stage))
                        .child(STAGES[ticket.stage])
                        .into_any_element(),
                    div().truncate().child(ticket.title).into_any_element(),
                    format!("{}/{}", ticket.criteria.0, ticket.criteria.1).into_any_element(),
                ])
            },
        );
        let table = table
            .sorted(0, self.sort)
            .selected(self.table_row)
            .on_sort({
                let gallery = cx.entity();
                move |_, direction, _, cx| {
                    gallery.update(cx, |gallery, cx| {
                        gallery.state.sort = direction;
                        cx.notify();
                    });
                }
            })
            .on_select(cx.processor(|gallery, row: usize, _, cx| {
                gallery.state.table_row = Some(row);
                cx.notify();
            }));
        sheet(
            vec![
                section("List", list, cx),
                section("Dense table", table, cx),
                section("Skeleton", SkeletonRows::new("Loading tickets", 3), cx),
            ],
            vec![
                section(
                    "Cards",
                    column()
                        .child(Card::new("loading", "").loading(true))
                        .child(
                            Card::new("disabled", "Global registry for custom fields")
                                .reference("APP-42")
                                .disabled(true),
                        )
                        .child(
                            Card::new("failed", "Global registry for custom fields")
                                .reference("APP-42")
                                .error("Not saved", |_, _, _| {}),
                        ),
                    cx,
                ),
                section(
                    "Empty states",
                    div()
                        .flex()
                        .child(
                            EmptyState::new(
                                "No tickets yet",
                                "Create the first one, or let an agent do it.",
                            )
                            .action(
                                Button::new("new", "New ticket")
                                    .icon(IconName::Plus)
                                    .variant(ButtonVariant::Primary),
                            ),
                        )
                        .child(
                            EmptyState::new("Nothing matches", "2 filters are hiding 22 tickets.")
                                .icon(IconName::Search)
                                .action(Button::new("clear", "Clear filters")),
                        ),
                    cx,
                ),
            ],
        )
    }
}

fn steps() -> Vec<RouteStep> {
    [
        ("Qualify", "3 min"),
        ("Plan", "8 min"),
        ("Implement", ""),
        ("Review and fix", ""),
        ("Deliver", ""),
    ]
    .into_iter()
    .map(|(name, duration)| {
        let step = RouteStep::new(name).duration(duration);
        if name == "Implement" {
            step.note("5 files changed")
        } else {
            step
        }
    })
    .collect()
}

fn agents(cx: &mut Cx) -> AnyElement {
    let routes = [
        ("Implement", RouteState::Working(2)),
        ("Plan", RouteState::Waiting(1)),
        ("Deliver", RouteState::Failed(4)),
        ("Queued", RouteState::NotStarted),
        ("Finished", RouteState::Done),
    ];
    let calls = [
        ToolCall::new(IconName::Search, "Worktree::create", "3 matches"),
        ToolCall::edited("git/worktree.rs", 5, 1),
        ToolCall::running("cargo test --all"),
        ToolCall::new(IconName::Terminal, "cargo test worktree", "3 passed")
            .output("running 3 tests\ntest result: ok. 3 passed; 0 failed"),
        ToolCall::failed("cargo clippy", "Exit code 101"),
    ];
    sheet(
        vec![
            section(
                "Routes",
                column().children(routes.map(|(name, state)| {
                    row()
                        .gap(space::S4)
                        .child(Route::new(steps(), state))
                        .child(div().text_label().child(name))
                })),
                cx,
            ),
            section(
                "Detail",
                Route::new(steps(), RouteState::Working(2)).vertical(),
                cx,
            ),
        ],
        vec![
            section(
                "Approval requests",
                column()
                    .child(
                        ApprovalRequest::new("Approve this plan?")
                            .detail("The agent adds one column to refunds.")
                            .answer(
                                Button::new("approve", "Approve plan")
                                    .variant(ButtonVariant::Primary),
                            )
                            .answer(
                                Button::new("change", "Ask for changes")
                                    .variant(ButtonVariant::Outline),
                            ),
                    )
                    .child(
                        ApprovalRequest::new("Run this command?")
                            .command("cargo test --all")
                            .answer(
                                Button::new("allow", "Allow once").variant(ButtonVariant::Primary),
                            )
                            .answer(Button::new("deny", "Deny").variant(ButtonVariant::Ghost)),
                    ),
                cx,
            ),
            section("Tool calls", ToolCalls::new("calls", calls), cx),
        ],
    )
}

fn editor(_: &mut Cx) -> AnyElement {
    use Syntax::{Call, Comment, Keyword, String, Type, Value};
    let lines = [
        CodeLine::new(12)
            .span(Keyword, "impl")
            .plain(" ")
            .span(Type, "Worktree")
            .plain(" {"),
        CodeLine::new(13)
            .plain("    ")
            .span(Keyword, "pub fn")
            .plain(" ")
            .span(Call, "create")
            .plain("(name: &")
            .span(Type, "str")
            .plain(") -> ")
            .span(Type, "PathBuf")
            .plain(" {"),
        CodeLine::new(None)
            .change(LineChange::Removed)
            .plain("        repo.")
            .span(Call, "join")
            .plain("(")
            .span(String, "\"..\"")
            .plain(").")
            .span(Call, "join")
            .plain("(name)"),
        CodeLine::new(14)
            .change(LineChange::Added)
            .plain("        root.")
            .span(Call, "join")
            .plain("(name)"),
        CodeLine::new(15)
            .change(LineChange::Current)
            .plain("        ")
            .span(Comment, "// The line of the cursor"),
        CodeLine::new(16)
            .plain("        ")
            .span(Keyword, "const")
            .plain(" LIMIT: ")
            .span(Type, "usize")
            .plain(" = ")
            .span(Value, "30")
            .plain(";"),
        CodeLine::new(17).plain("    }"),
        CodeLine::new(18).plain("}"),
    ];
    div()
        .flex()
        .size_full()
        .pt(space::S4)
        .child(CodeBlock::new(lines))
        .into_any_element()
}

fn icons(cx: &mut Cx) -> AnyElement {
    let ink = cx.theme().ink.low;
    div()
        .id("page")
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_wrap()
                .p(space::S6)
                .children(IconName::ALL.iter().map(|icon| {
                    column()
                        .gap(space::S2)
                        .w(px(112.))
                        .py(space::S2)
                        .child(
                            row()
                                .child(Icon::new(*icon))
                                .child(Icon::new(*icon).active(true)),
                        )
                        .child(div().text_data().text_color(ink).child(icon.name()))
                })),
        )
        .into_any_element()
}
