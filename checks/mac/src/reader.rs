//! Reads and uses a window through the accessibility interface of macOS, from inside the app.

use kui_core::Rect;
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, Sel},
    sel,
};
use objc2_foundation::{NSArray, NSNumber, NSRange, NSRect, NSString};

use crate::hand::Hand;

const TO_VISIBLE: &str = "AXScrollToVisible";

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    None,
    Is(bool),
    Text(String),
}

pub struct Item {
    object: Retained<AnyObject>,
    pub kind: String,
    pub name: String,
    pub value: Value,
    pub help: String,
    pub focused: bool,
    pub place: Rect,
    pub parent: Option<usize>,
}

fn string(text: Option<Retained<NSString>>) -> String {
    text.map(|t| t.to_string()).unwrap_or_default()
}

fn children(object: &AnyObject) -> Vec<Retained<AnyObject>> {
    // SAFETY: everything macOS hands out as an accessibility element answers this, on the main thread.
    let children: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![object, accessibilityChildren] };
    children.map(|c| c.to_vec()).unwrap_or_default()
}

pub fn read(h: &Hand) -> Vec<Item> {
    let mut items = Vec::new();
    // SAFETY: the view is alive while the window is.
    let view = unsafe { &*h.view() };
    children(view).into_iter().for_each(|c| add(h, c, None, &mut items));
    items
}

fn add(h: &Hand, object: Retained<AnyObject>, parent: Option<usize>, items: &mut Vec<Item>) {
    let inside = children(&object);
    // SAFETY: as in `children`. The types are those of the NSAccessibility protocol.
    let item = unsafe {
        let (role, subrole): (Option<Retained<NSString>>, Option<Retained<NSString>>) = (msg_send![&object, accessibilityRole], msg_send![&object, accessibilitySubrole]);
        let (title, help): (Option<Retained<NSString>>, Option<Retained<NSString>>) = (msg_send![&object, accessibilityTitle], msg_send![&object, accessibilityHelp]);
        let value: Option<Retained<AnyObject>> = msg_send![&object, accessibilityValue];
        let focused: Bool = msg_send![&object, isAccessibilityFocused];
        let frame: NSRect = msg_send![&object, accessibilityFrame];
        let value = value.map_or(Value::None, |v| match (v.downcast_ref::<NSString>(), v.downcast_ref::<NSNumber>()) {
            (Some(text), _) => Value::Text(text.to_string()),
            (_, Some(number)) => Value::Is(number.as_bool()),
            _ => Value::None,
        });
        let kind = [string(role), string(subrole)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/");
        Item { kind, name: string(title), value, help: string(help), focused: focused.as_bool(), place: h.in_window(frame), parent, object }
    };
    items.push(item);
    let at = items.len() - 1;
    inside.into_iter().for_each(|c| add(h, c, Some(at), items));
}

impl Item {
    fn allows(&self, selector: Sel) -> bool {
        // SAFETY: as in `children`.
        let allowed: Bool = unsafe { msg_send![&self.object, isAccessibilitySelectorAllowed: selector] };
        allowed.as_bool()
    }

    pub fn press(&self) -> bool {
        // SAFETY: as in `children`.
        self.allows(sel!(accessibilityPerformPress)) && unsafe { msg_send![&self.object, accessibilityPerformPress] }
    }

    pub fn takes_keyboard(&self) -> bool {
        self.allows(sel!(setAccessibilityFocused:))
    }

    pub fn focus(&self) {
        // SAFETY: as in `children`.
        unsafe { msg_send![&self.object, setAccessibilityFocused: Bool::YES] }
    }

    pub fn set_text(&self, text: &str) {
        // SAFETY: as in `children`.
        unsafe { msg_send![&self.object, setAccessibilityValue: &*NSString::from_str(text)] }
    }

    /// Selects by UTF-16 units, as macOS counts.
    pub fn select(&self, start: usize, length: usize) {
        // SAFETY: as in `children`.
        unsafe { msg_send![&self.object, setAccessibilitySelectedTextRange: NSRange::new(start, length)] }
    }

    pub fn selected(&self) -> String {
        // SAFETY: as in `children`.
        string(unsafe { msg_send![&self.object, accessibilitySelectedText] })
    }

    pub fn character(&self, h: &Hand, index: isize) -> (String, Rect) {
        // SAFETY: as in `children`.
        unsafe {
            let range: NSRange = msg_send![&self.object, accessibilityRangeForIndex: index];
            let frame: NSRect = msg_send![&self.object, accessibilityFrameForRange: range];
            (string(msg_send![&self.object, accessibilityStringForRange: range]), h.in_window(frame))
        }
    }

    pub fn length(&self) -> isize {
        // SAFETY: as in `children`.
        unsafe { msg_send![&self.object, accessibilityNumberOfCharacters] }
    }

    pub fn placeholder(&self) -> String {
        // SAFETY: as in `children`.
        string(unsafe { msg_send![&self.object, accessibilityPlaceholderValue] })
    }

    pub fn is_modal(&self) -> bool {
        // SAFETY: as in `children`.
        let modal: Bool = unsafe { msg_send![&self.object, isAccessibilityModal] };
        modal.as_bool()
    }

    pub fn scroll_into_view(&self) {
        // SAFETY: as in `children`. This action has no method of its own.
        unsafe { msg_send![&self.object, accessibilityPerformAction: &*NSString::from_str(TO_VISIBLE)] }
    }
}
