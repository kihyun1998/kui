// PROTOTYPE: tells the system what is on screen through AccessKit, and does what assistive technology asks for.

use std::{collections::BTreeMap, iter::once};

use accesskit::{
    Action, ActionData, ActionRequest, Affine, HasPopup, Live, Node, NodeId, Rect, Role as Kind, TextDirection, TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_winit::{Adapter, WindowEvent};
use kui_core::{Edit, InputText, Role, ScrollStep, Semantics, Ui};

const WINDOW: NodeId = NodeId(u64::MAX);
/// Marks the text inside an input, which is a node of its own.
const TEXT: u64 = 1 << 62;

type Told = (Vec<Semantics>, BTreeMap<u64, InputText>, Option<u64>, f32);

pub struct Access {
    pub adapter: Adapter,
    told: Option<Told>,
    log: bool,
}

impl Access {
    pub fn new(adapter: Adapter) -> Self {
        Self { adapter, told: None, log: std::env::var_os("KUI_ACCESS_LOG").is_some() }
    }

    /// Sends the screen where it is not as it was told last.
    pub fn tell(&mut self, ui: &mut Ui, scale: f32) {
        let told = &mut self.told;
        let log = self.log;
        let (mut sent, mut took) = (0, 0.0);
        let mut update = None;
        // Building costs something only once assistive technology has asked for the tree.
        self.adapter.update_if_active(|| {
            let start = std::time::Instant::now();
            let now = look(ui, scale);
            let tree = tree(&now);
            (sent, took) = (tree.nodes.len(), start.elapsed().as_secs_f64() * 1000.0);
            update = Some(now);
            tree
        });
        if let Some(now) = update {
            if log && told.as_ref() != Some(&now) {
                eprintln!("told {sent} nodes, built in {took:.3} ms");
            }
            *told = Some(now);
        }
    }

    pub fn hear(&mut self, event: WindowEvent, ui: &mut Ui) {
        if self.log {
            eprintln!("{event:?}");
        }
        if let WindowEvent::ActionRequested(request) = event {
            self.act(request, ui);
        }
    }

    fn act(&self, ActionRequest { action, target_node, data, .. }: ActionRequest, ui: &mut Ui) {
        let id = target_node.0 & !TEXT;
        if target_node == WINDOW {
            return;
        }
        let is_input = ui.input_text(id).is_some();
        match (action, data) {
            (Action::Click, _) if !is_input => {
                ui.set_focus(Some(id), true);
                ui.activate(id);
            }
            (Action::Click | Action::Focus, _) => ui.set_focus(Some(id), true),
            (Action::SetValue, Some(ActionData::Value(text))) => ui.replace_text(id, text.into()),
            (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => {
                ui.edit(Edit::Insert(text.into()));
            }
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(to))) => {
                let Some(text) = ui.input_text(id) else { return };
                let byte = |at: TextPosition| text.characters.get(at.character_index).map_or(text.text.len(), |c| c.0);
                ui.select_text(id, byte(to.anchor), byte(to.focus));
            }
            (Action::ScrollIntoView, _) => ui.show(id),
            (Action::ScrollDown, _) => ui.scroll_area(id, ScrollStep::Pages(1.0)),
            (Action::ScrollUp, _) => ui.scroll_area(id, ScrollStep::Pages(-1.0)),
            _ => {}
        }
    }
}

fn look(ui: &mut Ui, scale: f32) -> Told {
    // What a modal layer covers is out of reach, and a tooltip is told as the description of its owner.
    let seen: Vec<_> = ui.semantics().into_iter().filter(|s| !s.inert && s.role != Role::Tooltip).collect();
    let texts = seen.iter().filter(|s| s.role == Role::Input).filter_map(|s| Some((s.id, ui.input_text(s.id)?))).collect();
    let focused = ui.focused().filter(|id| seen.iter().any(|s| s.id == *id));
    (seen, texts, focused, scale)
}

