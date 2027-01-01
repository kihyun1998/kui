# Checking a change on screen

`cargo test` covers what kui does without a screen. These checks use the examples as a person would, in a real browser and a real Mac window. Run them yourself; ask a person only for what the last section lists.

| Check | Command | Opens a window | Time once built |
|---|---|---|---|
| Browser | `node checks/web/run.mjs [controls] [counter] [form] [list] [motion] [overlays]` | no, Chrome runs headless | about 60 s for all six |
| Mac window | `cargo check-mac list` | yes, for about 12 s | 12 s |
| Mac controls | `cargo check-mac controls` | yes, for about 11 s | 11 s |
| Mac animation | `cargo check-mac motion` | yes, for about 9 s | 9 s |
| Mac overlays | `cargo check-mac overlays` | yes, for about 22 s | 22 s |
| Mac accessibility | `cargo check-mac voiceover` | yes, for about 17 s | 17 s |
| Mac frame rate | `cargo check-mac scroll` | yes, for about 6 s | 7 s |

Each command prints a line per check and exits with 1 if one failed. The first `check-mac` build took 39 s on an Apple M2.

- **Browser** needs Node 22 or later and Chrome. Set `CHROME` to its path outside macOS. It builds the examples itself and leaves screenshots in `target/checks/`; look at them when a change alters how something looks. Text is composed through Chrome's own input method interface. The `list` check also prints the frame rate of scrolling 10,000 rows and the main thread's work per frame, which is three to four times as high on an idle machine as beside two busy threads with the same code, so compare it only with a number from a machine in the same state.
- **Browser**, `controls`: reads the roles and states Chrome exposes, and compares the width of text in the hidden DOM with the canvas for two weights.
- **Browser**, `motion`: reads pixels of the canvas on every frame, and turns reduced motion on in Chrome only.
- **Browser**, `overlays`: reads the roles, names and states of a dialog, a menu, a tooltip and a toast, works each with clicks and keys, and counts the frames while they are open. It also makes the window too short for the dialog and scrolls that with the wheel and the keys. It waits for toasts to leave, which makes it the longest.
- **Mac window** makes real macOS mouse, key and trackpad events inside the app, so it needs no accessibility permission and leaves the person's mouse and keyboard alone. The window does come to the front: agree with the person before the first run.
- **Mac controls** opens the `controls` example the same way. It clicks, presses keys and drags the knob of a switch and the marker of the tabs.
- **Mac animation** opens the `motion` example the same way and reads what each frame draws. It switches reduced motion on inside kui, not in System Settings.
- **Mac overlays** opens the `overlays` example the same way, in a window 780 high. It works the dialog, the menu, the tooltip and the toast, and reads where the dialog is, how much of it can be seen and where the highlight is in each frame.
- **Mac accessibility** opens the `voiceover` example the same way. It reads the kinds, names, states, places and the focus that macOS hands to assistive technology, and presses, types, selects and scrolls through the same interface. It asks the window from inside the app, so it needs no accessibility permission and VoiceOver stays off. At the end it covers the window with another for about a second. macOS tells the focus only while the window has the keyboard. Where another window has it, the check sends the app the notice that macOS would send, so that a person can go on using that one.
- **Mac frame rate** scrolls 10,000 rows for 6 seconds. Do not run it beside a build or another check, and keep its window uncovered. Compare the result with the table in `docs/roadmap.md`.

## Adding a check

- Browser: a file in `checks/web/` that calls `check` from `browser.mjs`, and its name in `run.mjs`.
- Mac: a list of steps like `checks/mac/src/list.rs`, using `Hand` to act and to read the screen, run by `play` in `script.rs`. `kui_desktop`'s `watch` feature is what lets a check into the running app; it is off in ordinary builds.

## What these cannot show

- How scrolling and animation feel.
- That Reduce motion in macOS System Settings reaches a running app. The Mac check posts the notice macOS sends, and leaves the setting alone.
- Korean input with a real keyboard. The browser check composes text itself, and the Mac check does not go through the system's input method.
- Whether a screen reader reads well. The browser check only reads the names, roles and states Chrome exposes, and the Mac check what macOS hands on. To listen on a Mac, run `cargo run -p voiceover` and turn VoiceOver on with Command-F5.
- Windows, Linux and phones.
