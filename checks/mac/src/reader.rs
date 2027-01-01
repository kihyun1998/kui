//! Reads and uses a window through the accessibility interface of macOS, from inside the app.

use kui_core::Rect;
use objc2::{msg_send, rc::Retained, runtime::Sel, sel};
use objc2_app_kit::{NSAccessibility, NSAccessibilityElement};
use objc2_foundation::{NSArray, NSNumber, NSRange, NSString};

use crate::hand::Hand;

const TO_VISIBLE: &str = "AXScrollToVisible";

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    None,
    Is(bool),
    Text(String),
}

pub struct Item {
    object: Retained<NSAccessibilityElement>,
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

fn elements(children: Option<Retained<NSArray>>) -> Vec<Retained<NSAccessibilityElement>> {
    let children = children.map(|c| c.to_vec()).unwrap_or_default();
    children.into_iter().map(|c| c.downcast().expect("AccessKit's items are accessibility elements")).collect()
}

pub fn read(h: &Hand) -> Vec<Item> {
    let mut items = Vec::new();
    elements(h.view().accessibilityChildren()).into_iter().for_each(|c| add(h, c, None, &mut items));
    items
}

fn add(h: &Hand, object: Retained<NSAccessibilityElement>, parent: Option<usize>, items: &mut Vec<Item>) {
    let inside = elements(object.accessibilityChildren());
    let value = object.accessibilityValue().map_or(Value::None, |v| match (v.downcast_ref::<NSString>(), v.downcast_ref::<NSNumber>()) {
        (Some(text), _) => Value::Text(text.to_string()),
        (_, Some(number)) => Value::Is(number.as_bool()),
        _ => Value::None,
    });
    let kind = [object.accessibilityRole(), object.accessibilitySubrole()].map(string).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/");
    let (name, help) = (string(object.accessibilityTitle()), string(object.accessibilityHelp()));
    let (focused, place) = (object.isAccessibilityFocused(), h.in_window(object.accessibilityFrame()));
    let item = Item { kind, name, value, help, focused, place, parent, object };
    items.push(item);
    let at = items.len() - 1;
    inside.into_iter().for_each(|c| add(h, c, Some(at), items));
}

impl Item {
    fn allows(&self, selector: Sel) -> bool {
        // SAFETY: each selector passed here is one of the NSAccessibility protocol.
        unsafe { self.object.isAccessibilitySelectorAllowed(selector) }
    }

    pub fn press(&self) -> bool {
        self.allows(sel!(accessibilityPerformPress)) && self.object.accessibilityPerformPress()
    }

    pub fn takes_keyboard(&self) -> bool {
        self.allows(sel!(setAccessibilityFocused:))
    }

    pub fn focus(&self) {
        self.object.setAccessibilityFocused(true);
    }

    pub fn set_text(&self, text: &str) {
        // SAFETY: the value of a text field is a string.
        unsafe { self.object.setAccessibilityValue(Some(&NSString::from_str(text))) }
    }

    /// Selects by UTF-16 units, as macOS counts.
    pub fn select(&self, start: usize, length: usize) {
        self.object.setAccessibilitySelectedTextRange(NSRange::new(start, length));
    }

    pub fn selected(&self) -> String {
        string(self.object.accessibilitySelectedText())
    }

    pub fn character(&self, h: &Hand, index: isize) -> (String, Rect) {
        let range = self.object.accessibilityRangeForIndex(index);
        (string(self.object.accessibilityStringForRange(range)), h.in_window(self.object.accessibilityFrameForRange(range)))
    }

    pub fn length(&self) -> isize {
        self.object.accessibilityNumberOfCharacters()
    }

    pub fn placeholder(&self) -> String {
        string(self.object.accessibilityPlaceholderValue())
    }

    pub fn is_enabled(&self) -> bool {
        self.object.isAccessibilityEnabled()
    }

    pub fn is_modal(&self) -> bool {
        self.object.isAccessibilityModal()
    }

    pub fn scroll_into_view(&self) {
        // SAFETY: the method takes one string. Its typed form is marked as deprecated, and macOS has no other for this action.
        unsafe { msg_send![&self.object, accessibilityPerformAction: &*NSString::from_str(TO_VISIBLE)] }
    }
}
