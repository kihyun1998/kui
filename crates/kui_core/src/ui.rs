use std::{collections::BTreeMap, mem, ops::Range, rc::Rc};

use crate::{
    edit::{Edit, Editor, floor_boundary},
    scene::{ATLAS_SIZE, Color, Frame, Rect, Scene},
    scroll::{ScrollState, ScrollStep, Scroller, bar_strip},
    spring::Spring,
    state::{self, Cell, Cx},
    text::{PHASES, ROUNDING_SLACK, Text},
    theme::Theme,
    view::{self, Align, Axis, Element, Flex, Kind, Placement, Render, View},
};

pub type NodeId = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Text,
    Button,
    Input,
    /// An area that scrolls. What is inside names it as `container`.
    Scroll,
    /// A layer above the window. What is inside names it as `container`.
    Layer,
    /// A layer that blocks the rest of the window, whose `rect` is the whole window.
    Modal,
}

/// One item for a screen reader, in reading order.
#[derive(Clone, PartialEq, Debug)]
pub struct Semantics {
    pub id: NodeId,
    pub role: Role,
    pub label: String,
    pub rect: Rect,
    /// Text size in logical pixels, or 0 for a button.
    pub font_size: f32,
    /// What an input holds.
    pub value: String,
    pub placeholder: String,
    /// The scrolling area or layer it is in.
    pub container: Option<NodeId>,
    /// Whether a modal layer keeps the pointer and the keyboard away from it.
    pub inert: bool,
    /// For [`Role::Scroll`] only.
    pub scroll: ScrollState,
}

/// The mouse cursor for what is under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    Default,
    Pointer,
    Text,
}

/// The state of an input that a platform's own text field edits. Positions are byte offsets.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Editing {
    pub text: String,
    /// From the end that stays put to the caret, which can come first.
    pub selection: Range<usize>,
    pub composing: Option<Range<usize>>,
    /// How far the field has scrolled sideways.
    pub scroll: f32,
}

impl Semantics {
    fn new(id: NodeId, role: Role, label: String, rect: Rect, font_size: f32) -> Self {
        Self { id, role, label, rect, font_size, value: String::new(), placeholder: String::new(), container: None, inert: false, scroll: ScrollState::default() }
    }
}

struct Node {
    parent: Option<NodeId>,
    key: Option<String>,
    content: Content,
    children: Vec<NodeId>,
    rect: Rect,
    hover: Spring,
    press: Spring,
}

enum Content {
    Text { view: view::Text, lines: Vec<String> },
    Flex(Flex),
    Input { view: view::Input, editor: Editor, scroll: f32, native: bool },
    Themed(Rc<Theme>),
    Scroll { view: view::Scroll, scroller: Scroller },
    List { view: view::List, scroller: Scroller, first: usize, changed: bool },
    Layer(view::Layer),
    Component { kind: std::any::TypeId, render: Render, cells: Vec<Cell> },
}

#[derive(Clone, Copy)]
struct Room {
    most: [f32; 2],
    exact: [bool; 2],
    size_only: bool,
}

impl Room {
    fn up_to(most: [f32; 2]) -> Self {
        Self { most, exact: [false; 2], size_only: false }
    }

