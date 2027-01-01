//! What a running screen does for its toasts.

use std::rc::Rc;

use super::{NodeId, Room, Ui};
use crate::{
    motion::{Around, Spot},
    theme::Theme,
    toast::Toaster,
};

impl Ui {
    /// The toast that a view is in.
    pub(super) fn toast_of(&self, id: NodeId) -> Option<NodeId> {
        let top = std::iter::successors(Some(id), |id| self.nodes[id].parent).last()?;
        self.toaster.staying().any(|(toast, _)| toast == top).then_some(top)
    }

    /// The toast in front, if a point is on it.
    pub(super) fn toast_at(&self, x: f32, y: f32) -> Option<NodeId> {
        self.toaster.front().filter(|id| self.nodes[id].rect.contains(x, y))
    }

    pub(super) fn pointed_toast(&self) -> Option<NodeId> {
        self.pointer.and_then(|(x, y)| self.toast_at(x, y))
    }

    pub(super) fn place_toasts(&mut self, theme: &Rc<Theme>) {
        for id in self.toaster.all() {
            let w = Toaster::width(self.width);
            let [_, h] = self.measure(id, Room { exact: [true, false], ..Room::up_to([w, self.height]) });
            let rest = Toaster::rest(w, h, [self.width, self.height]);
            self.nodes.get_mut(&id).expect("mounted").rect = rest;
            let mut spot = Spot::default();
            (spot.at, spot.theme) = ([rest.x, rest.y], theme.clone());
            self.place(id, spot);
        }
    }

    /// Sends away the toasts whose time is over, and goes on until none is, since one that leaves can let another come to the front.
    pub(super) fn count_down(&mut self, now: f64) {
        loop {
            self.toaster.pointed = self.pointed_toast();
            let holders = [self.toaster.pointed, self.toaster.keyboard, self.grip.map(|(id, _)| id)];
            let over = self.toaster.count_down(now, |id| holders.contains(&Some(id)));
            if over.is_empty() {
                return;
            }
            over.into_iter().for_each(|id| self.close_toast(id, None));
        }
    }

    pub(super) fn close_toast(&mut self, id: NodeId, side: Option<f32>) {
        let has_keyboard = self.toaster.keyboard == Some(id);
        if !self.toaster.leave(id, side) {
            return;
        }
        if has_keyboard {
            self.move_focus_to(self.toaster.before);
        }
        self.nodes.get_mut(&id).expect("mounted").leaving = true;
        self.let_go_inside(id);
        self.stale = true;
    }

    pub(super) fn paint_toasts(&mut self, theme: &Rc<Theme>) {
        for (i, id) in self.toaster.back_to_front() {
            let (grown, opacity) = self.toaster.drawn(i, self.nodes[&id].rect);
            self.scene.begin_layer(opacity);
            self.paint(id, &Around { theme: theme.clone(), ground: theme.background, opacity, shift: [0.0; 2], slide: [0.0; 2], greyed: None, grown: Some(grown) });
        }
        self.scene.begin_layer(1.0);
    }
}
