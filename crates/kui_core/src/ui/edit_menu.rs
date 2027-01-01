//! What a running screen does for the menu of a text input.

use std::{ops::Range, rc::Rc};

use super::{Content, NodeId, Ui};
use crate::{
    edit::Edit,
    edit_menu::{Clipboard, EditAct, EditWords, edit_menu},
};

#[derive(Clone, Copy)]
pub(super) struct Answer {
    input: NodeId,
    act: Option<EditAct>,
}

impl Ui {
    /// Sets what [`cut`](Self::cut), [`copy`](Self::copy), [`paste`](Self::paste) and the menu of an input use.
    pub fn set_clipboard(&mut self, clipboard: impl Clipboard + 'static) {
        self.clipboard = Some(Box::new(clipboard));
    }

    /// Sets what the menu of an input says.
    pub fn set_edit_words(&mut self, words: EditWords) {
        self.edit_words = words;
    }

    /// Takes a right click: gives the input under it the keyboard and opens its menu there. Beside a menu that is open it only closes that.
    ///
    /// Outside the selection, the click selects the word under it where `selects_word` is set, as macOS does, and moves the caret there otherwise.
    /// Returns whether a menu opened or closed.
    pub fn open_edit_menu(&mut self, x: f32, y: f32, selects_word: bool) -> bool {
        if self.layers.iter().any(|id| self.is_menu(*id)) {
            return self.dismiss_at(x, y);
        }
        let Some(id) = self.target_at(x, y).filter(|id| self.is_input(*id)) else { return false };
        let keeps = self.focused == Some(id) && self.is_on_selection(id, x);
        self.clicks.forget();
        self.set_focus(Some(id), false);
        self.finish_composing();
        match self.written_word(id, x).filter(|_| selects_word) {
            _ if keeps => {}
            Some(word) => self.change(id, |e| e.select(word)),
            None => self.caret_to(id, x, false),
        }
        let acts = self.usable_acts(id);
        let Content::Input { view, .. } = &self.nodes[&id].content else { return false };
        if acts.is_empty() {
            return false;
        }
        let answered = self.answered.clone();
        let menu = edit_menu(&view.label, &acts, &self.edit_words, [x, y], move |act| answered.set(Some(Answer { input: id, act })));
        let menu = self.mount(menu, Some(id), 0);
        self.nodes.get_mut(&id).expect("mounted").children.push(menu);
        self.layers.push(menu);
        self.stale = true;
        true
    }

    fn is_on_selection(&mut self, id: NodeId, x: f32) -> bool {
        self.line_at(id, x).is_some_and(|(run, editor, x)| {
            let Range { start, end } = editor.selection();
            run.x_at(start) <= x && x < run.x_at(end)
        })
    }

    fn written_word(&mut self, id: NodeId, x: f32) -> Option<Range<usize>> {
        let (run, editor, x) = self.line_at(id, x)?;
        let word = editor.word_at(run.byte_under(x));
        ((0.0..run.width).contains(&x) && !editor.text[word.clone()].trim().is_empty()).then_some(word)
    }

    fn usable_acts(&mut self, id: NodeId) -> Vec<EditAct> {
        let Content::Input { editor, .. } = &self.nodes[&id].content else { return Vec::new() };
        let (selected, all) = (editor.selected().len(), editor.text.len());
        let has_text = self.clipboard.as_mut().is_some_and(|c| c.has_text());
        let usable = |act: &EditAct| match act {
            EditAct::Cut | EditAct::Copy => selected > 0 && self.clipboard.is_some(),
            EditAct::Paste => has_text,
            EditAct::SelectAll => selected < all,
        };
        [EditAct::Cut, EditAct::Copy, EditAct::Paste, EditAct::SelectAll].into_iter().filter(usable).collect()
    }

    pub(super) fn run_action(&mut self, action: Rc<dyn Fn()>) {
        action();
        self.answer_edit_menu();
    }

    fn answer_edit_menu(&mut self) {
        let Some(Answer { input, act }) = self.answered.take() else { return };
        let Some(node) = self.nodes.get_mut(&input) else { return };
        std::mem::take(&mut node.children).into_iter().for_each(|menu| self.remove(menu));
        self.stale = true;
        if let Some(act) = act {
            self.act_on(input, act);
        }
    }

    /// Copies the selection of the focused input.
    pub fn copy(&mut self) {
        self.act(EditAct::Copy);
    }

    /// Copies the selection of the focused input and removes it.
    pub fn cut(&mut self) {
        self.act(EditAct::Cut);
    }

    /// Puts the text of the clipboard in place of the selection of the focused input.
    pub fn paste(&mut self) {
        self.act(EditAct::Paste);
    }

    fn act(&mut self, act: EditAct) {
        if let Some(id) = self.focused_input() {
            self.act_on(id, act);
        }
    }

    fn act_on(&mut self, id: NodeId, act: EditAct) {
        let edit = match act {
            EditAct::Copy | EditAct::Cut if !self.copy_from(id) => return,
            EditAct::Copy => return,
            EditAct::Cut => Edit::Cut,
            EditAct::Paste => match self.clipboard.as_mut().and_then(|c| c.text()) {
                Some(text) => Edit::Paste(text),
                None => return,
            },
            EditAct::SelectAll => Edit::SelectAll,
        };
        self.change(id, |e| e.apply(edit));
    }

    fn copy_from(&mut self, id: NodeId) -> bool {
        let Content::Input { editor, .. } = &self.nodes[&id].content else { return false };
        let text = editor.selected();
        !text.is_empty() && self.clipboard.as_mut().is_some_and(|c| c.set_text(text))
    }
}
