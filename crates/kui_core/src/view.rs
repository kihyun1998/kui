use std::{any::TypeId, rc::Rc};

use crate::{scene::Color, state::Cx};

/// Anything that can appear on screen.
pub trait View {
    fn into_element(self) -> Element;
}

/// A description of one piece of the screen, compared with the previous one on each run of its component.
pub struct Element {
    pub(crate) key: Option<String>,
    pub(crate) kind: Kind,
}

pub(crate) type Render = Rc<dyn Fn(&mut Cx) -> Element>;

pub(crate) enum Kind {
    Text(Text),
    Flex(Flex),
    Component(TypeId, Render),
}

impl View for Element {
    fn into_element(self) -> Element {
        self
    }
}

fn plain(kind: Kind) -> Element {
    Element { key: None, kind }
}

/// Gives a view a name among its siblings, so its state follows it when the order changes.
pub fn keyed(key: impl ToString, view: impl View) -> Element {
    Element { key: Some(key.to_string()), ..view.into_element() }
}

/// The views inside a container: a view, a tuple, a `Vec`, or an `Option` of these.
pub trait Children {
    fn append_to(self, out: &mut Vec<Element>);
}

impl<V: View> Children for V {
    fn append_to(self, out: &mut Vec<Element>) {
        out.push(self.into_element());
    }
}

impl<C: Children> Children for Vec<C> {
    fn append_to(self, out: &mut Vec<Element>) {
        self.into_iter().for_each(|c| c.append_to(out));
    }
}

impl<C: Children> Children for Option<C> {
    fn append_to(self, out: &mut Vec<Element>) {
        self.into_iter().for_each(|c| c.append_to(out));
    }
}

macro_rules! tuple_children {
    ($($name:ident)+) => {
        impl<$($name: Children),+> Children for ($($name,)+) {
            #[allow(non_snake_case)]
            fn append_to(self, out: &mut Vec<Element>) {
                let ($($name,)+) = self;
                $($name.append_to(out);)+
            }
        }
    };
}
tuple_children!(A);
tuple_children!(A B);
tuple_children!(A B C);
tuple_children!(A B C D);
tuple_children!(A B C D E);
tuple_children!(A B C D E F);
tuple_children!(A B C D E F G);
tuple_children!(A B C D E F G H);
tuple_children!(A B C D E F G H I);
tuple_children!(A B C D E F G H I J);
tuple_children!(A B C D E F G H I J K);
tuple_children!(A B C D E F G H I J K L);

const INK: Color = Color::rgb(23, 26, 33);
const ACCENT: Color = Color::rgb(37, 99, 235);

#[derive(Clone, PartialEq)]
pub struct Text {
    pub(crate) content: String,
    pub(crate) size: f32,
    pub(crate) color: Color,
}

pub fn text(content: impl Into<String>) -> Text {
    Text { content: content.into(), size: 16.0, color: INK }
}

impl Text {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

impl View for Text {
    fn into_element(self) -> Element {
        plain(Kind::Text(self))
    }
}

impl View for &str {
    fn into_element(self) -> Element {
        text(self).into_element()
    }
}

impl View for String {
    fn into_element(self) -> Element {
        text(self).into_element()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Axis {
    Row,
    Column,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Start,
    Center,
    End,
}

pub(crate) struct Press {
    pub on_click: Option<Rc<dyn Fn()>>,
}

pub struct Flex {
    pub(crate) axis: Axis,
    pub(crate) gap: f32,
    pub(crate) padding: [f32; 2],
    pub(crate) main: Align,
    pub(crate) cross: Align,
    pub(crate) fill: bool,
    pub(crate) background: Color,
    pub(crate) radius: f32,
    pub(crate) press: Option<Press>,
    pub(crate) children: Vec<Element>,
}

fn flex(axis: Axis, children: impl Children) -> Flex {
    let mut out = Vec::new();
    children.append_to(&mut out);
    Flex {
        axis,
        gap: 0.0,
        padding: [0.0; 2],
        main: Align::Start,
        cross: Align::Start,
        fill: false,
        background: Color::TRANSPARENT,
        radius: 0.0,
        press: None,
        children: out,
    }
}

/// Places its children from top to bottom.
pub fn column(children: impl Children) -> Flex {
    flex(Axis::Column, children)
}

/// Places its children from left to right.
pub fn row(children: impl Children) -> Flex {
    flex(Axis::Row, children)
}

impl Flex {
    /// Space between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Space inside every edge.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = [padding; 2];
        self
    }

    /// Where children sit along the direction they are placed in.
    pub fn align_main(mut self, align: Align) -> Self {
        self.main = align;
        self
    }

    /// Where children sit across the direction they are placed in.
    pub fn align_cross(mut self, align: Align) -> Self {
        self.cross = align;
        self
    }

    /// Centres children both ways.
    pub fn center(self) -> Self {
        self.align_main(Align::Center).align_cross(Align::Center)
    }

    /// Takes all the space the parent offers.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl View for Flex {
    fn into_element(self) -> Element {
        plain(Kind::Flex(self))
    }
}

pub struct Button {
    flex: Flex,
}

/// A button with a text label.
pub fn button(label: impl Into<String>) -> Button {
    let mut flex = row(text(label).color(Color::WHITE)).center().background(ACCENT).radius(10.0);
    flex.padding = [18.0, 11.0];
    flex.press = Some(Press { on_click: None });
    Button { flex }
}

impl Button {
    /// Runs on a click, a tap, or Enter or Space while focused.
    pub fn on_click(mut self, action: impl Fn() + 'static) -> Self {
        self.flex.press = Some(Press { on_click: Some(Rc::new(action)) });
        self
    }
}

impl View for Button {
    fn into_element(self) -> Element {
        self.flex.into_element()
    }
}

/// Turns a function into a view with its own state. Only this function runs again when that state changes.
pub fn component<V: View, F: Fn(&mut Cx) -> V + 'static>(render: F) -> Element {
    plain(Kind::Component(TypeId::of::<F>(), Rc::new(move |cx| render(cx).into_element())))
}
