//! The clipboard of the system.

pub struct System(Option<arboard::Clipboard>);

impl System {
    pub fn new() -> Self {
        Self(arboard::Clipboard::new().ok())
    }
}

impl kui_core::Clipboard for System {
    fn text(&mut self) -> Option<String> {
        self.0.as_mut()?.get_text().ok()
    }

    fn set_text(&mut self, text: &str) -> bool {
        self.0.as_mut().is_some_and(|clipboard| clipboard.set_text(text).is_ok())
    }

    /// Looks only at the kinds there are. macOS can ask the person before an app reads what is there.
    #[cfg(target_os = "macos")]
    fn has_text(&mut self) -> bool {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
        use objc2_foundation::NSArray;

        // SAFETY: AppKit sets this name before `main` and never changes it.
        let text = NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]);
        NSPasteboard::generalPasteboard().availableTypeFromArray(&text).is_some()
    }

    #[cfg(windows)]
    fn has_text(&mut self) -> bool {
        use windows::Win32::System::{DataExchange::IsClipboardFormatAvailable, Ole::CF_UNICODETEXT};

        // SAFETY: it only asks whether there is something of this format.
        unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT.0.into()) }.is_ok()
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn has_text(&mut self) -> bool {
        self.text().is_some_and(|text| !text.is_empty())
    }
}
