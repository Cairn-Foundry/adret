//! Everything needed to build a screen. Import it with `use adret::prelude::*;`.

pub use crate::{
    components::{
        agent::{ApprovalRequest, Route, RouteState, RouteStep, ToolCall, ToolCalls},
        button::{Button, ButtonGroup, ButtonSize, ButtonVariant, IconButton},
        card::{BoardColumn, Card, MoveDirection},
        choice::{Checkbox, ChoiceOption, RadioGroup, SegmentedControl, Switch},
        code::{CodeBlock, CodeLine, LineChange, Syntax},
        dialog::{Dialog, Properties, SidePanel},
        key_caps::KeyCaps,
        label::{Avatar, Badge, Tag},
        list::{Column, DataTable, List, ListRow, RowSelection, SortDirection},
        menu::{ContextMenu, DropdownMenu, MenuEntry, MenuItem, Popover},
        navigation::{NavItem, NavSection, Sidebar, Tabs},
        palette::{Command, CommandGroup, CommandPalette},
        select::{Combobox, ComboboxEvent, Select, SelectEvent},
        skeleton::{EmptyState, SkeletonRows},
        status::{
            Loader, ProcessState, Progress, ProgressState, StageMark, StatusDot, StepCount, Tone,
        },
        text_input::{Field, InputEvent, TextInput},
        toast::Toast,
        tooltip::Tooltip,
        window::{
            SearchTrigger, Shell, StatusBar, StatusItem, Tally, TitleBar, Toolbar, ViewHeader,
        },
    },
    config::Config,
    icon::{Icon, IconName},
    labels::Labels,
    light::{Light, LightPalette},
    metrics::{radius, size, space},
    surface::{FocusRing as _, LightFill, SurfaceStyles as _},
    theme::{ActiveTheme, Glass, Mode, Theme},
    typography::{Fonts, TextStyles as _, TypeStyle, Typeface},
};
