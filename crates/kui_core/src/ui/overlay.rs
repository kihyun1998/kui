//! What a running screen does for the menus and dialogs in it.

use super::{Content, Key, LAYER_GAP, NodeId, Room, Ui, WINDOW_MARGIN, press_kind};
use crate::{
    motion::{Grown, eased},
    scene::Rect,
    view::{self, Flex, LayerKind, Placement, PressKind},
};

impl Ui {
    fn is_dialog(&self, id: NodeId) -> bool {
        self.layer(id).is_some_and(|layer| layer.kind == LayerKind::Dialog)
    }

    pub(super) fn is_menu(&self, id: NodeId) -> bool {
        self.layer(id).is_some_and(|layer| layer.kind == LayerKind::Menu)
    }

    /// The button or the input that a menu belongs to.
    pub(super) fn menu_owner(&self, menu: NodeId) -> Option<NodeId> {
        let holder = self.nodes[&menu].parent.filter(|_| self.is_menu(menu))?;
        if self.is_input(holder) {
            return Some(holder);
        }
        let is_button = |id: &NodeId| matches!(press_kind(&self.nodes[id]), Some(PressKind::MenuButton { .. }));
        self.nodes[&holder].children.iter().copied().find(is_button)
    }

    /// The menu that an item is in.
    pub(super) fn menu_of(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(&id).filter(|n| matches!(press_kind(n), Some(PressKind::MenuItem { .. })))?;
        std::iter::successors(Some(id), |id| self.nodes[id].parent).find(|id| self.is_menu(*id))
    }

    fn items(&self, menu: NodeId) -> Vec<NodeId> {
        let node = &self.nodes[&menu];
        if let Some(PressKind::MenuItem { .. }) = press_kind(node) { vec![menu] } else { node.children.iter().flat_map(|c| self.items(*c)).collect() }
    }

    /// Moves the keyboard to an item of a menu.
    pub(super) fn aim(&mut self, item: NodeId, ring: bool) {
        self.set_focus(Some(item), ring);
        self.focus_moved = true;
    }

    /// The open menu that the keyboard is in, or on the button of when it has no items.
    fn focused_menu(&self) -> Option<NodeId> {
        let id = self.focused?;
        self.menu_of(id).or_else(|| self.layers.iter().copied().find(|layer| self.menu_owner(*layer) == Some(id)))
    }

    pub(super) fn close_menu(&mut self) -> bool {
        let Some(menu) = self.focused_menu().and_then(|menu| self.layer(menu)) else { return false };
        let closed = menu.on_dismiss.clone().inspect(|close| close()).is_some();
        self.answer_edit_menu();
        closed
    }

    pub(super) fn press_key_in(&mut self, menu: NodeId, item: NodeId, key: Key) -> bool {
        let items = self.items(menu);
        let at = items.iter().position(|i| *i == item).unwrap_or(0);
        let to = match key {
            Key::Up => at + items.len() - 1,
            Key::Down => at + 1,
            Key::Home => 0,
            Key::End => items.len() - 1,
            Key::Tab => return self.close_menu(),
            Key::Enter | Key::Space => {
                self.activate(item);
                return true;
            }
            Key::Left | Key::Right => return false,
        };
        let to = items[to % items.len()];
        self.aim(to, true);
        self.reveal(to, true);
        true
    }

    /// What gets the keyboard in a menu that opens.
    fn first_item(&self, menu: NodeId) -> Option<NodeId> {
        let items = self.items(menu);
        let is_chosen = |id: &&NodeId| matches!(press_kind(&self.nodes[id]), Some(PressKind::MenuItem { chosen: Some(true) }));
        items.iter().find(is_chosen).or(items.first()).copied()
    }

    /// What gets the keyboard in the highest modal layer when it opens.
    fn first_stop(&self) -> Option<NodeId> {
        let stops = self.stops();
        let starts = |id| matches!(self.nodes[&id].content, Content::Flex(Flex { starts: true, .. }));
        let is_in_start = |id: &&NodeId| std::iter::successors(Some(**id), |id| self.nodes[id].parent).any(starts);
        stops.iter().find(is_in_start).or(stops.first()).copied()
    }

