# Text input

## What it is

What a person does to the text of an input beyond typing it: undo and redo, choosing words with the mouse, cut, copy and paste, and the menu of a right click. On the desktop kui does all of this itself. In a browser a real `input` element under the canvas does it, and kui only keeps out of its way.

## Governing decisions

- [ADR 0002](../adr/0002-own-the-renderer-borrow-the-platform.md): the renderer is our own, and the clipboard and the input method are the platform's.
- [Issue #14](https://github.com/kihyun1998/kui/issues/14): what is undone together, what each click selects, what the menu offers and in which words.

## Design model

Chosen while building it, on 2027-01-01:

- A step of undo is a copy of the whole text with its selection, and an input keeps 100 of them. The text is one line, so a copy is small.
- Typing after deleting joins the step of the deleting, and deleting after typing begins one. Chrome does the same.
- A syllable that is being composed is no text yet for undo: undo first puts back what was there before the syllable, and then goes one step back.
- While a syllable is composed, moving the pointer with the button held does not select. It would move the caret out of the syllable, and a part of that would end up in a step.
- On macOS the syllable ends as soon as Command goes down, and the input method is told to forget it. Waiting for the key would be too late, as said below.
- Another value from the app clears the history, because the steps in it belong to a text the app has replaced. The same value leaves it.
- A double click counts the time from the last press and the distance from the first, so a row of presses cannot wander off.
- The menu of a right click is a menu layer that belongs to the input and is placed at a point. It shares the rows, the keys and the movement of the dropdown menu. The input is drawn as if it had the keyboard while the menu has it, so the selection that the menu works on stays in view.
- A right press beside an open menu only closes that menu, as a left one does. It never dismisses a dialog.
- On macOS a right click on a space, or past the end of the text, moves the caret, since there is no word under it.
- The platform gives `Ui` the clipboard (`Clipboard`), so the keys and the menu go the same way and a test can bring its own. Cut removes the text only if the clipboard took it.
- The words of the menu belong to the app and are set before it starts. They are English unless the app says otherwise, because kui does not know the language an app speaks.

## Code

- `crates/kui_core/src/edit.rs`: `Editor`, `Edit`
- `crates/kui_core/src/history.rs`: `History`
- `crates/kui_core/src/clicks.rs`: `DoubleClick`, `Clicks`
- `crates/kui_core/src/clipboard.rs`, `crates/kui_core/src/ui/clipboard.rs`: `Clipboard`, `Ui::cut`, `Ui::copy`, `Ui::paste`
- `crates/kui_core/src/edit_menu.rs`, `crates/kui_core/src/ui/edit_menu.rs`: `EditWords`, `Ui::open_edit_menu`
- `crates/kui_desktop/src/clicks.rs`, `crates/kui_desktop/src/clipboard.rs`, `crates/kui_desktop/src/keys.rs`: what each system says
- `crates/kui_web/js/kui.js`: `describe`
- `crates/kui_core/tests/editing.rs`, `checks/mac/src/form.rs`, `checks/web/form.mjs`: the tests and the checks

## Reference behaviour

How close together two presses are a double click:

| System | Time | Distance |
|---|---|---|
| macOS | `NSEvent.doubleClickInterval`, 0.5 s on the Mac this was built on | not published; 5 logical pixels, as on Linux |
| Windows | `GetDoubleClickTime` | half of `SM_CXDOUBLECLK` and `SM_CYDOUBLECLK` to each side, in physical pixels |
| Linux | 0.4 s | 5 logical pixels |

Linux has no setting that every desktop shares. The numbers are the defaults of GTK (`gtk-double-click-time`, `gtk-double-click-distance`), which also measures each axis from the first press.

Chrome, measured headless on 2027-01-01 with `abc` typed by key events:

- Setting the `placeholder` of the input begins a new step of undo, also to the value it has.
- A node that goes away anywhere on the page begins one as well. Setting `textContent` takes the old text node away, so an app that shows what is typed had its undo split at every letter. Changing the `data` of the text node, adding nodes and changing styles leave the step alone.

macOS can ask the person before an app reads the clipboard without being told to paste (`NSPasteboard.h`, from macOS 15.4). Opening the menu must therefore not read it: kui asks which kinds of data there are. Windows can answer the same question. On Linux the text is read.

On macOS the Korean input method ends the syllable when it gets a shortcut, and winit 0.30.13 then keeps that key to itself (`doCommandBySelector` in `platform_impl/macos/view.rs`). Measured on 2027-01-01 with the 2-Set Korean keyboard: the first Command-Z only ended the syllable, and the second undid.

An event that AppKit makes with `mouseEventWithType` has button number 0 also for the right button, and winit 0.30.13 goes by that number. The check sets the number in the `CGEvent` behind it.

## Cross-cutting invariants

- The web never writes to the page what is there already, and changes a text in place. Either one splits the undo of a browser.

## Blast radius

- `kui.js` writes the text of every element, so a change there can split the undo of an input elsewhere on the page.
- Whatever asks which view has the keyboard has to think of the input whose menu is open: `Ui::typed_in`.
- Whatever changes the text of an input has to go through `Ui::write`. [Disabled and read-only](disabled-and-read-only.md) tells what such an input still does.

## Known gaps

[The roadmap](../roadmap.md) lists what is missing or untried for a person who uses kui. Beside that:

- In Chrome, an app that removes a view while a person types splits the undo there.
- Whether macOS asks before Paste in the menu could not be seen on the Mac this was built on, where the setting of the terminal is to allow it always.
- The Windows code was compiled there and not run, and the Linux code was not compiled there.
- The desktop counts the time of a press from when the app gets it, since winit does not hand on the time of an event. An app that stands still between two presses can miss a double click.
