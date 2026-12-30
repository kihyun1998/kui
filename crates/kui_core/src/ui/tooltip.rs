//! What a running screen does for its tooltip.

use super::{NodeId, Ui};
use crate::tooltip::{Reached, STYLE};

impl Ui {
    fn has_tooltip(&self, id: NodeId) -> bool {
        self.live(id).is_some_and(|node| node.tooltip.is_some())
    }

    /// What the tooltip for a view under the pointer belongs to: that view, or the row that a tab is in.
    pub(super) fn explained(&self, id: NodeId) -> Option<NodeId> {
        Some(self.tab_list(id).unwrap_or(id)).filter(|id| self.has_tooltip(*id))
    }

    /// Whether the pointer is on the tooltip, or on its way there.
    pub(super) fn holds_tooltip(&self) -> bool {
        self.pointer.is_some_and(|(x, y)| self.tooltip.covers(x, y) || self.hovered.is_none() && self.tooltip.holds(x, y))
    }

    /// Whether some of a view is not scrolled away.
    fn is_in_view(&self, id: NodeId) -> bool {
        let r = self.nodes[&id].rect;
        self.scrollers_around(id).iter().map(|area| self.nodes[area].rect).all(|area| r.y < area.y + area.h && r.y + r.h > area.y)
    }

    pub(super) fn follow_tooltip(&mut self, now: f64) {
        if self.tooltip.owner.is_some_and(|id| !self.has_tooltip(id) || !self.is_in_view(id)) {
            self.tooltip.dismiss();
        }
        let hovered = self.hovered.and_then(|id| self.explained(id));
        let focused = self.focused.filter(|id| self.focus_ring && self.has_tooltip(*id));
        self.tooltip.reach(Reached { hovered, focused, held: self.holds_tooltip() }, now);
        let Some((id, node)) = self.tooltip.owner.and_then(|id| Some((id, self.nodes.get(&id)?))) else { return };
        let (Some(text), theme) = (&node.tooltip, self.theme_of(id)) else { return };
        let width = self.text.run(text, STYLE).width;
        self.tooltip.put(node.rect, text, width, [self.width, self.height], theme);
    }
}
