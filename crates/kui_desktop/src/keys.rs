use kui_core::{Boundary, Edit, ScrollStep};
use winit::{
    event::KeyEvent,
    keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    window::Window,
};

#[derive(Debug, PartialEq)]
pub enum Command {
    Edit(Edit),
    MoveFocus {
        backwards: bool,
    },
    Submit,
    /// Goes to the view that has the keyboard, and scrolls if that has no use for it.
    Press {
        key: kui_core::Key,
        or: Option<ScrollStep>,
    },
    Copy,
    Cut,
    Paste,
    Dismiss,
    Scroll(ScrollStep),
}

pub const MAC: bool = cfg!(target_os = "macos");

/// What a key press means. `typing` tells whether an input has the keyboard.
pub fn command(event: &KeyEvent, modifiers: ModifiersState, typing: bool) -> Option<Command> {
    read(&event.logical_key, event.physical_key, event.text.as_deref(), modifiers, typing)
}

fn read(key: &Key, physical: PhysicalKey, text: Option<&str>, modifiers: ModifiersState, typing: bool) -> Option<Command> {
    let select = modifiers.shift_key();
    if *key == Key::Named(NamedKey::Tab) {
        return Some(Command::MoveFocus { backwards: select });
    }
    match key {
        Key::Named(NamedKey::Escape) => return Some(Command::Dismiss),
        Key::Named(NamedKey::PageUp) => return Some(Command::Scroll(ScrollStep::Pages(-1.0))),
        Key::Named(NamedKey::PageDown) => return Some(Command::Scroll(ScrollStep::Pages(1.0))),
        _ => {}
    }
    if !typing {
        let press = |key| Command::Press { key, or: None };
        return Some(match key {
            Key::Named(NamedKey::Enter) => press(kui_core::Key::Enter),
            Key::Named(NamedKey::Space) => press(kui_core::Key::Space),
            Key::Named(NamedKey::ArrowLeft) if modifiers.is_empty() => press(kui_core::Key::Left),
            Key::Named(NamedKey::ArrowRight) if modifiers.is_empty() => press(kui_core::Key::Right),
            Key::Named(NamedKey::ArrowUp) if modifiers.is_empty() => Command::Press { key: kui_core::Key::Up, or: Some(ScrollStep::Lines(-1.0)) },
            Key::Named(NamedKey::ArrowDown) if modifiers.is_empty() => Command::Press { key: kui_core::Key::Down, or: Some(ScrollStep::Lines(1.0)) },
            Key::Named(NamedKey::ArrowUp) => Command::Scroll(ScrollStep::Lines(-1.0)),
            Key::Named(NamedKey::ArrowDown) => Command::Scroll(ScrollStep::Lines(1.0)),
            Key::Named(NamedKey::Home) => Command::Press { key: kui_core::Key::Home, or: Some(ScrollStep::Start) },
            Key::Named(NamedKey::End) => Command::Press { key: kui_core::Key::End, or: Some(ScrollStep::End) },
            _ => return None,
        });
    }
    let shortcut = if MAC { modifiers.super_key() } else { modifiers.control_key() && !modifiers.alt_key() };
    let by_word = if MAC { modifiers.alt_key() } else { modifiers.control_key() };
    let to = match () {
        () if MAC && shortcut => Boundary::Line,
        () if by_word => Boundary::Word,
        () => Boundary::Character,
    };
    let edit = match key {
        Key::Named(NamedKey::Enter) => return Some(Command::Submit),
        Key::Named(NamedKey::ArrowLeft) => Edit::Left { to, select },
        Key::Named(NamedKey::ArrowRight) => Edit::Right { to, select },
        Key::Named(NamedKey::Home | NamedKey::ArrowUp) => Edit::Left { to: Boundary::Line, select },
        Key::Named(NamedKey::End | NamedKey::ArrowDown) => Edit::Right { to: Boundary::Line, select },
        Key::Named(NamedKey::Backspace) => Edit::DeleteBack(to),
        Key::Named(NamedKey::Delete) => Edit::DeleteForward(to),
        _ if shortcut => {
            return match letter(key, physical)? {
                'a' => Some(Command::Edit(Edit::SelectAll)),
                'c' => Some(Command::Copy),
                'x' => Some(Command::Cut),
                'v' => Some(Command::Paste),
                'z' => Some(Command::Edit(if select { Edit::Redo } else { Edit::Undo })),
                'y' if !MAC => Some(Command::Edit(Edit::Redo)),
                _ => None,
            };
        }
        _ if modifiers.control_key() && !modifiers.alt_key() || modifiers.super_key() => return None,
        _ => Edit::Insert(text.filter(|t| !t.chars().any(char::is_control))?.to_string()),
    };
    Some(Command::Edit(edit))
}

