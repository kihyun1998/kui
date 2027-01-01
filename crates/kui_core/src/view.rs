use std::{any::TypeId, cell::Cell, rc::Rc};

use crate::{
    scene::Color,
    state::Cx,
    text::Style,
    theme::{Paint, Radius, Theme, Token},
    tick::Mark,
};

pub(crate) const FONT_SIZE: f32 = 14.0;
pub(crate) const LINE_HEIGHT: f32 = 1.5;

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

    /// Moves to a new opacity, position, size or colour instead of jumping to it.
    ///
    /// It moves when its place inside its container changes, and goes along at once when the container itself moves or
    /// the window changes size. Only what is drawn takes time: clicks, layout and screen readers use the new place.
    /// All colours of a button, an input, a checkbox, a switch or the names of [`tabs`] move to a new theme together.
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
    /// Whether it also goes with the motion, or at once.
    pub(crate) leaves: bool,
}

impl Motion {
    /// Fades in where it is.
    pub const fn fade() -> Self {
        Self::slide(0.0, 0.0)
    }

    /// Fades in while it moves to its place from `x` to the right of it and `y` below it.
    pub const fn slide(x: f32, y: f32) -> Self {
        Self { from: [x, y], leaves: true }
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
    /// What its tooltip says.
    pub(crate) tooltip: Option<String>,
    pub(crate) look: Look,
    pub(crate) kind: Kind,
}

pub(crate) type Render = Rc<dyn Fn(&mut Cx) -> Element>;

pub(crate) enum Kind {
    Text(Text),
    Flex(Flex),
    Input(Input),
    Toggle(Toggle),
    TabList(TabList),
    Tab {
        disabled: bool,
    },
    TabPanel(String, Box<Element>),
    Themed(Rc<Theme>, Box<Element>),
    Scroll(Scroll),
    List(List),
    Layer(Layer),
    /// A mark in a square with sides this long.
    Mark(Mark, f32, Paint),
    Component(TypeId, Render),
    Nothing,
}

impl View for Element {
    fn into_element(self) -> Element {
        self
    }
}

pub(crate) fn plain(kind: Kind) -> Element {
    Element { key: None, tooltip: None, look: Look { opacity: 1.0, animate: false, appear: None }, kind }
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

/// How thick the strokes of text are. A font without a weight axis draws all of them alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    #[default]
    Regular,
    Medium,
    Semibold,
}

impl Weight {
    pub(crate) const ALL: [Self; 3] = [Self::Regular, Self::Medium, Self::Semibold];

