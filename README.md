# kui

One Rust UI for the desktop and the web, drawn by its own renderer. It is at an early stage: text in three weights, buttons, one-line text fields, checkboxes, switches, tabs, cards, dialogs, dropdown menus, tooltips, toasts, themes, scrolling, long lists, layers, rows and columns that share out their space, and spring animation work on macOS and in the browser. On Windows and Linux a window opens and draws, and [no person has used it there yet](docs/roadmap.md#windows-and-linux).

```rust
use kui::prelude::*;

fn counter(cx: &mut Cx) -> impl View {
    let count = cx.state(|| 0);
    column((
        text(format!("{}", count.get())).size(48.0),
        button("+1").on_click(move || count.update(|n| *n += 1)),
    ))
}
```

## Run the examples

```sh
cargo run -p counter     # desktop window
cargo run -p controls    # checkboxes, switches, tabs and cards, light and dark
cargo run -p disabled    # controls that cannot be used and an input that can only be read
cargo run -p form        # Korean input and a dark theme
cargo run -p list        # 10,000 rows, a menu and a dialog
cargo run -p motion      # a switch, tabs, toasts and a dialog that move
cargo run -p overlays    # a dialog, menus, tooltips and toasts, light and dark
cargo run -p voiceover   # every component in one window, to hear with VoiceOver
cargo web counter        # http://localhost:8933, and the same for the others
```

The web build needs `rustup target add wasm32-unknown-unknown`.

[docs/agents/checks.md](docs/agents/checks.md) tells how to check a change in a browser and a window, and what Linux needs to build kui.

See the [roadmap](docs/roadmap.md) and the [decisions](docs/adr).

## License

MIT or Apache-2.0, at your option. The fonts in `assets/fonts` are subsets of [Pretendard](https://github.com/orioncactus/pretendard) under the [SIL Open Font License](assets/fonts/OFL.txt), which reserves that name, so they are called Kui Sans. Only the examples and tests use them.
