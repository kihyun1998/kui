# Roadmap

kui is a free, open source Rust UI framework with a component library in the spirit of [uiarc](https://github.com/kuratlielia/uiarc). The first priority is a smooth screen. The final name is chosen before the first release, because `kui` is taken on crates.io.

1. **One counter on macOS and the web.** Done: the same code gives the same pixels on both.
2. **Foundations:** theme, public spring animation, text input, scrolling, overlays, focus scopes, flexible layout, desktop accessibility.
3. **The first 12 components:** Button, Text, Input, Checkbox, Switch, Card, Tabs, Dialog, Dropdown menu, Tooltip, Toast, long list.
4. **Before release:** Windows and Linux; Korean input with real keyboards on Windows Chrome, iOS Safari and Android Chrome; a real screen reader.

Mobile and embedded Linux come after the first release.

## Known gaps

- The desktop window is not exposed to screen readers yet.
- An app must bring its own font. System fonts and loading fonts in slices are not built.
- Colour emoji are not drawn.
