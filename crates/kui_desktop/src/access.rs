//! Tells the system what is on screen through AccessKit, and does what assistive technology asks for.

use std::{collections::BTreeMap, iter::successors};

use accesskit::{Action, ActionData, ActionRequest, Affine, HasPopup, Live, Node, NodeId, Rect, Role as Kind, TextDirection, TextPosition, TextSelection, TreeId, TreeInfo, TreeUpdate};
use accesskit_winit::{Adapter, Event};
use kui_core::{InputText, Role, Semantics, Ui};
use winit::{
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::Window,
};

const WINDOW: NodeId = NodeId(u64::MAX);
/// Marks the text in an input, which is an item of its own for AccessKit.
const TEXT: u64 = 1 << 62;
/// The most bytes AccessKit takes as one character.
const LONGEST: usize = u8::MAX as usize;

pub struct Access {
    adapter: Adapter,
    told: Option<TreeUpdate>,
}

impl Access {
    pub fn new<T: From<Event> + Send + 'static>(events: &ActiveEventLoop, window: &Window, proxy: EventLoopProxy<T>) -> Self {
        Self { adapter: Adapter::with_event_loop_proxy(events, window, proxy), told: None }
    }

    pub fn follow(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    pub fn tell(&mut self, ui: &mut Ui, scale: f32) {
        let told = &mut self.told;
        self.adapter.update_if_active(|| {
            let now = describe(ui, scale);
            if told.as_ref() == Some(&now) {
                return TreeUpdate { nodes: Vec::new(), tree: None, ..now };
            }
            told.insert(now).clone()
        });
    }

    pub fn forget(&mut self) {
        self.told = None;
    }
}

pub fn perform(ActionRequest { action, target_node: NodeId(id), data, .. }: ActionRequest, ui: &mut Ui) {
    if !reachable(ui).iter().any(|s| s.id == id) {
        return;
    }
    match (action, data) {
        (Action::Click, _) => ui.press(id),
        (Action::Focus, _) => {
            ui.set_focus(Some(id), true);
            ui.scroll_into_view(id);
        }
        (Action::ScrollIntoView, _) => ui.scroll_into_view(id),
        (Action::SetValue, Some(ActionData::Value(text))) => ui.set_text(id, text.into()),
        (Action::SetTextSelection, Some(ActionData::SetTextSelection(to))) => {
            let Some(held) = ui.input_text(id) else { return };
            let pieces = pieces(&held);
            let byte = |at: TextPosition| pieces.get(at.character_index).map_or(held.text.len(), |p| p.start);
            ui.select_text(id, byte(to.anchor)..byte(to.focus));
        }
        _ => {}
    }
}

fn reachable(ui: &Ui) -> Vec<Semantics> {
    ui.semantics().into_iter().filter(|s| !s.inert && s.role != Role::Tooltip).collect()
}

fn describe(ui: &mut Ui, scale: f32) -> TreeUpdate {
    let all = reachable(ui);
    let by_id: BTreeMap<_, _> = all.iter().map(|s| (s.id, s)).collect();
    let mut inside: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for s in &all {
        inside.entry(s.container.filter(|id| by_id.contains_key(id))).or_default().push(NodeId(s.id));
    }
    let mut window = Node::new(Kind::Window);
    window.set_transform(Affine::scale(scale.into()));
    window.set_children(inside.remove(&None).unwrap_or_default());
    let mut nodes = vec![(WINDOW, window)];
    for s in &all {
        let mut around = successors(s.container, |id| by_id.get(id)?.container).filter_map(|id| by_id.get(&id));
        let is_no_step = s.role == Role::Scroll && around.any(|s| matches!(s.role, Role::Menu | Role::Modal));
        let mut node = item(s, if is_no_step { Kind::GenericContainer } else { kind(s) });
        node.set_children(inside.remove(&Some(s.id)).unwrap_or_default());
        if let Some(held) = ui.input_text(s.id) {
            let (run, pieces) = (NodeId(s.id | TEXT), pieces(&held));
            let at = |byte| TextPosition { node: run, character_index: pieces.partition_point(|p| p.start < byte) };
            node.set_children([run]);
            node.set_text_selection(TextSelection { anchor: at(held.selection.start), focus: at(held.selection.end) });
            nodes.push((run, text_run(&held, &pieces, bounds(s))));
        }
        nodes.push((NodeId(s.id), node));
    }
    let focus = ui.focused().filter(|id| by_id.contains_key(id)).map_or(WINDOW, NodeId);
    TreeUpdate { nodes, tree: Some(TreeInfo::new(WINDOW)), tree_id: TreeId::ROOT, focus }
}

fn bounds(s: &Semantics) -> Rect {
    let r = s.surface.unwrap_or(s.rect);
    let [x, y, w, h] = [r.x, r.y, r.w, r.h].map(f64::from);
    Rect { x0: x, y0: y, x1: x + w, y1: y + h }
}

fn kind(s: &Semantics) -> Kind {
    match s.role {
        Role::Text => Kind::Label,
        Role::Button => Kind::Button,
        Role::Input => Kind::TextInput,
        Role::Checkbox => Kind::CheckBox,
        Role::Switch => Kind::Switch,
        Role::TabList => Kind::TabList,
        Role::Tab => Kind::Tab,
        Role::TabPanel => Kind::TabPanel,
        Role::Scroll => Kind::ScrollView,
        Role::List => Kind::List,
        Role::Layer => Kind::Group,
        Role::Menu => Kind::Menu,
        Role::MenuItem if s.on.is_some() => Kind::MenuItemRadio,
        Role::MenuItem => Kind::MenuItem,
        Role::Status => Kind::Status,
        Role::Tooltip => Kind::Tooltip,
        Role::Modal => Kind::Dialog,
    }
}

