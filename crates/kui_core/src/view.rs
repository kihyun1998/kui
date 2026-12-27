use std::{any::TypeId, rc::Rc};

use crate::{
    scene::Color,
    state::Cx,
    theme::{Paint, Radius, Theme, Token},
};

/// Anything that can appear on screen.
pub trait View: Sized {
    fn into_element(self) -> Element;

    /// How much of it and of everything inside it is drawn, from 0 to 1. At 0 it still takes its space and clicks.
    ///
    /// Each part is made transparent by itself, so where two overlap, the lower one shows through.
    fn opacity(self, opacity: f32) -> Element {
        let mut element = self.into_element();
        element.look.opacity = opacity;
        element
    }

    /// Moves to a new opacity, position, size or background colour instead of jumping to it.
    ///
    /// It moves when its place inside its container changes, and goes along at once when the container itself moves or
    /// the window changes size. Only what is drawn takes time: clicks, layout and screen readers use the new place.
    fn animate(self) -> Element {
        let mut element = self.into_element();
        element.look.animate = true;
        element
    }

    /// Comes with `motion` when it is put on screen, and goes with the reverse when it is taken out.
    ///
    /// While it goes it takes no space, clicks or keyboard, and screen readers do not see it. Put back before it is
    /// gone, it turns around. When a container is taken out, what is inside goes with the container's motion. Views
    /// that take each other's place need their own [`keyed`] names. Rows of a [`list`]
    /// that come into view, or leave it, because of scrolling or a change to the rows before them do so at once.
    fn appear(self, motion: Motion) -> Element {
        let mut element = self.into_element();
        element.look.appear = Some(motion);
        element
    }
}

/// How a view comes and goes, for [`View::appear`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub(crate) from: [f32; 2],
}

impl Motion {
    /// Fades in where it is.
    pub const fn fade() -> Self {
        Self::slide(0.0, 0.0)
    }

    /// Fades in while it moves to its place from `x` to the right of it and `y` below it.
    pub const fn slide(x: f32, y: f32) -> Self {
        Self { from: [x, y] }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub opacity: f32,
    pub animate: bool,
    pub appear: Option<Motion>,
}

/// A description of one piece of the screen, compared with the previous one on each run of its component.
pub struct Element {
    pub(crate) key: Option<String>,
    pub(crate) look: Look,
    pub(crate) kind: Kind,
}

pub(crate) type Render = Rc<dyn Fn(&mut Cx) -> Element>;

pub(crate) enum Kind {
    Text(Text),
    Flex(Flex),
    Input(Input),
    Themed(Rc<Theme>, Box<Element>),
    Scroll(Scroll),
    List(List),
    Layer(Layer),
    Component(TypeId, Render),
    Nothing,
}

impl View for Element {
    fn into_element(self) -> Element {
        self
    }
}

fn plain(kind: Kind) -> Element {
    Element { key: None, look: Look { opacity: 1.0, animate: false, appear: None }, kind }
}

/// Gives a view a name among its siblings, so its state follows it when the order changes.
pub fn keyed(key: impl ToString, view: impl View) -> Element {
    Element { key: Some(key.to_string()), ..view.into_element() }
}

/// The views inside a container: a view, a tuple, a `Vec`, or an `Option` of these.
///
/// A view without a [`keyed`] name is told apart by its place among them. `None` keeps the place of one view.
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
        match self {
            Some(children) => children.append_to(out),
            None => out.push(plain(Kind::Nothing)),
        }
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

#[derive(Clone, PartialEq)]
pub struct Text {
    pub(crate) content: String,
    pub(crate) size: f32,
    pub(crate) color: Paint,
    pub(crate) grow: f32,
}

pub fn text(content: impl Into<String>) -> Text {
    Text { content: content.into(), size: 16.0, color: Token::Text.into(), grow: 0.0 }
}

impl Text {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: impl Into<Paint>) -> Self {
        self.color = color.into();
        self
    }

    /// Takes a share of the space its row or column has left. See [`Flex::grow`].
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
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
    pub(crate) grow: f32,
    pub(crate) stretch: bool,
    pub(crate) width: Option<f32>,
    pub(crate) max_width: f32,
    pub(crate) background: Paint,
    pub(crate) border: Option<Paint>,
    pub(crate) radius: Radius,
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
        grow: 0.0,
        stretch: false,
        width: None,
        max_width: f32::INFINITY,
        background: Color::TRANSPARENT.into(),
        border: None,
        radius: Radius::Fixed(0.0),
        press: None,
        children: out,
    }
}

