//! kui: one Rust UI for the desktop and the web, drawn by its own renderer.
//!
//! ```no_run
//! use kui::prelude::*;
//!
//! fn counter(cx: &mut Cx) -> impl View {
//!     let count = cx.state(|| 0);
//!     column((
//!         text(format!("{}", count.get())),
//!         button("+1").on_click(move || count.update(|n| *n += 1)),
//!     ))
//! }
//!
//! fn main() {
//!     App::new(counter).title("Counter").run();
//! }
//! ```

use std::borrow::Cow;

pub use kui_core::{
    Align, Button, Children, Color, Component, Cx, Dialog, EditWords, Element, Flex, Input, Layer, List, Menu, MenuItem, Motion, Paint, Radius, Scroll, State, Tab, Tabs, Text, Theme,
    Toast, Toasts, Toggle, Token, View, Weight, button, card, checkbox, column, component, dialog, input, item, keyed, layer, list, menu, row, scroll, switch, tab, tabs, text, themed,
    toast,
};

pub mod prelude {
    pub use crate::{
        Align, App, Color, Cx, EditWords, Motion, Radius, State, Theme, Toasts, Token, View, Weight, button, card, checkbox, column, component, dialog, input, item, keyed, layer, list, menu,
        row, scroll, switch, tab, tabs, text, themed, toast,
    };
}

/// An application: one root component and its window.
pub struct App {
    root: Element,
    title: String,
    size: (f32, f32),
    fonts: Vec<Vec<u8>>,
    edit_words: EditWords,
}

impl App {
    pub fn new<F: for<'a> Component<'a> + 'static>(root: F) -> Self {
        Self { root: component(root), title: "kui".into(), size: (480.0, 360.0), fonts: Vec::new(), edit_words: EditWords::default() }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// The first size of a desktop window. A browser decides its own.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = (width, height);
        self
    }

    /// Adds a TrueType or OpenType font, from `include_bytes!` or a `Vec`. Each character uses the first added font that has it. Text needs at least one.
    pub fn font(mut self, data: impl Into<Cow<'static, [u8]>>) -> Self {
        self.fonts.push(data.into().into_owned());
        self
    }

    /// Sets what the right-click menu of a text input says on the desktop: [`EditWords::korean`], or words of your own. It is in English without it.
    pub fn edit_words(mut self, words: EditWords) -> Self {
        self.edit_words = words;
        self
    }

    pub fn run(self) {
        #[cfg(target_arch = "wasm32")]
        self.fonts.iter().for_each(|font| kui_web::add_font(font));
        let mut ui = kui_core::Ui::new(self.root, self.fonts);
        ui.set_edit_words(self.edit_words);
        #[cfg(target_arch = "wasm32")]
        kui_web::run(ui, self.title);
        #[cfg(not(target_arch = "wasm32"))]
        kui_desktop::run(ui, self.title, self.size);
    }
}
