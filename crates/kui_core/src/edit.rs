use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::history::{Change, History, Moment};

/// One editing step, from a key or a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Adds typed text, or puts it in place of the selection.
    Insert(String),
    /// Like [`Insert`](Self::Insert), but never undone together with what was typed around it.
    Paste(String),
    /// Removes the selection, as a step of its own for undo.
    Cut,
    /// Removes the selection, or from the caret back to a boundary.
    DeleteBack(Boundary),
    /// Removes the selection, or from the caret forward to a boundary.
    DeleteForward(Boundary),
    Left { to: Boundary, select: bool },
    Right { to: Boundary, select: bool },
    SelectAll,
    /// Takes back a whole run of typing or deleting, or a paste or a cut.
    Undo,
    Redo,
}

impl Edit {
    pub(crate) fn only_selects(&self) -> bool {
        matches!(self, Self::Left { .. } | Self::Right { .. } | Self::SelectAll)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    /// What a person sees as one character.
    Character,
    Word,
    /// The start or end of the text.
    Line,
}

/// The text of an input with its selection, in byte offsets.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Editor {
    pub text: String,
    /// The end of the selection that stays put while selecting.
    pub anchor: usize,
    pub caret: usize,
    /// The part an input method is still composing.
    pub composing: Option<Range<usize>>,
    before_composing: Option<Moment>,
    history: History,
}

impl Editor {
    pub fn new(text: &str) -> Self {
        Self { text: text.to_string(), anchor: text.len(), caret: text.len(), ..Self::default() }
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    /// Takes a new value from the app, keeping the caret as near as it can. Undo does not go back past another value.
    pub fn replace_text(&mut self, text: &str) {
        if self.text != text {
            self.history = History::default();
        }
        self.text = text.to_string();
        self.composing = None;
        self.anchor = floor_boundary(text, self.anchor);
        self.caret = floor_boundary(text, self.caret);
    }

    pub fn move_to(&mut self, at: usize, select: bool) {
        self.history.close();
        self.put_caret(at, select);
    }

    fn put_caret(&mut self, at: usize, select: bool) {
        self.caret = floor_boundary(&self.text, at);
        if !select {
            self.anchor = self.caret;
        }
    }

    fn replace(&mut self, range: Range<usize>, with: &str) {
        self.text.replace_range(range.clone(), with);
        self.caret = range.start + with.len();
        self.anchor = self.caret;
    }

    fn now(&self) -> Moment {
        Moment { text: self.text.clone(), anchor: self.anchor, caret: self.caret }
    }

    fn go_to(&mut self, moment: Moment) {
        Moment { text: self.text, anchor: self.anchor, caret: self.caret } = moment;
        self.composing = None;
    }

    fn change(&mut self, kind: Change, change: impl FnOnce(&mut Self)) {
        let before = self.now();
        change(self);
        if self.text != before.text {
            self.history.record(kind, before);
        }
    }

    fn undo(&mut self) {
        let shown = self.text.clone();
        if let Some(before) = self.composing.take().and(self.before_composing.take()) {
            self.go_to(before);
        }
        if let Some(before) = self.history.undo(&shown, self.now()) {
            self.go_to(before);
        }
    }

    fn redo(&mut self) {
        if let Some(after) = self.history.redo(self.now()) {
            self.go_to(after);
        }
    }

    fn target(&self) -> Range<usize> {
        self.composing.clone().unwrap_or_else(|| self.selection())
    }

    /// Shows text that is still being composed, with the caret at `caret` bytes into it.
    pub fn compose(&mut self, text: &str, caret: Option<usize>) {
        if text.is_empty() && self.composing.is_none() {
            return;
        }
        if self.composing.is_none() {
            self.before_composing = Some(self.now());
        }
        let range = self.target();
        let start = range.start;
        self.change(Change::Typing, |e| e.replace(range, text));
        self.composing = (!text.is_empty()).then_some(start..start + text.len());
        self.put_caret(start + caret.unwrap_or(text.len()).min(text.len()), false);
    }

    /// Puts finished text in place of what was being composed.
    pub fn commit(&mut self, text: &str) {
        let range = self.target();
        self.composing = None;
        self.change(Change::Typing, |e| e.replace(range, text));
    }

    /// Keeps what was being composed as ordinary text.
    pub fn finish_composing(&mut self) {
        self.composing = None;
    }

    pub fn word_at(&self, at: usize) -> Range<usize> {
        let words = self.text.split_word_bound_indices().map(|(start, word)| start..start + word.len());
        words.take_while(|word| word.start <= at).last().unwrap_or_default()
    }

    pub fn select(&mut self, selection: Range<usize>) {
        self.move_to(selection.start, false);
        self.move_to(selection.end, true);
    }

    fn before(&self, to: Boundary) -> usize {
        let text = &self.text[..self.caret];
        match to {
            Boundary::Character => text.grapheme_indices(true).next_back().map_or(0, |(i, _)| i),
            Boundary::Word => text.unicode_word_indices().next_back().map_or(0, |(i, _)| i),
            Boundary::Line => 0,
        }
    }

    fn after(&self, to: Boundary) -> usize {
        let text = &self.text[self.caret..];
        self.caret
            + match to {
                Boundary::Character => text.graphemes(true).next().map_or(0, str::len),
                Boundary::Word => text.unicode_word_indices().next().map_or(text.len(), |(i, word)| i + word.len()),
                Boundary::Line => text.len(),
            }
    }

    pub fn apply(&mut self, edit: Edit) {
        if !matches!(edit, Edit::Undo | Edit::Redo) {
            self.finish_composing();
        }
        let selection = self.selection();
        match edit {
            Edit::Undo => self.undo(),
            Edit::Redo => self.redo(),
            Edit::Insert(text) => self.change(Change::Typing, |e| e.replace(selection, &one_line(&text))),
            Edit::Paste(text) => self.change(Change::Whole, |e| e.replace(selection, &one_line(&text))),
            Edit::Cut => self.change(Change::Whole, |e| e.replace(selection, "")),
            Edit::DeleteBack(to) => {
                let range = if selection.is_empty() { self.before(to)..self.caret } else { selection };
                self.change(Change::Deleting, |e| e.replace(range, ""));
            }
            Edit::DeleteForward(to) => {
                let range = if selection.is_empty() { self.caret..self.after(to) } else { selection };
                self.change(Change::Deleting, |e| e.replace(range, ""));
            }
            Edit::Left { to: Boundary::Character, select: false } if !selection.is_empty() => self.move_to(selection.start, false),
            Edit::Right { to: Boundary::Character, select: false } if !selection.is_empty() => self.move_to(selection.end, false),
            Edit::Left { to, select } => self.move_to(self.before(to), select),
            Edit::Right { to, select } => self.move_to(self.after(to), select),
            Edit::SelectAll => self.select(0..self.text.len()),
        }
    }
}

fn one_line(text: &str) -> String {
    text.chars().filter_map(|c| if c == '\n' { Some(' ') } else { (!c.is_control()).then_some(c) }).collect()
}

pub(crate) fn floor_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Editor {
        Editor::new(text)
    }