fn item(s: &Semantics, kind: Kind) -> Node {
    let mut node = Node::new(kind);
    node.set_bounds(bounds(s));
    node.add_action(Action::ScrollIntoView);
    match s.role {
        Role::Text => node.set_value(s.label.as_str()),
        _ if !s.label.is_empty() => node.set_label(s.label.as_str()),
        _ => {}
    }
    if !s.description.is_empty() {
        node.set_description(s.description.as_str());
    }
    if let Some(open) = s.open {
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(open);
    }
    if s.disabled {
        node.set_disabled();
    }
    if s.read_only {
        node.set_read_only();
    }
    match (s.role, s.on) {
        (Role::Tab, Some(on)) => node.set_selected(on),
        (_, Some(on)) => node.set_toggled(on.into()),
        _ => {}
    }
    match s.role {
        Role::Modal => node.set_modal(),
        Role::Status => node.set_live(Live::Polite),
        Role::Button => node.set_live(Live::Off),
        Role::Scroll | Role::List => node.set_clips_children(),
        Role::Input => {
            if !s.placeholder.is_empty() {
                node.set_placeholder(s.placeholder.as_str());
            }
            if !s.disabled && !s.read_only {
                node.add_action(Action::SetValue);
            }
            if !s.disabled {
                node.add_action(Action::SetTextSelection);
            }
        }
        _ => {}
    }
    if !s.disabled && matches!(s.role, Role::Button | Role::Checkbox | Role::Switch | Role::Tab | Role::MenuItem) {
        node.add_action(Action::Click);
    }
    if s.stop || s.role == Role::MenuItem || s.role == Role::Button && !s.disabled {
        node.add_action(Action::Focus);
    }
    node
}

struct Piece {
    start: usize,
    bytes: u8,
    x: f32,
    width: f32,
}

fn pieces(held: &InputText) -> Vec<Piece> {
    let mut pieces = Vec::with_capacity(held.characters.len());
    for c in &held.characters {
        let (mut start, mut x, mut width) = (c.bytes.start, c.x, c.width);
        while start < c.bytes.end {
            let end = held.text.floor_char_boundary(c.bytes.end.min(start + LONGEST));
            pieces.push(Piece { start, bytes: (end - start) as u8, x, width });
            (start, x, width) = (end, c.x + c.width, 0.0);
        }
    }
    pieces
}

fn text_run(held: &InputText, pieces: &[Piece], field: Rect) -> Node {
    let (left, width) = (f64::from(held.left), held.characters.last().map_or(0.0, |c| c.x + c.width));
    let mut node = Node::new(Kind::TextRun);
    node.set_bounds(Rect { x0: left, x1: left + f64::from(width), ..field });
    node.set_value(held.text.as_str());
    node.set_text_direction(TextDirection::LeftToRight);
    node.set_character_lengths(pieces.iter().map(|p| p.bytes).collect::<Vec<_>>());
    node.set_character_positions(pieces.iter().map(|p| p.x).collect::<Vec<_>>());
    node.set_character_widths(pieces.iter().map(|p| p.width).collect::<Vec<_>>());
    node
}

#[cfg(test)]
mod tests {
    use kui_core::{Element, View, button, checkbox, column, input, switch, tab, tabs};

    use super::*;

    fn told(root: Element) -> Vec<Node> {
        let mut ui = Ui::new(root, vec![include_bytes!("../../../assets/fonts/KuiSans-counter.ttf").to_vec()]);
        ui.resize(400.0, 400.0, 2.0);
        ui.frame(0.0);
        describe(&mut ui, 2.0).nodes.into_iter().map(|(_, node)| node).collect()
    }

    fn called<'a>(nodes: &'a [Node], label: &str) -> &'a Node {
        nodes.iter().find(|node| node.label() == Some(label)).expect(label)
    }

    #[test]
    fn what_is_disabled_is_marked_and_offers_no_press() {
        for disabled in [false, true] {
            let nodes = told(
                column((
                    button("button").disabled(disabled),
                    checkbox("checkbox", true).disabled(disabled),
                    switch("switch", false).disabled(disabled),
                    input("input", "text").disabled(disabled),
                    tabs("tabs", [tab("first"), tab("second").disabled(disabled)], 0, |_| "panel"),
                ))
                .into_element(),
            );
            for name in ["button", "checkbox", "switch", "second"] {
                let node = called(&nodes, name);
                assert_eq!((node.is_disabled(), node.supports_action(Action::Click)), (disabled, !disabled), "{name}");
            }
            let field = called(&nodes, "input");
            assert_eq!((field.is_disabled(), field.supports_action(Action::SetValue), field.is_read_only()), (disabled, !disabled, false));
            assert!(!called(&nodes, "first").is_disabled());
        }
    }

    #[test]
    fn a_read_only_input_is_marked_and_its_text_can_be_read_and_selected() {
        let nodes = told(input("address", "text").read_only(true).into_element());
        let field = called(&nodes, "address");
        assert!(field.is_read_only() && !field.is_disabled());
        assert_eq!((field.supports_action(Action::SetValue), field.supports_action(Action::SetTextSelection)), (false, true));
        assert!(nodes.iter().any(|node| node.role() == Kind::TextRun && node.value() == Some("text")));
    }
}
