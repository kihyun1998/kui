//! What a running screen does for its tabs.

use super::{Content, Key, Node, NodeId, Ui};

impl Ui {
    pub(super) fn tab_list(&self, tab: NodeId) -> Option<NodeId> {
        let node = &self.nodes[&tab];
        node.parent.filter(|_| matches!(node.content, Content::Tab { .. }))
    }

    pub(super) fn chosen_tab(&self, list: NodeId) -> Option<NodeId> {
        let node = self.nodes.get(&list)?;
        let Content::TabList { view, .. } = &node.content else { return None };
        node.children.get(view.chosen).copied()
    }

    pub(super) fn tab_in_reach(&self, list: NodeId) -> Option<NodeId> {
        self.reached_tab.filter(|tab| self.nodes.get(&list).is_some_and(|node| node.children.contains(tab))).or_else(|| self.chosen_tab(list))
    }

    pub(super) fn is_only_reached(&self, tab: NodeId) -> bool {
        self.is_disabled(tab) && self.tab_list(tab).is_some_and(|list| self.chosen_tab(list) != Some(tab))
    }

    pub(super) fn go_to_tab(&mut self, list: NodeId, to: usize) {
        let tab = self.nodes[&list].children[to];
        if self.is_only_reached(tab) {
            self.set_focus(Some(tab), true);
            (self.focus_moved, self.stale) = (true, true);
        } else {
            self.choose(list, to);
        }
    }

    pub(super) fn choose(&mut self, list: NodeId, to: usize) {
        if self.reached_tab.take().is_some() {
            (self.focus_moved, self.stale) = (true, true);
        }
        let Some(Node { content: Content::TabList { view, .. }, .. }) = self.nodes.get(&list) else { return };
        if to != view.chosen {
            view.on_choose.clone()(to);
            self.stale = true;
        }
    }

    /// The tab a key goes to from the one that has the keyboard, around the ends.
    pub(super) fn tab_for(&self, list: NodeId, key: Key) -> Option<usize> {
        let tabs = &self.nodes[&list].children;
        let (at, count) = (tabs.iter().position(|tab| Some(*tab) == self.tab_in_reach(list))?, tabs.len());
        match key {
            Key::Left => Some((at + count - 1) % count),
            Key::Right => Some((at + 1) % count),
            Key::Home => Some(0),
            Key::End => Some(count - 1),
            Key::Enter | Key::Space => Some(at),
            Key::Up | Key::Down | Key::Tab => None,
        }
    }
}
