//! What a running screen does with the clipboard, for the keys and for the menu of a text input.

use super::{Content, NodeId, Ui};
use crate::{clipboard::Clipboard, edit::Edit};

impl Ui {
    /// Sets what [`cut`](Self::cut), [`copy`](Self::copy), [`paste`](Self::paste) and the menu of an input use.
    pub fn set_clipboard(&mut self, clipboard: impl Clipboard + 'static) {
        self.clipboard = Some(Box::new(clipboard));
    }

    /// Copies the selection of the focused input.
    pub fn copy(&mut self) {
        if let Some(id) = self.focused_input() {
            self.copy_from(id);
        }
    }

    /// Copies the selection of the focused input and removes it, if a person can change that.
    pub fn cut(&mut self) {
        if let Some(id) = self.focused {
            self.cut_from(id);
        }
    }

    /// Puts the text of the clipboard in place of the selection of the focused input, if a person can change that.
    pub fn paste(&mut self) {
        if let Some(id) = self.written_in() {
            self.paste_into(id);
        }
    }

    pub(super) fn copy_from(&mut self, id: NodeId) -> bool {
        let Content::Input { editor, .. } = &self.nodes[&id].content else { return false };
        let text = editor.selected();
        !text.is_empty() && self.clipboard.as_mut().is_some_and(|c| c.set_text(text))
    }

    pub(super) fn cut_from(&mut self, id: NodeId) {
        if self.is_writable(id) && self.copy_from(id) {
            self.change(id, |e| e.apply(Edit::Cut));
        }
    }

    pub(super) fn paste_into(&mut self, id: NodeId) {
        if let Some(text) = self.clipboard.as_mut().and_then(|c| c.text()) {
            self.write(id, |e| e.apply(Edit::Paste(text)));
        }
    }
}