fn tree((seen, texts, focused, scale): &Told) -> TreeUpdate {
    let mut window = Node::new(Kind::Window);
    window.set_transform(Affine::scale(f64::from(*scale)));
    let mut inside: BTreeMap<Option<u64>, Vec<NodeId>> = BTreeMap::new();
    for s in seen {
        let holder = s.container.filter(|id| seen.iter().any(|s| s.id == *id));
        inside.entry(holder).or_default().push(NodeId(s.id));
    }
    window.set_children(inside.remove(&None).unwrap_or_default());
    let mut nodes = vec![(WINDOW, window)];
    for s in seen {
        let mut node = describe(s);
        // The area that scrolls in a menu or a dialog is no step of its own for a person who listens.
        let is_inner = s.role == Role::Scroll && seen.iter().any(|o| Some(o.id) == s.container && matches!(o.role, Role::Menu | Role::Modal));
        if is_inner {
            node.set_role(Kind::GenericContainer);
        }
        node.set_children(inside.remove(&Some(s.id)).unwrap_or_default());
        if let Some(text) = texts.get(&s.id) {
            let run = NodeId(s.id | TEXT);
            node.set_children([run]);
            let at = |byte| TextPosition { node: run, character_index: text.characters.iter().filter(|c| c.0 < byte).count() };
            node.set_text_selection(TextSelection { anchor: at(text.anchor), focus: at(text.caret) });
            nodes.push((run, text_run(text, bounds(s))));
        }
        nodes.push((NodeId(s.id), node));
    }
    let focus = focused.map_or(WINDOW, NodeId);
    TreeUpdate { nodes: once(nodes.remove(0)).chain(nodes).collect(), tree: Some(TreeInfo::new(WINDOW)), tree_id: TreeId::ROOT, focus }
}

fn bounds(s: &Semantics) -> Rect {
    let [x, y, w, h] = [s.rect.x, s.rect.y, s.rect.w, s.rect.h].map(f64::from);
    Rect { x0: x, y0: y, x1: x + w, y1: y + h }
}

fn describe(s: &Semantics) -> Node {
    let kind = match s.role {
        Role::Text => Kind::Label,
        Role::Button => Kind::Button,
        Role::Input => Kind::TextInput,
        Role::Checkbox => Kind::CheckBox,
        Role::Switch => Kind::Switch,
        Role::TabList => Kind::TabList,
        Role::Tab => Kind::Tab,
        Role::TabPanel => Kind::TabPanel,
        Role::Scroll => Kind::ScrollView,
        Role::Layer => Kind::Group,
        Role::Menu => Kind::Menu,
        Role::MenuItem if s.on.is_some() => Kind::MenuItemRadio,
        Role::MenuItem => Kind::MenuItem,
        Role::Status => Kind::Status,
        Role::Tooltip => Kind::Tooltip,
        Role::Modal => Kind::Dialog,
    };
    let mut node = Node::new(kind);
    node.set_bounds(bounds(s));
    match s.role {
        Role::Text => node.set_value(s.label.clone()),
        _ if !s.label.is_empty() => node.set_label(s.label.clone()),
        _ => {}
    }
    if !s.description.is_empty() {
        node.set_description(s.description.clone());
    }
    match (s.role, s.on) {
        (Role::Tab, Some(on)) => node.set_selected(on),
        (_, Some(on)) => node.set_toggled(Toggled::from(on)),
        _ => {}
    }
    if let Some(open) = s.open {
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(open);
    }
    match s.role {
        Role::Modal => node.set_modal(),
        Role::Status => node.set_live(Live::Polite),
        Role::Scroll => {
            node.set_clips_children();
            node.set_scroll_y(s.scroll.offset);
            node.add_action(Action::ScrollDown);
            node.add_action(Action::ScrollUp);
        }
        Role::Input => {
            if !s.placeholder.is_empty() {
                node.set_placeholder(s.placeholder.clone());
            }
            for action in [Action::Focus, Action::SetValue, Action::SetTextSelection, Action::ReplaceSelectedText] {
                node.add_action(action);
            }
        }
        Role::Button | Role::Checkbox | Role::Switch | Role::Tab | Role::MenuItem => {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        _ => {}
    }
    node.add_action(Action::ScrollIntoView);
    node
}

fn text_run(text: &InputText, field: Rect) -> Node {
    let mut node = Node::new(Kind::TextRun);
    let (left, right) = (text.characters.first().map_or(0.0, |c| c.1), text.characters.last().map_or(0.0, |c| c.1 + c.2));
    node.set_bounds(Rect { x0: field.x0 + f64::from(left), x1: field.x0 + f64::from(right), ..field });
    node.set_value(text.text.clone());
    node.set_text_direction(TextDirection::LeftToRight);
    let ends = text.characters.iter().skip(1).map(|c| c.0).chain([text.text.len()]);
    node.set_character_lengths(text.characters.iter().zip(ends).map(|(c, end)| (end - c.0) as u8).collect::<Vec<_>>());
    node.set_character_positions(text.characters.iter().map(|c| c.1 - left).collect::<Vec<_>>());
    node.set_character_widths(text.characters.iter().map(|c| c.2).collect::<Vec<_>>());
    let gap = |i: usize| text.text[text.characters[i].0..].starts_with(' ');
    let words = (0..text.characters.len()).filter(|i| !gap(*i) && (*i == 0 || gap(*i - 1)));
    node.set_word_starts(words.filter_map(|i| u8::try_from(i).ok()).collect::<Vec<_>>());
    node
}
