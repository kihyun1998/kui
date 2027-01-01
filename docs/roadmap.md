# Roadmap

kui is a free, open source Rust UI framework with a component library in the spirit of [uiarc](https://github.com/kuratlielia/uiarc). The first priority is a smooth screen. The final name is chosen before the first release, because `kui` is taken on crates.io.

1. **One counter on macOS and the web.** Done: the same code gives the same pixels on both.
2. **Foundations.** Done: theme, one-line text input with undo and a right-click menu, scrolling, long lists, layers above the window with focus kept inside modal ones, rows and columns that share out their space, spring animation for views that change, come and go, and a description of the desktop window for VoiceOver on macOS.
3. **The first 12 components.** Done: Button, Text, Input, Checkbox, Switch, Card, Tabs, long list, Dialog, Dropdown menu, Tooltip, Toast.
4. **Before release:** Windows and Linux used by a person at a real computer ([#11](https://github.com/kihyun1998/kui/issues/11)); Korean input with real keyboards on Windows Chrome, iOS Safari and Android Chrome; a real screen reader.

Mobile and embedded Linux come after the first release.

## Known gaps

- The desktop window is described to assistive technology through AccessKit, which was run and checked on macOS only. These do not reach macOS through AccessKit yet:
  - whether a menu button is open ([#904](https://github.com/AccessKit/accesskit/issues/904))
  - text that another program puts in at the caret, which is lost ([#876](https://github.com/AccessKit/accesskit/issues/876))
  - that a menu item is chosen, which VoiceOver does not say ([#928](https://github.com/AccessKit/accesskit/issues/928))
  - the tab that was pressed: VoiceOver says the one that was left ([#933](https://github.com/AccessKit/accesskit/issues/933))
  - a toast that comes while VoiceOver is speaking ([#852](https://github.com/AccessKit/accesskit/issues/852))
  - that an input is read-only, for which macOS has no mark: its text is read like that of any input
  - how many rows a long list has, on every system ([#871](https://github.com/AccessKit/accesskit/issues/871))
  - what an area is that only scrolls, outside a menu and a dialog: it arrives as an unknown kind
- An app must bring its own font. System fonts and loading fonts in slices are not built.
- Colour emoji are not drawn.
- Desktop Korean input was tried by hand on macOS only: finishing a syllable with an arrow, Enter or Tab, clicking away while composing, and copy, paste and select all on the Korean layout. Windows and Linux are untried, and on Windows the caret of a composition is expected to be in the wrong place ([#11](https://github.com/kihyun1998/kui/issues/11)).
- In Chrome, undo takes back Korean one syllable at a time, which is the browser's own way, while on the desktop it takes back a whole run of typing.
- The right-click menu of a text field cannot be opened from the keyboard or by a screen reader, and has only kui's four items on the desktop: none of the system's, such as Look Up, and none of an app's own. Its words are set when the app starts.
- On Windows and Linux, undo, double clicks and the right-click menu of text fields were not tried ([#11](https://github.com/kihyun1998/kui/issues/11)). On macOS it is not known whether the system asks before Paste in that menu reads the clipboard.
- A closure that returns another component function's view must call `.into_element()` on it. Named functions do not need this.
- Rows of a `list` all have one height. Row state is lost when the row scrolls away, and in-page find only reaches the rows in view. A screen reader in a browser reaches only those as well. On macOS the next item past them is there too, and going to it scrolls.
- A tooltip is one line of text and is cut where it is wider than the window. Only what takes the keyboard can have one.
- A menu has no groups, no submenus and no typing of a letter to go to an item. The shortcut in an item is only shown: the app must act on the keys itself.
- A toast has one place, one time and at most one action.
- The fonts of the examples have no `⌘`, `⌥`, `⇧` or `⌫`, so the shortcuts in the `overlays` example are written as `Ctrl+N`.
- Animation covers opacity, position, size and colours. Its three speeds, for a press, a move and an opening, cannot be tuned.
- A checkbox cannot be partly on. The button of a `menu` cannot be disabled, only its items. A single tab or menu item has no tooltip of its own to tell why it is disabled.
- A tab set does not wrap or scroll its names, so they can be wider than the window.
- A view that is partly transparent lets its overlapping parts show through each other, so a bordered box looks slightly tinted while it fades.
- Reduced motion follows the system on Linux only where the desktop answers through xdg-desktop-portal. Elsewhere on Linux the app moves.
- Scrolling is vertical only, and does not stretch past the end on macOS.

## Windows and Linux

Run on GitHub's runners for every push since 2027-01-01, and by no person yet:

| | Windows Server 2025 | Ubuntu 26.04, Wayland | Ubuntu 26.04, X11 |
|---|---|---|---|
| Tests, with what they draw | pass | pass | the same tests |
| A window opens, draws and closes | yes | yes, also with OpenGL only | yes |
| Less motion follows the system | yes | yes, GNOME's settings | not run |

The seven examples were opened there once as well, on 2027-01-01. Text and components looked right in photographs of the screen: two examples on Windows, two under Wayland and all seven under X11. Closed from outside, as the close button does, all seven on Windows and the two tried under X11 ended without an error.

All of it was drawn by software, since the runners have no graphics card. Not run there: a real graphics card, a mouse, a keyboard, Korean input, the clipboard, screen readers, displays with different scales, and a whole Linux desktop such as GNOME or KDE. [#11](https://github.com/kihyun1998/kui/issues/11) is where a person checks these.

## Measurements

Scrolling the `list` example with 10,000 rows, 560 by 640 at 2x, on an Apple M2 with a 60 Hz display, 2026-12-27:

| | Frame rate | Longest gap | kui's own work per frame |
|---|---|---|---|
| Mac window, optimized build | 60.0 fps over 306 frames | 17.2 ms | 0.14 ms median, 0.20 ms at p99 |
| Headless Chrome | 60.0 fps over 244 frames | under 20 ms | 0.62 ms average, all main-thread work |

The work per frame was measured again on 2027-01-01 on the same M2: six commits in turn, three rounds each, with the checks of each commit.

| Headless Chrome 159, average | `75c6293`, 2026-12-27 | `12b95e8`, 2027-01-01 |
|---|---|---|
| Idle machine | 1.81 to 2.37 ms | 2.16 to 2.36 ms |
| Two busy threads beside it | 0.59 to 0.62 ms | 0.68 to 0.74 ms |

On the same commit, the 0.62 ms above came back only beside the busy threads, and an idle machine gave up to four times as much. The likely reason, not measured itself, is that the processor runs slower when it has little to do. Compare two numbers from Chrome only if the machine was in the same state.

kui alone on the Mac, 2,000 frames in a row:

| Commits | Median |
|---|---|
| `75c6293`, `061cc17` | 0.14 ms |
| `0cf0a64`, where views can animate | 0.16 to 0.17 ms |
| `c5922be`, `360f45b`, `12b95e8` | 0.17 to 0.18 ms |

The 99th percentile was between 0.20 and 0.27 ms once warm.
