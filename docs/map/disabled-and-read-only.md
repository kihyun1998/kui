# Disabled and read-only

## What it is

What a control does and looks like while it cannot be used, and an input whose text can be read and not changed. `disabled` is for buttons, inputs, checkboxes, switches, one tab and one menu item, and `read_only` for inputs.

## Governing decisions

- [Issue #15](https://github.com/kihyun1998/kui/issues/15): the look, who keeps the keyboard, what Tab and the arrows reach, and the names of the calls.
- [ADR 0002](../adr/0002-own-the-renderer-borrow-the-platform.md): in a browser the real elements under the canvas do the work of the platform.

## Design model

From issue #15:

- The look is grey and not faded, and set part by part. Fading a whole control lets its outline show through its fill.
- The colours are worked out from the theme, which has no entries for them, so a theme made by an app needs nothing new: `Theme::disabled_fill` goes from 9% to 36% of the text over the surface as a checkbox or switch goes on, and `Theme::disabled_placeholder` is 72% of `muted` over it.
- Tab passes over what is disabled. The arrows still reach a disabled tab or menu item, so that a person learns that it is there.
- What becomes disabled keeps the keyboard.

Chosen while building it, on 2027-01-01:

- How far a control is disabled is a number from 0 to 1 that moves like the other movements (`Animation::off`), and each part mixes its colours by it. It moves also where the control was not asked to `animate`, as the knob of a switch does.
- The text and marks inside a button or a menu item turn grey through `Around::greyed`, because they are views of their own. A menu item has no `Press::greyed`, so its background stays as it is.
- `Ui::set_focus` still gives the keyboard to something disabled. A browser does so when its window comes back, and a dialog when it closes. What keeps a person away from it is that Tab does not stop there and a press there does nothing.
- A press with the mouse on something disabled leaves the keyboard where it is, unlike one on empty space.
- The keyboard can be on a disabled tab while another is chosen (`Ui::reached_tab`). The ring is drawn there, over the marker. Once that tab is chosen or goes away, the keyboard is with the chosen tab again.
- A chosen tab that is disabled is still a stop for Tab, since the arrows start from it. Its marker cannot be dragged, and a drag under way ends as soon as the chosen tab is disabled, also where the app chooses one that was disabled before. It goes on while another tab is disabled.
- Where the first answer of a dialog is disabled, the next one that can be used has the keyboard when it opens, as in HTML.
- A menu still opens on its chosen item or its first one, also where that is disabled.
- A menu item that is disabled has no highlight. A thin line shows the keyboard on it, and nothing shows the pointer.
- An input that is made disabled or read-only keeps the syllable that was being composed, as if the person had gone on, and its open menu closes.
- A read-only input has no caret, as in a browser. It keeps what can be undone for when it can be written in again.
- An input that is both read-only and disabled has the shape of the one and the colours of the other.

## Code

- `crates/kui_core/src/view.rs`: `Button::disabled`, `Toggle::disabled`, `Input::disabled`, `Input::read_only`, `tab`, `Tab::disabled`
- `crates/kui_core/src/overlay.rs`: `MenuItem::disabled`
- `crates/kui_core/src/ui.rs`: `Ui::is_disabled`, `Ui::stop_using`, `Ui::is_writable`, `Ui::is_in_input`
- `crates/kui_core/src/ui/tabs.rs`: `Ui::tab_in_reach`, `Ui::is_only_reached`, `Ui::go_to_tab`
- `crates/kui_core/src/theme.rs`, `crates/kui_core/src/control.rs`: the colours
- `crates/kui_desktop/src/access.rs`, `crates/kui_web/js/kui.js`: what assistive technology is told
- `crates/kui_core/tests/disabled.rs`, `checks/web/disabled.mjs`: the tests, and the browser check on the `disabled` example
- `checks/mac/src/controls.rs`, `checks/mac/src/form.rs`, `checks/mac/src/overlays.rs`: a disabled button, a read-only input and a disabled menu item in a Mac window

## Reference behaviour

Contrast of `muted`, calculated for the two themes of kui on 2027-01-01:

| On | Light | Dark |
|---|---|---|
| a disabled main or danger button | 4.11 | 4.63 |
| `well`: a disabled quiet button, input or tab | 4.46 | 5.47 |
| `surface`: a label or a menu item | 4.95 | 5.81 |

Chrome 159, headless, on 2027-01-01:

- Setting the HTML attribute `disabled` on the focused button takes the keyboard away from it. `aria-disabled` does not.
- With `readonly`, neither typing, composing, deleting, `cut` and `insertText` through `execCommand`, nor undo and redo changed an input. With `aria-disabled` alone, what was composed and inserted went in.
- Setting `readonly` while a syllable is composed through the DevTools protocol leaves the syllable in the value, and typing works again once it is taken away. A real input method was not tried.

Read in the sources of AccessKit on 2027-01-01:

| Adapter | Disabled | Read-only |
|---|---|---|
| `accesskit_macos` 0.27.3 | `isAccessibilityEnabled` is false | no mark; no new value can be set |
| `accesskit_windows` 0.35.3 | `IsEnabled` is false | `IsReadOnly` of the value and of the text |
| `accesskit_atspi_common` 0.21.2 (Linux) | not `Enabled` nor `Sensitive` | `ReadOnly`, and none of `Editable`, `Enabled` and `Sensitive` |

## Cross-cutting invariants

- Every way into a control asks whether it is disabled: a press, a key, a drag, assistive technology, the clipboard and the browser's own field. A new way has to ask as well.

## Blast radius

- What changes the text of an input goes through `Ui::write`, which asks whether it can be written in. `Ui::change` only asks whether it is disabled, and is for selecting and for ending a composition.
- `Ui::accepts_text` is false for a read-only input, and without it the caret does not ask for frames. What asks whether an input has the keyboard at all asks `Ui::is_in_input`.
- `Semantics::stop` is what both Tab and the web's `tabindex` go by.

## Known holes / open

- Where no answer of a dialog can be used, nothing in it has the keyboard when it opens. What should have it is open in [issue #17](https://github.com/kihyun1998/kui/issues/17).
- The button of a `menu` cannot be disabled, and a single tab or menu item has no tooltip of its own. See the [roadmap](../roadmap.md).
- A disabled input in a browser is also marked as read-only there, since `readonly` is what keeps text out.
- Only macOS was read through its own interface. The marks on Windows and Linux are from the sources above.
