//! The clipboard of the platform.

/// The text that is cut, copied and pasted, which a platform gives with [`Ui::set_clipboard`](crate::Ui::set_clipboard).
pub trait Clipboard {
    fn text(&mut self) -> Option<String>;

    /// Returns whether the text is there now.
    fn set_text(&mut self, text: &str) -> bool;

    /// Whether there is text to paste. Where it can, a platform answers without reading it.
    fn has_text(&mut self) -> bool;
}
