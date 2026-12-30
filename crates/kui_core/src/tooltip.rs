//! The one tooltip of a window, which goes from one view to the next.

use std::rc::Rc;

use crate::{
    brush::Brush,
    scene::Rect,
    spring::{Glide, REST_PIXELS, REST_UNIT},
    text::Style,
    theme::Theme,
    tick::Mark,
    ui::NodeId,
    view::Weight,
};

/// How long the pointer rests before it comes, and how long it stays once nothing holds it, in seconds.
const DELAY: f64 = 0.35;
const LINGER: f64 = 0.09;
const HEIGHT: f32 = 28.0;
const PADDING: f32 = 10.0;
const RADIUS: f32 = 9.0;
const GAP: f32 = 8.0;
const WINDOW_MARGIN: f32 = 6.0;
/// How far below its place it starts.
const RISE: f32 = 4.0;
pub(crate) const STYLE: Style = Style { size: 12.5, weight: Weight::Medium };

/// The views with a tooltip that the pointer and the keyboard are at, and whether the pointer holds the tooltip itself.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Reached {
    pub hovered: Option<NodeId>,
    pub focused: Option<NodeId>,
    pub held: bool,
}

pub(crate) struct Tooltip {
    pub id: NodeId,
    pub reached: Reached,
    /// What it comes for next, and when.
    asked: Option<(NodeId, f64)>,
    pub owner: Option<NodeId>,
    /// What it was put at last.
    put_at: Option<NodeId>,
    leaves_at: Option<f64>,
    pub rect: Rect,
    pub text: String,
    text_before: String,
    theme: Rc<Theme>,
    seen: Glide<1>,
    /// Its middle, its top, its width, where its arrow is, and how far that reaches down, or up where it is less than 0.
    place: Glide<5>,
    /// How much of `text` has taken the place of `text_before`.
    swapped: Glide<1>,
}

