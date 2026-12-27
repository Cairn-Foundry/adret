# Adret

A design system for GPUI applications: tokens, light, fonts, 65 icons and 75 components. Dark and
light themes, smoked or opaque chrome, and a light in the colour of your brand.

## Use it

Needs Rust 1.101 and GPUI 0.3.

```toml
[dependencies]
adret = { git = "<repository-url>" }
gpui = { version = "0.3.0", default-features = false }
gpui_platform = { version = "0.3.0", features = ["font-kit", "runtime_shaders"] }
```

During development, use `adret = { path = "../adret" }` instead. On macOS, `runtime_shaders`
compiles the shaders at launch; without it, the build needs the Metal toolchain of Xcode. On
Linux, add the `wayland` and `x11` features to `gpui_platform`.

```rust
use adret::prelude::*;
use gpui::{App, Context, IntoElement, Render, Window, div, prelude::*};

struct Home {
    count: usize,
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div().p(space::S6).child(
            Button::new("add", format!("Clicked {} times", self.count))
                .variant(ButtonVariant::Primary)
                .on_click(cx.listener(|home, _, _, cx| {
                    home.count += 1;
                    cx.notify();
                })),
        );
        Shell::new(content)
            .title_bar(TitleBar::new().brand(StageMark::new(4).on_glass(), "Example"))
            .header(ViewHeader::new("Home"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        adret::init(cx, Config::new()).expect("the embedded fonts load");
        let options = adret::window_options("Example", cx);
        cx.open_window(options, |_, cx| cx.new(|_| Home { count: 0 }))
            .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

Fonts, icons and images are embedded: there is no asset to ship.

## Make it yours

Everything goes through `Config`, given once to `adret::init`. Each part has a default.

```rust
let config = Config::new()
    // One colour is enough: the shades and the image are derived from it, and stay readable.
    .light(Light::from_color("Ocean", rgb(0x2563eb)))
    .mode(Mode::Light)
    .glass(Glass::Opaque)
    // The words that the components write by themselves.
    .labels(Labels {
        close: "Fermer".into(),
        no_match: "Aucun résultat pour {query}.".into(),
        ..Labels::default()
    })
    // Any colour of the theme. Called again when the user switches between dark and light.
    .colors(|theme| {
        if theme.mode == Mode::Dark {
            theme.surface.sheet = rgb(0x101418).into();
        }
    })
    .fonts(
        Fonts::default()
            .ui("Example Sans")
            .file(include_bytes!("example-sans.ttf").as_slice()),
    );
