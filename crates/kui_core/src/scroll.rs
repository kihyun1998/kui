use crate::scene::Rect;

/// A step from the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollStep {
    Lines(f32),
    Pages(f32),
    Start,
    End,
}

/// How far a scrolling area has moved, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollState {
    pub offset: f64,
    /// The height of everything inside.
    pub content: f64,
}

#[derive(Default)]
pub(crate) struct Scroller {
    pub state: ScrollState,
    target: f64,
    view: f64,
    /// Whether kui moved it since the platform last asked.
    pub moved: bool,
}

const LINE: f64 = 40.0;
const EASE: f64 = 18.0;
const BAR_WIDTH: f32 = 6.0;
const BAR_MARGIN: f32 = 3.0;
const BAR_SHORTEST: f32 = 28.0;

impl Scroller {
    fn end(&self) -> f64 {
        (self.state.content - self.view).max(0.0)
    }

    pub fn fit(&mut self, view: f32, content: f64) {
        (self.view, self.state.content) = (f64::from(view), content);
        let end = self.end();
        self.target = self.target.clamp(0.0, end);
        if self.state.offset > end {
            (self.state.offset, self.moved) = (end, true);
        }
    }

    pub fn can_scroll(&self) -> bool {
        self.end() > 0.5
    }

    /// Takes a position from a platform that scrolls by itself.
    pub fn follow(&mut self, offset: f64) {
        self.state.offset = offset.clamp(0.0, self.end());
        self.target = self.state.offset;
    }

    /// Returns `false` at the end it is already at.
    pub fn by(&mut self, delta: f64, smooth: bool) -> bool {
        self.to(self.target + delta, smooth)
    }

    pub fn to(&mut self, offset: f64, smooth: bool) -> bool {
        let before = self.target;
        self.target = offset.clamp(0.0, self.end());
        if !smooth {
            self.state.offset = self.target;
        }
        self.moved |= self.target != before;
        self.target != before
    }

    pub fn step(&mut self, step: ScrollStep) -> bool {
        match step {
            ScrollStep::Lines(n) => self.by(f64::from(n) * LINE, true),
            ScrollStep::Pages(n) => self.by(f64::from(n) * (self.view - LINE).max(LINE), true),
            ScrollStep::Start => self.to(0.0, true),
            ScrollStep::End => self.to(self.end(), true),
        }
    }

    /// Moves so that `top..bottom` of the content is in view.
    pub fn reveal(&mut self, top: f64, bottom: f64, smooth: bool) {
        const ROOM: f64 = 8.0;
        let highest = (bottom + ROOM - self.view).min(top - ROOM);
        self.to(self.target.min(top - ROOM).max(highest), smooth);
    }

    /// Advances a smooth move and reports whether it goes on.
    pub fn animate(&mut self, dt: f32) -> bool {
        let left = self.target - self.state.offset;
        if left == 0.0 {
            return false;
        }
        self.moved = true;
        self.state.offset = if left.abs() < 0.5 { self.target } else { self.state.offset + left * (1.0 - (-EASE * f64::from(dt)).exp()) };
        self.state.offset != self.target
    }

    /// The offset on whole physical pixels, so everything inside moves together.
    pub fn snapped(&self, scale: f32) -> f64 {
        let scale = f64::from(scale);
        (self.state.offset * scale).round() / scale
    }

    pub fn thumb(&self, area: Rect) -> Option<Rect> {
        if !self.can_scroll() {
            return None;
        }
        let track = area.h - 2.0 * BAR_MARGIN;
        let h = (track * (self.view / self.state.content) as f32).max(BAR_SHORTEST).min(track);
        let y = area.y + BAR_MARGIN + (track - h) * (self.state.offset / self.end()) as f32;
        Some(Rect { x: area.x + area.w - BAR_WIDTH - BAR_MARGIN, y, w: BAR_WIDTH, h })
    }

    pub fn drag_thumb_to(&mut self, area: Rect, top: f32) {
        let Some(thumb) = self.thumb(area) else { return };
        let room = area.h - 2.0 * BAR_MARGIN - thumb.h;
        if room > 0.0 {
            self.to(f64::from((top - area.y - BAR_MARGIN) / room) * self.end(), false);
        }
    }
}

/// The strip along the right edge that takes hold of the scrollbar.
pub(crate) fn bar_strip(area: Rect) -> Rect {
    let w = BAR_WIDTH + 2.0 * BAR_MARGIN;
    Rect { x: area.x + area.w - w, w, ..area }
}