/// The letter of a shortcut. A Korean layout reports `ㅊ` for C, so the position of the key decides there.
fn letter(key: &Key, physical: PhysicalKey) -> Option<char> {
    if let Key::Character(c) = key
        && let Some(c) = c.chars().next().filter(char::is_ascii)
    {
        return Some(c.to_ascii_lowercase());
    }
    match physical {
        PhysicalKey::Code(KeyCode::KeyA) => Some('a'),
        PhysicalKey::Code(KeyCode::KeyC) => Some('c'),
        PhysicalKey::Code(KeyCode::KeyX) => Some('x'),
        PhysicalKey::Code(KeyCode::KeyV) => Some('v'),
        PhysicalKey::Code(KeyCode::KeyY) => Some('y'),
        PhysicalKey::Code(KeyCode::KeyZ) => Some('z'),
        _ => None,
    }
}

/// Makes the input method forget a syllable that the app has already kept as text.
pub fn reset_input_method(window: &Window) {
    #[cfg(target_os = "macos")]
    discard_marked_text(window);
    window.set_ime_allowed(false);
    window.set_ime_allowed(true);
}

/// winit clears its own copy of the text but does not tell macOS, which would then insert the syllable a second time:
/// <https://github.com/rust-windowing/winit/issues/3095>
#[cfg(target_os = "macos")]
fn discard_marked_text(window: &Window) {
    use objc2::{msg_send, runtime::AnyObject};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
    // SAFETY: winit runs on the main thread and keeps this NSView alive as long as `window`. Both messages take no arguments.
    unsafe {
        let view: *mut AnyObject = handle.ns_view.as_ptr().cast();
        let context: *mut AnyObject = msg_send![view, inputContext];
        if !context.is_null() {
            let _: () = msg_send![context, discardMarkedText];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORTCUT: ModifiersState = if MAC { ModifiersState::SUPER } else { ModifiersState::CONTROL };

    fn character(c: &str, code: KeyCode, modifiers: ModifiersState) -> Option<Command> {
        read(&Key::Character(c.into()), PhysicalKey::Code(code), Some(c), modifiers, true)
    }

    #[test]
    fn shortcuts_work_on_a_korean_layout() {
        assert_eq!(character("ㅊ", KeyCode::KeyC, SHORTCUT), Some(Command::Copy));
        assert_eq!(character("ㅍ", KeyCode::KeyV, SHORTCUT), Some(Command::Paste));
        assert_eq!(character("c", KeyCode::KeyI, SHORTCUT), Some(Command::Copy));
    }

    #[test]
    fn undo_and_redo_have_the_keys_of_the_system_also_on_a_korean_layout() {
        let (undo, redo) = (Some(Command::Edit(Edit::Undo)), Some(Command::Edit(Edit::Redo)));
        let shifted = SHORTCUT | ModifiersState::SHIFT;
        for (z, shifted_z, y) in [("z", "Z", "y"), ("ㅋ", "ㅋ", "ㅛ")] {
            assert_eq!(character(z, KeyCode::KeyZ, SHORTCUT), undo);
            assert_eq!(character(shifted_z, KeyCode::KeyZ, shifted), redo);
            assert_eq!(character(y, KeyCode::KeyY, SHORTCUT), if MAC { None } else { Some(Command::Edit(Edit::Redo)) });
        }
        assert_eq!(character("z", KeyCode::KeyY, SHORTCUT), undo, "the letter decides where the layout has one");
    }

    #[test]
    fn letters_are_typed_and_unknown_shortcuts_are_not() {
        assert_eq!(character("a", KeyCode::KeyA, ModifiersState::empty()), Some(Command::Edit(Edit::Insert("a".into()))));
        assert_eq!(character("k", KeyCode::KeyK, SHORTCUT), None);
    }

    #[test]
    fn space_types_in_an_input_and_presses_a_button() {
        let space = |typing| read(&Key::Named(NamedKey::Space), PhysicalKey::Code(KeyCode::Space), Some(" "), ModifiersState::empty(), typing);
        assert_eq!(space(true), Some(Command::Edit(Edit::Insert(" ".into()))));
        assert_eq!(space(false), Some(Command::Press { key: kui_core::Key::Space, or: None }));
    }

    #[test]
    fn keys_go_to_the_control_first_and_those_up_and_down_scroll_otherwise() {
        let pressed = |key, modifiers| read(&Key::Named(key), PhysicalKey::Code(KeyCode::F1), None, modifiers, false);
        let none = ModifiersState::empty();
        for (named, key, or) in [
            (NamedKey::Enter, kui_core::Key::Enter, None),
            (NamedKey::ArrowLeft, kui_core::Key::Left, None),
            (NamedKey::ArrowRight, kui_core::Key::Right, None),
            (NamedKey::ArrowUp, kui_core::Key::Up, Some(ScrollStep::Lines(-1.0))),
            (NamedKey::ArrowDown, kui_core::Key::Down, Some(ScrollStep::Lines(1.0))),
            (NamedKey::Home, kui_core::Key::Home, Some(ScrollStep::Start)),
            (NamedKey::End, kui_core::Key::End, Some(ScrollStep::End)),
        ] {
            assert_eq!(pressed(named, none), Some(Command::Press { key, or }));
        }
        assert_eq!(pressed(NamedKey::ArrowLeft, SHORTCUT), None, "a shortcut of the window or the system");
        assert_eq!(pressed(NamedKey::ArrowDown, SHORTCUT), Some(Command::Scroll(ScrollStep::Lines(1.0))));
    }
}
