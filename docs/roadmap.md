# Roadmap

kui is a free, open source Rust UI framework with a component library in the spirit of [uiarc](https://github.com/kuratlielia/uiarc). The first priority is a smooth screen. The final name is chosen before the first release, because `kui` is taken on crates.io.

1. **One counter on macOS and the web.** Done: the same code gives the same pixels on both.
2. **Foundations.** Done: theme, one-line text input. Left: public spring animation, scrolling, overlays, focus scopes, flexible layout, desktop accessibility.
3. **The first 12 components:** Button, Text, Input, Checkbox, Switch, Card, Tabs, Dialog, Dropdown menu, Tooltip, Toast, long list.
4. **Before release:** Windows and Linux; Korean input with real keyboards on Windows Chrome, iOS Safari and Android Chrome; a real screen reader.

Mobile and embedded Linux come after the first release.

## Known gaps

- The desktop window is not exposed to screen readers yet.
- An app must bring its own font. System fonts and loading fonts in slices are not built.
- Colour emoji are not drawn.
- Desktop Korean input was tried by hand on macOS only: finishing a syllable with an arrow, Enter or Tab, clicking away while composing, and copy, paste and select all on the Korean layout. Windows and Linux are untried.
- Text fields have no undo, no double-click selection and no right-click menu on the desktop.
- A closure that returns another component function's view must call `.into_element()` on it. Named functions do not need this.
