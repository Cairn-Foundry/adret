# Rules for this repository

Adret is an open source design system for GPUI applications. It is a library: people the authors
never met use it in applications the authors never heard of. Every rule below follows from that.

## 1. Stay generic

This rule has no exception. Before adding anything to `src/`, ask: would this make sense in a music
player, an accounting tool and a chat? If not, it belongs in the application.

- **No application, company, product or person name**, in the code, the tokens, the assets, the
  tests, the examples or the docs. The only name allowed is Adret.
- **No business logic.** A component knows about shapes, states and input, never about tickets,
  invoices or sprints. `Card::steps(done, total)`, not `Card::criteria`. `Card::notice(icon, text)`,
  not `Card::blocked_by`.
- **No closed list of what an application may want.** Offer good defaults and a way to bring one's
  own: `Light::from_color`, `IconName::custom`, `StageMark::stages`.
- **No text in a component.** A word comes from the caller, or from a field of `Labels` with an
  English default. This includes `aria_label`, placeholders and key names. Build a sentence with
  `fill_in` and names in braces, never with `format!`: word order changes with the language.
- **No colour outside of `src/theme.rs` and `src/light.rs`.** Components read `cx.theme()`.
- **Anything an application may want to choose at setup goes in `Config`**, with a default that
  keeps `Config::new()` enough to start.
- Examples and tests use invented data: `Jane Doe`, `APP-42`, `example.com`.

## 2. Where things are

| Path | Content |
|---|---|
| `src/config.rs` | What an application chooses, given to `adret::init` |
| `src/theme.rs` | Every colour, resolved for a mode, a light and a glass setting |
| `src/light.rs` | The built-in lights, and those derived from one colour |
| `src/labels.rs` | Every word the components write |
| `src/typography.rs`, `src/metrics.rs` | Fonts and text styles; spacing, sizes, radii, durations |
| `src/surface.rs` | Glass, floating surfaces, focus rings, the light as an element |
| `src/icon.rs`, `assets/icons/` | Icons, on a 16px grid |
| `src/components/` | One file per family of components |
| `src/prelude.rs` | What applications import. A new public component is added here |
| `design/tokens.json` | The reference for the values |
| `examples/gallery/` | Every component, in every state |

## 3. Design

- One light per window. The content sheet is opaque and neutral. The only hue on it is
  `theme.light.marker`, for something alive or a progress, and never for text.
- The title bar and the sidebar stay dark in both modes.
- A state is never told by colour alone: it also has a shape or an icon, and a word.
- Text keeps a contrast of 4.5:1, the outline of a control 3:1, white on the light 6:1.
- One primary action per view. The filled danger button only appears in a confirmation dialog.
- Everything works with the keyboard, with a visible focus ring. What takes the focus when it opens
  gives it back when it closes.
- No shadow at rest, no spinner, no pulse on skeletons.
- A value in `design/tokens.json` and its copy in the code change together. `tests/tokens.rs`
  compares them.

## 4. Code

- Rust 2024. `rustfmt` decides the format, and Clippy passes with `-D warnings`.
- No `unsafe`, no `.unwrap()`. A library does not panic: `expect` is only for what cannot fail,
  such as reading an embedded file, and says why.
- A component is a `RenderOnce` builder, controlled by the application. It is an entity only when it
  owns a state that the application has no use for, such as a caret.
- Every builder method that returns `Self` is `#[must_use]`. Booleans read `is_`, `has_` or `can_`.
- Click handlers take `&ClickEvent`. Handlers that report a value take that value.
- A comment gives what the code cannot say: a reason, a constraint, a trap. It does not narrate the
  code, tell its history or cite a ticket.
- Extract shared code the second time it is needed, not the first.
- Before using a GPUI function, read its source in the version of `Cargo.lock`. Do not guess.
- No new dependency without a strong reason: every application pays for it.
- Everything is written in English, in plain ASCII punctuation and without emoji. In Rust, a special
  glyph is written as an escape. Accented letters keep their accents.

## 5. Tests

- Test behaviour that a user would miss: a key, a boundary, an error. Not the implementation.
- Never delete, skip or loosen a test to make it pass. Fix the code, or explain why the test is
  wrong.
- A button answers when the key is released: a test sends the key down and the key up.
- A visual change is checked by looking at the snapshots, in dark and in light.

Before handing a change over:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo run --example gallery --all-features -- --snapshot <dir>
```

Say what was not checked, such as a platform that was not tried.

## 6. Changes

- Keep the diff small: every changed line serves the request. Mention other problems instead of
  fixing them on the way.
- Renaming or removing something public breaks applications. Say so, and raise the version: the
  second number while it starts with 0.
- A commit is one logical change, `type(scope): description`, in 80 characters at most.
- Only commit, push or publish when asked to.
- The project is under MPL-2.0. Do not add code, fonts or images whose license is unknown or
  incompatible, and keep the license file of each font next to it.