/// Places its children from top to bottom.
pub fn column(children: impl Children) -> Flex {
    flex(Axis::Column, children)
}

/// Places its children from left to right.
///
/// Buttons and children with a set width keep their size, and text wraps in what they leave.
/// A row or column that holds text as well as a button is not one of these, so long text before it can push the button out.
/// Give the long text [`grow`](Text::grow), and it wraps in what the others leave.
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

    /// Takes all the space the parent offers, in both directions.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Takes a share of the space its row or column has left along the direction it places children in.
    ///
    /// The space goes to the children in proportion to their shares. One that fills or scrolls has a share of 1.
    /// Where the space has no end, as down a scrolling area, it takes the size of its content.
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
        self
    }

    /// Gives every child the full size of this container across the direction they are placed in.
    pub fn stretch(mut self) -> Self {
        self.stretch = true;
        self
    }

    /// The width it always has. It wins over [`grow`](Self::grow), [`fill`](Self::fill) and a parent's [`stretch`](Self::stretch).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The most width it takes. It is narrower where its content or its space is.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self
    }

    pub fn background(mut self, color: impl Into<Paint>) -> Self {
        self.background = color.into();
        self
    }

    /// Draws a thin line inside the edge. The background must be opaque.
    pub fn border(mut self, color: impl Into<Paint>) -> Self {
        self.border = Some(color.into());
        self
    }

    pub fn radius(mut self, radius: impl Into<Radius>) -> Self {
        self.radius = radius.into();
        self
    }
}

impl View for Flex {
    fn into_element(self) -> Element {
        plain(Kind::Flex(self))
    }
}

pub struct Button {
    label: String,
    on_click: Option<Rc<dyn Fn()>>,
    secondary: bool,
    grow: f32,
}

/// A button with a text label.
pub fn button(label: impl Into<String>) -> Button {
    Button { label: label.into(), on_click: None, secondary: false, grow: 0.0 }
}

impl Button {
    /// Runs on a click, a tap, or Enter or Space while focused.
    pub fn on_click(mut self, action: impl Fn() + 'static) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }

    /// Looks quieter, for an action beside the main one.
    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    /// Takes a share of the space its row or column has left. See [`Flex::grow`].
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
        self
    }
}

impl View for Button {
    fn into_element(self) -> Element {
        let (ink, fill) = if self.secondary { (Token::Text, Token::Surface) } else { (Token::OnAccent, Token::Accent) };
        let mut flex = row(text(self.label).color(ink)).center().background(fill).radius(Radius::Control);
        flex.border = self.secondary.then_some(Token::Border.into());
        flex.padding = [18.0, 10.0];
        flex.grow = self.grow;
        flex.press = Some(Press { on_click: self.on_click });
        flex.into_element()
    }
}

/// A one-line text field.
pub struct Input {
    pub(crate) label: String,
    pub(crate) value: String,
    pub(crate) placeholder: String,
    pub(crate) width: Option<f32>,
    pub(crate) grow: f32,
    pub(crate) on_change: Option<Rc<dyn Fn(String)>>,
    pub(crate) on_submit: Option<Rc<dyn Fn()>>,
}

/// A one-line text field. `label` is what a screen reader calls it and is not drawn.
///
/// With [`on_change`](Input::on_change), the field always shows `value`, so the app must store each change.
/// Without it, the field keeps its own text and `value` is where it starts.
pub fn input(label: impl Into<String>, value: impl Into<String>) -> Input {
    Input { label: label.into(), value: value.into(), placeholder: String::new(), width: None, grow: 0.0, on_change: None, on_submit: None }
}

impl Input {
    /// Runs with the whole text on every change, including while a syllable is being composed.
    pub fn on_change(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    /// Runs when Enter is pressed, but not when Enter only finishes a syllable.
    pub fn on_submit(mut self, action: impl Fn() + 'static) -> Self {
        self.on_submit = Some(Rc::new(action));
        self
    }

    /// Shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The width it takes where there is room. Without it, that is 280 unless its row or column gives it another.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Takes a share of the space its row or column has left. See [`Flex::grow`].
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
        self
    }
}

