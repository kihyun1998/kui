# kui

One Rust UI for the desktop and the web, drawn by its own renderer. It is at an early stage: text, buttons, one-line text fields, themes, scrolling, long lists, layers, rows and columns that share out their space, and spring animation work on macOS and in the browser.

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
cargo run -p form        # Korean input and a dark theme
cargo run -p list        # 10,000 rows, a menu and a dialog
cargo run -p motion      # a switch, tabs, toasts and a dialog that move
cargo web counter        # http://localhost:8933, and the same for the others
```

The web build needs `rustup target add wasm32-unknown-unknown`.

[docs/agents/checks.md](docs/agents/checks.md) tells how to check a change in a browser and a Mac window.

See the [roadmap](docs/roadmap.md) and the [decisions](docs/adr).

## License

MIT or Apache-2.0, at your option. The font in `assets/fonts` is Noto Sans KR under the [SIL Open Font License](assets/fonts/OFL.txt).
