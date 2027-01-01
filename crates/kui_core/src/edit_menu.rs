//! The menu that a right click on a desktop text input opens.

use std::rc::Rc;

use crate::{
    overlay::{item, menu_layer},
    view::{Element, Placement, View},
};

/// The text that is cut, copied and pasted, which a platform gives with [`Ui::set_clipboard`](crate::Ui::set_clipboard).
pub trait Clipboard {
    fn text(&mut self) -> Option<String>;

    /// Returns whether the text is there now.
    fn set_text(&mut self, text: &str) -> bool;

    /// Whether there is text to paste. Where it can, a platform answers without reading it.
    fn has_text(&mut self) -> bool;
}

/// What the menu of a desktop text input says. A browser has its own menu and does not use it.
///
/// It is in English unless an app chooses another. Korean is built in, and the fields take any other words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditWords {
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
}

impl EditWords {
    fn new([cut, copy, paste, select_all]: [&str; 4]) -> Self {
        Self { cut: cut.into(), copy: copy.into(), paste: paste.into(), select_all: select_all.into() }
    }

    pub fn english() -> Self {
        Self::new(["Cut", "Copy", "Paste", "Select all"])
    }

    pub fn korean() -> Self {
        Self::new(["잘라내기", "복사", "붙여넣기", "모두 선택"])
    }

    fn name(&self, act: EditAct) -> &str {
        match act {
            EditAct::Cut => &self.cut,
            EditAct::Copy => &self.copy,
            EditAct::Paste => &self.paste,
            EditAct::SelectAll => &self.select_all,
        }
    }
}

impl Default for EditWords {
    fn default() -> Self {
        Self::english()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EditAct {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

pub(crate) fn edit_menu(label: &str, acts: &[EditAct], words: &EditWords, at: [f32; 2], answer: impl Fn(Option<EditAct>) + 'static) -> Element {
    let answer = Rc::new(answer);
    let line = |act: &EditAct| {
        let (act, answer) = (*act, answer.clone());
        item(words.name(act)).on_choose(move || answer(Some(act)))
    };
    let items: Vec<_> = acts.iter().map(line).collect();
    let close = answer.clone();
    let mut layer = menu_layer(label, &items, None, move || close(None));
    layer.placement = Placement::At(at);
    layer.into_element()
}