impl View for Input {
    fn into_element(self) -> Element {
        plain(Kind::Input(self))
    }
}

/// A view that moves up and down when it is taller than its space.
pub struct Scroll {
    pub(crate) child: Option<Box<Element>>,
    pub(crate) height: Option<f32>,
}

/// Lets `view` scroll when it is taller than its space. Everything inside is built, so use [`list`] for many rows.
pub fn scroll(view: impl View) -> Scroll {
    Scroll { child: Some(Box::new(view.into_element())), height: None }
}

impl Scroll {
    /// The most height it takes.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
}

impl View for Scroll {
    fn into_element(self) -> Element {
        plain(Kind::Scroll(self))
    }
}

/// A scrolling column that only builds the rows in view.
pub struct List {
    pub(crate) count: usize,
    pub(crate) row_height: f32,
    pub(crate) row: Rc<dyn Fn(usize) -> Element>,
    pub(crate) height: Option<f32>,
}

/// A scrolling column of `count` rows, each `row_height` tall. `row` builds one from its index.
///
/// Only the rows in view exist, so state made inside a row is lost once the row scrolls away. Keep it in the list's
/// component instead.
pub fn list<V: View>(count: usize, row_height: f32, row: impl Fn(usize) -> V + 'static) -> List {
    List { count, row_height, row: Rc::new(move |i| row(i).into_element()), height: None }
}

impl List {
    /// The most height it takes.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
}

impl View for List {
    fn into_element(self) -> Element {
        plain(Kind::List(self))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Placement {
    Center,
    Below,
    Above,
    Corner,
}

impl Placement {
    pub fn follows_container(self) -> bool {
        matches!(self, Self::Below | Self::Above)
    }
}

/// A view drawn above the rest of the window.
pub struct Layer {
    pub(crate) label: String,
    pub(crate) child: Option<Box<Element>>,
    pub(crate) placement: Placement,
    pub(crate) modal: bool,
    pub(crate) on_dismiss: Option<Rc<dyn Fn()>>,
}

/// Draws `view` above the rest of the window, in the middle of it. It takes no space where it is written.
/// It fades in and out, unless [`appear`](View::appear) gives it another motion.
/// `label` is what a screen reader calls it.
pub fn layer(label: impl Into<String>, view: impl View) -> Layer {
    Layer { label: label.into(), child: Some(Box::new(view.into_element())), placement: Placement::Center, modal: false, on_dismiss: None }
}

impl Layer {
    /// Puts it under the container it is written in, or over it where there is no room.
    pub fn below(mut self) -> Self {
        self.placement = Placement::Below;
        self
    }

    /// Puts it over the container it is written in, or under it where there is no room.
    pub fn above(mut self) -> Self {
        self.placement = Placement::Above;
        self
    }

    /// Puts it in the bottom right corner of the window.
    pub fn corner(mut self) -> Self {
        self.placement = Placement::Corner;
        self
    }

    /// Dims the rest of the window and keeps the pointer and the keyboard inside.
    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }

    /// Runs on Escape and on a press outside, which then does nothing else. The app must take the layer away.
    pub fn on_dismiss(mut self, action: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(action));
        self
    }
}

impl View for Layer {
    fn into_element(self) -> Element {
        plain(Kind::Layer(self)).appear(Motion::fade())
    }
}

/// Uses another theme for everything inside `view`. At the root it also colours the window.
pub fn themed(theme: Theme, view: impl View) -> Element {
    plain(Kind::Themed(Rc::new(theme), Box::new(view.into_element())))
}

/// A function that builds a view, for [`component`]. Write it as `fn name(cx: &mut Cx) -> impl View`.
pub trait Component<'a>: Fn(&'a mut Cx) -> Self::View {
    type View: View;
}

impl<'a, V: View, F: Fn(&'a mut Cx) -> V> Component<'a> for F {
    type View = V;
}

/// Turns a function into a view with its own state. Only this function runs again when that state changes.
pub fn component<F: for<'a> Component<'a> + 'static>(render: F) -> Element {
    plain(Kind::Component(TypeId::of::<F>(), Rc::new(move |cx| render(cx).into_element())))
}
