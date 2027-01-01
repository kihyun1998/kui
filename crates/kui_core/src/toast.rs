//! Short notices that come up from the bottom of the window and leave by themselves.

use std::{cell::RefCell, rc::Rc};

use crate::{
    motion::Grown,
    scene::Rect,
    spring::{Glide, Pace, REST_PIXELS, REST_UNIT, Spring},
    state::{Cell, State},
    theme::{Radius, Token},
    ui::NodeId,
    view::{Align, Element, Press, PressKind, View, Weight, pressable, row, text},
};

const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 50.0;
const RADIUS: f32 = 15.0;
/// How far the one in front is from the bottom of the window, and all are from its sides at least.
const BOTTOM: f32 = 26.0;
const WINDOW_MARGIN: f32 = 8.0;
/// How long one stays once it has come to the front, in seconds.
const STAY: f64 = 4.5;
const MOST: usize = 4;
/// How much higher and how much narrower each older one is.
const HIGHER: f32 = 11.0;
const NARROWER: f32 = 0.045;
/// How far below its place one starts.
const RISE: f32 = 80.0;
/// How far to the side one must land to leave, where it is gone, and how much of its speed counts for where it lands, in seconds.
const FAR: f32 = 110.0;
const OUT: f32 = 240.0;
const CARRY: f32 = 0.12;

/// A notice for [`Toasts::show`].
pub struct Toast {
    text: String,
    action: Option<(String, Rc<dyn Fn()>)>,
}

/// A notice that says `text`.
pub fn toast(text: impl Into<String>) -> Toast {
    Toast { text: text.into(), action: None }
}

impl Toast {
    /// Gives it one button, which runs `action` once and closes it.
    ///
    /// The notice leaves 4.5 seconds after it came to the front, so the same must also be possible somewhere else in the
    /// app, for people who need longer ([WCAG 2.2.1](https://www.w3.org/WAI/WCAG22/Understanding/timing-adjustable.html)).
    pub fn action(mut self, label: impl Into<String>, action: impl Fn() + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(action)));
        self
    }
}

impl Toast {
    fn into_view(self) -> Element {
        let button = self.action.map(|(label, action)| {
            let press = Press { kind: PressKind::Button, hovered: (Token::Well.into(), 1.0), disabled: false, greyed: None, on_click: Some(action) };
            let mut button = pressable(text(label).weight(Weight::Medium).color(Token::AccentText), Token::Surface, press).radius(Radius::Fixed(9.0));
            button.padding = [10.0, 6.0];
            button
        });
        let mut words = row(text(self.text).weight(Weight::Medium).grow(1.0)).grow(1.0);
        words.padding = [8.0, 0.0];
        let mut surface = row((words, button)).align_cross(Align::Center).background(Token::Surface).border(Token::Border).radius(Radius::Fixed(RADIUS));
        surface.padding = [8.0, 8.5];
        surface.raised = true;
        surface.into_element()
    }
}

impl From<&str> for Toast {
    fn from(text: &str) -> Self {
        toast(text)
    }
}

impl From<String> for Toast {
    fn from(text: String) -> Self {
        toast(text)
    }
}

type Queue = State<RefCell<Vec<Toast>>>;

/// Shows notices. [`Cx::toasts`](crate::Cx::toasts) gives it; copy it into as many closures as needed.
#[derive(Clone, Copy)]
pub struct Toasts {
    queue: Queue,
}

impl Toasts {
    /// Shows a notice in front of those already there, or behind the one whose button has the keyboard.
    ///
    /// It leaves after 4.5 seconds, which start when it first comes to the front, and again after the pointer or the
    /// keyboard was on it. A person can also push it aside. The fifth sends the oldest away that has not the keyboard.
    pub fn show(self, toast: impl Into<Toast>) {
        let toast = toast.into();
        self.queue.update(move |queue| queue.get_mut().push(toast));
    }
}

struct Shown {
    id: NodeId,
    text: String,
    /// Whether it has been in front, before which its time does not start.
    was_in_front: bool,
    /// `None` until its time starts, and while something holds it.
    leaves_at: Option<f64>,
    leaving: bool,
    seen: Spring,
    /// How many are in front of it.
    depth: Spring,
    x: Glide<1>,
}