```

| What | How |
|---|---|
| Light | `Light::spruce()`, `ember()`, `heather()`, `lichen()`, `Light::from_color(..)`, or `Light::new(..)` with your own image |
| Colours | `Config::colors`, over any colour of `Theme` |
| Words | `Labels`. The words in braces are replaced, in any order |
| Fonts | `Fonts`: an installed family, or your files |
| Calendars | `Config::week_start(Weekday::Sunday)`. The months, the days and the date format are in `Labels` |
| Icons | `IconName::custom(include_bytes!("rocket.svg"), None)`, accepted wherever an icon is |

While the application runs, `Theme::set_light`, `Theme::set_mode`, `Theme::set_glass` and
`Labels::set` redraw every window. The changes given to `Config::colors` are kept.

Sizes, spacing and radii are constants: they are what makes the applications look related.

## Rules that matter

- Make `Shell` the root of the window. It draws the light, moves the focus with Tab and shows
  the toasts.
- One light per window.
- Read colours with `cx.theme()`, never write a hexadecimal value in a view.
- Pass `.on_glass()` to the controls placed on the title bar, the sidebar or a floating surface.
- `cx.listener` fits the callbacks that receive a click. Use `cx.processor` for the ones that
  receive a value, such as `on_change`, `on_select` or `on_move`.
- `TextInput`, `InlineEdit`, `Select`, `Combobox`, `DatePicker`, `ColorPicker`, `ShortcutRecorder`
  and `CommandPalette` are entities: keep them in the view, and subscribe to their events. The
  other components are rebuilt at each render from your state.

## Components

| Module | Components |
|---|---|
| `button`, `copy_button`, `link` | `Button`, `IconButton`, `ButtonGroup` (also a split button), `CopyButton`, `Link` |
| `text_input` | `TextInput` (line, area, search, password, number, message), `Field` |
| `inline_edit`, `shortcut_recorder` | `InlineEdit`, `ShortcutRecorder` |
| `date_picker`, `color_picker` | `DatePicker`, `ColorPicker` |
| `select` | `Select`, `Combobox` (one or several options) |
| `choice`, `chips` | `Checkbox`, `RadioGroup`, `Switch`, `SegmentedControl`, `ToggleChips` |
| `navigation`, `tab_strip` | `Tabs`, `NavItem`, `NavSection`, `Sidebar`, `TabStrip` |
| `window` | `Shell`, `TitleBar`, `ViewHeader`, `Toolbar`, `StatusBar`, `SearchTrigger`, `Tally` |
| `settings`, `collapsible`, `split` | `SettingGroup`, `SettingRow`, `Collapsible`, `SplitView` |
| `label` | `Badge`, `Tag`, `Avatar` |
| `status`, `banner` | `StageMark`, `StepCount`, `Loader`, `StatusDot`, `Progress`, `Banner` |
| `stats` | `StatTile`, `RankedBars` |
| `key_caps`, `tooltip` | `KeyCaps`, `Tooltip` |
| `menu` | `DropdownMenu`, `ContextMenu`, `Popover` |
| `dialog`, `toast` | `Dialog`, `SidePanel`, `Properties`, `Toast` |
| `palette` | `CommandPalette` |
| `card`, `list` | `Card`, `BoardColumn`, `List`, `VirtualList`, `ListRow`, `DataTable` |
| `tree`, `reorder` | `Tree`, `ReorderableList` |
| `skeleton` | `EmptyState`, `Skeleton`, `SkeletonRows` |
| `chat`, `comment` | `ChatMessage`, `Composer`, `Comment`, `CommentThread` |
| `agent`, `code` | `Route`, `ApprovalRequest`, `ToolCalls`, `CodeBlock` |
| `markdown` | `Markdown`, with the `markdown` feature |

`Markdown` needs a parser, so it is optional:
`adret = { git = "<repository-url>", features = ["markdown"] }`. By default, its links only open web
and mail addresses.

## Work on it

```sh
cargo run --example gallery --all-features                       # every component in a window
cargo run --example gallery --all-features -- --snapshot <dir>   # every page as a PNG, without a window
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
```

`design/tokens.json` is the reference for the values. `tests/tokens.rs` fails when the code and
that file differ: change both. The rules for contributors are in `AGENTS.md`.

## Limits

- GPUI cannot blur what is behind an element of the same window. Floating surfaces are therefore
  opaque, with the `solid-float` token.
- `CodeBlock` colours the spans it is given. It does not parse code. `Markdown::highlight` takes
  your highlighter.
- `List` and `DataTable::row` render all their rows. For thousands of them, use `VirtualList` and
  `DataTable::lazy_rows`.
- The text of `Markdown` cannot be selected, and its images are shown by their description. The
  embedded interface font has no italic: give one with `Fonts` to see the emphasis.
- `DatePicker` does not know the current day: give it with `DatePicker::today`.
- Tooltips open under the pointer only, not on keyboard focus.
- The layout is not mirrored for languages written from right to left.
- The window buttons and resize edges drawn on Linux and Windows have not been tried there.

## License

Mozilla Public License 2.0: see `LICENSE`. Any application can use Adret, open source or not. The
files of Adret that you change and distribute stay under this license.

The fonts, Familjen Grotesk and Commit Mono, are under the SIL Open Font License: see
`assets/fonts`.
