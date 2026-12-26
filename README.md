# kui

One Rust UI for the desktop and the web, drawn by its own renderer. It is at an early stage: text, buttons and simple layout work on macOS and in the browser.

```rust
use kui::prelude::*;

fn counter(cx: &mut Cx) -> impl View + use<> {
    let count = cx.state(|| 0);
    column((
        text(format!("{}", count.get())).size(48.0),
        button("+1").on_click(move || count.update(|n| *n += 1)),
    ))
}
```

## Run the counter

```sh
cargo run -p counter     # desktop window
cargo web counter        # http://localhost:8933
```

The web build needs `rustup target add wasm32-unknown-unknown`.

See the [roadmap](docs/roadmap.md) and the [decisions](docs/adr).

## License

MIT or Apache-2.0, at your option. The font in `assets/fonts` is Noto Sans KR under the [SIL Open Font License](assets/fonts/OFL.txt).
