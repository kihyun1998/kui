//! What assistive technology needs of a running screen beyond [`Ui::semantics`].

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::{Content, INPUT_FONT, NodeId, Ui};
use crate::edit::Edit;

/// What an input holds, a character at a time. Positions are byte offsets.
#[derive(Clone, PartialEq, Debug)]
pub struct InputText {
    pub text: String,
    /// From the end that stays put to the caret, which can come first.
    pub selection: Range<usize>,
    /// Where the text starts in the window. That is left of the input when it has scrolled sideways.
    pub left: f32,
    pub characters: Vec<Character>,
}

/// What a person sees as one character, which can be several code points.
#[derive(Clone, PartialEq, Debug)]
pub struct Character {
    pub bytes: Range<usize>,
    /// How far after the start of the text it is.
    pub x: f32,
    pub width: f32,
}

impl Ui {
    /// Does what a person's press on a view does, without a place on the screen: it gives the view the keyboard and [`activate`](Self::activate)s it.
    ///
    /// Where a press outside a menu or another layer dismisses that, as in [`dismiss_at`](Self::dismiss_at), it does nothing else,
    /// and with a view that is disabled it does nothing.
    pub fn press(&mut self, id: NodeId) {
        if self.live(id).is_none() || self.toast_of(id).is_none() && self.dismiss_outside(|ui, layer| ui.is_inside(id, layer)) {
            return;
        }
        if self.is_disabled(id) {
            return;
        }
        self.set_focus(Some(id), true);
        self.activate(id);
    }

    fn is_inside(&self, id: NodeId, layer: NodeId) -> bool {
        std::iter::successors(Some(id), |id| self.nodes[id].parent).any(|id| id == layer)
    }

    /// What an input holds and where each character of it is, as of the last frame. `None` for anything else.
    pub fn input_text(&mut self, id: NodeId) -> Option<InputText> {
        let node = self.nodes.get(&id)?;
        let Content::Input { view, editor, scroll, .. } = &node.content else { return None };
        let (text, selection, left) = (editor.text.clone(), editor.anchor..editor.caret, node.rect.x + view.padding() - scroll);
        let run = self.text.run(&text, INPUT_FONT);
        let mut glyphs = run.glyphs.iter().peekable();
        let mut x_at = |byte| {
            while glyphs.next_if(|g| g.byte < byte).is_some() {}
            glyphs.peek().map_or(run.width, |g| g.x)
        };
        let mut end = x_at(0);
        let character = |(at, c): (usize, &str)| {
            let (bytes, x) = (at..at + c.len(), end);
            end = x_at(bytes.end);
            Character { bytes, x, width: end - x }
        };
        let characters = text.grapheme_indices(true).map(character).collect();
        Some(InputText { selection, left, characters, text })
    }

    /// Puts `text` in place of all that an input holds, as if it was typed, if a person could type there. The platform must also reset its input method if that ended a composition.
    pub fn set_text(&mut self, id: NodeId, text: String) {
        self.write(id, |e| {
            e.apply(Edit::SelectAll);
            e.apply(Edit::Paste(text));
        });
    }

    /// Selects text of an input, from the end that stays put to the caret. A syllable being composed stays as it is, as in [`finish_composing`](Self::finish_composing).
    pub fn select_text(&mut self, id: NodeId, selection: Range<usize>) {
        self.change(id, |e| {
            e.finish_composing();
            e.select(selection);
        });
    }

    /// Scrolls the areas around a view until it can be seen.
    pub fn scroll_into_view(&mut self, id: NodeId) {
        if self.live(id).is_some() {
            self.reveal(id, true);
        }
    }
}
