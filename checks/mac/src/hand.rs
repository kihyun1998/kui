use kui_core::{Rect, Role, Semantics, Ui};
use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSScreen, NSView, NSWindow, NSWindowOcclusionState};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventField, CGEventFlags, CGScrollEventUnit};
use objc2_foundation::{NSPoint, NSRect, NSString};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub const TAB: (&str, u16) = ("\t", 48);
pub const ENTER: (&str, u16) = ("\r", 36);
pub const ESCAPE: (&str, u16) = ("\u{1b}", 53);
pub const SPACE: (&str, u16) = (" ", 49);
pub const LEFT: (&str, u16) = ("\u{f702}", 123);
pub const RIGHT: (&str, u16) = ("\u{f703}", 124);
pub const UP: (&str, u16) = ("\u{f700}", 126);
pub const DOWN: (&str, u16) = ("\u{f701}", 125);
pub const HOME: (&str, u16) = ("\u{f729}", 115);
pub const END: (&str, u16) = ("\u{f72b}", 119);

/// Where a trackpad scroll comes from.
#[derive(Clone, Copy)]
pub enum Glide {
    Fingers,
    Begins,
    GoesOn,
}

/// How many of the places a thing was drawn at are between the two ends.
pub fn on_the_way(places: &[f32]) -> usize {
    let ends = [places.iter().copied().fold(f32::MAX, f32::min), places.iter().copied().fold(f32::MIN, f32::max)];
    places.iter().filter(|x| ends.iter().all(|e| (*x - e).abs() > 2.0)).count()
}

pub fn middle(s: &Semantics) -> (f32, f32) {
    (s.rect.x + s.rect.w / 2.0, s.rect.y + s.rect.h / 2.0)
}

/// Uses one window the way a person does, and reads what is on its screen.
pub struct Hand<'a> {
    pub ui: &'a Ui,
    window: &'a Window,
    pub screen: Vec<Semantics>,
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("winit calls the watcher on the main thread")
}

impl<'a> Hand<'a> {
    pub fn new(ui: &'a Ui, window: &'a Window) -> Self {
        Self { ui, window, screen: ui.semantics() }
    }

    pub fn view(&self) -> &NSView {
        match self.window.window_handle().map(|h| h.as_raw()) {
            // SAFETY: winit hands out its own view, which is alive while `window` is.
            Ok(RawWindowHandle::AppKit(handle)) => unsafe { handle.ns_view.cast().as_ref() },
            other => panic!("a Mac window has an AppKit view, not {other:?}"),
        }
    }

    fn ns_window(&self) -> Retained<NSWindow> {
        // SAFETY: the view is alive while `window` is, and it is in a window.
        unsafe { msg_send![self.view(), window] }
    }

    fn number(&self) -> isize {
        self.ns_window().windowNumber()
    }

    pub fn frame(&self) -> NSRect {
        self.ns_window().frame()
    }

    pub fn claim_keyboard(&self) {
        if self.window.has_focus() {
            return;
        }
        let delegate = self.ns_window().delegate().expect("winit gives its window a delegate");
        // SAFETY: winit's delegate takes this message with no notification.
        unsafe { msg_send![&delegate, windowDidBecomeKey: std::ptr::null::<AnyObject>()] }
    }

    pub fn keep_mouse_out(&self) {
        self.ns_window().setIgnoresMouseEvents(true);
    }

    pub fn is_covered(&self) -> bool {
        !self.ns_window().occlusionState().contains(NSWindowOcclusionState::Visible)
    }

    pub fn in_window(&self, place: NSRect) -> Rect {
        let place = self.ns_window().convertRectFromScreen(place);
        let [x, y, w, h] = [place.origin.x, place.origin.y, place.size.width, place.size.height].map(|v| v as f32);
        Rect { x, y: self.height() - y - h, w, h }
    }

    fn height(&self) -> f32 {
        self.window.inner_size().to_logical::<f32>(self.window.scale_factor()).height
    }

    fn post(event: Option<Retained<NSEvent>>) {
        NSApplication::sharedApplication(main_thread()).postEvent_atStart(&event.expect("AppKit makes the event"), false);
    }

    pub fn click(&self, x: f32, y: f32) {
        self.mouse(&[NSEventType::MouseMoved, NSEventType::LeftMouseDown, NSEventType::LeftMouseUp], x, y);
    }

    /// Moves the mouse to a point without a press.
    pub fn hover(&self, x: f32, y: f32) {
        self.mouse(&[NSEventType::MouseMoved], x, y);
    }

    /// Presses the mouse at a point and keeps it down.
    pub fn take(&self, x: f32, y: f32) {
        self.mouse(&[NSEventType::MouseMoved, NSEventType::LeftMouseDown], x, y);
    }

    /// Moves the mouse while it is down.
    pub fn pull(&self, x: f32, y: f32) {
        self.mouse(&[NSEventType::LeftMouseDragged], x, y);
    }

    pub fn let_go(&self, x: f32, y: f32) {
        self.mouse(&[NSEventType::LeftMouseUp], x, y);
    }

    pub fn right_click(&self, x: f32, y: f32, with_control: bool) {
        if with_control {
            self.mouse_with(NSEventModifierFlags::Control, &[NSEventType::MouseMoved, NSEventType::LeftMouseDown, NSEventType::LeftMouseUp], x, y);
        } else {
            self.mouse(&[NSEventType::MouseMoved, NSEventType::RightMouseDown, NSEventType::RightMouseUp], x, y);
        }
    }

