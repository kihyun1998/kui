use std::{collections::BTreeMap, mem};

use crate::{
    scene::{ATLAS_SIZE, Color, Frame, Rect, Scene},
    spring::Spring,
    state::{self, Cell, Cx},
    text::{PHASES, Text},
    view::{self, Align, Axis, Element, Flex, Kind, Render, View},
};

pub type NodeId = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Text,
    Button,
}

/// One item for a screen reader, in reading order.
#[derive(Clone, PartialEq, Debug)]
pub struct Semantics {
    pub id: NodeId,
    pub role: Role,
    pub label: String,
    pub rect: Rect,
    /// Text size in logical pixels, or 0 where the item is not text.
    pub font_size: f32,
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
    Component { kind: std::any::TypeId, render: Render, cells: Vec<Cell> },
}

const LINE_HEIGHT: f32 = 1.5;
const BASELINE: f32 = 0.36;
const BACKGROUND: Color = Color::rgb(246, 247, 249);
const SHADOW: Color = Color::rgb(13, 20, 51);
const FOCUS: Color = Color::rgb(37, 99, 235);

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
    stale: bool,
    animating: bool,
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
            stale: true,
            animating: false,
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

    /// Asks for the whole glyph atlas again, for a backend that lost its texture.
    pub fn restore_atlas(&mut self) {
        self.text.mark_all_dirty();
        self.stale = true;
    }

    /// Runs changed components, lays out, advances animations to `now` seconds and returns what to draw.
    pub fn frame(&mut self, now: f64) -> Frame<'_> {
        self.run_changed();
        let root = self.root;
        self.measure(root, self.width, self.height);
        self.place(root, 0.0, 0.0);
        let dt = self.last_time.map_or(0.0, |last| (now - last).clamp(0.0, 0.05) as f32);
        self.animate(dt);
        self.last_time = self.animating.then_some(now);
        for _attempt in 0..2 {
            let epoch = self.text.atlas_epoch;
            self.scene.quads.clear();
            self.paint(root);
            if epoch == self.text.atlas_epoch {
                break;
            }
        }
        self.stale = false;
        Frame { quads: &self.scene.quads, background: BACKGROUND, atlas_dirty: self.text.take_dirty(), atlas: &self.text.atlas }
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
        let (render, mut taken) = (render.clone(), mem::take(cells));
        let element = render(&mut Cx { scope: id, cells: &mut taken, seen: Vec::new() });
        if let Some(Node { content: Content::Component { cells, .. }, .. }) = self.nodes.get_mut(&id) {
            *cells = taken;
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
        if let Content::Component { cells, .. } = node.content {
            state::clear_dirty(id);
            state::release(cells);
        }
    }

    fn matches(&self, id: NodeId, element: &Element) -> bool {
        let node = &self.nodes[&id];
        node.key == element.key
            && match (&node.content, &element.kind) {
                (Content::Text { .. }, Kind::Text(_)) => true,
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
            (Content::Component { render, .. }, Kind::Component(_, new)) => {
                *render = new;
                state::clear_dirty(id);
                self.run(id);
            }
            _ => unreachable!("`matches` compared the kinds"),
        }
    }

    fn measure(&mut self, id: NodeId, max_w: f32, max_h: f32) -> (f32, f32) {
        let children = self.nodes[&id].children.clone();
        let node = self.nodes.get_mut(&id).expect("mounted");
        let size = match &mut node.content {
            Content::Text { view, lines } => {
                *lines = self.text.wrap(&view.content, view.size, max_w);
                let width = lines.iter().map(|l| self.text.run(l, view.size).width).fold(0.0, f32::max);
                (width, lines.len() as f32 * view.size * LINE_HEIGHT)
            }
            Content::Component { .. } => {
                children.iter().map(|c| self.measure(*c, max_w, max_h)).fold((0f32, 0f32), |a, b| (a.0.max(b.0), a.1.max(b.1)))
            }
            Content::Flex(flex) => {
                let (axis, gap, [px, py], fill) = (flex.axis, flex.gap, flex.padding, flex.fill);
                let (inner_w, inner_h) = ((max_w - 2.0 * px).max(0.0), (max_h - 2.0 * py).max(0.0));
                let (mut main, mut cross) = (gap * children.len().saturating_sub(1) as f32, 0f32);
                for child in &children {
                    let (w, h) = match axis {
                        Axis::Row => self.measure(*child, (inner_w - main).max(0.0), inner_h),
                        Axis::Column => self.measure(*child, inner_w, (inner_h - main).max(0.0)),
                    };
                    let (m, c) = if axis == Axis::Row { (w, h) } else { (h, w) };
                    main += m;
                    cross = cross.max(c);
                }
                let (w, h) = if axis == Axis::Row { (main, cross) } else { (cross, main) };
                if fill { (max_w, max_h) } else { (w + 2.0 * px, h + 2.0 * py) }
            }
        };
        let rect = &mut self.nodes.get_mut(&id).expect("mounted").rect;
        (rect.w, rect.h) = size;
        size
    }

    fn place(&mut self, id: NodeId, x: f32, y: f32) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        (node.rect.x, node.rect.y) = (x, y);
        let (rect, children) = (node.rect, node.children.clone());
        let Content::Flex(flex) = &node.content else {
            children.into_iter().for_each(|c| self.place(c, x, y));
            return;
        };
        let (axis, gap, main, cross, [px, py]) = (flex.axis, flex.gap, flex.main, flex.cross, flex.padding);
        let inner = rect.inset(px, py);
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
    }

    fn animate(&mut self, dt: f32) {
        self.animating = false;
        for (id, node) in &mut self.nodes {
            node.hover.target = f32::from(u8::from(self.hovered == Some(*id)));
            node.press.target = f32::from(u8::from(self.pressed == Some(*id) && self.hovered == Some(*id)));
            self.animating |= node.hover.step(dt);
            self.animating |= node.press.step(dt);
        }
    }

    fn paint(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        let (rect, hover, press) = (node.rect, node.hover.value, node.press.value);
        match &node.content {
            Content::Component { .. } => {}
            Content::Text { view, lines } => {
                let step = view.size * LINE_HEIGHT;
                for (i, line) in lines.iter().enumerate() {
                    paint_line(&mut self.text, &mut self.scene, self.scale, line, view, rect.x, rect.y + step * (i as f32 + 0.5));
                }
            }
            Content::Flex(flex) => {
                let snapped = snap(rect, self.scale);
                if flex.press.is_some() {
                    if self.focused == Some(id) {
                        self.scene.rect(snapped.inset(-3.0, -3.0), flex.radius + 3.0, FOCUS.alpha(0.35));
                    }
                    let body = snapped.inset(press * 2.0, press * 1.2);
                    self.scene.shadow(Rect { y: body.y + 2.0 + hover * 2.0, ..body }, flex.radius, 5.0 + hover * 6.0, SHADOW.alpha(0.14 + hover * 0.08));
                    self.scene.rect(body, flex.radius, flex.background.mix(SHADOW, hover * 0.12 + press * 0.1));
                } else if flex.background.0[3] > 0.0 {
                    self.scene.rect(snapped, flex.radius, flex.background);
                }
            }
        }
        for child in self.nodes[&id].children.clone() {
            self.paint(child);
        }
    }

    fn button_at(&self, x: f32, y: f32) -> Option<NodeId> {
        fn find(ui: &Ui, id: NodeId, x: f32, y: f32) -> Option<NodeId> {
            let node = &ui.nodes[&id];
            node.children.iter().rev().find_map(|c| find(ui, *c, x, y)).or_else(|| (is_button(node) && node.rect.contains(x, y)).then_some(id))
        }
        find(self, self.root, x, y)
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        let hovered = self.button_at(x, y);
        self.stale |= hovered != self.hovered;
        self.hovered = hovered;
    }

    pub fn pointer_left(&mut self) {
        self.stale |= self.hovered.is_some() || self.pressed.is_some();
        (self.hovered, self.pressed) = (None, None);
    }

    pub fn pointer_pressed(&mut self, x: f32, y: f32) {
        self.pointer_moved(x, y);
        self.pressed = self.hovered;
        self.stale |= self.pressed.is_some();
    }

    /// Returns the button that was clicked. The platform decides whether to [`activate`](Self::activate) it.
    pub fn pointer_released(&mut self, x: f32, y: f32) -> Option<NodeId> {
        self.pointer_moved(x, y);
        let pressed = self.pressed.take()?;
        self.stale = true;
        (self.hovered == Some(pressed)).then_some(pressed)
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

    /// Shows the focus ring on a button, or on nothing.
    pub fn set_focus(&mut self, id: Option<NodeId>) {
        self.focused = id.filter(|id| self.nodes.get(id).is_some_and(is_button));
        self.stale = true;
    }

    /// Moves focus to the next button in reading order, or the previous one, wrapping at the end.
    pub fn move_focus(&mut self, backwards: bool) {
        let buttons: Vec<_> = self.semantics().into_iter().filter(|s| s.role == Role::Button).map(|s| s.id).collect();
        let at = buttons.iter().position(|id| Some(*id) == self.focused);
        let next = match (at, backwards) {
            (Some(i), false) => i + 1,
            (Some(i), true) => i + buttons.len() - 1,
            (None, false) => 0,
            (None, true) => buttons.len().saturating_sub(1),
        };
        let target = buttons.get(next % buttons.len().max(1)).copied();
        self.set_focus(target);
    }

    /// Lists what is on screen for assistive technology, as of the last frame.
    pub fn semantics(&self) -> Vec<Semantics> {
        let mut out = Vec::new();
        self.describe(self.root, &mut out);
        out
    }

    fn describe(&self, id: NodeId, out: &mut Vec<Semantics>) {
        let node = &self.nodes[&id];
        if is_button(node) {
            out.push(Semantics { id, role: Role::Button, label: self.label(id), rect: node.rect, font_size: 0.0 });
            return;
        }
        if let Content::Text { view, .. } = &node.content {
            out.push(Semantics { id, role: Role::Text, label: view.content.clone(), rect: node.rect, font_size: view.size });
        }
        node.children.iter().for_each(|c| self.describe(*c, out));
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

fn snap(r: Rect, scale: f32) -> Rect {
    let s = |v: f32| (v * scale).round() / scale;
    let (x, y) = (s(r.x), s(r.y));
    Rect { x, y, w: s(r.x + r.w) - x, h: s(r.y + r.h) - y }
}

fn paint_line(text: &mut Text, scene: &mut Scene, scale: f32, line: &str, view: &view::Text, x: f32, middle: f32) {
    let run = text.run(line, view.size);
    let phases = if scale < 1.5 { f32::from(PHASES) } else { 1.0 };
    let baseline = ((middle + view.size * BASELINE) * scale).round();
    for glyph in &run.glyphs {
        let steps = ((x + glyph.x) * scale * phases).round();
        let (pixel, phase) = ((steps / phases).floor(), steps.rem_euclid(phases) as u8);
        let cell = text.cell(glyph.font, glyph.id, view.size * scale, phase);
        if cell.w == 0 {
            continue;
        }
        let (w, h) = (cell.w as f32, cell.h as f32);
        let rect = Rect { x: (pixel + cell.left) / scale, y: (baseline - cell.top) / scale, w: w / scale, h: h / scale };
        let uv = [cell.u as f32, cell.v as f32, w, h].map(|v| v / ATLAS_SIZE as f32);
        scene.glyph(rect, uv, view.color);
    }
}