impl Tooltip {
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            reached: Reached::default(),
            asked: None,
            owner: None,
            put_at: None,
            leaves_at: None,
            rect: Rect::default(),
            text: String::new(),
            text_before: String::new(),
            theme: Rc::default(),
            seen: Glide::default(),
            place: Glide::default(),
            swapped: Glide::default(),
        }
    }

    /// Decides what it is shown for at `now`.
    pub fn reach(&mut self, reached: Reached, now: f64) {
        let before = std::mem::replace(&mut self.reached, reached);
        let is_at = |id: NodeId| reached.hovered == Some(id) || reached.focused == Some(id);
        self.asked = self.asked.filter(|(id, _)| is_at(*id));
        if let Some(id) = reached.hovered.filter(|_| reached.hovered != before.hovered) {
            self.asked = Some((id, if self.owner.is_some() { now } else { now + DELAY }));
        }
        if let Some(id) = reached.focused.filter(|_| reached.focused != before.focused) {
            self.asked = Some((id, now));
        }
        if let Some((id, _)) = self.asked.take_if(|(_, at)| *at <= now) {
            self.owner = Some(id);
        }
        let Some(owner) = self.owner else { return };
        self.leaves_at = if reached.held || is_at(owner) { None } else { self.leaves_at.or(Some(now + LINGER)) };
        if self.leaves_at.is_some_and(|at| at <= now) {
            self.dismiss();
        }
    }

    /// Takes it away. Returns whether it was there.
    pub fn dismiss(&mut self) -> bool {
        (self.asked, self.leaves_at) = (None, None);
        self.owner.take().is_some()
    }

    /// Takes it away for a press on `hovered`, for which it does not come again until the pointer has left it.
    pub fn press(&mut self, hovered: Option<NodeId>) -> bool {
        self.reached.hovered = hovered;
        self.dismiss()
    }

    pub fn wake_at(&self) -> Option<f64> {
        self.asked.map(|(_, at)| at).into_iter().chain(self.leaves_at).reduce(f64::min)
    }

    pub fn covers(&self, x: f32, y: f32) -> bool {
        self.owner.is_some() && self.rect.contains(x, y)
    }

    /// Whether a point is on it or between it and its owner, so that a slow pointer can reach it.
    pub fn holds(&self, x: f32, y: f32) -> bool {
        self.owner.is_some() && self.rect.inset(0.0, -GAP).contains(x, y)
    }

    /// Puts it over `owner`, or under it where there is no room. `text_width` is that of `text` on one line.
    pub fn put(&mut self, owner: Rect, text: &str, text_width: f32, window: [f32; 2], theme: Rc<Theme>) {
        let [seen] = self.seen.drawn();
        let is_new = std::mem::replace(&mut self.put_at, self.owner) != self.owner;
        if self.text != text {
            self.text_before = std::mem::replace(&mut self.text, text.to_string());
            self.swapped.jump([0.0]);
        }
        self.swapped.go_while_seen([1.0], seen, true);
        let w = (text_width.ceil() + 2.0 * PADDING).min(window[0] - 2.0 * WINDOW_MARGIN).max(0.0);
        let x = (owner.x + (owner.w - w) / 2.0).min(window[0] - WINDOW_MARGIN - w).max(WINDOW_MARGIN);
        let over = owner.y - GAP - HEIGHT;
        let y = if over >= WINDOW_MARGIN { over } else { owner.y + owner.h + GAP };
        self.rect = Rect { x, y: y.min(window[1] - HEIGHT).max(0.0), w, h: HEIGHT };
        let (middle, aside) = (x + w / 2.0, (w / 2.0 - RADIUS - arrow_of(&theme)).max(0.0));
        let points_at = (owner.x + owner.w / 2.0).clamp(middle - aside, middle + aside);
        let reach = arrow_of(&theme) * if self.rect.y < owner.y { 1.0 } else { -1.0 };
        self.place.go_while_seen([middle, self.rect.y, w, points_at, reach], seen, is_new);
        self.theme = theme;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.seen.to([f32::from(u8::from(self.owner.is_some()))], true);
        self.seen.step(dt, REST_UNIT) | self.place.step(dt, REST_PIXELS) | self.swapped.step(dt, REST_UNIT)
    }

    pub fn paint(&self, brush: &mut Brush) {
        let seen = self.seen.drawn()[0].clamp(0.0, 1.0);
        if seen == 0.0 {
            return;
        }
        let [middle, top, w, points_at, reach] = self.place.drawn();
        let body = brush.snap(Rect { x: middle - w / 2.0, y: top + RISE * (1.0 - seen), w, h: HEIGHT });
        brush.scene.begin_layer(seen);
        brush.scene.rect(body, RADIUS, self.theme.text);
        let clip = brush.scene.narrow(body);
        let swapped = self.swapped.drawn()[0].clamp(0.0, 1.0);
        for (text, shown) in [(&self.text_before, 1.0 - 2.0 * swapped), (&self.text, swapped)] {
            if shown > 0.0 {
                brush.line(text, STYLE, self.theme.background.alpha(shown), body.x + PADDING, body.y + body.h / 2.0);
            }
        }
        brush.scene.clip = clip;
        self.paint_arrow(brush, body, points_at, reach);
        brush.scene.begin_layer(1.0);
    }

    /// Draws as much of the arrow as reaches out of `body`.
    fn paint_arrow(&self, brush: &mut Brush, body: Rect, points_at: f32, reach: f32) {
        let size = arrow_of(&self.theme);
        if size == 0.0 || reach == 0.0 {
            return;
        }
        let edge = if reach > 0.0 { body.y + body.h } else { body.y };
        let (mark, top, outside) = if reach > 0.0 { (Mark::PointDown, edge + reach - size, edge) } else { (Mark::PointUp, edge + reach, edge - GAP) };
        let clip = brush.scene.narrow(Rect { y: outside, h: GAP, ..body });
        let place = Rect { x: points_at - size, y: top, w: 2.0 * size, h: 2.0 * size };
        brush.mark(mark, Rect { w: place.w, h: place.h, ..brush.snap(place) }, self.theme.text);
        brush.scene.clip = clip;
    }
}

fn arrow_of(theme: &Theme) -> f32 {
    theme.tooltip_arrow.clamp(0.0, GAP)
}