    /// The number fonts and CSS use for it.
    pub const fn number(self) -> u16 {
        match self {
            Self::Regular => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Text {
    pub(crate) content: String,
    pub(crate) size: f32,
    pub(crate) weight: Weight,
    pub(crate) color: Paint,
    pub(crate) grow: f32,
}

/// Text in one size, weight and colour, 14 pixels high unless it is given another [`size`](Text::size).
pub fn text(content: impl Into<String>) -> Text {
    Text { content: content.into(), size: FONT_SIZE, weight: Weight::Regular, color: Token::Text.into(), grow: 0.0 }
}

impl Text {
    pub(crate) fn style(&self) -> Style {
        Style { size: self.size, weight: self.weight }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn weight(mut self, weight: Weight) -> Self {
        self.weight = weight;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PressKind {
    Button,
    MenuButton { open: bool },
    MenuItem { chosen: Option<bool> },
}

pub(crate) struct Press {
    pub kind: PressKind,
    /// The colour that comes over it under the pointer, and how much of it.
    pub hovered: (Paint, f32),
    pub disabled: bool,
    pub greyed: Option<fn(&Theme) -> Color>,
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
    /// Whether it gets its space after all that take no share, and no more of it than its content needs.
    pub(crate) yields: bool,
    pub(crate) stretch: bool,
    pub(crate) width: Option<f32>,
    pub(crate) max_width: f32,
    pub(crate) background: Paint,
    pub(crate) border: Option<Paint>,
    pub(crate) radius: Radius,
    /// Whether it throws a soft shadow.
    pub(crate) raised: bool,
    pub(crate) press: Option<Press>,
    /// Whether a highlight slides to the child that has the keyboard.
    pub(crate) highlight: bool,
    /// Whether the keyboard starts in it when the modal layer it is in opens.
    pub(crate) starts: bool,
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
        yields: false,
        stretch: false,
        width: None,
        max_width: f32::INFINITY,
        background: Color::TRANSPARENT.into(),
        border: None,
        radius: Radius::Fixed(0.0),
        raised: false,
        press: None,
        highlight: false,
        starts: false,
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

/// A frame around `children`, placed from top to bottom: the surface of the theme with a thin line and a soft shadow.
///
/// It is a [`column`](fn@column) and can be changed like one.
pub fn card(children: impl Children) -> Flex {
    let mut card = column(children).padding(18.0).background(Token::Surface).border(Token::Border).radius(Radius::Panel);
    card.raised = true;
    card
}

#[derive(Clone, Copy)]
pub(crate) enum ButtonLook {
    Main,
    Secondary,
    Danger,
}

pub struct Button {
    label: String,
    on_click: Option<Rc<dyn Fn()>>,
    look: ButtonLook,
    grow: f32,
    disabled: bool,
    tooltip: Option<String>,
}

/// A button with a text label.
pub fn button(label: impl Into<String>) -> Button {
    Button { label: label.into(), on_click: None, look: ButtonLook::Main, grow: 0.0, disabled: false, tooltip: None }
}

impl Button {
    /// Runs on a click, a tap, or Enter or Space while focused.
    pub fn on_click(mut self, action: impl Fn() + 'static) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }

    /// Looks quieter, for an action beside the main one.
    pub fn secondary(mut self) -> Self {
        self.look = ButtonLook::Secondary;
        self
    }

    /// Explains it in one line of text, for a pointer that rests on it and for the keyboard.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Looks dangerous, for an action that deletes something.
    pub fn danger(mut self) -> Self {
        self.look = ButtonLook::Danger;
        self
    }

    /// Cannot be used for now: it turns grey, does nothing, and Tab passes over it. Its tooltip still opens, so that can tell why.
    ///
    /// If it has the keyboard at that moment, it keeps it, also when its own press disabled it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Takes a share of the space its row or column has left. See [`Flex::grow`].
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
        self
    }
}

impl ButtonLook {
    /// The colours of the label and of what is under it, and what goes over that under the pointer.
    pub(crate) fn colors(self) -> (Token, Token, (Paint, f32)) {
        const BLACK: Color = Color::rgb(0, 0, 0);
        match self {
            Self::Main => (Token::Background, Token::Text, (Token::Background.into(), 0.16)),
            Self::Secondary => (Token::Text, Token::Well, (Token::Text.into(), 0.05)),
            Self::Danger => (Token::OnDanger, Token::DangerFill, (BLACK.into(), 0.12)),
        }
    }

    fn greyed(self) -> fn(&Theme) -> Color {
        match self {
            Self::Main | Self::Danger => |theme| theme.disabled_fill(0.0),
            Self::Secondary => |theme| theme.well,
        }
    }
}

impl View for Button {
    fn into_element(self) -> Element {
        let (ink, fill, hovered) = self.look.colors();
        let label = text(self.label).weight(Weight::Medium).color(ink);
        let press = Press { kind: PressKind::Button, hovered, disabled: self.disabled, greyed: Some(self.look.greyed()), on_click: self.on_click };
        let button = pressable(label, fill, press).grow(self.grow);
        Element { tooltip: self.tooltip, ..button.into_element() }
    }
}

const INPUT_PADDING: f32 = 12.0;

/// What a button looks like around `content`.
pub(crate) fn pressable(content: impl Children, fill: Token, press: Press) -> Flex {
    let mut flex = row(content).center().background(fill).radius(Radius::Control);
    flex.padding = [15.0, 7.5];
    flex.press = Some(press);
    flex
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ToggleKind {
    Checkbox,
    Switch,
}

/// A checkbox or a switch with its label.
pub struct Toggle {
    pub(crate) kind: ToggleKind,
    pub(crate) label: String,
    pub(crate) on: bool,
    pub(crate) disabled: bool,
    pub(crate) on_change: Option<Rc<dyn Fn(bool)>>,
    tooltip: Option<String>,
}

/// A box to tick, with its label after it. A click on either changes it, and so does Space.
///
/// With [`on_change`](Toggle::on_change), it always shows `on`, so the app must store each change.
/// Without it, it keeps its own value and `on` is where it starts.
pub fn checkbox(label: impl Into<String>, on: bool) -> Toggle {
    Toggle { kind: ToggleKind::Checkbox, label: label.into(), on, disabled: false, on_change: None, tooltip: None }
}

/// A setting to turn on or off, with its label before it. Its knob can also be dragged.
///
/// The knob sits at the end of the width it gets, so switches in a [`stretch`](Flex::stretch)ed column line up.
/// It keeps its value as a [`checkbox`] does.
pub fn switch(label: impl Into<String>, on: bool) -> Toggle {
    Toggle { kind: ToggleKind::Switch, label: label.into(), on, disabled: false, on_change: None, tooltip: None }
}

impl Toggle {
    /// Runs with the new value when a person changes it.
    pub fn on_change(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    /// Cannot be changed for now, and still shows whether it is on. See [`Button::disabled`].
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Explains it in one line of text, for a pointer that rests on it and for the keyboard.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

impl View for Toggle {
    fn into_element(mut self) -> Element {
        Element { tooltip: self.tooltip.take(), ..plain(Kind::Toggle(self)) }
    }
}

/// One name in the row of [`tabs`].
#[derive(Clone)]
pub struct Tab {
    pub(crate) name: String,
    pub(crate) disabled: bool,
}

/// A name for [`tabs`] that can be disabled. Where none is, plain strings do as well.
pub fn tab(name: impl Into<String>) -> Tab {
    Tab { name: name.into(), disabled: false }
}

impl Tab {
    /// Cannot be chosen for now. The arrows still reach it, so that a person learns that it is there.
    ///
    /// One that is chosen already stays so and shows its content.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<S: Into<String>> From<S> for Tab {
    fn from(name: S) -> Self {
        tab(name)
    }
}

/// A row of names, with what belongs to the chosen one below it.
pub struct Tabs {
    label: String,
    names: Vec<Tab>,
    chosen: usize,
    content: Rc<dyn Fn(usize) -> Element>,
    on_change: Option<Rc<dyn Fn(usize)>>,
    tooltip: Option<String>,
}

/// A row of `names` to choose from, each a string or a [`tab`], with `content` for the chosen one below it. `label` is what a screen reader calls the row.
///
/// Only the content of the chosen tab is built, so state made inside it is lost once another is chosen. The left and
/// right arrows, Home and End choose with the keyboard, and the marker can be dragged. Tab goes on from the chosen name
/// into the content, or stops at the content as a whole when nothing in it takes the keyboard.
///
/// With [`on_change`](Tabs::on_change), it always shows `chosen`, so the app must store each change.
/// Without it, it keeps its own choice and `chosen` is where it starts. Past the end, the last one is chosen.
pub fn tabs<V: View>(label: impl Into<String>, names: impl IntoIterator<Item: Into<Tab>>, chosen: usize, content: impl Fn(usize) -> V + 'static) -> Tabs {
    let names = names.into_iter().map(Into::into).collect();
    Tabs { label: label.into(), names, chosen, content: Rc::new(move |i| content(i).into_element()), on_change: None, tooltip: None }
}

impl Tabs {
    /// Runs with the place of the new tab, counted from 0, when a person chooses it.
    pub fn on_change(mut self, action: impl Fn(usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    /// Explains the whole row in one line of text, for a pointer that rests on any of its names and for the keyboard.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}

/// The choice a tab set shows, kept by its component.
#[derive(Clone, Copy)]
struct Shown {
    given: usize,
    own: usize,
    shown: usize,
    motion: Option<Motion>,
}

impl Shown {
    const SLIDE: f32 = 26.0;

    fn next(self, given: usize, held: bool, count: usize) -> Self {
        let own = if held || given != self.given { given } else { self.own };
        let shown = own.min(count.saturating_sub(1));
        let motion = if shown == self.shown {
            self.motion
        } else {
            let from = if shown > self.shown { Self::SLIDE } else { -Self::SLIDE };
            Some(Motion { from: [from, 0.0], leaves: false })
        };
        Self { given, own, shown, motion }
    }
}

pub(crate) struct TabList {
    pub label: String,
    pub names: Vec<Tab>,
    pub chosen: usize,
    pub on_choose: Rc<dyn Fn(usize)>,
}

impl TabList {
    pub fn children(&self) -> Vec<Element> {
        self.names.iter().map(|tab| plain(Kind::Tab { disabled: tab.disabled })).collect()
    }
}

impl Tabs {
    fn build(&self, cx: &mut Cx) -> Element {
        const GAP: f32 = 12.0;
        let (chosen, held, count) = (self.chosen, self.on_change.is_some(), self.names.len());
        let kept = cx.state(|| Cell::new(Shown { given: chosen, own: chosen, shown: chosen.min(count.saturating_sub(1)), motion: None }));
        let Shown { shown, motion, .. } = kept.with(|kept| {
            kept.set(kept.get().next(chosen, held, count));
            kept.get()
        });
        let on_choose = self.on_change.clone().unwrap_or_else(|| Rc::new(move |own| kept.update(move |kept| kept.set(Shown { own, ..kept.get() }))));
        let list = plain(Kind::TabList(TabList { label: self.label.clone(), names: self.names.clone(), chosen: shown, on_choose }));
        let list = Element { tooltip: self.tooltip.clone(), ..list };
        let panel = self.names.get(shown).map(|Tab { name, .. }| {
            let mut panel = keyed(shown, plain(Kind::TabPanel(name.clone(), Box::new((self.content)(shown)))));
            panel.look.appear = motion;
            panel
        });
        column((list, panel)).gap(GAP).stretch().into_element()
    }
}

impl View for Tabs {
    fn into_element(self) -> Element {
        plain(Kind::Component(TypeId::of::<Self>(), Rc::new(move |cx| self.build(cx))))
    }
}

/// A one-line text field.
pub struct Input {
    pub(crate) label: String,
    pub(crate) value: String,
    pub(crate) placeholder: String,
    pub(crate) width: Option<f32>,
    pub(crate) grow: f32,
    pub(crate) disabled: bool,
    pub(crate) read_only: bool,
    pub(crate) on_change: Option<Rc<dyn Fn(String)>>,
    pub(crate) on_submit: Option<Rc<dyn Fn()>>,
    tooltip: Option<String>,
}

/// A one-line text field. `label` is what a screen reader calls it and is not drawn.
///
/// With [`on_change`](Input::on_change), the field always shows `value`, so the app must store each change.
/// Without it, the field keeps its own text and `value` is where it starts.
pub fn input(label: impl Into<String>, value: impl Into<String>) -> Input {
    Input {
        label: label.into(),
        value: value.into(),
        placeholder: String::new(),
        width: None,
        grow: 0.0,
        disabled: false,
        read_only: false,
        on_change: None,
        on_submit: None,
        tooltip: None,
    }
}

impl Input {
    pub(crate) fn is_writable(&self) -> bool {
        !self.disabled && !self.read_only
    }

    pub(crate) fn padding(&self) -> f32 {
        if self.read_only { 0.0 } else { INPUT_PADDING }
    }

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

    /// Explains it in one line of text, for a pointer that rests on it and for the keyboard.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Cannot be used for now: its text cannot be changed, selected or copied. See [`Button::disabled`].
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a text to read, select and copy that a person cannot change. Enter still runs [`on_submit`](Self::on_submit).
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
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
    fn into_element(mut self) -> Element {
        Element { tooltip: self.tooltip.take(), ..plain(Kind::Input(self)) }
    }
}

/// A view that moves up and down when it is taller than its space.
pub struct Scroll {
    pub(crate) child: Option<Box<Element>>,
    pub(crate) height: Option<f32>,
    /// Whether a list inside, however deep, scrolls instead of it.
    pub(crate) leaves_to_list: bool,
}

/// Lets `view` scroll when it is taller than its space. Everything inside is built, so use [`list`] for many rows.
pub fn scroll(view: impl View) -> Scroll {
    Scroll { child: Some(Box::new(view.into_element())), height: None, leaves_to_list: false }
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Placement {
    Center,
    Below,
    Above,
    Corner,
    At([f32; 2]),
}

impl Placement {
    pub fn follows_container(self) -> bool {
        matches!(self, Self::Below | Self::Above | Self::At(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LayerKind {
    Plain,
    Dialog,
    Menu,
}

/// A view drawn above the rest of the window.
pub struct Layer {
    pub(crate) kind: LayerKind,
    /// The least and the most width it takes, between which its content decides.
    pub(crate) fit: Option<[f32; 2]>,
    pub(crate) label: String,
    pub(crate) child: Option<Box<Element>>,
    pub(crate) placement: Placement,
    pub(crate) modal: bool,
    /// How dark the rest of the window is behind a modal one.
    pub(crate) backdrop: f32,
    /// How far over the middle of the window it is.
    pub(crate) lift: f32,
    pub(crate) on_dismiss: Option<Rc<dyn Fn()>>,
}

/// Draws `view` above the rest of the window, in the middle of it. It takes no space where it is written.
/// It fades in and out, unless [`appear`](View::appear) gives it another motion.
/// `label` is what a screen reader calls it.
pub fn layer(label: impl Into<String>, view: impl View) -> Layer {
    Layer {
        kind: LayerKind::Plain,
        fit: None,
        label: label.into(),
        child: Some(Box::new(view.into_element())),
        placement: Placement::Center,
        modal: false,
        backdrop: 0.45,
        lift: 0.0,
        on_dismiss: None,
    }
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
