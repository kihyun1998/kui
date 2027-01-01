# Desktop accessibility

## What it is

What a desktop window tells assistive technology, and what it does when that asks for something. `kui_core` describes the screen and carries out requests; `kui_desktop` turns the description into AccessKit's tree and its requests into calls on `Ui`. The web uses the same description for its hidden DOM and no AccessKit.

## Governing decisions

- [ADR 0002](../adr/0002-own-the-renderer-borrow-the-platform.md): AccessKit is borrowed and used unchanged.
- [Issue #9](https://github.com/kihyun1998/kui/issues/9): macOS first, how each kind maps, and what was left out.

## Design model

From issue #9:

- Nothing is described before assistive technology asks. After that the whole screen is described after each frame, and sent only where it differs from what was sent last.
- What a modal layer covers is left out. A tooltip is the description of its owner. An area that scrolls inside a menu or a dialog is no step of its own.
- A request goes the way a person's does: a press gives the keyboard and then activates, and text and selection go through the same path as typing.
- With a menu open, a press on something outside it only closes the menu, as a press with the mouse there does. The menu's own button is outside it, and a toast is not. Decided by the owner on 2027-01-01.

Chosen while building it, on 2027-01-01:

- A request for something that is gone or behind a modal layer by now is dropped, as a click there would be.
- What is disabled is marked and offers no press, and a disabled button, checkbox, switch or input no focus. A read-only input is marked and offers no new value. What is marked and what the adapters hand on is in [Disabled and read-only](disabled-and-read-only.md).
- Only the chosen tab offers to take the focus, or a disabled one while the keyboard is on it. `Ui::set_focus` gives the keyboard to the chosen tab whichever is asked for, so an offer on the others would pull VoiceOver back from them.
- The button of a toast is not live. AccessKit lets what is inside a live item inherit that, and would announce the button apart from the text.
- A dialog is placed where it is drawn (`Semantics::surface`) and not over the whole window that it blocks (`Semantics::rect`), which the web needs.
- A request for the first description is answered at once, from the last layout, and waits for no frame.
- `Ui::press` and `Ui::dismiss_at` share the rule for what a press outside closes, so it holds for every layer that such a press dismisses and not only for a menu. `Ui::activate` does not have it: a key goes through there as well, and Enter on a button beside an open layer runs the button.

## Code

- `crates/kui_core/src/ui.rs`: `Ui::semantics`, `Semantics`, `Role`
- `crates/kui_core/src/ui/access.rs`: `Ui::press`, `Ui::input_text`, `Ui::set_text`, `Ui::select_text`, `Ui::scroll_into_view`
- `crates/kui_desktop/src/access.rs`: `Access`, `describe`, `perform`
- `crates/kui_desktop/src/lib.rs`: `Runner::draw`, `Event::Access`
- `checks/mac/src/voiceover.rs`, `checks/mac/src/reader.rs`: the check, which reads the window from inside the app

## Reference behaviour

Read in the sources of `accesskit` 0.25.2, `accesskit_consumer` 0.39.3, `accesskit_macos` 0.27.3 and `accesskit_winit` 0.34.3 on 2027-01-01:

- The adapter panics if the window is already visible, so the window is made hidden and shown once the adapter is there.
- The handlers must be `Send`, which `Ui` is not. Requests therefore come through winit's event loop, and macOS gets an empty window as the first answer.
- The length of a character is one byte, and the lengths must add up to the text. A character of more than 255 bytes is sent in parts.
- Under a parent that clips, an item out of view is left out, except the one right before and the one right after what is in view. That is how VoiceOver goes on past the last row.
- On macOS the only request to scroll is the one that brings an item into view.
- An item has the focus only while its window has the keyboard.
- `ScrollView` arrives on macOS as an unknown kind, and `List` as a list.

winit 0.30.13 draws a frame that was asked for also while the window is covered: it keeps its own queue and does not wait for macOS to ask for drawing.

Measured on an Apple M2 on 2027-01-01, in optimized builds: making the description of the `voiceover` example, 32 items, took 0.02 ms as the median of 2,000 runs and 0.11 ms at most. The `overlays` app grew from 7,069,472 to 7,159,184 bytes.

## Cross-cutting invariants

**None.**

## Blast radius

- The hidden DOM in `crates/kui_web/src/lib.rs` (`semantics_json`) and `js/kui.js`: a new `Role`, or another meaning of `Semantics::rect`, changes what a browser is told.
- Tab order in `Ui::stops`: it is read from the same description, so an item left out there is no longer reached with Tab.

## Known holes / open

- What AccessKit does not pass on is listed in the [roadmap](../roadmap.md).
- Windows and Linux use the same connection. It is made whenever a window opens in the [check on GitHub](desktop-platforms.md), and no screen reader has read it there. AccessKit can turn itself off and on again there. `Access::forget` then makes the next description a whole one, which AccessKit needs or it panics. A frame drawn after it is on again and before winit hands over that it was off still sends the short one.
- Where words start in an input is not told. The macOS adapter does not read it; the others do.
- With a menu open, moving only the focus to something outside leaves the menu open, and Tab does not close it afterwards. Whether that should close it is not decided.
- In the browser, a click that comes without a pointer, as assistive technology can send it, still runs what is outside an open menu and leaves the menu open. Seen with a scripted click in headless Chrome on 2027-01-01. Enter on a button arrives there as the same kind of click, so `kui_activate` cannot tell the two apart.
- What has scrolled out of a long menu or dialog is still found when assistive technology asks what is at a point over it. Telling AccessKit that the menu clips did not change that.
