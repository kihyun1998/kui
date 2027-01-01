use std::{any::TypeId, rc::Rc};

use crate::{
    scene::Color,
    state::Cx,
    theme::{Paint, Token},
    tick::Mark,
    view::{Align, ButtonLook, Children, Element, Kind, Layer, LayerKind, Motion, Press, PressKind, Scroll, View, Weight, card, column, layer, plain, pressable, row, scroll, text},
};

const DIALOG_WIDTH: f32 = 360.0;
const DIALOG_PADDING: f32 = 22.0;
/// How much of the space over and under its content scrolls with that, so that the mark of the keyboard is not cut.
const DIALOG_ROOM: f32 = 4.0;
const DIALOG_BACKDROP: f32 = 0.28;
const DIALOG_LIFT: f32 = 20.0;
/// How far below its place a dialog starts.
const DIALOG_RISE: f32 = 14.0;
/// The least and the most width of a menu, <https://github.com/kihyun1998/kui/issues/4>.
const MENU_WIDTH: [f32; 2] = [190.0, 280.0];
const MENU_PADDING: f32 = 5.0;
const MENU_RADIUS: f32 = 14.0;
const ITEM_PADDING: [f32; 2] = [11.0, 7.5];
const ITEM_GAP: f32 = 16.0;
const TICK: f32 = 15.0;
const ARROW: f32 = 9.0;
const ARROW_GAP: f32 = 8.0;

/// A question or a notice in front of the rest of the window.
pub struct Dialog {
    title: String,
    content: Element,
    buttons: Vec<Element>,
    on_dismiss: Option<Rc<dyn Fn()>>,
}

/// Asks something in front of the rest of the window, which waits until it is gone. `title` is also what a screen reader calls it.
///
/// It is there while the app writes it, as a [`layer`] is. It fades in while it rises to its place, a little over the
/// middle of the window, and leaves the same way. Plain text as `content` takes the second colour. Where the window is
/// not high enough, the content scrolls between the title and the answers. With a [`list`](crate::list) anywhere in the
/// content only that scrolls. What is beside it stays in place, and is cut where there is no room for it.
pub fn dialog(title: impl Into<String>, content: impl View) -> Dialog {
    let mut content = content.into_element();
    if let Kind::Text(text) = &mut content.kind
        && text.color == Token::Text.into()
    {
        text.color = Token::Secondary.into();
    }
    Dialog { title: title.into(), content, buttons: Vec::new(), on_dismiss: None }
}

impl Dialog {
    /// The answers, from left to right. The first that is not disabled has the keyboard when the dialog opens, so write the safe one first.
    pub fn buttons(mut self, buttons: impl Children) -> Self {
        self.buttons.clear();
        buttons.append_to(&mut self.buttons);
        self
    }

    /// Runs on Escape and on a press outside, which then does nothing else. The app must take the dialog away.
    pub fn on_dismiss(mut self, action: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(action));
        self
    }
}

impl View for Dialog {
    fn into_element(self) -> Element {
        let mut title = column(text(self.title.clone()).size(18.0).weight(Weight::Semibold)).stretch();
        title.padding = [DIALOG_PADDING, 0.0];
        let scrolls = matches!(self.content.kind, Kind::Scroll(_));
        let mut content = column(self.content).stretch();
        content.padding = [DIALOG_PADDING, DIALOG_ROOM];
        let content = if scrolls { content.into_element() } else { Scroll { leaves_to_list: true, ..scroll(content) }.into_element() };
        let mut words = column((title, content)).gap(6.0 - DIALOG_ROOM).stretch();
        words.yields = true;
        let mut answers = row(self.buttons).gap(8.0).align_main(Align::End);
        (answers.padding, answers.starts) = ([DIALOG_PADDING, 0.0], true);
        let mut surface = card((words, answers)).gap(20.0 - DIALOG_ROOM).stretch();
        surface.padding = [0.0, DIALOG_PADDING];
        let mut layer = layer(self.title, surface).modal();
        (layer.kind, layer.fit, layer.on_dismiss) = (LayerKind::Dialog, Some([DIALOG_WIDTH; 2]), self.on_dismiss);
        (layer.backdrop, layer.lift) = (DIALOG_BACKDROP, DIALOG_LIFT);
        layer.appear(Motion::slide(0.0, DIALOG_RISE))
    }
}

/// One line of a [`menu`].
pub struct MenuItem {
    label: String,
    chosen: Option<bool>,
    shortcut: Option<String>,
    disabled: bool,
    on_choose: Option<Rc<dyn Fn()>>,
}