    fn fit(self, size: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|d| if self.exact[d] { self.most[d] } else { size[d] })
    }

    fn scrolling_height(self, set: Option<f32>, window: f32, content: f32) -> f32 {
        let most = if self.most[1].is_finite() { self.most[1] } else { window };
        let most = set.unwrap_or(most).min(most);
        if self.exact[1] { most } else { most.min(content) }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Claim {
    Fixed,
    Shrinks,
    Shares(Share),
}

#[derive(Clone, Copy, PartialEq)]
struct Share {
    weight: f32,
    most: f32,
    takes_all: bool,
}

const LINE_HEIGHT: f32 = 1.5;
const BASELINE: f32 = 0.36;
const INPUT_WIDTH: f32 = 280.0;
const INPUT_FONT: f32 = 16.0;
const INPUT_HEIGHT: f32 = 44.0;
const INPUT_PADDING: f32 = 14.0;
const CARET_WIDTH: f32 = 2.0;
const BLINK: f64 = 0.53;
const SPARE_ROWS: usize = 2;
const LAYER_GAP: f32 = 6.0;
const WINDOW_MARGIN: f32 = 8.0;
const CORNER_MARGIN: f32 = 20.0;
const BACKDROP: f32 = 0.45;

/// A running screen. A platform feeds it input, asks for frames and draws them.
pub struct Ui {
    nodes: BTreeMap<NodeId, Node>,
    root: NodeId,
    text: Text,
    scene: Scene,
    width: f32,
    height: f32,
    scale: f32,
    last_time: Option<f64>,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    focused: Option<NodeId>,
    focus_ring: bool,
    active: bool,
    caret_since: Option<f64>,
    caret_shown: bool,
    stale: bool,
    animating: bool,
    pointer: Option<(f32, f32)>,
    /// The scrollbar being dragged, and where in its thumb the pointer holds it.
    dragged: Option<(NodeId, f32)>,
    /// From the lowest to the highest, as of the last layout.
    layers: Vec<NodeId>,
    /// The open modal layers, each with what had the keyboard before it.
    modals: Vec<(NodeId, Option<NodeId>)>,
    focus_moved: bool,
}

thread_local! {
    static NEXT_ID: std::cell::Cell<NodeId> = const { std::cell::Cell::new(1) };
}

fn next_id() -> NodeId {
    NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

impl Ui {
    /// Builds the first screen. Earlier fonts are tried first for each character.
    pub fn new(root: impl View, fonts: Vec<Vec<u8>>) -> Self {
        let mut ui = Self {
            nodes: BTreeMap::new(),
            root: 0,
            text: Text::new(fonts),
            scene: Scene::default(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            last_time: None,
            hovered: None,
            pressed: None,
            focused: None,
            focus_ring: false,
            active: true,
            caret_since: None,
            caret_shown: false,
            stale: true,
            animating: false,
            pointer: None,
            dragged: None,
            layers: Vec::new(),
            modals: Vec::new(),
            focus_moved: false,
        };
        ui.root = ui.mount(root.into_element(), None);
        ui
    }

    /// Sets the window size in logical pixels and the physical pixels in each.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        (self.width, self.height, self.scale) = (width, height, scale);
        self.stale = true;
    }

    pub fn needs_frame(&self) -> bool {
        self.stale || self.animating || state::dirty().iter().any(|scope| self.nodes.contains_key(scope))
    }

    /// When a caret must blink next, in the same seconds [`frame`](Self::frame) takes.
    pub fn wake_at(&self) -> Option<f64> {
        self.caret_since.map(|since| since + BLINK)
    }

    /// Tells whether the window has the keyboard. Without it no caret is drawn.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.restart_caret();
    }

    /// Asks for the whole glyph atlas again, for a backend that lost its texture.
    pub fn restore_atlas(&mut self) {
        self.text.mark_all_dirty();
        self.stale = true;
    }

    /// Runs changed components, lays out, advances animations to `now` seconds and returns what to draw.
    pub fn frame(&mut self, now: f64) -> Frame<'_> {
        self.run_changed();
        let root = self.root;
        self.measure(root, Room::up_to([self.width, self.height]));
        self.layers.clear();
        self.place(root, 0.0, 0.0);
        self.follow_modals();
        if let (Some((x, y)), None) = (self.pointer, self.dragged) {
            self.hovered = self.target_at(x, y);
        }
        let dt = self.last_time.map_or(0.0, |last| (now - last).clamp(0.0, 0.05) as f32);
        self.animate(dt);
        self.last_time = self.animating.then_some(now);
        self.blink(now);
        let theme = self.window_theme();
        for _attempt in 0..2 {
            let epoch = self.text.atlas_epoch;
            self.scene.clear();
            self.paint(root, &theme);
            for id in self.layers.clone() {
                self.paint_layer(id);
            }
            if epoch == self.text.atlas_epoch {
                break;
            }
        }
        self.stale = false;
        Frame { quads: &self.scene.quads, background: theme.background, atlas_dirty: self.text.take_dirty(), atlas: &self.text.atlas }
    }

    fn window_theme(&self) -> Rc<Theme> {
        let (mut id, mut theme) = (self.root, Rc::default());
        loop {
            let node = &self.nodes[&id];
            match &node.content {
                Content::Themed(own) => theme = own.clone(),
                Content::Component { .. } => {}
                _ => return theme,
            }
            let Some(child) = node.children.first() else { return theme };
            id = *child;
        }
    }

    fn blink(&mut self, now: f64) {
        let typing = self.active && self.focused.is_some_and(|id| self.is_input(id));
        if !typing {
            (self.caret_since, self.caret_shown) = (None, false);
            return;
        }
        match self.caret_since {
            Some(since) if now < since + BLINK => {}
            Some(_) => (self.caret_since, self.caret_shown) = (Some(now), !self.caret_shown),
            None => (self.caret_since, self.caret_shown) = (Some(now), true),
        }
    }

    fn restart_caret(&mut self) {
        self.caret_since = None;
        self.stale = true;
    }

    fn is_input(&self, id: NodeId) -> bool {
        matches!(self.nodes.get(&id), Some(Node { content: Content::Input { .. }, .. }))
    }

    fn depth(&self, mut id: NodeId) -> usize {
        let mut depth = 0;
        while let Some(parent) = self.nodes[&id].parent {
            depth += 1;
            id = parent;
        }
        depth
    }

    fn run_changed(&mut self) {
        let mut scopes: Vec<_> = state::dirty().into_iter().filter(|s| self.nodes.contains_key(s)).collect();
        scopes.sort_by_key(|s| self.depth(*s));
        for scope in scopes {
            if self.nodes.contains_key(&scope) && state::clear_dirty(scope) {
                self.run(scope);
            }
        }
    }

    fn run(&mut self, id: NodeId) {
        let node = self.nodes.get_mut(&id).expect("a running component is mounted");
        let Content::Component { render, cells, .. } = &mut node.content else { return };
        let render = render.clone();
        let mut cx = Cx { scope: id, cells: mem::take(cells), seen: Vec::new() };
        let element = render(&mut cx);
        if let Some(Node { content: Content::Component { cells, .. }, .. }) = self.nodes.get_mut(&id) {
            *cells = cx.cells;
        }
        self.reconcile(id, vec![element]);
    }

    fn mount(&mut self, element: Element, parent: Option<NodeId>) -> NodeId {
        let id = next_id();
        let (content, children, runs) = match element.kind {
            Kind::Text(view) => (Content::Text { view, lines: Vec::new() }, Vec::new(), false),
            Kind::Flex(mut flex) => {
                let children = mem::take(&mut flex.children);
                (Content::Flex(flex), children, false)
            }
            Kind::Input(view) => {
                let editor = Editor::new(&view.value);
                (Content::Input { view, editor, scroll: 0.0, native: false }, Vec::new(), false)
            }
            Kind::Themed(theme, child) => (Content::Themed(theme), vec![*child], false),
            Kind::Scroll(mut view) => {
                let child = view.child.take().into_iter().map(|c| *c).collect();
                (Content::Scroll { view, scroller: Scroller::default() }, child, false)
            }
            Kind::List(view) => (Content::List { view, scroller: Scroller::default(), first: 0, changed: false }, Vec::new(), false),
            Kind::Layer(mut view) => {
                let child = view.child.take().into_iter().map(|c| *c).collect();
                (Content::Layer(view), child, false)
            }
            Kind::Component(kind, render) => (Content::Component { kind, render, cells: Vec::new() }, Vec::new(), true),
        };
        let node = Node {
            parent,
            key: element.key,
            content,
            children: Vec::new(),
            rect: Rect::default(),
            hover: Spring::default(),
            press: Spring::default(),
        };
        self.nodes.insert(id, node);
        if runs {
            self.run(id);
        } else {
            let children = children.into_iter().map(|c| self.mount(c, Some(id))).collect();
            self.nodes.get_mut(&id).expect("just inserted").children = children;
        }
        id
    }

    fn unmount(&mut self, id: NodeId) {
        let Some(node) = self.nodes.remove(&id) else { return };
        for child in node.children {
            self.unmount(child);
        }
        for slot in [&mut self.hovered, &mut self.pressed, &mut self.focused] {
            if *slot == Some(id) {
                *slot = None;
            }
        }
        self.layers.retain(|l| *l != id);
        self.dragged = self.dragged.filter(|(d, _)| *d != id);
        if let Content::Component { cells, .. } = node.content {
            state::clear_dirty(id);
            state::release(cells);
        }
    }

    fn matches(&self, id: NodeId, element: &Element) -> bool {
        let node = &self.nodes[&id];
        node.key == element.key
            && match (&node.content, &element.kind) {
                (Content::Text { .. }, Kind::Text(_)) | (Content::Input { .. }, Kind::Input(_)) | (Content::Themed(_), Kind::Themed(..)) => true,
                (Content::Scroll { .. }, Kind::Scroll(_)) | (Content::List { .. }, Kind::List(_)) => true,
                (Content::Layer(old), Kind::Layer(new)) => old.modal == new.modal,
                (Content::Flex(old), Kind::Flex(new)) => old.press.is_some() == new.press.is_some(),
                (Content::Component { kind: old, .. }, Kind::Component(new, _)) => old == new,
                _ => false,
            }
    }

    fn reconcile(&mut self, parent: NodeId, elements: Vec<Element>) {
        let mut old: Vec<Option<NodeId>> = mem::take(&mut self.nodes.get_mut(&parent).expect("mounted").children).into_iter().map(Some).collect();
        let mut children = Vec::with_capacity(elements.len());
        for (at, element) in elements.into_iter().enumerate() {
            let found = if element.key.is_some() {
                old.iter().position(|o| o.is_some_and(|id| self.matches(id, &element)))
            } else {
                (at < old.len() && old[at].is_some_and(|id| self.matches(id, &element))).then_some(at)
            };
            children.push(match found.and_then(|i| old[i].take()) {
                Some(id) => {
                    self.update(id, element);
                    id
                }
                None => self.mount(element, Some(parent)),
            });
        }
        for id in old.into_iter().flatten() {
            self.unmount(id);
        }
        self.nodes.get_mut(&parent).expect("mounted").children = children;
    }

    fn update(&mut self, id: NodeId, element: Element) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        match (&mut node.content, element.kind) {
            (Content::Text { view, .. }, Kind::Text(new)) => *view = new,
            (Content::Flex(flex), Kind::Flex(mut new)) => {
                let children = mem::take(&mut new.children);
                *flex = new;
                self.reconcile(id, children);
            }
            (Content::Input { view, editor, .. }, Kind::Input(new)) => {
                if new.on_change.is_none() && new.value != view.value {
                    editor.replace_text(&new.value);
                }
                *view = new;
            }
            (Content::Themed(theme), Kind::Themed(new, child)) => {
                *theme = new;
                self.reconcile(id, vec![*child]);
            }
            (Content::Scroll { view, .. }, Kind::Scroll(mut new)) => {
                let child = new.child.take().into_iter().map(|c| *c).collect();
                *view = new;
                self.reconcile(id, child);
            }
            (Content::List { view, changed, .. }, Kind::List(new)) => (*view, *changed) = (new, true),
            (Content::Layer(layer), Kind::Layer(mut new)) => {
                let child = new.child.take().into_iter().map(|c| *c).collect();
                *layer = new;
                self.reconcile(id, child);
            }
            (Content::Component { render, .. }, Kind::Component(_, new)) => {
                *render = new;
                state::clear_dirty(id);
                self.run(id);
            }
            _ => unreachable!("`matches` compared the kinds"),
        }
    }

    /// Whether a view takes no space where it is written.
    fn floats(&self, id: NodeId) -> bool {
        let node = &self.nodes[&id];
        match node.content {
            Content::Layer(_) => true,
            Content::Component { .. } | Content::Themed(_) => !node.children.is_empty() && node.children.iter().all(|c| self.floats(*c)),
            _ => false,
        }
    }

    fn claim(&self, id: NodeId, along: Axis) -> Claim {
        let node = &self.nodes[&id];
        let grown = |weight: f32, most: f32| if weight > 0.0 { Claim::Shares(Share { weight, most, takes_all: true }) } else { Claim::Shrinks };
        let scrolls = |height: Option<f32>| match height {
            Some(_) if along == Axis::Column => Claim::Shrinks,
            _ => Claim::Shares(Share { weight: 1.0, most: f32::INFINITY, takes_all: false }),
        };
        match &node.content {
            Content::Text { view, .. } => grown(view.grow, f32::INFINITY),
            Content::Input { view: view::Input { width: Some(_), .. }, .. } | Content::Flex(Flex { width: Some(_), .. }) if along == Axis::Row => Claim::Fixed,
            Content::Input { view, .. } => grown(view.grow, f32::INFINITY),
            Content::Flex(flex) => {
                let share = if flex.grow > 0.0 { flex.grow } else { f32::from(u8::from(flex.fill)) };
                let most = if along == Axis::Row { flex.max_width } else { f32::INFINITY };
                let fixed = || flex.press.is_some() || node.children.iter().all(|c| self.claim(*c, along) == Claim::Fixed);
                if share <= 0.0 && fixed() { Claim::Fixed } else { grown(share, most) }
            }
            Content::Scroll { view, .. } => scrolls(view.height),
            Content::List { view, .. } => scrolls(view.height),
            Content::Component { .. } | Content::Themed(_) => node.children.first().map_or(Claim::Fixed, |c| self.claim(*c, along)),
            Content::Layer(_) => Claim::Fixed,
        }
    }

    /// Builds the rows in view and drops the others.
    fn measure_list(&mut self, id: NodeId, room: Room) -> [f32; 2] {
        let (max_w, window) = (room.most[0], self.height);
        let children = self.nodes[&id].children.clone();
        let Some(Node { content: Content::List { view, scroller, first, changed }, .. }) = self.nodes.get_mut(&id) else { return [0.0; 2] };
        let (step, total) = (f64::from(view.row_height), f64::from(view.row_height) * view.count as f64);
        let height = room.scrolling_height(view.height, window, total as f32);
        if room.size_only {
            return [max_w, height];
        }
        scroller.fit(height, total);
        let top = (scroller.state.offset / step) as usize;
        let rows = top.saturating_sub(SPARE_ROWS)..(top + (f64::from(height) / step).ceil() as usize + 1 + SPARE_ROWS).min(view.count);
        let (old, row, row_height) = (*first..*first + children.len(), view.row.clone(), view.row_height);
        let changed = mem::take(changed);
        *first = rows.start;
        if changed || rows != old {
            let mut next = Vec::with_capacity(rows.len());
            for i in rows.clone() {
                next.push(if old.contains(&i) { children[i - old.start] } else { self.mount(row(i), Some(id)) });
            }
            for (i, child) in old.zip(children) {
                if !rows.contains(&i) {
                    self.unmount(child);
                }
            }
            self.nodes.get_mut(&id).expect("mounted").children = next;
            if changed {
                self.reconcile(id, rows.map(|i| row(i)).collect());
            }
        }
        for child in self.nodes[&id].children.clone() {
            self.measure(child, Room::up_to([max_w, row_height]));
        }
        [max_w, height]
    }

    fn share_out(&mut self, flow: &[(NodeId, Claim)], main: usize, gap: f32, inner: Room) -> [f32; 2] {
        let mut content = [0.0; 2];
        content[main] = gap * flow.len().saturating_sub(1) as f32;
        let offer = |most: f32, takes_all: bool| {
            let mut offer = inner;
            (offer.most[main], offer.exact[main]) = (most, takes_all && most.is_finite());
            offer
        };
        for claim in [Claim::Fixed, Claim::Shrinks] {
            for (child, _) in flow.iter().filter(|(_, c)| *c == claim) {
                let size = self.measure(*child, offer((inner.most[main] - content[main]).max(0.0), false));
                content[main] += size[main];
                content[1 - main] = content[1 - main].max(size[1 - main]);
            }
        }

        let mut sharing: Vec<_> = flow.iter().filter_map(|(child, c)| if let Claim::Shares(share) = c { Some((*child, *share)) } else { None }).collect();
        if sharing.len() > 1 {
            let left = (inner.most[main] - content[main]).max(0.0);
            for (child, share) in sharing.iter_mut().filter(|(_, s)| !s.takes_all) {
                share.most = self.measure(*child, Room { size_only: true, ..offer(left, false) })[main];
            }
            sharing.sort_by(|(_, a), (_, b)| (a.most / a.weight).total_cmp(&(b.most / b.weight)));
        }
        let endless = inner.size_only && inner.most[main].is_infinite();
        let (mut per_weight, mut weights) = (0f32, 0.0);
        for (i, (child, share)) in sharing.iter().enumerate() {
            let left = (inner.most[main] - content[main]).max(0.0);
            let part = share.weight / sharing[i..].iter().map(|(_, s)| s.weight).sum::<f32>();
            let size = self.measure(*child, offer(left * part, share.takes_all));
            if endless && share.takes_all {
                per_weight = per_weight.max(size[main] / share.weight);
                weights += share.weight;
            } else {
                content[main] += size[main];
            }
            content[1 - main] = content[1 - main].max(size[1 - main]);
        }
        content[main] += per_weight * weights;
        content
    }

    fn measure_flex(&mut self, id: NodeId, mut room: Room) -> [f32; 2] {
        let node = &self.nodes[&id];
        let Content::Flex(flex) = &node.content else { return [0.0; 2] };
        let (axis, gap, padding, stretch, max_width) = (flex.axis, flex.gap, flex.padding, flex.stretch, flex.max_width);
        let (main, cross) = (axis as usize, 1 - axis as usize);
        if flex.fill {
            room.exact = room.most.map(f32::is_finite);
        }
        if let Some(width) = flex.width {
            (room.most[0], room.exact[0]) = (width, true);
        }
        room.most[0] = room.most[0].min(max_width);
        let (floating, flow): (Vec<NodeId>, Vec<NodeId>) = node.children.iter().copied().partition(|c| self.floats(*c));
        let flow: Vec<_> = flow.into_iter().map(|c| (c, self.claim(c, axis))).collect();

        let mut inner = Room { size_only: room.size_only, ..Room::up_to([0, 1].map(|d| (room.most[d] - 2.0 * padding[d]).max(0.0))) };
        for child in floating {
            self.measure(child, inner);
        }
        let outer = |content: [f32; 2]| {
            let [w, h] = room.fit([0, 1].map(|d| content[d] + 2.0 * padding[d]));
            [w.min(max_width), h]
        };
        if stretch && !room.exact[cross] {
            let natural = self.share_out(&flow, main, gap, Room { size_only: true, ..inner });
            if room.size_only && natural[cross] <= inner.most[cross] + ROUNDING_SLACK {
                return outer(natural);
            }
            let widest = if cross == 0 { (max_width - 2.0 * padding[0]).max(0.0) } else { f32::INFINITY };
            inner.most[cross] = natural[cross].min(widest);
        }
        inner.exact[cross] = stretch;
        outer(self.share_out(&flow, main, gap, inner))
    }

    fn measure(&mut self, id: NodeId, room: Room) -> [f32; 2] {
        let max_w = room.most[0];
        let children = self.nodes[&id].children.clone();
        let node = self.nodes.get_mut(&id).expect("mounted");
        let size = match &mut node.content {
            Content::Text { view, lines } => {
                *lines = self.text.wrap(&view.content, view.size, max_w);
                let width = lines.iter().map(|l| self.text.run(l, view.size).width).fold(0.0, f32::max);
                room.fit([width, lines.len() as f32 * view.size * LINE_HEIGHT])
            }
            Content::Input { view, editor, scroll, native } => {
                if view.on_change.is_some() && editor.composing.is_none() && editor.text != view.value {
                    editor.replace_text(&view.value);
                }
                let mut size = room.fit([INPUT_WIDTH.min(max_w), INPUT_HEIGHT]);
                size[0] = view.width.map_or(size[0], |w| w.min(max_w));
                if !*native && !room.size_only {
                    let run = self.text.run(&editor.text, INPUT_FONT);
                    let (room, caret) = ((size[0] - 2.0 * INPUT_PADDING - CARET_WIDTH).max(0.0), run.x_at(editor.caret));
                    *scroll = scroll.clamp((caret - room).max(0.0), caret).min((run.width - room).max(0.0));
                }
                size
            }
            Content::Component { .. } | Content::Themed(_) => {
                children.iter().map(|c| self.measure(*c, room)).fold([0f32; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])])
            }
            Content::Scroll { view, .. } => {
                let set = view.height;
                let inside = Room { most: [max_w, f32::INFINITY], exact: [room.exact[0], false], ..room };
                let [w, h] = children.first().map_or([0.0; 2], |c| self.measure(*c, inside));
                let height = room.scrolling_height(set, self.height, h);
                if let (false, Some(scroller)) = (room.size_only, self.scroller_mut(id)) {
                    scroller.fit(height, f64::from(h));
                }
                [room.fit([w, h])[0], height]
            }
            Content::List { .. } => self.measure_list(id, room),
            Content::Layer(_) if room.size_only => [0.0; 2],
            Content::Layer(_) => {
                let room = Room::up_to([self.width, self.height].map(|all| (all - 2.0 * WINDOW_MARGIN).max(0.0)));
                children.iter().for_each(|c| {
                    self.measure(*c, room);
                });
                [0.0; 2]
            }
            Content::Flex(_) => self.measure_flex(id, room),
        };
        let rect = &mut self.nodes.get_mut(&id).expect("mounted").rect;
        [rect.w, rect.h] = size;
        size
    }

    fn place(&mut self, id: NodeId, x: f32, y: f32) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        (node.rect.x, node.rect.y) = (x, y);
        let (rect, children) = (node.rect, node.children.clone());
        let flex = match &node.content {
            Content::Flex(flex) => flex,
            Content::Scroll { scroller, .. } => {
                let up = scroller.snapped(self.scale) as f32;
                children.into_iter().for_each(|c| self.place(c, x, y - up));
                return;
            }
            Content::List { view, scroller, first, .. } => {
                let (up, first, step) = (scroller.snapped(self.scale), *first, f64::from(view.row_height));
                for (i, child) in children.into_iter().enumerate() {
                    self.place(child, x, y + ((first + i) as f64 * step - up) as f32);
                }
                return;
            }
            Content::Layer(_) => return self.place_layer(id),
            _ => {
                children.into_iter().for_each(|c| self.place(c, x, y));
                return;
            }
        };
        let (axis, gap, main, cross, [px, py]) = (flex.axis, flex.gap, flex.main, flex.cross, flex.padding);
        let inner = rect.inset(px, py);
        let (floating, children): (Vec<_>, Vec<_>) = children.into_iter().partition(|c| self.floats(*c));
        let offset = |align: Align, space: f32| match align {
            Align::Start => 0.0,
            Align::Center => space / 2.0,
            Align::End => space,
        };
        let sizes: Vec<_> = children.iter().map(|c| (self.nodes[c].rect.w, self.nodes[c].rect.h)).collect();
        let used = sizes.iter().map(|s| if axis == Axis::Row { s.0 } else { s.1 }).sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
        let mut at = offset(main, if axis == Axis::Row { inner.w } else { inner.h } - used);
        for (child, (w, h)) in children.into_iter().zip(sizes) {
            match axis {
                Axis::Row => self.place(child, inner.x + at, inner.y + offset(cross, inner.h - h)),
                Axis::Column => self.place(child, inner.x + offset(cross, inner.w - w), inner.y + at),
            }
            at += gap + if axis == Axis::Row { w } else { h };
        }
        floating.into_iter().for_each(|c| self.place(c, x, y));
    }

    /// The nearest container around a layer that is more than a component.
    fn anchor(&self, id: NodeId) -> Rect {
        let mut parent = self.nodes[&id].parent;
        while let Some(node) = parent.map(|p| &self.nodes[&p]) {
            if !matches!(node.content, Content::Component { .. } | Content::Themed(_)) || node.parent.is_none() {
                return node.rect;
            }
            parent = node.parent;
        }
        Rect { w: self.width, h: self.height, ..Rect::default() }
    }

    fn place_layer(&mut self, id: NodeId) {
        let anchor = self.anchor(id);
        let node = &self.nodes[&id];
        let (Content::Layer(layer), Some(child)) = (&node.content, node.children.first().copied()) else { return };
        let Rect { w, h, .. } = self.nodes[&child].rect;
        let (over, under) = (anchor.y - LAYER_GAP - h, anchor.y + anchor.h + LAYER_GAP);
        let fits_over = over >= WINDOW_MARGIN;
        let fits_under = under + h <= self.height - WINDOW_MARGIN;
        let (x, y) = match layer.placement {
            Placement::Center => ((self.width - w) / 2.0, (self.height - h) / 2.0),
            Placement::Below => (anchor.x, if fits_under || !fits_over { under } else { over }),
            Placement::Above => (anchor.x, if fits_over || !fits_under { over } else { under }),
            Placement::Corner => (self.width - w - CORNER_MARGIN, self.height - h - CORNER_MARGIN),
        };
        let keep = |at: f32, size: f32, all: f32| at.min(all - WINDOW_MARGIN - size).max(WINDOW_MARGIN);
        let (x, y) = (keep(x, w, self.width), keep(y, h, self.height));
        self.nodes.get_mut(&id).expect("mounted").rect = Rect { x, y, w, h };
        self.layers.push(id);
        self.place(child, x, y);
    }

    fn is_modal(&self, id: NodeId) -> bool {
        matches!(self.nodes.get(&id), Some(Node { content: Content::Layer(view::Layer { modal: true, .. }), .. }))
    }

    /// Moves the keyboard into a modal layer that opened, and back when it closed.
    fn follow_modals(&mut self) {
        let mut back = None;
        while let Some((_, before)) = self.modals.pop_if(|(id, _)| !self.layers.contains(id)) {
            back = Some(before);
        }
        if let Some(before) = back {
            self.move_focus_to(before);
        }
        for id in self.layers.clone() {
            if self.is_modal(id) && !self.modals.iter().any(|(m, _)| *m == id) {
                self.modals.push((id, self.focused));
                let first = self.stops().first().copied();
                self.move_focus_to(first);
            }
        }
    }

    fn move_focus_to(&mut self, id: Option<NodeId>) {
        self.set_focus(id, self.focus_ring);
        self.focus_moved = true;
    }

    /// Where kui moved the keyboard by itself since the last call, for a platform with its own focus.
    pub fn take_focus_move(&mut self) -> Option<Option<NodeId>> {
        mem::take(&mut self.focus_moved).then_some(self.focused)
    }

    fn animate(&mut self, dt: f32) {
        self.animating = false;
        for (id, node) in &mut self.nodes {
            node.hover.target = f32::from(u8::from(self.hovered == Some(*id)));
            let pressed = match node.content {
                Content::Input { .. } => self.focused == Some(*id),
                Content::Layer(_) => true,
                _ => self.pressed == Some(*id) && self.hovered == Some(*id),
            };
            if let Content::Scroll { scroller, .. } | Content::List { scroller, .. } = &mut node.content {
                self.animating |= scroller.animate(dt);
            }
            node.press.target = f32::from(u8::from(pressed));
            self.animating |= node.hover.step(dt);
            self.animating |= node.press.step(dt);
        }
    }

    fn paint(&mut self, id: NodeId, theme: &Rc<Theme>) {
        let node = &self.nodes[&id];
        let (rect, hover, press) = (node.rect, node.hover.value, node.press.value);
        let mut inner = theme.clone();
        let mut clip = None;
        match &node.content {
            Content::Component { .. } => {}
            Content::Layer(_) => return,
            Content::Scroll { .. } | Content::List { .. } => clip = Some(self.scene.narrow(snap(rect, self.scale))),
            Content::Themed(own) => inner = own.clone(),
            Content::Text { view, lines } => {
                let step = view.size * LINE_HEIGHT;
                let ink = view.color.color(theme);
                for (i, line) in lines.iter().enumerate() {
                    let top = rect.y + step * i as f32;
                    if !self.scene.shows(top - step, top + 2.0 * step) {
                        continue;
                    }
                    paint_line(&mut self.text, &mut self.scene, self.scale, line, view.size, ink, rect.x, rect.y + step * (i as f32 + 0.5));
                }
            }
            Content::Input { .. } => self.paint_input(id, theme),
            Content::Flex(flex) => {
                let (radius, mut fill) = (flex.radius.size(theme), flex.background.color(theme));
                let mut body = snap(rect, self.scale);
                if flex.press.is_some() {
                    if self.focused == Some(id) && self.focus_ring {
                        self.scene.rect(body.inset(-3.0, -3.0), radius + 3.0, theme.accent.alpha(0.45));
                    }
                    body = body.inset(press * 2.0, press * 1.2);
                    self.scene.shadow(Rect { y: body.y + 2.0 + hover * 2.0, ..body }, radius, 5.0 + hover * 6.0, theme.shadow.alpha(0.14 + hover * 0.08));
                    fill = fill.mix(theme.text.alpha(fill.0[3]), hover * 0.06 + press * 0.06);
                }
                if let Some(border) = flex.border {
                    self.scene.rect(body, radius, border.color(theme));
                    self.scene.rect(body.inset(1.0, 1.0), (radius - 1.0).max(0.0), fill);
                } else if fill.0[3] > 0.0 {
                    self.scene.rect(body, radius, fill);
                }
            }
        }
        for child in self.nodes[&id].children.clone() {
            self.paint(child, &inner);
        }
        let Some(clip) = clip else { return };
        if let Some(thumb) = self.scroller(id).and_then(|s| s.thumb(rect)) {
            let held = self.dragged.is_some_and(|(d, _)| d == id) || self.pointer.is_some_and(|(x, y)| bar_strip(rect).contains(x, y));
            self.scene.rect(snap(thumb, self.scale), thumb.w / 2.0, theme.muted.alpha(if held { 0.7 } else { 0.4 }));
        }
        self.scene.clip = clip;
    }

    fn paint_layer(&mut self, id: NodeId) {
        let mut theme = None;
        let mut above = self.nodes[&id].parent;
        while let (None, Some(node)) = (&theme, above.map(|p| &self.nodes[&p])) {
            if let Content::Themed(own) = &node.content {
                theme = Some(own.clone());
            }
            above = node.parent;
        }
        let theme = theme.unwrap_or_default();
        self.scene.begin_layer(self.nodes[&id].press.value.clamp(0.0, 1.0));
        if self.is_modal(id) {
            self.scene.rect(self.window(), 0.0, theme.shadow.alpha(BACKDROP));
        }
        for child in self.nodes[&id].children.clone() {
            self.paint(child, &theme);
        }
        self.scene.begin_layer(1.0);
    }

    fn window(&self) -> Rect {
        Rect { x: 0.0, y: 0.0, w: self.width, h: self.height }
    }

    fn scroller(&self, id: NodeId) -> Option<&Scroller> {
        match &self.nodes.get(&id)?.content {
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => Some(scroller),
            _ => None,
        }
    }

    fn scroller_mut(&mut self, id: NodeId) -> Option<&mut Scroller> {
        match &mut self.nodes.get_mut(&id)?.content {
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => Some(scroller),
            _ => None,
        }
    }

    /// Scrolling areas under a point that are not blocked, from the innermost out.
    fn scrollers_at(&self, x: f32, y: f32) -> Vec<NodeId> {
        fn find(ui: &Ui, id: NodeId, x: f32, y: f32, out: &mut Vec<NodeId>) {
            let node = &ui.nodes[&id];
            let own = ui.scroller(id).is_some();
            if matches!(node.content, Content::Layer(_)) || own && !node.rect.contains(x, y) {
                return;
            }
            node.children.iter().for_each(|c| find(ui, *c, x, y, out));
            if own {
                out.push(id);
            }
        }
        let mut out = Vec::new();
        match self.surface_at(x, y) {
            Some(root) if root == self.root => find(self, root, x, y, &mut out),
            Some(layer) => self.nodes[&layer].children.iter().for_each(|c| find(self, *c, x, y, &mut out)),
            None => {}
        }
        out
    }

    /// Scrolls what is under the pointer. `smooth` is for a wheel that moves in steps.
    pub fn scroll_by(&mut self, x: f32, y: f32, delta: f32, smooth: bool) {
        for id in self.scrollers_at(x, y) {
            if self.scroller_mut(id).is_some_and(|s| s.by(f64::from(delta), smooth)) {
                self.stale = true;
                return;
            }
        }
    }

    /// Scrolls the area around the focused view, or else the one under the pointer.
    pub fn scroll_step(&mut self, step: ScrollStep) {
        let around = self.focused.into_iter().flat_map(|id| self.scrollers_around(id));
        let under = self.pointer.into_iter().flat_map(|(x, y)| self.scrollers_at(x, y));
        for id in around.chain(under).collect::<Vec<_>>() {
            if self.scroller_mut(id).is_some_and(|s| s.step(step)) {
                self.stale = true;
                return;
            }
        }
    }

    fn scrollers_around(&self, id: NodeId) -> Vec<NodeId> {
        std::iter::successors(self.nodes[&id].parent, |p| self.nodes[p].parent).filter(|p| self.scroller(*p).is_some()).collect()
    }

    /// Takes the position of an area that the platform scrolls by itself.
    pub fn set_scroll(&mut self, id: NodeId, offset: f64) {
        if let Some(scroller) = self.scroller_mut(id) {
            scroller.follow(offset);
            self.stale = true;
        }
    }

    /// The areas kui scrolled by itself since the last call, for a platform that also scrolls them.
    pub fn take_scroll_moves(&mut self) -> Vec<(NodeId, f64)> {
        let moved = |(id, node): (&NodeId, &mut Node)| match &mut node.content {
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => mem::take(&mut scroller.moved).then_some((*id, scroller.state.offset)),
            _ => None,
        };
        self.nodes.iter_mut().filter_map(moved).collect()
    }

    /// Takes hold of a scrollbar under the pointer. Moving the pointer then drags it until it is released.
    pub fn grab_scrollbar(&mut self, x: f32, y: f32) -> bool {
        let found = self.scrollers_at(x, y).into_iter().find(|id| bar_strip(self.nodes[id].rect).contains(x, y));
        let Some((id, thumb)) = found.and_then(|id| Some((id, self.scroller(id)?.thumb(self.nodes[&id].rect)?))) else { return false };
        let inside = y >= thumb.y && y < thumb.y + thumb.h;
        self.dragged = Some((id, if inside { y - thumb.y } else { thumb.h / 2.0 }));
        self.pointer_moved(x, y);
        true
    }

    fn reveal(&mut self, id: NodeId) {
        let target = self.nodes[&id].rect;
        for area in self.scrollers_around(id) {
            let y = self.nodes[&area].rect.y;
            if let Some(scroller) = self.scroller_mut(area) {
                let top = f64::from(target.y - y) + scroller.state.offset;
                scroller.reveal(top, top + f64::from(target.h));
            }
        }
        self.stale = true;
    }

    /// Runs the dismiss action of the highest layer that has one. Returns `false` when there is none.
    pub fn dismiss(&mut self) -> bool {
        for id in self.layers.iter().rev() {
            let Content::Layer(layer) = &self.nodes[id].content else { continue };
            if let Some(action) = layer.on_dismiss.clone() {
                action();
                return true;
            }
            if layer.modal {
                break;
            }
        }
        false
    }

    /// Dismisses the highest layer that can be, if the press is outside it. Returns whether the press is used up.
    pub fn dismiss_at(&mut self, x: f32, y: f32) -> bool {
        for id in self.layers.iter().rev() {
            let node = &self.nodes[id];
            let Content::Layer(layer) = &node.content else { continue };
            if node.rect.contains(x, y) {
                return false;
            }
            if layer.on_dismiss.is_some() {
                return self.dismiss();
            }
            if layer.modal {
                return true;
            }
        }
        false
    }

    fn paint_input(&mut self, id: NodeId, theme: &Theme) {
        let node = &self.nodes[&id];
        let Content::Input { view, editor, scroll, .. } = &node.content else { return };
        let (body, focus, radius) = (snap(node.rect, self.scale), node.press.value, theme.control_radius);
        if focus > 0.0 {
            let ring = 3.0 * focus;
            self.scene.rect(body.inset(-ring, -ring), radius + ring, theme.accent.alpha(0.28 * focus.min(1.0)));
        }
        let edge = theme.border.mix(theme.muted, node.hover.value * 0.4).mix(theme.accent, focus.clamp(0.0, 1.0));
        self.scene.rect(body, radius, edge);
        self.scene.rect(body.inset(1.0, 1.0), radius - 1.0, theme.surface);

        let area = body.inset(INPUT_PADDING, 0.0);
        let (x, middle) = (area.x - scroll, body.y + body.h / 2.0);
        let clip = self.scene.narrow(Rect { w: area.w + CARET_WIDTH, ..area });
        let run = self.text.run(&editor.text, INPUT_FONT);
        let span = |r: &Range<usize>| (x + run.x_at(r.start), run.x_at(r.end) - run.x_at(r.start));
        let selection = editor.selection();
        let focused = self.focused == Some(id);
        if focused && !selection.is_empty() {
            let (x, w) = span(&selection);
            self.scene.rect(Rect { x, y: middle - 12.0, w, h: 24.0 }, 0.0, theme.accent.alpha(0.3));
        }
        let (shown, ink) = if editor.text.is_empty() { (&view.placeholder, theme.muted) } else { (&editor.text, theme.text) };
        paint_line(&mut self.text, &mut self.scene, self.scale, shown, INPUT_FONT, ink, x, middle);
        if let Some(composing) = &editor.composing {
            let (x, w) = span(composing);
            self.scene.rect(Rect { x, y: middle + 11.0, w, h: 1.5 }, 0.0, theme.text);
        }
        if focused && self.caret_shown && selection.is_empty() {
            self.scene.rect(Rect { x: x + run.x_at(editor.caret), y: middle - 11.0, w: CARET_WIDTH, h: 22.0 }, 0.0, theme.accent);
        }
        self.scene.clip = clip;
    }

    /// The layer that takes the pointer at a point, or the root. `None` where a modal layer blocks it.
    fn surface_at(&self, x: f32, y: f32) -> Option<NodeId> {
        for id in self.layers.iter().rev() {
            if self.nodes[id].rect.contains(x, y) {
                return Some(*id);
            }
            if self.is_modal(*id) {
                return None;
            }
        }
        Some(self.root)
    }

    fn target_at(&self, x: f32, y: f32) -> Option<NodeId> {
        fn find(ui: &Ui, id: NodeId, x: f32, y: f32) -> Option<NodeId> {
            let node = &ui.nodes[&id];
            let hidden = match node.content {
                Content::Layer(_) => true,
                Content::Scroll { .. } | Content::List { .. } => !node.rect.contains(x, y),
                _ => false,
            };
            if hidden {
                return None;
            }
            node.children.iter().rev().find_map(|c| find(ui, *c, x, y)).or_else(|| (is_focusable(node) && node.rect.contains(x, y)).then_some(id))
        }
        match self.surface_at(x, y)? {
            root if root == self.root => find(self, root, x, y),
            layer => self.nodes[&layer].children.iter().find_map(|c| find(self, *c, x, y)),
        }
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        if let Some((id, held)) = self.dragged {
            let area = self.nodes[&id].rect;
            if let Some(scroller) = self.scroller_mut(id) {
                scroller.drag_thumb_to(area, y - held);
            }
            self.stale = true;
            return;
        }
        let hovered = self.target_at(x, y);
        self.stale |= hovered != self.hovered;
        self.hovered = hovered;
    }

    pub fn pointer_left(&mut self) {
        self.stale |= self.hovered.is_some() || self.pressed.is_some() || self.dragged.is_some();
        (self.pointer, self.dragged) = (None, None);
        (self.hovered, self.pressed) = (None, None);
    }

    pub fn pointer_pressed(&mut self, x: f32, y: f32) {
        self.pointer_moved(x, y);
        self.pressed = self.hovered.filter(|id| is_button(&self.nodes[id]));
        self.stale |= self.pressed.is_some();
    }

    /// Returns the button that was clicked. The platform decides whether to [`activate`](Self::activate) it.
    pub fn pointer_released(&mut self, x: f32, y: f32) -> Option<NodeId> {
        self.stale |= self.dragged.take().is_some();
        self.pointer_moved(x, y);
        let pressed = self.pressed.take()?;
        self.stale = true;
        (self.hovered == Some(pressed)).then_some(pressed)
    }

    /// The mouse cursor to show, from the last pointer position.
    pub fn cursor(&self) -> Cursor {
        match self.hovered {
            Some(id) if self.is_input(id) => Cursor::Text,
            Some(_) => Cursor::Pointer,
            None => Cursor::Default,
        }
    }

    /// Runs a button's click action.
    pub fn activate(&mut self, id: NodeId) {
        let Some(Node { content: Content::Flex(Flex { press: Some(press), .. }), .. }) = self.nodes.get(&id) else { return };
        if let Some(action) = press.on_click.clone() {
            action();
        }
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Moves the keyboard to a button or an input, or to nothing. `ring` marks a button that was reached from the keyboard.
    pub fn set_focus(&mut self, id: Option<NodeId>, ring: bool) {
        let id = id.filter(|id| self.nodes.get(id).is_some_and(is_focusable));
        if id != self.focused {
            self.finish_composing();
        }
        (self.focused, self.focus_ring) = (id, ring);
        self.restart_caret();
    }

    fn focused_input(&mut self) -> Option<NodeId> {
        self.focused.filter(|id| self.is_input(*id))
    }

    fn change(&mut self, id: NodeId, change: impl FnOnce(&mut Editor)) {
        let Some(Node { content: Content::Input { view, editor, .. }, .. }) = self.nodes.get_mut(&id) else { return };
        let before = editor.text.clone();
        change(editor);
        let report = (editor.text != before).then(|| view.on_change.clone()).flatten();
        let text = editor.text.clone();
        self.restart_caret();
        if let Some(report) = report {
            report(text);
        }
    }

    /// Edits the focused input. Returns `false` when no input has the keyboard.
    pub fn edit(&mut self, edit: Edit) -> bool {
        let Some(id) = self.focused_input() else { return false };
        self.change(id, |e| e.apply(edit));
        true
    }

    /// Shows a syllable that an input method is still composing.
    pub fn compose(&mut self, text: &str, caret: Option<usize>) {
        if let Some(id) = self.focused_input() {
            self.change(id, |e| e.compose(text, caret));
        }
    }

    /// Adds text that an input method has finished.
    pub fn commit(&mut self, text: &str) {
        if let Some(id) = self.focused_input() {
            self.change(id, |e| e.commit(text));
        }
    }

    /// Keeps the syllable being composed as it is. The platform must also reset its input method.
    pub fn finish_composing(&mut self) {
        if let Some(id) = self.focused_input() {
            self.change(id, Editor::finish_composing);
        }
    }

    /// Whether typed text goes to an input.
    pub fn accepts_text(&self) -> bool {
        self.focused.is_some_and(|id| self.is_input(id))
    }

    pub fn is_composing(&self) -> bool {
        self.focused.is_some_and(|id| matches!(&self.nodes[&id].content, Content::Input { editor, .. } if editor.composing.is_some()))
    }

    /// The selected text of the focused input.
    pub fn selected_text(&self) -> Option<&str> {
        match &self.nodes[&self.focused?].content {
            Content::Input { editor, .. } => Some(editor.selected()).filter(|s| !s.is_empty()),
            _ => None,
        }
    }

    /// Focuses the input under the pointer and puts the caret there. Returns `false` when there is none.
    pub fn place_caret(&mut self, x: f32, y: f32, select: bool) -> bool {
        let Some(id) = self.target_at(x, y).filter(|id| self.is_input(*id)) else { return false };
        let select = select && self.focused == Some(id);
        self.set_focus(Some(id), false);
        self.finish_composing();
        self.caret_to(id, x, select);
        true
    }

    /// Stretches the selection of the focused input to the pointer, which may be outside it.
    pub fn select_to(&mut self, x: f32) {
        if let Some(id) = self.focused_input() {
            self.caret_to(id, x, true);
        }
    }

    fn caret_to(&mut self, id: NodeId, x: f32, select: bool) {
        let Node { content: Content::Input { editor, scroll, .. }, rect, .. } = &self.nodes[&id] else { return };
        let run = self.text.run(&editor.text, INPUT_FONT);
        let at = run.byte_at(x - rect.x - INPUT_PADDING + scroll, editor.text.len());
        self.change(id, |e| e.move_to(at, select));
    }

    /// Where the caret is, for an input method to put its window beside.
    pub fn caret_rect(&self) -> Option<Rect> {
        let node = &self.nodes[&self.focused?];
        let Content::Input { editor, scroll, .. } = &node.content else { return None };
        let x = self.text.cached_x(&editor.text, INPUT_FONT, editor.caret)?;
        Some(Rect { x: node.rect.x + INPUT_PADDING + x - scroll, y: node.rect.y, w: CARET_WIDTH, h: node.rect.h })
    }

    /// Runs an input's submit action, unless a syllable is being composed.
    pub fn submit(&mut self, id: NodeId) {
        let Some(Node { content: Content::Input { view, editor, .. }, .. }) = self.nodes.get(&id) else { return };
        if let (Some(action), None) = (view.on_submit.clone(), &editor.composing) {
            action();
        }
    }

    /// Takes over what a platform's own text field holds. The field then decides the selection and scrolling.
    pub fn set_editing(&mut self, id: NodeId, new: Editing) {
        if let Some(Node { content: Content::Input { scroll, native, .. }, .. }) = self.nodes.get_mut(&id) {
            (*scroll, *native) = (new.scroll, true);
        }
        self.change(id, |e| {
            let at = |i: usize| floor_boundary(&new.text, i);
            (e.anchor, e.caret) = (at(new.selection.start), at(new.selection.end));
            e.composing = new.composing.map(|c| at(c.start)..at(c.end)).filter(|c| !c.is_empty());
            e.text = new.text;
        });
    }

    /// Moves focus to the next button or input in reading order, or the previous one, wrapping at the end.
    pub fn move_focus(&mut self, backwards: bool) {
        let stops = self.stops();
        let at = stops.iter().position(|id| Some(*id) == self.focused);
        let next = match (at, backwards) {
            (Some(i), false) => i + 1,
            (Some(i), true) => i + stops.len() - 1,
            (None, false) => 0,
            (None, true) => stops.len().saturating_sub(1),
        };
        let target = stops.get(next % stops.len().max(1)).copied();
        self.set_focus(target, true);
        self.edit(Edit::SelectAll);
        if let Some(id) = target {
            self.reveal(id);
        }
    }

    fn stops(&self) -> Vec<NodeId> {
        self.semantics().into_iter().filter(|s| !s.inert && matches!(s.role, Role::Button | Role::Input)).map(|s| s.id).collect()
    }

    /// Lists what is on screen for assistive technology, as of the last frame.
    pub fn semantics(&self) -> Vec<Semantics> {
        let mut out = Vec::new();
        self.describe(self.root, None, &mut out);
        for id in &self.layers {
            let node = &self.nodes[id];
            let Content::Layer(layer) = &node.content else { continue };
            let (role, rect) = if layer.modal { (Role::Modal, self.window()) } else { (Role::Layer, node.rect) };
            if layer.modal {
                out.iter_mut().for_each(|s: &mut Semantics| s.inert = true);
            }
            out.push(Semantics::new(*id, role, layer.label.clone(), rect, 0.0));
            node.children.iter().for_each(|c| self.describe(*c, Some(*id), &mut out));
        }
        out
    }

    fn describe(&self, id: NodeId, mut container: Option<NodeId>, out: &mut Vec<Semantics>) {
        let node = &self.nodes[&id];
        if is_button(node) {
            out.push(Semantics { container, ..Semantics::new(id, Role::Button, self.label(id), node.rect, 0.0) });
            return;
        }
        match &node.content {
            Content::Text { view, .. } => out.push(Semantics { container, ..Semantics::new(id, Role::Text, view.content.clone(), node.rect, view.size) }),
            Content::Input { view, editor, .. } => out.push(Semantics {
                value: editor.text.clone(),
                placeholder: view.placeholder.clone(),
                container,
                ..Semantics::new(id, Role::Input, view.label.clone(), node.rect, INPUT_FONT)
            }),
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => {
                let scroll = ScrollState { offset: scroller.snapped(self.scale), ..scroller.state };
                out.push(Semantics { container, scroll, ..Semantics::new(id, Role::Scroll, String::new(), node.rect, 0.0) });
                container = Some(id);
            }
            Content::Layer(_) => return,
            _ => {}
        }
        node.children.iter().for_each(|c| self.describe(*c, container, out));
    }

    fn label(&self, id: NodeId) -> String {
        let node = &self.nodes[&id];
        if let Content::Text { view, .. } = &node.content {
            return view.content.clone();
        }
        node.children.iter().map(|c| self.label(*c)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        self.unmount(self.root);
    }
}

fn is_button(node: &Node) -> bool {
    matches!(&node.content, Content::Flex(Flex { press: Some(_), .. }))
}

fn is_focusable(node: &Node) -> bool {
    is_button(node) || matches!(node.content, Content::Input { .. })
}

fn snap(r: Rect, scale: f32) -> Rect {
    let s = |v: f32| (v * scale).round() / scale;
    let (x, y) = (s(r.x), s(r.y));
    Rect { x, y, w: s(r.x + r.w) - x, h: s(r.y + r.h) - y }
}

#[allow(clippy::too_many_arguments)]
fn paint_line(text: &mut Text, scene: &mut Scene, scale: f32, line: &str, size: f32, ink: Color, x: f32, middle: f32) {
    let run = text.run(line, size);
    let phases = if scale < 1.5 { f32::from(PHASES) } else { 1.0 };
    let baseline = ((middle + size * BASELINE) * scale).round();
    for glyph in &run.glyphs {
        let steps = ((x + glyph.x) * scale * phases).round();
        let (pixel, phase) = ((steps / phases).floor(), steps.rem_euclid(phases) as u8);
        let cell = text.cell(glyph.font, glyph.id, size * scale, phase);
        if cell.w == 0 {
            continue;
        }
        let (w, h) = (cell.w as f32, cell.h as f32);
        let rect = Rect { x: (pixel + cell.left) / scale, y: (baseline - cell.top) / scale, w: w / scale, h: h / scale };
        let uv = [cell.u as f32, cell.v as f32, w, h].map(|v| v / ATLAS_SIZE as f32);
        scene.glyph(rect, uv, ink);
    }
}