/// The toasts of a window, from the oldest to the newest. What each shows is a view of its own.
pub(crate) struct Toaster {
    /// What the queue belongs to.
    pub id: NodeId,
    pub toasts: Toasts,
    pub cell: Option<Cell>,
    shown: Vec<Shown>,
    /// How high the one in front is, which the others take on behind it.
    height: Glide<1>,
    /// The one under the pointer, as of the last frame.
    pub pointed: Option<NodeId>,
    /// The one with the keyboard, which stays in front of newer ones.
    pub keyboard: Option<NodeId>,
    /// What had the keyboard before it went to a toast.
    pub before: Option<NodeId>,
}

impl Toaster {
    pub fn new(id: NodeId) -> Self {
        let (queue, cell) = State::owned(id, RefCell::default());
        Self { id, toasts: Toasts { queue }, cell: Some(cell), shown: Vec::new(), height: Glide::default(), pointed: None, keyboard: None, before: None }
    }

    /// Takes out what waits to be shown.
    pub fn take_new(&self) -> Vec<(String, Element)> {
        self.toasts.queue.with(RefCell::take).into_iter().map(|toast| (toast.text.clone(), toast.into_view())).collect()
    }

    /// Adds one, and returns the one that has to leave for it.
    pub fn add(&mut self, id: NodeId, text: String) -> Option<NodeId> {
        let mut x = Glide::default();
        x.jump([0.0]);
        self.shown.push(Shown { id, text, was_in_front: false, leaves_at: None, leaving: false, seen: Spring::new(0.0, 1.0), depth: Spring::default(), x });
        self.stack();
        self.shown.last_mut().into_iter().for_each(|added| added.depth.value = added.depth.target);
        let oldest = self.staying().map(|(id, _)| id).find(|id| self.keyboard != Some(*id));
        oldest.filter(|_| self.staying().count() > MOST)
    }

    fn stack(&mut self) {
        let front = self.front();
        let (first, behind): (Vec<_>, Vec<_>) = self.shown.iter_mut().rev().filter(|s| !s.leaving).partition(|s| Some(s.id) == front);
        for (depth, shown) in first.into_iter().chain(behind).enumerate() {
            shown.depth.target = depth as f32;
            shown.was_in_front |= Some(shown.id) == front;
        }
    }

    /// Tells which one has the keyboard, if any.
    pub fn give_keyboard(&mut self, id: Option<NodeId>) {
        self.keyboard = id;
        self.stack();
    }

    /// Those that do not leave, with what they say.
    pub fn staying(&self) -> impl DoubleEndedIterator<Item = (NodeId, &str)> {
        self.shown.iter().filter(|s| !s.leaving).map(|s| (s.id, s.text.as_str()))
    }

    pub fn all(&self) -> Vec<NodeId> {
        self.shown.iter().map(|s| s.id).collect()
    }

    pub fn newest(&self) -> Option<NodeId> {
        self.staying().next_back().map(|(id, _)| id)
    }

    /// The one in front of the others, which takes the pointer.
    pub fn front(&self) -> Option<NodeId> {
        self.keyboard.or(self.newest())
    }

    /// Each with its place in the list, the one in front last.
    pub fn back_to_front(&self) -> Vec<(usize, NodeId)> {
        let mut all: Vec<_> = self.shown.iter().enumerate().collect();
        all.sort_by(|(_, a), (_, b)| b.depth.value.total_cmp(&a.depth.value));
        all.into_iter().map(|(i, s)| (i, s.id)).collect()
    }

    fn get(&mut self, id: NodeId) -> Option<&mut Shown> {
        self.shown.iter_mut().find(|s| s.id == id && !s.leaving)
    }

    /// Sends one away, down or to a `side`. Returns whether it was still there.
    pub fn leave(&mut self, id: NodeId, side: Option<f32>) -> bool {
        let Some(shown) = self.get(id) else { return false };
        (shown.leaving, shown.leaves_at) = (true, None);
        shown.x.let_go();
        match side {
            Some(side) => shown.x.to([side * OUT], true),
            None => shown.seen.target = 0.0,
        }
        self.stack();
        true
    }