/// A line of a [`menu`] to choose.
pub fn item(label: impl Into<String>) -> MenuItem {
    MenuItem { label: label.into(), chosen: None, shortcut: None, disabled: false, on_choose: None }
}

impl MenuItem {
    /// Tells whether it is the one chosen among the items that say so, and marks it if it is.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// Shows keys at the end of the line. The app must act on them itself.
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// Cannot be chosen for now: a press on it does nothing and leaves the menu open. The arrows still reach it, so that
    /// a person learns that it is there.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs on a click, a tap, or Enter or Space, once the menu is closed.
    pub fn on_choose(mut self, action: impl Fn() + 'static) -> Self {
        self.on_choose = Some(Rc::new(action));
        self
    }

    /// `marked` keeps room for the mark of the chosen item.
    fn build(&self, marked: bool, close: Rc<dyn Fn()>) -> Element {
        let ink = if self.chosen == Some(true) { Token::AccentText } else { Token::Text };
        let name = text(self.label.clone()).weight(Weight::Medium).color(ink).grow(1.0);
        let shortcut = self.shortcut.clone().map(|keys| text(keys).color(Token::Secondary));
        let paint: Paint = if self.chosen == Some(true) { ink.into() } else { Color::TRANSPARENT.into() };
        let mark = marked.then(|| plain(Kind::Mark(Mark::Tick, TICK, paint)));
        let action = self.on_choose.clone();
        let choose = move || {
            close();
            action.iter().for_each(|action| action());
        };
        let mut line = row((name, shortcut, mark)).gap(ITEM_GAP).align_cross(Align::Center);
        line.padding = ITEM_PADDING;
        let hovered = (Token::Text.into(), 0.0);
        line.press = Some(Press { kind: PressKind::MenuItem { chosen: self.chosen }, hovered, disabled: self.disabled, greyed: None, on_click: Some(Rc::new(choose)) });
        line.into_element()
    }
}

pub(crate) fn menu_layer(label: &str, items: &[MenuItem], width: Option<f32>, close: impl Fn() + 'static) -> Layer {
    let close: Rc<dyn Fn()> = Rc::new(close);
    let marked = items.iter().any(|item| item.chosen.is_some());
    let mut rows = column(items.iter().map(|item| item.build(marked, close.clone())).collect::<Vec<_>>()).stretch();
    rows.highlight = true;
    let surface = card(scroll(rows)).padding(MENU_PADDING).radius(MENU_RADIUS).stretch();
    let mut menu = layer(label, surface).below();
    (menu.kind, menu.fit, menu.on_dismiss) = (LayerKind::Menu, Some(width.map_or(MENU_WIDTH, |width| [width; 2])), Some(close));
    menu
}

/// A button that opens a list of things to choose from.
pub struct Menu {
    label: String,
    items: Vec<MenuItem>,
    width: Option<f32>,
    tooltip: Option<String>,
}

/// A button called `label` that opens `items` under it, or over it where there is more room. It keeps by itself whether it is open.
///
/// It is as wide as its widest item, from 190 to 280 unless it is given a [`width`](Menu::width), and a name that does
/// not fit wraps. The arrows, Home and End move in it, Enter and Space choose, and Escape, Tab and a press outside
/// close it. It scrolls when the window has no room for all of it.
pub fn menu(label: impl Into<String>, items: impl IntoIterator<Item = MenuItem>) -> Menu {
    Menu { label: label.into(), items: items.into_iter().collect(), width: None, tooltip: None }
}

impl Menu {
    /// Explains its button in one line of text, for a pointer that rests on it and for the keyboard.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// The width of the open menu, where the window has room for it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    fn build(&self, cx: &mut Cx) -> Element {
        let open = cx.state(|| false);
        let menu = menu_layer(&self.label, &self.items, self.width, move || open.set(false));
        let (ink, fill, hovered) = ButtonLook::Secondary.colors();
        let toggle = move || open.update(|open| *open = !*open);
        let press = Press { kind: PressKind::MenuButton { open: open.get() }, hovered, disabled: false, greyed: None, on_click: Some(Rc::new(toggle)) };
        let label = text(self.label.clone()).weight(Weight::Medium).color(ink);
        let button = pressable((label, plain(Kind::Mark(Mark::Arrow, ARROW, ink.into()))), fill, press).gap(ARROW_GAP);
        let button = Element { tooltip: self.tooltip.clone(), ..button.into_element() };
        column((button, open.get().then_some(menu))).into_element()
    }
}

impl View for Menu {
    fn into_element(self) -> Element {
        plain(Kind::Component(TypeId::of::<Self>(), Rc::new(move |cx| self.build(cx))))
    }
}