    #[test]
    fn korean_syllables_compose_in_place() {
        let mut e = typed("가나");
        e.move_to("가".len(), false);
        for step in ["ㅎ", "하", "한"] {
            e.compose(step, None);
        }
        assert_eq!((e.text.as_str(), e.composing.clone()), ("가한나", Some(3..6)));
        e.compose("", None);
        e.commit("한");
        e.compose("ㄱ", None);
        assert_eq!((e.text.as_str(), e.caret), ("가한ㄱ나", 9));
        e.commit("글");
        assert_eq!((e.text.as_str(), e.composing.clone(), e.caret), ("가한글나", None, 9));
    }

    #[test]
    fn composing_replaces_the_selection_once() {
        let mut e = typed("지울 글");
        e.apply(Edit::SelectAll);
        e.compose("ㅅ", None);
        e.compose("새", None);
        e.commit("새");
        assert_eq!(e.text, "새");
    }

    #[test]
    fn moving_away_keeps_the_composed_syllable() {
        let mut e = typed("");
        e.compose("한", None);
        e.finish_composing();
        e.move_to(0, false);
        e.compose("ㄱ", None);
        assert_eq!(e.text, "ㄱ한");
    }

    #[test]
    fn deletes_what_a_person_sees_as_one_character() {
        let mut e = typed("a👩‍👩‍👧");
        e.apply(Edit::DeleteBack(Boundary::Character));
        assert_eq!(e.text, "a");
        e.apply(Edit::DeleteBack(Boundary::Character));
        e.apply(Edit::DeleteBack(Boundary::Character));
        assert_eq!(e.text, "");
    }

    #[test]
    fn moves_and_deletes_by_word() {
        let mut e = typed("안녕 하세요 kui");
        e.apply(Edit::DeleteBack(Boundary::Word));
        assert_eq!(e.text, "안녕 하세요 ");
        e.apply(Edit::Left { to: Boundary::Word, select: true });
        assert_eq!(e.selected(), "하세요 ");
        e.apply(Edit::Left { to: Boundary::Character, select: false });
        assert_eq!(e.caret, "안녕 ".len());
        e.apply(Edit::DeleteForward(Boundary::Line));
        assert_eq!(e.text, "안녕 ");
    }

    #[test]
    fn pasted_lines_become_one_line() {
        let mut e = typed("");
        e.apply(Edit::Insert("한\r\n글\t".into()));
        assert_eq!(e.text, "한 글");
    }
}
