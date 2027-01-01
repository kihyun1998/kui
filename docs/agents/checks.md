# Checking a change on screen

`cargo test` covers what kui does without a screen. These checks use the examples as a person would, in a real browser and a real window. Run them yourself; ask a person only for what the last section lists.

| Check | Command | Opens a window | Time once built |
|---|---|---|---|
| Browser | `node checks/web/run.mjs [controls] [counter] [disabled] [form] [list] [motion] [overlays]` | no, Chrome runs headless | about 60 s for all seven |
| Window | `cargo check-window open` | yes, for a moment | 1 s |
| Mac window | `cargo check-mac list` | yes, for about 12 s | 12 s |
| Mac controls | `cargo check-mac controls` | yes, for about 11 s | 11 s |
| Mac text input | `cargo check-mac form` | yes, for about 14 s | 14 s |
| Mac animation | `cargo check-mac motion` | yes, for about 9 s | 9 s |
| Mac overlays | `cargo check-mac overlays` | yes, for about 22 s | 22 s |
| Mac accessibility | `cargo check-mac voiceover` | yes, for about 17 s | 17 s |
| Mac frame rate | `cargo check-mac scroll` | yes, for about 6 s | 7 s |

Each command prints a line per check and exits with 1 if one failed. The first `check-mac` build took 39 s on an Apple M2.

- **Browser** needs Node 22 or later and Chrome. Set `CHROME` to its path outside macOS, where it draws without the graphics card and the checks run one after another, because several at once are too slow for the animation checks. It builds the examples itself and leaves screenshots in `target/checks/`; look at them when a change alters how something looks. Text is composed through Chrome's own input method interface. The `list` check also prints the frame rate of scrolling 10,000 rows and the main thread's work per frame, which is three to four times as high on an idle machine as beside two busy threads with the same code, so compare it only with a number from a machine in the same state.
- **Browser**, `controls`: reads the roles and states Chrome exposes, and compares the width of text in the hidden DOM with the canvas for two weights.
- **Browser**, `disabled`: clicks, drags, types, composes and presses keys on controls that are disabled and on an input that is read-only, and sees that the app hears nothing. It reads what Chrome marks as disabled and read-only, and disables controls that have the keyboard.
- **Browser**, `form`: composes Korean, types, undoes and redoes, double-clicks and triple-clicks, and sees that a right click is left to the browser's own menu.
- **Browser**, `motion`: reads pixels of the canvas on every frame, and turns reduced motion on in Chrome only.
- **Browser**, `overlays`: reads the roles, names and states of a dialog, a menu, a tooltip and a toast, works each with clicks and keys, and counts the frames while they are open. It also makes the window too short for the dialog and scrolls that with the wheel and the keys. It waits for toasts to leave, which makes it the longest.
- **Window** runs on Windows, Linux and macOS. It opens the `motion` example, sees that its first frame was drawn and closes the window. `cargo check-window moves` also turns the switch of the example on from inside the app and sees the knob go all the way over in several frames within ten seconds, which it does not where the system asks for less motion. `cargo check-window stops` waits up to ten seconds until the knob jumps instead, for a system that asks for less motion and answers late. `cargo check-window follows` turns that setting of the system on and off and sees the window follow, so it refuses to run anywhere but on a GitHub runner.
- **Mac window** makes real macOS mouse, key and trackpad events inside the app, so it needs no accessibility permission and leaves the person's mouse and keyboard alone. The window does come to the front: agree with the person before the first run.
- **Mac controls** opens the `controls` example the same way. It clicks, presses keys and drags the knob of a switch and the marker of the tabs. It also reads what macOS hands to assistive technology about a disabled button.
- **Mac text input** opens the `form` example the same way. It types, composes, pastes and deletes in a read-only input and copies from it. It undoes and redoes, double-clicks, drags on by words, and opens the right-click menu with the right button and with Control. Where a Korean input method is the chosen one, it also composes a syllable through it and undoes that; it says so when it leaves this out, and never changes the choice. It uses the real clipboard, and puts back what was there when it ends, also when it fails. The person's own mouse passes through its window, since it would move what the check is dragging.
- **Mac animation** opens the `motion` example the same way and reads what each frame draws. It switches reduced motion on inside kui, not in System Settings.
- **Mac overlays** opens the `overlays` example the same way, in a window 780 high. It works the dialog, the menu, the tooltip and the toast, and reads where the dialog is, how much of it can be seen and where the highlight is in each frame.
- **Mac accessibility** opens the `voiceover` example the same way. It reads the kinds, names, states, places and the focus that macOS hands to assistive technology, and presses, types, selects and scrolls through the same interface. It asks the window from inside the app, so it needs no accessibility permission and VoiceOver stays off. At the end it covers the window with another for about a second. macOS tells the focus only while the window has the keyboard. Where another window has it, the check sends the app the notice that macOS would send, so that a person can go on using that one.
- **Mac frame rate** scrolls 10,000 rows for 6 seconds. Do not run it beside a build or another check, and keep its window uncovered. Compare the result with the table in `docs/roadmap.md`.

## What runs on GitHub

`.github/workflows/check.yml` runs for a push to any branch and for a pull request from a fork. A pull request from a branch of this repository shows the checks of its push.

| Job | Runs |
|---|---|
| `test` on Windows, Linux and macOS | `cargo test --workspace`, and `cargo clippy --workspace --all-targets` with every warning an error |
| `window-linux` | `cargo check-window open` under Wayland, under Wayland with OpenGL only and under X11, `moves` where no desktop offers the setting, `follows` for each of the two settings Linux has, and `stops` with a desktop that is held for six seconds before it answers |
| `window-windows` | `cargo check-window open` and `follows` |
| `web` | `node checks/web/run.mjs` |

The runners have no graphics card, so everything is drawn by software. The browser `list` check prints the frame rate there and does not judge it. The Mac window checks are not run there.

The version of Rust is set in the workflow.

## Building on Linux

A C linker and the headers of the C library are all that is needed beside Rust: `gcc` and `libc6-dev` on Ubuntu. A window also needs libraries that a desktop has already. In an empty Ubuntu 26.04 with only Mesa and the compositor `cage`, Wayland needed nothing more, and X11 under `xvfb` needed `libxcursor1`, `libxi6` and `libxkbcommon-x11-0`.

## Adding a check

- Browser: a file in `checks/web/` that calls `check` from `browser.mjs`, and its name in `run.mjs`.
- Mac: a list of steps like `checks/mac/src/list.rs`, using `Hand` to act and to read the screen, run by `play` in `script.rs`. `kui_desktop`'s `watch` feature is what lets a check into the running app; it is off in ordinary builds.

## What these cannot show

- How scrolling and animation feel.
- That Reduce motion in macOS System Settings reaches a running app. The Mac check posts the notice macOS sends, and leaves the setting alone.
- Korean input with a real keyboard. The browser check composes text itself. Of the Mac checks only `form` goes through the system's input method, for one syllable and its undo, and only where a Korean one is chosen.
- Whether a screen reader reads well. The browser check only reads the names, roles and states Chrome exposes, and the Mac check what macOS hands on. To listen on a Mac, run `cargo run -p voiceover` and turn VoiceOver on with Command-F5.
- How a window feels on Windows and Linux, and everything there that needs a mouse, a keyboard, a graphics card or a whole desktop. The check only sees that the window opens, draws and follows the setting.
- Phones.