    fn mouse(&self, kinds: &[NSEventType], x: f32, y: f32) {
        self.mouse_with(NSEventModifierFlags::empty(), kinds, x, y);
    }

    fn mouse_with(&self, held: NSEventModifierFlags, kinds: &[NSEventType], x: f32, y: f32) {
        let at = NSPoint::new(x.into(), (self.height() - y).into());
        for kind in kinds {
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                *kind,
                at,
                held,
                0.0,
                self.number(),
                None,
                0,
                1,
                1.0,
            );
            let is_right = [NSEventType::RightMouseDown, NSEventType::RightMouseUp].contains(kind);
            Self::post(if is_right { event.and_then(|event| Self::with_right_button(&event)) } else { event });
        }
    }

    /// AppKit gives every mouse event it makes button 0, the left one, and winit goes by that number.
    fn with_right_button(event: &NSEvent) -> Option<Retained<NSEvent>> {
        let event = event.CGEvent()?;
        CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventButtonNumber, 1);
        NSEvent::eventWithCGEvent(&event)
    }

    pub fn buttons<'b>(&'b self, label: &'b str) -> impl Iterator<Item = &'b Semantics> {
        self.screen.iter().filter(move |s| s.role == Role::Button && s.label == label)
    }

    /// Clicks the `n`th button with this label, counted from 0.
    pub fn press(&self, label: &str, n: usize) {
        let (x, y) = middle(self.buttons(label).nth(n).unwrap_or_else(|| panic!("button {n} called {label} is on screen")));
        self.click(x, y);
    }

    pub fn key(&self, key: (&str, u16)) {
        self.key_with(NSEventModifierFlags::empty(), key);
    }

    pub fn shortcut(&self, shift: bool, key: (&str, u16)) {
        let held = NSEventModifierFlags::Command;
        self.key_with(if shift { held | NSEventModifierFlags::Shift } else { held }, key);
    }

    pub fn input_source(&self) -> String {
        self.view().inputContext().and_then(|context| context.selectedKeyboardInputSource()).map(|name| name.to_string()).unwrap_or_default()
    }

    /// Presses a key as a keyboard does, so that it goes through the input method, which passes over what `key` sends.
    pub fn strike(&self, code: u16) {
        [true, false].into_iter().for_each(|down| Self::post(Self::struck(code, down, CGEventFlags::empty())));
    }

    pub fn strike_shortcut(&self, code: u16) {
        const COMMAND: u16 = 55;
        let held = CGEventFlags::MaskCommand;
        for (code, down, flags) in [(COMMAND, true, held), (code, true, held), (code, false, held), (COMMAND, false, CGEventFlags::empty())] {
            Self::post(Self::struck(code, down, flags));
        }
    }

    fn struck(code: u16, down: bool, flags: CGEventFlags) -> Option<Retained<NSEvent>> {
        let event = CGEvent::new_keyboard_event(None, code, down)?;
        CGEvent::set_flags(Some(&event), flags);
        NSEvent::eventWithCGEvent(&event)
    }

    fn key_with(&self, held: NSEventModifierFlags, (text, code): (&str, u16)) {
        let text = NSString::from_str(text);
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            Self::post(NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::ZERO,
                held,
                0.0,
                self.number(),
                None,
                &text,
                &text,
                false,
                code,
            ));
        }
    }

    /// Scrolls down by `distance` with the pointer at a point of the window.
    pub fn trackpad(&self, x: f32, y: f32, distance: i32, glide: Glide) {
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, -distance, 0, 0).expect("macOS makes the event");
        let screen = NSScreen::screens(main_thread()).objectAtIndex(0).frame().size.height;
        let from_bottom = f64::from(self.height() - y);
        CGEvent::set_location(Some(&event), CGPoint::new(x.into(), screen - from_bottom));
        let phase = match glide {
            Glide::Fingers => 0,
            Glide::Begins => 1,
            Glide::GoesOn => 2,
        };
        CGEvent::set_integer_value_field(Some(&event), CGEventField::ScrollWheelEventMomentumPhase, phase);
        let event = NSEvent::eventWithCGEvent(&event).expect("AppKit takes the event");
        // SAFETY: the view is alive while `window` is, and `scrollWheel:` takes one NSEvent.
        unsafe {
            let _: () = msg_send![self.view(), scrollWheel: &*event];
        }
    }

    pub fn find(&self, role: Role, label: &str) -> &Semantics {
        self.screen.iter().find(|s| s.role == role && s.label == label).unwrap_or_else(|| panic!("{label} is on screen"))
    }

    pub fn shows(&self, role: Role) -> bool {
        self.screen.iter().any(|s| s.role == role)
    }

    pub fn texts(&self, role: Role) -> Vec<String> {
        self.screen.iter().filter(|s| s.role == role).map(|s| s.label.clone()).collect()
    }

    /// The first scrolling area on screen.
    pub fn scroll_area(&self) -> &Semantics {
        self.screen.iter().find(|s| matches!(s.role, Role::Scroll | Role::List)).expect("a scrolling area is on screen")
    }

    pub fn offset(&self) -> f64 {
        self.scroll_area().scroll.offset
    }

    pub fn focused(&self) -> Option<&Semantics> {
        self.screen.iter().find(|s| Some(s.id) == self.ui.focused())
    }

    pub fn keyboard_is_in_modal(&self) -> bool {
        let modal = self.screen.iter().find(|s| s.role == Role::Modal).map(|s| s.id);
        modal.is_some() && self.focused().is_some_and(|s| s.container == modal)
    }
}
