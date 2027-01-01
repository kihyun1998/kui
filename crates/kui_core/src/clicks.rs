//! Tells a double click and a triple click from single ones.

use crate::ui::NodeId;

/// How close together two presses are a double click. What the system says, or else what GTK does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DoubleClick {
    pub seconds: f64,
    /// The second press is less than this far from the first, across and down, in logical pixels.
    pub reach: [f32; 2],
}

impl Default for DoubleClick {
    fn default() -> Self {
        Self { seconds: 0.4, reach: [5.0; 2] }
    }
}

struct Press {
    on: NodeId,
    first: [f32; 2],
    at: f64,
    nth: usize,
}

#[derive(Default)]
pub(crate) struct Clicks {
    pub rule: DoubleClick,
    last: Option<Press>,
}

impl Clicks {
    pub fn press(&mut self, on: NodeId, place: [f32; 2], now: f64) -> usize {
        let DoubleClick { seconds, reach } = self.rule;
        let goes_on = |last: &Press| last.on == on && now - last.at <= seconds && (0..2).all(|d| (place[d] - last.first[d]).abs() < reach[d]);
        let (first, nth) = self.last.take().filter(goes_on).map_or((place, 1), |last| (last.first, last.nth + 1));
        self.last = Some(Press { on, first, at: now, nth });
        nth
    }

    pub fn forget(&mut self) {
        self.last = None;
    }
}