    /// Starts and stops the time of each at `now`, and returns those whose time is over.
    pub fn count_down(&mut self, now: f64, is_held: impl Fn(NodeId) -> bool) -> Vec<NodeId> {
        for shown in self.shown.iter_mut().filter(|s| !s.leaving && s.was_in_front) {
            shown.leaves_at = if is_held(shown.id) { None } else { shown.leaves_at.or(Some(now + STAY)) };
        }
        self.shown.iter().filter(|s| s.leaves_at.is_some_and(|at| at <= now)).map(|s| s.id).collect()
    }

    pub fn wake_at(&self) -> Option<f64> {
        self.shown.iter().filter_map(|s| s.leaves_at).reduce(f64::min)
    }

    /// How far to the side one is.
    pub fn aside(&mut self, id: NodeId) -> Option<f32> {
        self.get(id).map(|s| s.x.drawn()[0])
    }

    /// Lets go of one that was dragged to `at`. Returns the side it leaves on, if it does.
    pub fn let_go(&mut self, id: NodeId, at: f32) -> Option<f32> {
        let shown = self.get(id)?;
        shown.x.hold([at], 0.0, REST_PIXELS);
        let [speed] = shown.x.let_go();
        let lands = at + speed * CARRY;
        (lands.abs() > FAR).then_some(lands.signum())
    }

    /// Moves them on. `held` is the one that is dragged, where to and in what time, `height` that of the one in front.
    pub fn step(&mut self, dt: f32, held: Option<(NodeId, f32, f32)>, height: Option<f32>) -> bool {
        if let Some(height) = height {
            self.height.to([height], true);
        }
        let moves = self.shown.iter_mut().fold(false, |moving, s| {
            let dragged = held.filter(|(id, ..)| *id == s.id).is_some_and(|(_, at, passed)| s.x.hold([at], passed, REST_PIXELS));
            moving | dragged | s.seen.step(dt, Pace::Opening, REST_UNIT) | s.depth.step(dt, Pace::Opening, REST_UNIT) | s.x.step(dt, REST_PIXELS)
        });
        moves | self.height.step(dt, REST_PIXELS)
    }

    /// Forgets those that are out of sight, and returns them.
    pub fn take_gone(&mut self) -> Vec<NodeId> {
        let is_gone = |s: &Shown| s.leaving && !s.seen.is_moving() && !s.x.is_moving();
        let gone = self.shown.iter().filter(|s| is_gone(s)).map(|s| s.id).collect();
        self.shown.retain(|s| !is_gone(s));
        gone
    }

    /// The box one gets in a window, but for its height.
    pub fn width(window: f32) -> f32 {
        WIDTH.min(window - 2.0 * WINDOW_MARGIN).max(0.0)
    }

    pub fn rest(w: f32, h: f32, window: [f32; 2]) -> Rect {
        let h = h.max(HEIGHT);
        Rect { x: (window[0] - w) / 2.0, y: window[1] - BOTTOM - h, w, h }
    }

    /// How the one at `i` is drawn that has its place at `rest`, and how much of it can be seen.
    pub fn drawn(&self, i: usize, rest: Rect) -> (Grown, f32) {
        let shown = &self.shown[i];
        let (seen, depth, x) = (shown.seen.value.clamp(0.0, 1.0), shown.depth.value, shown.x.drawn()[0]);
        let w = rest.w * (1.0 - NARROWER * depth);
        let h = rest.h + (self.height.drawn()[0] - rest.h) * depth.clamp(0.0, 1.0);
        let bottom = rest.y + rest.h - HIGHER * depth + RISE * (1.0 - seen);
        let body = Rect { x: rest.x + (rest.w - w) / 2.0 + x, y: bottom - h, w, h };
        let shift = [body.x - rest.x, body.y + h / 2.0 - rest.y - rest.h / 2.0];
        let opacity = seen * (1.0 - x.abs() / OUT).clamp(0.0, 1.0) * (3.4 - depth).clamp(0.0, 1.0);
        (Grown { body, inside: (1.0 - depth).clamp(0.0, 1.0), shift }, opacity)
    }
}
