// PROTOTYPE: what AccessKit needs from a running screen beyond `semantics`.

use super::*;
use unicode_segmentation::UnicodeSegmentation;

/// The text of an input, a character at a time.
#[derive(Clone, PartialEq, Debug)]
pub struct InputText {
    pub text: String,
    pub anchor: usize,
    pub caret: usize,
    /// Of each character: where it starts in bytes, how far right of the input's left side, and its width.
    pub characters: Vec<(usize, f32, f32)>,
}

impl Ui {
    pub fn input_text(&mut self, id: NodeId) -> Option<InputText> {
        let Content::Input { editor, scroll, .. } = &self.nodes.get(&id)?.content else { return None };
        let (text, anchor, caret, scroll) = (editor.text.clone(), editor.anchor, editor.caret, *scroll);
        let run = self.text.run(&text, INPUT_FONT);
        let characters = text.grapheme_indices(true).map(|(at, c)| {
            let x = run.x_at(at);
            (at, INPUT_PADDING + x - scroll, run.x_at(at + c.len()) - x)
        });
        Some(InputText { anchor, caret, characters: characters.collect(), text })
    }

    pub fn select_text(&mut self, id: NodeId, anchor: usize, caret: usize) {
        if self.live(id).is_some() {
            self.change(id, |e| {
                e.move_to(anchor, false);
                e.move_to(caret, true);
            });
        }
    }

    pub fn replace_text(&mut self, id: NodeId, text: String) {
        if self.live(id).is_some() {
            self.change(id, |e| {
                e.apply(Edit::SelectAll);
                e.apply(Edit::Insert(text));
            });
        }
    }

    pub fn show(&mut self, id: NodeId) {
        if self.live(id).is_some() {
            self.reveal(id, true);
        }
    }

    pub fn scroll_area(&mut self, id: NodeId, step: ScrollStep) {
        if let Some(scroller) = self.scroller_mut(id) {
            self.stale |= scroller.step(step);
        }
    }
}