    /// The area that scrolls in the dialog a view is in.
    pub(super) fn area_beside(&self, id: NodeId) -> Option<NodeId> {
        fn find(ui: &Ui, id: NodeId) -> Option<NodeId> {
            if ui.scroller(id).is_some() { Some(id) } else { ui.nodes[&id].children.iter().find_map(|c| find(ui, *c)) }
        }
        std::iter::successors(Some(id), |id| self.nodes[id].parent).find(|id| self.layer(*id).is_some()).filter(|id| self.is_dialog(*id)).and_then(|dialog| find(self, dialog))
    }

    /// Moves the keyboard into a modal layer or a menu that opened, and back when it closed. Returns whether that scrolled a menu.
    pub(super) fn follow_holders(&mut self) -> bool {
        let (mut back, opener) = (None, self.opener.take());
        while let Some((_, before)) = self.holders.pop_if(|(id, _)| !self.layers.contains(id)) {
            back = Some(before);
        }
        if let Some(before) = back {
            self.move_focus_to(before.into_iter().flatten().find(|id| self.live(*id).is_some()));
        }
        for id in self.layers.clone() {
            let is_new = !self.holders.iter().any(|(holder, _)| *holder == id);
            if self.is_modal(id) && is_new {
                let opened_by = opener.filter(|_| self.is_dialog(id));
                let under_toast = self.toaster.keyboard.and(self.toaster.before);
                self.holders.push((id, [self.focused.or(opened_by), under_toast]));
                let first = self.first_stop();
                self.move_focus_to(first);
            } else if let Some(owner) = self.menu_owner(id).filter(|_| is_new) {
                self.holders.push((id, [Some(owner), None]));
                self.move_focus_to(Some(owner));
            }
        }
        let open = self.holders.last().map(|(id, _)| *id).filter(|id| self.is_menu(*id));
        let waits = |menu: &NodeId| self.focused.is_none_or(|id| Some(id) == self.menu_owner(*menu));
        let Some(first) = open.filter(waits).and_then(|menu| self.first_item(menu)) else { return false };
        self.move_focus_to(Some(first));
        self.reveal(first, false);
        true
    }

    /// Measures a menu, which gets no more height than there is on the side of its button with more room, or in the window if it has no button.
    pub(super) fn measure_menu(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        let (Content::Layer(view::Layer { kind: LayerKind::Menu, fit, placement, .. }), Some(child)) = (&node.content, node.children.first().copied()) else { return };
        let (anchor, fit) = (self.anchor(id), *fit);
        let taken = LAYER_GAP + WINDOW_MARGIN;
        let beside = (anchor.y - taken).max(self.height - anchor.y - anchor.h - taken);
        let most = if let Placement::At(_) = placement { self.height - 2.0 * WINDOW_MARGIN } else { beside }.max(0.0);
        self.measure_surface(child, fit, Room::up_to([(self.width - 2.0 * WINDOW_MARGIN).max(0.0), most]));
    }

    /// The surface of a menu on its way in or out, and how much of it can be seen.
    pub(super) fn grown(&self, layer: NodeId) -> Option<(Grown, f32)> {
        const START: f32 = 20.0;
        let node = &self.nodes[&layer];
        let (menu, at) = (self.layer(layer).filter(|_| self.is_menu(layer))?, node.animation.presence());
        if at == 1.0 {
            return None;
        }
        let (surface, anchor) = (self.nodes[node.children.first()?].rect, self.anchor(layer));
        let bottom = surface.y + surface.h - START;
        let start = match menu.placement {
            Placement::At([x, y]) => Rect { x: x.min(surface.x + surface.w - START).max(surface.x), y: y.min(bottom).max(surface.y), w: START, h: START },
            _ => Rect { y: if surface.y < anchor.y { bottom } else { surface.y }, w: anchor.w, h: START, ..surface },
        };
        let grown = Grown { body: start.mix(surface, at), inside: eased(0.2, 0.9, at), shift: [0.0; 2] };
        Some((grown, (2.0 * at).min(1.0)))
    }
}
