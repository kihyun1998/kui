use std::{collections::BTreeMap, mem, ops::Range, rc::Rc};

use crate::{
    brush::{Brush, snap},
    control::{Feel, Grip, LABEL, TabRow, knob_lands_on, paint_tabs, paint_toggle},
    edit::{Edit, Editor, floor_boundary},
    motion::{Animation, Around, Grown, Inside, Spot, Travel, eased},
    scene::{Color, Frame, Rect, Scene},
    scroll::{ScrollState, ScrollStep, Scroller, bar_strip},
    spring::{REST_PIXELS, REST_UNIT},
    state::{self, Cell, Cx},
    text::{ROUNDING_SLACK, Style, Text},
    theme::{Paint, Theme},
    tick::Mark,
    toast::Toaster,
    tooltip::{self, Reached, Tooltip},
    view::{self, Align, Axis, Element, FONT_SIZE, Flex, Kind, LINE_HEIGHT, LayerKind, Look, Placement, Press, PressKind, Render, ToggleKind, View, Weight},
};

pub type NodeId = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Text,
    Button,
    Input,
    Checkbox,
    Switch,
    /// The names of a tab set. Each names it as `container`.
    TabList,
    Tab,
    /// What the chosen tab shows. What is inside names it as `container`.
    TabPanel,
    /// An area that scrolls. What is inside names it as `container`.
    Scroll,
    /// A layer above the window. What is inside names it as `container`.
    Layer,
    /// A list to choose from, above the window. What is inside names it as `container`.
    Menu,
    MenuItem,
    /// A short notice. It is announced without taking the keyboard, and its button names it as `container`.
    Status,
    /// What explains the item that names it as `tooltip`.
    Tooltip,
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
    /// Text size in logical pixels, or 0 for what is no plain text or input.
    pub font_size: f32,
    pub weight: Weight,
    /// What an input holds.
    pub value: String,
    pub placeholder: String,
    /// Whether a checkbox or a switch is on, or a tab or a menu item is chosen.
    pub on: Option<bool>,
    /// For a button that opens a menu, whether that is open.
    pub open: Option<bool>,
    /// The panel of a chosen tab, or the tab of a panel.
    pub pair: Option<NodeId>,
    /// The tooltip that is shown for it.
    pub tooltip: Option<NodeId>,
    /// What its tooltip says, also while that is not shown.
    pub description: String,
    /// The scrolling area, layer, tab list or panel it is in.
    pub container: Option<NodeId>,
    /// Whether a modal layer keeps the pointer and the keyboard away from it.
    pub inert: bool,
    /// Whether Tab stops at it, unless it is `inert`.
    pub stop: bool,
    /// For [`Role::Scroll`] only.
    pub scroll: ScrollState,
}

/// A key that does something to the view that has the keyboard, for [`Ui::press_key`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Space,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Tab,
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
    fn new(id: NodeId, role: Role, label: String, rect: Rect) -> Self {
        Self {
            id,
            role,
            label,
            rect,
            font_size: 0.0,
            weight: Weight::Regular,
            value: String::new(),
            placeholder: String::new(),
            on: None,
            open: None,
            pair: None,
            tooltip: None,
            description: String::new(),
            container: None,
            inert: false,
            stop: false,
            scroll: ScrollState::default(),
        }
    }

    fn in_style(self, style: Style) -> Self {
        Self { font_size: style.size, weight: style.weight, ..self }
    }
}

struct Node {
    parent: Option<NodeId>,
    key: Option<String>,
    slot: usize,
    look: Look,
    /// What its tooltip says.
    tooltip: Option<String>,
    content: Content,
    children: Vec<NodeId>,
    leavers: Vec<NodeId>,
    leaving: bool,
    rect: Rect,
    animation: Animation,
}

impl Node {
    fn wraps(&self) -> bool {
        matches!(self.content, Content::Component { .. } | Content::Themed(_) | Content::TabPanel(_))
    }

    fn place_at(&mut self, mut spot: Spot, resized: bool, floats: bool) -> Spot {
        spot.animate |= self.look.animate;
        let moves = spot.animate && !resized;
        let travel = if self.leaving && !floats {
            Travel::Stay
        } else if moves && !floats {
            Travel::Smooth
        } else {
            Travel::Jump
        };
        self.animation.move_to(&mut spot, travel);
        [self.rect.x, self.rect.y] = spot.at;
        self.animation.size.to([self.rect.w, self.rect.h], moves);
        self.animation.opacity.to([self.look.opacity], spot.animate);
        let recolors = spot.animate || spot.recolors;
        match &mut self.content {
            Content::Text { view: view::Text { color, .. }, .. } | Content::Mark { color, .. } => self.animation.fill.to(color.color(&spot.theme), recolors),
            Content::Flex(flex) => {
                self.animation.fill.to(flex.background.color(&spot.theme), recolors);
                self.animation.outline.to(flex.border.map_or(Color::TRANSPARENT, |b| b.color(&spot.theme)), recolors);
            }
            Content::Toggle { on, .. } => self.animation.on.to([f32::from(u8::from(*on))], true),
            Content::TabList { view, row, names_went } => {
                if let Some(to) = row.marker_on(view.chosen) {
                    let marker = &mut self.animation.marker;
                    let is_new = marker.target() != Some(to);
                    if is_new && (*names_went || !row.reaches(marker.drawn()[0])) { marker.jump(to) } else { marker.to(to, true) }
                }
                *names_went = false;
            }
            Content::Themed(theme) => spot.theme = theme.clone(),
            _ => {}
        }
        if is_control(self) {
            self.animation.palette.to(&spot.theme, recolors);
        }
        spot
    }

    /// Puts the part of a control that is dragged where the pointer has it. Reports whether that still changes.
    fn hold(&mut self, at: f32, dt: f32) -> bool {
        match &self.content {
            Content::Toggle { .. } => self.animation.on.hold([at], dt, REST_UNIT),
            Content::TabList { row, .. } => self.animation.marker.hold(row.marker_around(at), dt, REST_PIXELS),
            _ => false,
        }
    }

    /// Moves the highlight of a menu to the item at `at`, or takes it away.
    fn highlight(&mut self, at: Option<[f32; 2]>) {
        const HIDDEN: f32 = 0.05;
        let Animation { marker, on, .. } = &mut self.animation;
        if let Some(at) = at {
            if on.drawn()[0] < HIDDEN { marker.jump(at) } else { marker.to(at, true) }
        }
        on.to([f32::from(u8::from(at.is_some()))], true);
    }

    fn within(&self, around: &Around) -> Around {
        let mut inner = around.and(&self.animation, self.look.appear);
        if let Content::Themed(theme) = &self.content {
            inner.theme = theme.clone();
        }
        inner
    }
}

enum Content {
    Text {
        view: view::Text,
        lines: Vec<String>,
    },
    Flex(Flex),
    /// `on` is what it shows, and `view.on` what the app gave last.
    Toggle {
        view: view::Toggle,
        on: bool,
        lines: Vec<String>,
    },
    TabList {
        view: view::TabList,
        row: TabRow,
        /// Whether it has fewer names than when it was last placed.
        names_went: bool,
    },
    Tab,
    TabPanel(String),
    Input {
        view: view::Input,
        editor: Editor,
        scroll: f32,
        native: bool,
    },
    Themed(Rc<Theme>),
    Mark {
        mark: Mark,
        side: f32,
        color: Paint,
    },
    Scroll {
        view: view::Scroll,
        scroller: Scroller,
    },
    List {
        view: view::List,
        scroller: Scroller,
        rows: Range<usize>,
        count: usize,
        changed: bool,
    },
    Layer {
        view: view::Layer,
        /// The button it grows out of.
        origin: Option<Origin>,
        /// The button that opened it again while it was on its way back to another.
        next: Option<Origin>,
    },
    Component {
        kind: std::any::TypeId,
        render: Render,
        cells: Vec<Cell>,
    },
}

/// The button a dialog came out of, as it was when it was last there.
#[derive(Clone, Copy)]
struct Origin {
    id: NodeId,
    rect: Rect,
    radius: f32,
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

const INPUT_WIDTH: f32 = 280.0;
const INPUT_FONT: Style = Style { size: FONT_SIZE, weight: Weight::Regular };
const INPUT_HEIGHT: f32 = 40.0;
const INPUT_PADDING: f32 = 12.0;
/// How round the mark around a tab panel with the keyboard is, before the space between them.
const PANEL_RADIUS: f32 = 2.0;
/// How much of its size a button loses while it is pressed.
const PRESSED_IN: f32 = 0.03;
const HIGHLIGHT_RADIUS: f32 = 10.0;
const CARET_WIDTH: f32 = 2.0;
const BLINK: f64 = 0.53;
const SPARE_ROWS: usize = 2;
const LAYER_GAP: f32 = 6.0;
const WINDOW_MARGIN: f32 = 8.0;
const CORNER_MARGIN: f32 = 20.0;
const BACKDROP: f32 = 0.45;
const DIALOG_BACKDROP: f32 = 0.28;
/// How far over the middle of the window a dialog is.
const DIALOG_RISE: f32 = 20.0;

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
    resized: bool,
    reduced_motion: bool,
    animating: bool,
    pointer: Option<(f32, f32)>,
    /// The scrollbar being dragged, and where in its thumb the pointer holds it.
    dragged: Option<(NodeId, f32)>,
    /// The control whose movable part is pressed or dragged.
    grip: Option<(NodeId, Grip)>,
    /// From the lowest to the highest, as of the last layout.
    layers: Vec<NodeId>,
    drawn_layers: Vec<(NodeId, Option<Around>)>,
    /// The open modal layers and menus, each with what gets the keyboard after it, and what does if that is gone.
    holders: Vec<(NodeId, [Option<NodeId>; 2])>,
    focus_moved: bool,
    /// The button that was pressed since the last frame, which a dialog that opens now grows out of.
    opener: Option<NodeId>,
    tooltip: Tooltip,
    toaster: Toaster,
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
            resized: false,
            reduced_motion: false,
            animating: false,
            pointer: None,
            dragged: None,
            grip: None,
            layers: Vec::new(),
            drawn_layers: Vec::new(),
            holders: Vec::new(),
            focus_moved: false,
            opener: None,
            tooltip: Tooltip::new(next_id()),
            toaster: Toaster::new(next_id()),
        };
        ui.root = ui.mount(root.into_element(), None, 0);
        ui
    }

    /// Sets the window size in logical pixels and the physical pixels in each.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        (self.width, self.height, self.scale) = (width, height, scale);
        (self.stale, self.resized) = (true, true);
    }

    pub fn needs_frame(&self) -> bool {
        self.stale || self.animating || state::dirty().iter().any(|scope| *scope == self.toaster.id || self.nodes.contains_key(scope))
    }

    /// When the next frame is due although nothing moves, for a caret or something that comes or goes by itself, in the same seconds [`frame`](Self::frame) takes.
    pub fn wake_at(&self) -> Option<f64> {
        self.caret_since.map(|since| since + BLINK).into_iter().chain(self.tooltip.wake_at()).chain(self.toaster.wake_at()).reduce(f64::min)
    }

    /// Tells whether the window has the keyboard. Without it no caret is drawn.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.restart_caret();
    }

    /// Tells whether the system asks for reduced motion. Then everything goes straight to where it is going.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// Asks for the whole glyph atlas again, for a backend that lost its texture.
    pub fn restore_atlas(&mut self) {
        self.text.mark_all_dirty();
        self.stale = true;
    }

    /// Runs changed components, lays out, advances animations to `now` seconds and returns what to draw.
    pub fn frame(&mut self, now: f64) -> Frame<'_> {
        self.run_changed();
        self.opener = None;
        let passed = self.last_time.map_or(0.0, |last| (now - last).clamp(0.0, 0.05) as f32);
        let dt = if self.reduced_motion { f32::INFINITY } else { passed };
        self.animating = self.scroll_on(dt);
        let root = self.root;
        self.measure(root, Room::up_to([self.width, self.height]));
        self.place_all();
        if self.follow_holders() {
            self.place_all();
        }
        let theme = self.window_theme();
        self.place_toasts(&theme);
        self.count_down(now);
        if let (Some((x, y)), None, false) = (self.pointer, self.dragged, self.is_dragging()) {
            self.hovered = self.target_at(x, y);
        }
        self.follow_tooltip(now);
        self.animate(dt, passed);
        self.last_time = self.animating.then_some(now);
        self.blink(now);
        for _attempt in 0..2 {
            let epoch = self.text.atlas_epoch;
            self.scene.clear();
            self.paint(root, &Around { theme: Rc::default(), ground: theme.background, opacity: 1.0, shift: [0.0; 2], slide: [0.0; 2], grown: None });
            for i in 0..self.drawn_layers.len() {
                self.paint_layer(i);
            }
            self.paint_toasts(&theme);
            self.tooltip.paint(&mut Brush { text: &mut self.text, scene: &mut self.scene, scale: self.scale });
            if epoch == self.text.atlas_epoch {
                break;
            }
        }
        (self.stale, self.resized) = (false, false);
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

    fn live(&self, id: NodeId) -> Option<&Node> {
        let node = self.nodes.get(&id)?;
        std::iter::successors(Some(node), |n| self.nodes.get(&n.parent?)).all(|n| !n.leaving).then_some(node)
    }

    fn run_changed(&mut self) {
        let mut scopes: Vec<_> = state::dirty().into_iter().filter(|s| self.nodes.contains_key(s)).collect();
        scopes.sort_by_key(|s| self.depth(*s));
        for scope in scopes {
            if self.live(scope).is_some() && state::clear_dirty(scope) {
                self.run(scope);
            }
        }
        if state::clear_dirty(self.toaster.id) {
            for (text, view) in self.toaster.take_new() {
                let id = self.mount(view, None, 0);
                if let Some(oldest) = self.toaster.add(id, text) {
                    self.close_toast(oldest, None);
                }
            }
        }
    }

    fn run(&mut self, id: NodeId) {
        let node = self.nodes.get_mut(&id).expect("a running component is mounted");
        let Content::Component { render, cells, .. } = &mut node.content else { return };
        let render = render.clone();
        let mut cx = Cx { scope: id, cells: mem::take(cells), seen: Vec::new(), toasts: self.toaster.toasts };
        let element = render(&mut cx);
        if let Some(Node { content: Content::Component { cells, .. }, .. }) = self.nodes.get_mut(&id) {
            *cells = cx.cells;
        }
        self.reconcile(id, 0, vec![element]);
    }

    fn mount(&mut self, element: Element, parent: Option<NodeId>, slot: usize) -> NodeId {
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
            Kind::Toggle(view) => (Content::Toggle { on: view.on, view, lines: Vec::new() }, Vec::new(), false),
            Kind::TabList(view) => {
                let tabs = view.children();
                (Content::TabList { view, row: TabRow::default(), names_went: false }, tabs, false)
            }
            Kind::Tab => (Content::Tab, Vec::new(), false),
            Kind::TabPanel(name, child) => (Content::TabPanel(name), vec![*child], false),
            Kind::Themed(theme, child) => (Content::Themed(theme), vec![*child], false),
            Kind::Scroll(mut view) => {
                let child = view.child.take().into_iter().map(|c| *c).collect();
                (Content::Scroll { view, scroller: Scroller::default() }, child, false)
            }
            Kind::List(view) => (Content::List { view, scroller: Scroller::default(), rows: 0..0, count: 0, changed: false }, Vec::new(), false),
            Kind::Layer(mut view) => {
                let child = view.child.take().into_iter().map(|c| *c).collect();
                let origin = self.opener.filter(|_| view.kind == LayerKind::Dialog).and_then(|id| self.origin(id));
                (Content::Layer { view, origin, next: None }, child, false)
            }
            Kind::Mark(mark, side, color) => (Content::Mark { mark, side, color }, Vec::new(), false),
            Kind::Component(kind, render) => (Content::Component { kind, render, cells: Vec::new() }, Vec::new(), true),
            Kind::Nothing => unreachable!("only `Children` makes these, and `present` takes them out"),
        };
        let mut animation = Animation::new(element.look.appear.is_some());
        animation.starts = matches!(content, Content::Layer { origin: Some(_), .. });
        let node = Node {
            parent,
            key: element.key,
            slot,
            look: element.look,
            tooltip: element.tooltip,
            content,
            children: Vec::new(),
            leavers: Vec::new(),
            leaving: false,
            rect: Rect::default(),
            animation,
        };
        self.nodes.insert(id, node);
        if runs {
            self.run(id);
        } else {
            let children = present(children, 0).map(|(slot, c)| self.mount(c, Some(id), slot)).collect();
            self.nodes.get_mut(&id).expect("just inserted").children = children;
        }
        id
    }

    fn unmount(&mut self, id: NodeId) {
        let Some(node) = self.nodes.remove(&id) else { return };
        for child in node.children.into_iter().chain(node.leavers) {
            self.unmount(child);
        }
        self.let_go(id);
        if let Content::Component { cells, .. } = node.content {
            state::clear_dirty(id);
            state::release(cells);
        }
    }

    fn let_go(&mut self, id: NodeId) {
        for slot in [&mut self.hovered, &mut self.pressed, &mut self.focused] {
            if *slot == Some(id) {
                *slot = None;
            }
        }
        self.layers.retain(|l| *l != id);
        self.dragged = self.dragged.filter(|(d, _)| *d != id);
        self.grip = self.grip.filter(|(g, _)| *g != id);
    }

    fn stands_for(&self, id: NodeId) -> Vec<NodeId> {
        std::iter::successors(Some(id), |id| self.nodes[id].children.first().filter(|_| self.nodes[id].wraps()).copied()).collect()
    }

    fn remove(&mut self, id: NodeId) {
        let going: Vec<_> = self.stands_for(id).into_iter().filter(|n| self.nodes[n].look.appear.is_some_and(|m| m.leaves)).collect();
        let Some(parent) = self.nodes[&id].parent.filter(|_| !going.is_empty()) else { return self.unmount(id) };
        for view in going {
            self.nodes.get_mut(&view).expect("mounted").animation.leave();
        }
        self.nodes.get_mut(&id).expect("mounted").leaving = true;
        self.nodes.get_mut(&parent).expect("mounted").leavers.push(id);
        self.let_go_inside(id);
    }

    /// Takes the pointer and the keyboard away from a view that leaves and all that is in it.
    fn let_go_inside(&mut self, id: NodeId) {
        let mut inside = vec![id];
        while let Some(id) = inside.pop() {
            self.let_go(id);
            let node = self.nodes.get_mut(&id).expect("mounted");
            if let Content::Input { editor, .. } = &mut node.content {
                editor.finish_composing();
            }
            inside.extend(&node.children);
        }
    }

    fn turn_around(&mut self, id: NodeId) {
        self.nodes.get_mut(&id).expect("mounted").leaving = false;
        let opener = self.opener.and_then(|id| self.origin(id));
        for view in self.stands_for(id) {
            let node = self.nodes.get_mut(&view).expect("mounted");
            node.animation.come_back();
            if let Content::Layer { view: view::Layer { kind: LayerKind::Dialog, .. }, origin, next } = &mut node.content {
                *if origin.is_some() { next } else { origin } = opener;
            }
        }
        self.describe_again(id);
    }

    fn describe_again(&mut self, id: NodeId) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        match &mut node.content {
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => scroller.moved = true,
            Content::Input { scroll, native: true, .. } => *scroll = 0.0,
            _ => {}
        }
        node.children.clone().into_iter().for_each(|c| self.describe_again(c));
    }

    fn skip_way_in(&mut self, id: NodeId) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        node.animation.skip_way_in();
        node.children.clone().into_iter().for_each(|c| self.skip_way_in(c));
    }

    fn matches(&self, id: NodeId, element: &Element) -> bool {
        let node = &self.nodes[&id];
        node.key == element.key
            && match (&node.content, &element.kind) {
                (Content::Text { .. }, Kind::Text(_)) | (Content::Input { .. }, Kind::Input(_)) | (Content::Themed(_), Kind::Themed(..)) => true,
                (Content::Scroll { .. }, Kind::Scroll(_)) | (Content::List { .. }, Kind::List(_)) => true,
                (Content::TabList { .. }, Kind::TabList(_)) | (Content::Tab, Kind::Tab) | (Content::TabPanel(_), Kind::TabPanel(..)) => true,
                (Content::Mark { .. }, Kind::Mark(..)) => true,
                (Content::Toggle { view: old, .. }, Kind::Toggle(new)) => old.kind == new.kind,
                (Content::Layer { view: old, .. }, Kind::Layer(new)) => old.modal == new.modal && old.kind == new.kind,
                (Content::Flex(old), Kind::Flex(new)) => old.press.is_some() == new.press.is_some(),
                (Content::Component { kind: old, .. }, Kind::Component(new, _)) => old == new,
                _ => false,
            }
    }

    fn reconcile(&mut self, parent: NodeId, first: usize, elements: Vec<Element>) {
        let node = self.nodes.get_mut(&parent).expect("mounted");
        let (children, mut leavers) = (mem::take(&mut node.children), mem::take(&mut node.leavers));
        let mut old: Vec<_> = children.into_iter().map(|id| (self.nodes[&id].slot, Some(id))).collect();
        let mut children = Vec::with_capacity(elements.len());
        for (slot, element) in present(elements, first) {
            let found = if element.key.is_some() {
                old.iter().position(|(_, o)| o.is_some_and(|id| self.matches(id, &element)))
            } else {
                old.binary_search_by_key(&slot, |(s, _)| *s).ok().filter(|i| old[*i].1.is_some_and(|id| self.matches(id, &element)))
            };
            let returns = || leavers.iter().position(|id| (element.key.is_some() || self.nodes[id].slot == slot) && self.matches(*id, &element));
            let id = match found.and_then(|i| old[i].1.take()) {
                Some(id) => Some(id),
                None => returns().map(|i| leavers.remove(i)).inspect(|id| self.turn_around(*id)),
            };
            children.push(match id {
                Some(id) => {
                    self.nodes.get_mut(&id).expect("mounted").slot = slot;
                    self.update(id, element);
                    id
                }
                None => self.mount(element, Some(parent), slot),
            });
        }
        let node = self.nodes.get_mut(&parent).expect("mounted");
        (node.children, node.leavers) = (children, leavers);
        for id in old.into_iter().filter_map(|(_, id)| id) {
            self.remove(id);
        }
    }

    fn update(&mut self, id: NodeId, element: Element) {
        let node = self.nodes.get_mut(&id).expect("mounted");
        (node.look, node.tooltip) = (element.look, element.tooltip);
        match (&mut node.content, element.kind) {
            (Content::Text { view, .. }, Kind::Text(new)) => *view = new,
            (Content::Flex(flex), Kind::Flex(mut new)) => {
                let children = mem::take(&mut new.children);
                *flex = new;
                self.reconcile(id, 0, children);
            }
            (Content::Input { view, editor, .. }, Kind::Input(new)) => {
                if new.on_change.is_none() && new.value != view.value {
                    editor.replace_text(&new.value);
                }
                *view = new;
            }
            (Content::Toggle { view, on, .. }, Kind::Toggle(new)) => {
                if new.on_change.is_some() || new.on != view.on {
                    *on = new.on;
                }
                *view = new;
            }
            (Content::TabList { view, names_went, .. }, Kind::TabList(new)) => {
                *names_went |= new.names.len() < view.names.len();
                self.focus_moved |= self.focused == Some(id) && new.chosen != view.chosen;
                if new.names.len() != view.names.len() && self.grip.take_if(|(held, _)| *held == id).is_some() {
                    node.animation.marker.let_go();
                }
                let tabs = new.children();
                *view = new;
                self.reconcile(id, 0, tabs);
            }
            (Content::Tab, Kind::Tab) => {}
            (Content::Mark { mark, side, color }, Kind::Mark(new, long, paint)) => (*mark, *side, *color) = (new, long, paint),
            (Content::TabPanel(name), Kind::TabPanel(new, child)) => {
                *name = new;
                self.reconcile(id, 0, vec![*child]);
            }
            (Content::Themed(theme), Kind::Themed(new, child)) => {
                *theme = new;
                self.reconcile(id, 0, vec![*child]);
            }
            (Content::Scroll { view, .. }, Kind::Scroll(mut new)) => {
                let child = new.child.take().into_iter().map(|c| *c).collect();
                *view = new;
                self.reconcile(id, 0, child);
            }
            (Content::List { view, changed, .. }, Kind::List(new)) => (*view, *changed) = (new, true),
            (Content::Layer { view: layer, .. }, Kind::Layer(mut new)) => {
                let child = new.child.take().into_iter().map(|c| *c).collect();
                *layer = new;
                self.reconcile(id, 0, child);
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
            Content::Layer { .. } => true,
            _ if node.wraps() => !node.children.is_empty() && node.children.iter().all(|c| self.floats(*c)),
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
            Content::Toggle { .. } => Claim::Shrinks,
            Content::Flex(flex) => {
                let share = if flex.grow > 0.0 { flex.grow } else { f32::from(u8::from(flex.fill)) };
                let most = if along == Axis::Row { flex.max_width } else { f32::INFINITY };
                let fixed = || flex.press.is_some() || node.children.iter().all(|c| self.claim(*c, along) == Claim::Fixed);
                if share <= 0.0 && fixed() { Claim::Fixed } else { grown(share, most) }
            }
            Content::Scroll { view, .. } => scrolls(view.height),
            Content::List { view, .. } => scrolls(view.height),
            Content::Component { .. } | Content::Themed(_) | Content::TabPanel(_) => node.children.first().map_or(Claim::Fixed, |c| self.claim(*c, along)),
            Content::Layer { .. } | Content::TabList { .. } | Content::Tab | Content::Mark { .. } => Claim::Fixed,
        }
    }

    /// Builds the rows in view and drops the others.
    fn measure_list(&mut self, id: NodeId, room: Room) -> [f32; 2] {
        let (max_w, window) = (room.most[0], self.height);
        let children = self.nodes[&id].children.clone();
        let Some(Node { content: Content::List { view, scroller, rows: built, count: built_of, changed }, .. }) = self.nodes.get_mut(&id) else { return [0.0; 2] };
        let (step, total) = (f64::from(view.row_height), f64::from(view.row_height) * view.count as f64);
        let height = room.scrolling_height(view.height, window, total as f32);
        if room.size_only {
            return [max_w, height];
        }
        scroller.fit(height, total);
        let top = (scroller.state.offset / step) as usize;
        let rows = top.saturating_sub(SPARE_ROWS)..(top + (f64::from(height) / step).ceil() as usize + 1 + SPARE_ROWS).min(view.count);
        let (row, row_height, count) = (view.row.clone(), view.row_height, view.count);
        let (old, old_count) = (mem::replace(built, rows.clone()), mem::replace(built_of, count));
        if mem::take(changed) {
            self.reconcile(id, rows.start, rows.clone().map(|i| row(i)).collect());
            let now = self.nodes[&id].children.clone();
            for i in at_hidden_ends(&now, |c| !children.contains(c), old.start > 0, old.end < old_count) {
                self.skip_way_in(now[i]);
            }
            for i in at_hidden_ends(&children, |c| !now.contains(c), rows.start > 0, rows.end < count) {
                self.nodes.get_mut(&id).expect("mounted").leavers.retain(|l| *l != children[i]);
                self.unmount(children[i]);
            }
        } else if rows != old {
            let mut next = Vec::with_capacity(rows.len());
            for i in rows.clone() {
                if old.contains(&i) {
                    next.push(children[i - old.start]);
                } else {
                    let row = self.mount(row(i), Some(id), i);
                    self.skip_way_in(row);
                    next.push(row);
                }
            }
            for (i, child) in old.zip(children) {
                if !rows.contains(&i) {
                    self.unmount(child);
                }
            }
            self.nodes.get_mut(&id).expect("mounted").children = next;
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
        let node = self.nodes.get_mut(&id).expect("mounted");
        let size = match &mut node.content {
            Content::Text { view, lines } => {
                let size;
                (*lines, size) = self.text.block(&view.content, view.style(), max_w);
                room.fit(size)
            }
            Content::Toggle { view, lines, .. } => {
                let size;
                (*lines, size) = self.text.block(&view.label, LABEL, view.kind.room_for_label(max_w));
                room.fit(view.kind.size_around(size))
            }
            Content::TabList { view, row, .. } => {
                *row = TabRow::new(view.names.iter().map(|name| self.text.run(name, LABEL).width));
                let size = row.size();
                let tabs: Vec<_> = node.children.iter().enumerate().map(|(i, tab)| (*tab, row.tab_size(i))).collect();
                for (tab, size) in tabs {
                    self.measure(tab, Room { most: size, exact: [true; 2], ..room });
                }
                size
            }
            Content::Tab => room.most,
            Content::Mark { side, .. } => [*side; 2],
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
            Content::Component { .. } | Content::Themed(_) | Content::TabPanel(_) => {
                node.children.clone().into_iter().map(|c| self.measure(c, room)).fold([0f32; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])])
            }
            Content::Scroll { view, .. } => {
                let set = view.height;
                let inside = Room { most: [max_w, f32::INFINITY], exact: [room.exact[0], false], ..room };
                let [w, h] = node.children.first().copied().map_or([0.0; 2], |c| self.measure(c, inside));
                let height = room.scrolling_height(set, self.height, h);
                if let (false, Some(scroller)) = (room.size_only, self.scroller_mut(id)) {
                    scroller.fit(height, f64::from(h));
                }
                [room.fit([w, h])[0], height]
            }
            Content::List { .. } => self.measure_list(id, room),
            Content::Layer { .. } if room.size_only => [0.0; 2],
            Content::Layer { view, .. } if view.kind == LayerKind::Menu => [0.0; 2],
            Content::Layer { view, .. } => {
                let fit = view.fit;
                let room = Room::up_to([self.width, self.height].map(|all| (all - 2.0 * WINDOW_MARGIN).max(0.0)));
                for child in node.children.clone() {
                    self.measure_surface(child, fit, room);
                }
                [0.0; 2]
            }
            Content::Flex(_) => self.measure_flex(id, room),
        };
        let rect = &mut self.nodes.get_mut(&id).expect("mounted").rect;
        [rect.w, rect.h] = size;
        size
    }

    /// Measures what a layer shows, as wide as its content needs between the two widths of `fit`.
    fn measure_surface(&mut self, id: NodeId, fit: Option<[f32; 2]>, mut room: Room) {
        if let Some([least, most]) = fit {
            let [natural, _] = if least < most { self.measure(id, Room { most: [f32::INFINITY, room.most[1]], size_only: true, ..room }) } else { [most, 0.0] };
            (room.most[0], room.exact[0]) = (natural.ceil().clamp(least, most).min(room.most[0]), true);
        }
        self.measure(id, room);
    }

    fn place_all(&mut self) {
        self.layers.clear();
        self.drawn_layers.clear();
        self.place(self.root, Spot::default());
    }

    fn place(&mut self, id: NodeId, spot: Spot) {
        let (resized, floats) = (self.resized, self.floats(id));
        let node = self.nodes.get_mut(&id).expect("mounted");
        let spot = node.place_at(spot, resized, floats);
        if let Content::Layer { .. } = &node.content {
            return self.place_layer(id, spot);
        }
        let (rect, children, wraps, scroller) = (node.rect, node.children.clone(), node.wraps(), self.scroller(id));
        let inside = match scroller {
            Some(scroller) => Inside::new_surface(spot.at, scroller.snapped(self.scale), spot),
            None => Inside::new(spot),
        };
        self.place_leavers(id, &inside);
        let flex = match &self.nodes[&id].content {
            Content::Flex(flex) => flex,
            Content::List { view, rows, .. } => {
                let (first, step) = (rows.start, f64::from(view.row_height));
                for (i, child) in children.into_iter().enumerate() {
                    self.place(child, inside.to(0.0, (first + i) as f64 * step));
                }
                return;
            }
            Content::TabList { row, .. } => {
                let places: Vec<_> = (0..children.len()).map(|i| row.tab_place(i)).collect();
                for (child, [x, y]) in children.into_iter().zip(places) {
                    self.place(child, inside.to(x, f64::from(y)));
                }
                return;
            }
            _ => {
                let spot = if wraps { inside.spot } else { inside.to(0.0, 0.0) };
                children.into_iter().for_each(|c| self.place(c, spot.clone()));
                return;
            }
        };
        let (axis, gap, align, padding) = (flex.axis, flex.gap, [flex.main, flex.cross], flex.padding);
        let (main, cross) = (axis as usize, 1 - axis as usize);
        let room = [rect.w - 2.0 * padding[0], rect.h - 2.0 * padding[1]];
        let (floating, children): (Vec<_>, Vec<_>) = children.into_iter().partition(|c| self.floats(*c));
        let offset = |align: Align, space: f32| match align {
            Align::Start => 0.0,
            Align::Center => space / 2.0,
            Align::End => space,
        };
        let sizes: Vec<_> = children.iter().map(|c| [self.nodes[c].rect.w, self.nodes[c].rect.h]).collect();
        let used = sizes.iter().map(|s| s[main]).sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
        let mut at = padding[main] + offset(align[0], room[main] - used);
        let button = is_button(&self.nodes[&id]);
        for (child, size) in children.into_iter().zip(sizes) {
            let mut to = [at; 2];
            to[cross] = padding[cross] + offset(align[1], room[cross] - size[cross]);
            let mut spot = inside.to(to[0], f64::from(to[1]));
            spot.recolors = inside.spot.animate && (button || matches!(self.nodes[&child].content, Content::TabList { .. }));
            self.place(child, spot);
            at += gap + size[main];
        }
        floating.into_iter().for_each(|c| self.place(c, inside.to(0.0, 0.0)));
    }

    fn place_leavers(&mut self, id: NodeId, inside: &Inside) {
        for leaver in self.nodes[&id].leavers.clone() {
            self.place(leaver, inside.to_leaver(&self.nodes[&leaver].animation));
        }
    }

    /// The nearest container around a layer that is more than a component.
    fn anchor(&self, id: NodeId) -> Rect {
        if let Some(button) = self.menu_button(id) {
            return self.nodes[&button].rect;
        }
        let mut parent = self.nodes[&id].parent;
        while let Some(node) = parent.map(|p| &self.nodes[&p]) {
            if !node.wraps() || node.parent.is_none() {
                return node.rect;
            }
            parent = node.parent;
        }
        Rect { w: self.width, h: self.height, ..Rect::default() }
    }

    /// Measures a menu, which gets no more height than there is on the side of its button with more room.
    fn measure_menu(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        let (Content::Layer { view: view::Layer { kind: LayerKind::Menu, fit, .. }, .. }, Some(child)) = (&node.content, node.children.first().copied()) else { return };
        let (anchor, fit) = (self.anchor(id), *fit);
        let taken = LAYER_GAP + WINDOW_MARGIN;
        let most = (anchor.y - taken).max(self.height - anchor.y - anchor.h - taken).max(0.0);
        self.measure_surface(child, fit, Room::up_to([(self.width - 2.0 * WINDOW_MARGIN).max(0.0), most]));
    }

    fn place_layer(&mut self, id: NodeId, spot: Spot) {
        self.measure_menu(id);
        let anchor = self.anchor(id);
        let node = &self.nodes[&id];
        let (Content::Layer { view: layer, .. }, Some(child)) = (&node.content, node.children.first().copied()) else { return };
        let follows = layer.placement.follows_container();
        let Rect { w, h, .. } = self.nodes[&child].rect;
        let (over, under) = (anchor.y - LAYER_GAP - h, anchor.y + anchor.h + LAYER_GAP);
        let fits_over = over >= WINDOW_MARGIN;
        let fits_under = under + h <= self.height - WINDOW_MARGIN;
        let (x, y) = match layer.placement {
            Placement::Center => ((self.width - w) / 2.0, (self.height - h) / 2.0 - if layer.kind == LayerKind::Dialog { DIALOG_RISE } else { 0.0 }),
            Placement::Below => (anchor.x, if fits_under || !fits_over { under } else { over }),
            Placement::Above => (anchor.x, if fits_over || !fits_under { over } else { under }),
            Placement::Corner => (self.width - w - CORNER_MARGIN, self.height - h - CORNER_MARGIN),
        };
        let keep = |at: f32, size: f32, all: f32| at.min(all - WINDOW_MARGIN - size).max(WINDOW_MARGIN);
        let (x, y) = (keep(x, w, self.width), keep(y, h, self.height));
        self.nodes.get_mut(&id).expect("mounted").rect = Rect { x, y, w, h };
        self.follow_origin(id);
        if !spot.leaving {
            self.layers.push(id);
        }
        self.drawn_layers.push((id, None));
        let at = if follows { [anchor.x, anchor.y] } else { [0.0; 2] };
        let inside = Inside::new_surface(at, 0.0, spot);
        self.place_leavers(id, &inside);
        let mut spot = inside.to(x - at[0], f64::from(y - at[1]));
        spot.animate = inside.spot.animate;
        self.place(child, spot);
    }

    fn origin(&self, id: NodeId) -> Option<Origin> {
        let node = self.live(id)?;
        let Content::Flex(flex) = &node.content else { return None };
        Some(Origin { id, rect: node.rect, radius: flex.radius.size(&self.theme_of(id)) })
    }

    /// Keeps the button a dialog returns to where it is now.
    fn follow_origin(&mut self, dialog: NodeId) {
        let node = &self.nodes[&dialog];
        let Content::Layer { origin, next, .. } = &node.content else { return };
        let is_open = node.animation.presence() == 1.0;
        let from = if is_open { next.or(*origin) } else { *origin };
        let next = next.filter(|_| !is_open);
        let from = from.map(|from| self.origin(from.id).unwrap_or(from));
        let Some(Node { content: Content::Layer { origin, next: old, .. }, .. }) = self.nodes.get_mut(&dialog) else { return };
        (*origin, *old) = (from, next);
    }

    fn theme_of(&self, id: NodeId) -> Rc<Theme> {
        let themes = std::iter::successors(Some(id), |id| self.nodes[id].parent).filter_map(|id| match &self.nodes[&id].content {
            Content::Themed(theme) => Some(theme.clone()),
            _ => None,
        });
        themes.take(1).next().unwrap_or_default()
    }

    fn is_modal(&self, id: NodeId) -> bool {
        matches!(self.nodes.get(&id), Some(Node { content: Content::Layer { view: view::Layer { modal: true, .. }, .. }, .. }))
    }

    fn is_menu(&self, id: NodeId) -> bool {
        matches!(self.nodes.get(&id), Some(Node { content: Content::Layer { view: view::Layer { kind: LayerKind::Menu, .. }, .. }, .. }))
    }

    /// The button that a menu belongs to.
    fn menu_button(&self, menu: NodeId) -> Option<NodeId> {
        self.nodes[&menu].parent.filter(|_| self.is_menu(menu)).and_then(|holder| self.nodes[&holder].children.first().copied())
    }

    /// The menu that an item is in.
    fn menu_of(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(&id).filter(|n| matches!(press_kind(n), Some(PressKind::MenuItem { .. })))?;
        std::iter::successors(Some(id), |id| self.nodes[id].parent).find(|id| self.is_menu(*id))
    }

    fn items(&self, menu: NodeId) -> Vec<NodeId> {
        let node = &self.nodes[&menu];
        if let Some(PressKind::MenuItem { .. }) = press_kind(node) { vec![menu] } else { node.children.iter().flat_map(|c| self.items(*c)).collect() }
    }

    /// Moves the keyboard to an item of a menu.
    fn aim(&mut self, item: NodeId, ring: bool) {
        self.set_focus(Some(item), ring);
        self.focus_moved = true;
    }

    /// The open menu that the keyboard is in, or on the button of when it has no items.
    fn focused_menu(&self) -> Option<NodeId> {
        let id = self.focused?;
        self.menu_of(id).or_else(|| self.layers.iter().copied().find(|layer| self.menu_button(*layer) == Some(id)))
    }

    fn close_menu(&mut self) -> bool {
        let Some(menu) = self.focused_menu() else { return false };
        let Content::Layer { view, .. } = &self.nodes[&menu].content else { return false };
        view.on_dismiss.clone().inspect(|close| close()).is_some()
    }

    fn press_key_in(&mut self, menu: NodeId, item: NodeId, key: Key) -> bool {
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

    /// What gets the keyboard in a modal layer that opens.
    fn first_stop(&self, layer: NodeId) -> Option<NodeId> {
        let stops = self.stops();
        let node = &self.nodes[&layer];
        let answers = match &node.content {
            Content::Layer { view: view::Layer { kind: LayerKind::Dialog, .. }, .. } => node.children.first().and_then(|surface| self.nodes[surface].children.last()),
            _ => None,
        };
        let is_answer = |id: &&NodeId| answers.is_some() && std::iter::successors(Some(**id), |id| self.nodes[id].parent).any(|id| Some(&id) == answers);
        stops.iter().find(is_answer).or(stops.first()).copied()
    }

    /// Moves the keyboard into a modal layer or a menu that opened, and back when it closed. Returns whether that scrolled a menu.
    fn follow_holders(&mut self) -> bool {
        let mut back = None;
        while let Some((_, before)) = self.holders.pop_if(|(id, _)| !self.layers.contains(id)) {
            back = Some(before);
        }
        if let Some(before) = back {
            self.move_focus_to(before.into_iter().flatten().find(|id| self.live(*id).is_some()));
        }
        for id in self.layers.clone() {
            let is_new = !self.holders.iter().any(|(holder, _)| *holder == id);
            if self.is_modal(id) && is_new {
                let opened_by = match self.nodes[&id].content {
                    Content::Layer { origin, .. } => origin.map(|origin| origin.id),
                    _ => None,
                };
                let under_toast = self.focused.filter(|id| self.toast_of(*id).is_some()).and(self.toaster.before);
                self.holders.push((id, [self.focused.or(opened_by), under_toast]));
                let first = self.first_stop(id);
                self.move_focus_to(first);
            } else if let Some(button) = self.menu_button(id).filter(|_| is_new) {
                self.holders.push((id, [Some(button), None]));
                self.move_focus_to(Some(button));
            }
        }
        let open = self.holders.last().map(|(id, _)| *id).filter(|id| self.is_menu(*id));
        let waits = |menu: &NodeId| self.focused.is_none_or(|id| Some(id) == self.menu_button(*menu));
        let Some(first) = open.filter(waits).and_then(|menu| self.first_item(menu)) else { return false };
        self.move_focus_to(Some(first));
        self.reveal(first, false);
        true
    }

    fn move_focus_to(&mut self, id: Option<NodeId>) {
        self.set_focus(id, self.focus_ring);
        self.focus_moved = true;
    }

    /// Where kui moved the keyboard by itself since the last call, for a platform with its own focus.
    pub fn take_focus_move(&mut self) -> Option<Option<NodeId>> {
        mem::take(&mut self.focus_moved).then(|| self.focused())
    }

    fn has_tooltip(&self, id: NodeId) -> bool {
        self.live(id).is_some_and(|node| node.tooltip.is_some())
    }

    /// Whether the pointer is on the tooltip, or on its way there.
    fn holds_tooltip(&self) -> bool {
        self.pointer.is_some_and(|(x, y)| self.tooltip.covers(x, y) || self.hovered.is_none() && self.tooltip.holds(x, y))
    }

    /// Whether some of a view is not scrolled away.
    fn is_in_view(&self, id: NodeId) -> bool {
        let r = self.nodes[&id].rect;
        self.scrollers_around(id).iter().map(|area| self.nodes[area].rect).all(|area| r.y < area.y + area.h && r.y + r.h > area.y)
    }

    fn follow_tooltip(&mut self, now: f64) {
        if self.tooltip.owner.is_some_and(|id| !self.has_tooltip(id) || !self.is_in_view(id)) {
            self.tooltip.dismiss();
        }
        let hovered = self.hovered.filter(|id| self.has_tooltip(*id));
        let focused = self.focused.filter(|id| self.focus_ring && self.has_tooltip(*id));
        self.tooltip.reach(Reached { hovered, focused, held: self.holds_tooltip() }, now);
        let Some((id, node)) = self.tooltip.owner.and_then(|id| Some((id, self.nodes.get(&id)?))) else { return };
        let (Some(text), theme) = (&node.tooltip, self.theme_of(id)) else { return };
        let width = self.text.run(text, tooltip::STYLE).width;
        self.tooltip.put(node.rect, text, width, [self.width, self.height], theme);
    }

    /// The toast that a view is in.
    fn toast_of(&self, id: NodeId) -> Option<NodeId> {
        let top = std::iter::successors(Some(id), |id| self.nodes[id].parent).last()?;
        self.toaster.staying().any(|(toast, _)| toast == top).then_some(top)
    }

    /// The newest toast, if a point is on it.
    fn toast_at(&self, x: f32, y: f32) -> Option<NodeId> {
        self.toaster.newest().filter(|id| self.nodes[id].rect.contains(x, y))
    }

    fn pointed_toast(&self) -> Option<NodeId> {
        self.pointer.and_then(|(x, y)| self.toast_at(x, y))
    }

    fn place_toasts(&mut self, theme: &Rc<Theme>) {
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

    fn count_down(&mut self, now: f64) {
        self.toaster.pointed = self.pointed_toast();
        let holders = [self.toaster.pointed, self.focused.and_then(|id| self.toast_of(id)), self.grip.map(|(id, _)| id)];
        for id in self.toaster.count_down(now, |id| holders.contains(&Some(id))) {
            self.close_toast(id, None);
        }
    }

    fn close_toast(&mut self, id: NodeId, side: Option<f32>) {
        let has_keyboard = self.focused.and_then(|id| self.toast_of(id)) == Some(id);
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

    fn paint_toasts(&mut self, theme: &Rc<Theme>) {
        for (i, id) in self.toaster.all().into_iter().enumerate() {
            let (grown, opacity) = self.toaster.drawn(i, self.nodes[&id].rect);
            self.scene.begin_layer(opacity);
            self.paint(id, &Around { theme: theme.clone(), ground: theme.background, opacity, shift: [0.0; 2], slide: [0.0; 2], grown: Some(grown) });
        }
        self.scene.begin_layer(1.0);
    }

    fn scroll_on(&mut self, dt: f32) -> bool {
        let step = |node: &mut Node| match &mut node.content {
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => scroller.animate(dt),
            _ => false,
        };
        self.nodes.values_mut().fold(false, |moving, n| moving | step(n))
    }

    /// Moves everything on by `dt`, and what a hand drags by the time that has `passed`.
    fn animate(&mut self, dt: f32, passed: f32) {
        let held = self.grip.and_then(|(id, grip)| Some((id, grip.at?)));
        let aimed = self.focused.map(|id| &self.nodes[&id]).and_then(|item| {
            let list = item.parent?;
            Some((list, [item.rect.y - self.nodes[&list].rect.y, item.rect.h]))
        });
        for (id, node) in &mut self.nodes {
            let held = held.filter(|(h, _)| h == id).map(|(_, at)| at);
            node.animation.hover.target = f32::from(u8::from(self.hovered == Some(*id)));
            node.animation.press.target = f32::from(u8::from(held.is_some() || self.pressed == Some(*id) && self.hovered == Some(*id)));
            self.animating |= held.is_some_and(|at| node.hold(at, passed));
            if let Content::Input { .. } = node.content {
                node.animation.on.to([f32::from(u8::from(self.focused == Some(*id)))], true);
            }
            if let Content::Flex(Flex { highlight: true, .. }) = node.content {
                node.highlight(aimed.filter(|(list, _)| list == id).map(|(_, at)| at));
            }
            self.animating |= node.animation.step(dt);
        }
        self.animating |= self.tooltip.step(dt);
        let height = self.toaster.newest().map(|id| self.nodes[&id].rect.h);
        self.animating |= self.toaster.step(dt, held.map(|(id, at)| (id, at, passed)), height);
        for id in self.toaster.take_gone() {
            self.unmount(id);
        }
        self.drop_faded();
    }

    fn drop_faded(&mut self) {
        let faded = |id: &NodeId| self.stands_for(*id).iter().any(|n| self.nodes[n].animation.has_left());
        let faded: Vec<_> = self.nodes.iter().filter(|(_, n)| n.leaving).map(|(id, _)| *id).filter(faded).collect();
        for id in faded {
            if let Some(parent) = self.nodes.get(&id).and_then(|n| n.parent) {
                self.nodes.get_mut(&parent).expect("mounted").leavers.retain(|g| *g != id);
                self.unmount(id);
            }
        }
    }

    fn paint(&mut self, id: NodeId, around: &Around) {
        let node = &self.nodes[&id];
        if self.is_away(id) {
            return;
        }
        if let Content::Layer { .. } = node.content {
            self.drawn_layers.iter_mut().filter(|(l, _)| *l == id).for_each(|(_, a)| *a = Some(around.clone()));
            return;
        }
        let mut inner = node.within(around);
        let grown = inner.grown.take_if(|_| matches!(node.content, Content::Flex(_)));
        if inner.opacity <= 0.0 {
            return;
        }
        self.scene.opacity = inner.opacity;
        let theme = &node.animation.palette.drawn(&inner.theme);
        let rect = node.animation.drawn_rect(node.rect, inner.shift);
        let (hover, press) = (node.animation.hover.value, node.animation.press.value);
        let ringed = self.focused == Some(id) && self.focus_ring && self.menu_of(id).is_none();
        let (mut clip, mut ground) = (None, inner.ground);
        let mut brush = Brush { text: &mut self.text, scene: &mut self.scene, scale: self.scale };
        match &node.content {
            Content::Component { .. } | Content::Layer { .. } | Content::Themed(_) | Content::Tab => {}
            Content::TabPanel(_) if ringed => brush.scene.ring(brush.snap(rect), PANEL_RADIUS, theme.accent, ground),
            Content::TabPanel(_) => {}
            Content::Scroll { .. } | Content::List { .. } => clip = Some(brush.scene.narrow(brush.snap(rect))),
            Content::Text { view, lines } => {
                let step = view.size * LINE_HEIGHT;
                let ink = node.animation.fill.drawn();
                for (i, line) in lines.iter().enumerate() {
                    let top = rect.y + step * i as f32;
                    if !brush.scene.shows(top - step, top + 2.0 * step) {
                        continue;
                    }
                    brush.line(line, view.style(), ink, rect.x, rect.y + step * (i as f32 + 0.5));
                }
            }
            Content::Mark { mark, .. } => brush.mark(*mark, brush.snap(rect), node.animation.fill.drawn()),
            Content::Toggle { view, lines, .. } => {
                let feel = Feel { on: node.animation.on.drawn()[0], hover, press, ringed };
                paint_toggle(&mut brush, view, lines, rect, feel, theme, ground);
            }
            Content::TabList { view, row, .. } => {
                paint_tabs(&mut brush, view, row, rect, node.animation.marker.drawn(), ringed, theme);
            }
            Content::Input { .. } => self.paint_input(id, rect, theme),
            Content::Flex(flex) => {
                let (fixed, mut fill, outline) = (flex.radius.size(theme), node.animation.fill.drawn(), node.animation.outline.drawn());
                let (rect, radius) = grown.map_or((rect, fixed), |g| (g.body, g.radius));
                let mut body = brush.snap(rect);
                if let Some(Press { hovered: (tint, most), .. }) = &flex.press {
                    if ringed {
                        brush.scene.ring(body, radius, theme.accent, ground);
                    }
                    let shrink = PRESSED_IN * press / 2.0;
                    body = body.inset(body.w * shrink, body.h * shrink);
                    fill = fill.mix(tint.color(theme).alpha(fill.0[3]), hover * most);
                }
                if flex.raised {
                    brush.scene.shadow(Rect { y: body.y + 16.0, ..body }.inset(22.0, 22.0), (radius - 22.0).max(0.0), 40.0, theme.shadow.alpha(0.2));
                    brush.scene.shadow(Rect { y: body.y + 1.0, ..body }, radius, 2.0, theme.shadow.alpha(0.03));
                }
                let outlined = outline.0[3] > 0.0;
                if outlined {
                    brush.scene.outlined(body, radius, 1.0, outline.over(fill), fill);
                } else if fill.0[3] > 0.0 {
                    brush.scene.rect(body, radius, fill);
                }
                ground = fill.over(ground);
                let shown = node.animation.on.drawn()[0];
                if flex.highlight && shown > 0.0 {
                    let [top, h] = node.animation.marker.drawn();
                    brush.scene.rect(brush.snap(Rect { y: rect.y + top, h, ..rect }), HIGHLIGHT_RADIUS, theme.well.alpha(shown.min(1.0)));
                }
                if let Some(grown) = grown {
                    clip = Some(brush.scene.narrow_round(body, radius));
                    inner.opacity *= grown.inside;
                    (0..2).for_each(|d| inner.shift[d] += grown.shift[d]);
                } else if node.animation.size.is_moving() && (outlined || fill.0[3] > 0.0) {
                    clip = Some(brush.scene.narrow(brush.snap(rect)));
                }
            }
        }
        inner.ground = ground;
        self.paint_inside(id, &inner);
        let Some(clip) = clip else { return };
        self.scene.opacity = inner.opacity;
        if let Some(thumb) = self.scroller(id).and_then(|s| s.thumb(rect)) {
            let held = self.dragged.is_some_and(|(d, _)| d == id) || self.pointer.is_some_and(|(x, y)| bar_strip(rect).contains(x, y));
            self.scene.rect(snap(thumb, self.scale), thumb.w / 2.0, theme.muted.alpha(if held { 0.7 } else { 0.4 }));
        }
        self.scene.clip = clip;
    }

    /// Whether a dialog has come out of a button and is not back in it yet.
    fn is_away(&self, id: NodeId) -> bool {
        self.drawn_layers.iter().any(|(layer, _)| matches!(self.nodes.get(layer), Some(Node { content: Content::Layer { origin: Some(origin), .. }, .. }) if origin.id == id))
    }

    /// The surface of a layer on its way in or out, and how much of it can be seen.
    fn grown(&self, layer: NodeId) -> Option<(Grown, f32)> {
        const MENU_START: f32 = 20.0;
        let node = &self.nodes[&layer];
        let (Content::Layer { origin, .. }, at) = (&node.content, node.animation.presence()) else { return None };
        if at == 1.0 {
            return None;
        }
        let surface = &self.nodes[node.children.first()?];
        let Content::Flex(flex) = &surface.content else { return None };
        let radius = flex.radius.size(&self.theme_of(layer));
        if let Some(button) = self.menu_button(layer).map(|id| self.nodes[&id].rect) {
            let start = Rect { w: button.w, h: MENU_START, ..surface.rect };
            let is_over = surface.rect.y < button.y;
            let start = if is_over { Rect { y: surface.rect.y + surface.rect.h - MENU_START, ..start } } else { start };
            let grown = Grown { body: start.mix(surface.rect, at), radius, inside: eased(0.2, 0.9, at), shift: [0.0; 2] };
            return Some((grown, (2.0 * at).min(1.0)));
        }
        let from = (*origin)?;
        let body = from.rect.mix(surface.rect, at);
        let shift = [body.x - surface.rect.x, body.y - surface.rect.y];
        Some((Grown { body, radius: from.radius + (radius - from.radius) * at, inside: eased(0.35, 1.0, at), shift }, 1.0))
    }

    fn paint_inside(&mut self, id: NodeId, inner: &Around) {
        let node = &self.nodes[&id];
        for child in node.leavers.iter().chain(&node.children).copied().collect::<Vec<_>>() {
            self.paint(child, inner);
        }
    }

    fn paint_layer(&mut self, i: usize) {
        let (id, Some(around)) = &self.drawn_layers[i] else { return };
        let id = *id;
        let Content::Layer { view: layer, .. } = &self.nodes[&id].content else { return };
        let backdrop = if layer.kind == LayerKind::Dialog { DIALOG_BACKDROP } else { BACKDROP };
        let shift = if layer.placement.follows_container() { around.shift } else { around.slide };
        let mut inner = self.nodes[&id].within(&Around { shift, grown: None, ..around.clone() });
        let grown = self.grown(id).map(|(grown, seen)| (grown, seen * around.opacity));
        self.scene.begin_layer(inner.opacity);
        if self.is_modal(id) {
            self.scene.rect(self.window(), 0.0, inner.theme.shadow.alpha(backdrop));
        }
        if let Some((grown, seen)) = grown {
            (inner.grown, inner.opacity) = (Some(grown), seen);
        }
        self.paint_inside(id, &inner);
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
            if matches!(node.content, Content::Layer { .. }) || own && !node.rect.contains(x, y) {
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

    /// The areas that a view scrolls with. A layer is over them and does not.
    fn scrollers_around(&self, id: NodeId) -> Vec<NodeId> {
        let around = std::iter::successors(self.nodes[&id].parent, |p| self.nodes[p].parent);
        around.take_while(|p| !matches!(self.nodes[p].content, Content::Layer { .. })).filter(|p| self.scroller(*p).is_some()).collect()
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

    fn reveal(&mut self, id: NodeId, smooth: bool) {
        let target = self.nodes[&id].rect;
        for area in self.scrollers_around(id) {
            let y = self.nodes[&area].rect.y;
            if let Some(scroller) = self.scroller_mut(area) {
                let top = f64::from(target.y - y) + scroller.state.offset;
                scroller.reveal(top, top + f64::from(target.h), smooth);
            }
        }
        self.stale = true;
    }

    /// Takes the tooltip away, or else runs the dismiss action of the highest layer that has one. Returns `false` when there is none.
    pub fn dismiss(&mut self) -> bool {
        if self.tooltip.dismiss() {
            self.stale = true;
            return true;
        }
        for id in self.layers.iter().rev() {
            let Content::Layer { view: layer, .. } = &self.nodes[id].content else { continue };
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
    ///
    /// Any press takes the tooltip away, and one on the tooltip does nothing else.
    pub fn dismiss_at(&mut self, x: f32, y: f32) -> bool {
        let on_tooltip = self.tooltip.covers(x, y);
        self.stale |= self.tooltip.dismiss();
        if on_tooltip {
            return true;
        }
        if self.toast_at(x, y).is_some() {
            return false;
        }
        for id in self.layers.iter().rev() {
            let node = &self.nodes[id];
            let Content::Layer { view: layer, .. } = &node.content else { continue };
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

    fn paint_input(&mut self, id: NodeId, rect: Rect, theme: &Theme) {
        let node = &self.nodes[&id];
        let Content::Input { view, editor, scroll, .. } = &node.content else { return };
        let mut brush = Brush { text: &mut self.text, scene: &mut self.scene, scale: self.scale };
        let (body, focus, radius) = (brush.snap(rect), node.animation.on.drawn()[0], theme.control_radius);
        let band = theme.focus_band * focus;
        if band > 0.0 {
            brush.scene.rect(body.inset(-band, -band), radius + band, theme.accent.alpha(0.14));
        }
        let outline = theme.input_outline.mix(theme.input_outline_hovered, node.animation.hover.value).mix(theme.accent, focus);
        brush.scene.outlined(body, radius, 1.0 + 0.5 * focus, outline, theme.surface);

        let area = body.inset(INPUT_PADDING, 0.0);
        let (x, middle) = (area.x - scroll, body.y + body.h / 2.0);
        let clip = brush.scene.narrow(Rect { w: area.w + CARET_WIDTH, ..area });
        let run = brush.text.run(&editor.text, INPUT_FONT);
        let span = |r: &Range<usize>| (x + run.x_at(r.start), run.x_at(r.end) - run.x_at(r.start));
        let selection = editor.selection();
        let focused = self.focused == Some(id);
        if focused && !selection.is_empty() {
            let (x, w) = span(&selection);
            brush.scene.rect(Rect { x, y: middle - 10.5, w, h: 21.0 }, 0.0, theme.accent.alpha(0.3));
        }
        let (shown, ink) = if editor.text.is_empty() { (&view.placeholder, theme.muted) } else { (&editor.text, theme.text) };
        brush.line(shown, INPUT_FONT, ink, x, middle);
        if let Some(composing) = &editor.composing {
            let (x, w) = span(composing);
            brush.scene.rect(Rect { x, y: middle + 9.5, w, h: 1.5 }, 0.0, theme.text);
        }
        if focused && self.caret_shown && selection.is_empty() {
            brush.scene.rect(Rect { x: x + run.x_at(editor.caret), y: middle - 9.0, w: CARET_WIDTH, h: 18.0 }, 0.0, theme.accent);
        }
        brush.scene.clip = clip;
    }

    /// The toast or the layer that takes the pointer at a point, or the root. `None` where a modal layer or the tooltip blocks it.
    fn surface_at(&self, x: f32, y: f32) -> Option<NodeId> {
        if self.tooltip.covers(x, y) {
            return None;
        }
        if let Some(toast) = self.toast_at(x, y) {
            return Some(toast);
        }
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
                Content::Layer { .. } => true,
                Content::Scroll { .. } | Content::List { .. } => !node.rect.contains(x, y),
                _ => false,
            };
            if hidden {
                return None;
            }
            node.children.iter().rev().find_map(|c| find(ui, *c, x, y)).or_else(|| (takes_clicks(node) && node.rect.contains(x, y)).then_some(id))
        }
        match self.surface_at(x, y)? {
            root if root == self.root => find(self, root, x, y),
            layer => self.nodes[&layer].children.iter().find_map(|c| find(self, *c, x, y)),
        }
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        let rests = self.pointer == Some((x, y));
        self.pointer = Some((x, y));
        if let Some((id, held)) = self.dragged {
            let area = self.nodes[&id].rect;
            if let Some(scroller) = self.scroller_mut(id) {
                scroller.drag_thumb_to(area, y - held);
            }
            self.stale = true;
            return;
        }
        if let Some((_, grip)) = &mut self.grip {
            grip.move_to(x);
            if grip.at.is_some() {
                self.pressed = None;
                self.stale = true;
                return;
            }
        }
        let hovered = self.target_at(x, y);
        self.stale |= hovered != self.hovered;
        self.hovered = hovered;
        self.stale |= self.holds_tooltip() != self.tooltip.reached.held || self.pointed_toast() != self.toaster.pointed;
        if let Some(item) = hovered.filter(|id| !rests && self.focused != Some(*id) && self.menu_of(*id).is_some()) {
            self.aim(item, false);
        }
    }

    /// Whether the pointer moves a part of a control, so that letting go is not a click.
    pub fn is_dragging(&self) -> bool {
        self.grip.is_some_and(|(_, grip)| grip.at.is_some())
    }

    fn take_grip(&self, id: NodeId, x: f32, y: f32) -> Option<(NodeId, Grip)> {
        let node = &self.nodes[&id];
        match &node.content {
            Content::Toggle { view, .. } => Some((id, view.kind.grip(node.rect, x, y, node.animation.on.drawn()[0])?)),
            Content::Tab => {
                let list = self.tab_list(id)?;
                let node = &self.nodes[&list];
                let Content::TabList { row, .. } = &node.content else { return None };
                let grip = || row.grip(node.animation.marker.drawn(), x);
                Some((list, (self.chosen_tab(list) == Some(id)).then(grip)??))
            }
            _ => None,
        }
    }

    fn end_drag(&mut self) {
        let Some((id, Grip { at: Some(at), .. })) = self.grip.take() else { return };
        self.stale = true;
        if self.toast_of(id).is_some() {
            if let Some(side) = self.toaster.let_go(id, at) {
                self.close_toast(id, Some(side));
            }
            return;
        }
        let Some(node) = self.nodes.get_mut(&id) else { return };
        node.hold(at, 0.0);
        match &node.content {
            Content::Toggle { on, .. } => {
                let [speed] = node.animation.on.let_go();
                let to = knob_lands_on(at, speed);
                if to != *on {
                    self.turn(id, to);
                }
            }
            Content::TabList { row, .. } => {
                let to = row.lands_on(at, node.animation.marker.let_go());
                self.choose(id, to);
            }
            _ => {}
        }
    }

    fn tab_list(&self, tab: NodeId) -> Option<NodeId> {
        let node = &self.nodes[&tab];
        node.parent.filter(|_| matches!(node.content, Content::Tab))
    }

    fn chosen_tab(&self, list: NodeId) -> Option<NodeId> {
        let node = self.nodes.get(&list)?;
        let Content::TabList { view, .. } = &node.content else { return None };
        node.children.get(view.chosen).copied()
    }

    fn choose(&mut self, list: NodeId, to: usize) {
        let Some(Node { content: Content::TabList { view, .. }, .. }) = self.nodes.get(&list) else { return };
        if to != view.chosen {
            view.on_choose.clone()(to);
            self.stale = true;
        }
    }

    /// The tab a key goes to from the chosen one, around the ends.
    fn tab_for(&self, list: NodeId, key: Key) -> Option<usize> {
        let Content::TabList { view, .. } = &self.nodes[&list].content else { return None };
        let count = view.names.len();
        match key {
            _ if count == 0 => None,
            Key::Left => Some((view.chosen + count - 1) % count),
            Key::Right => Some((view.chosen + 1) % count),
            Key::Home => Some(0),
            Key::End => Some(count - 1),
            Key::Enter | Key::Space => Some(view.chosen),
            Key::Up | Key::Down | Key::Tab => None,
        }
    }

    pub fn pointer_left(&mut self) {
        self.end_drag();
        self.stale |= self.hovered.is_some() || self.pressed.is_some() || self.dragged.is_some() || self.tooltip.reached.held || self.toaster.pointed.is_some();
        (self.pointer, self.dragged) = (None, None);
        (self.hovered, self.pressed) = (None, None);
    }

    pub fn pointer_pressed(&mut self, x: f32, y: f32) {
        self.pointer_moved(x, y);
        self.stale |= self.tooltip.press(self.hovered.filter(|id| self.has_tooltip(*id)));
        self.pressed = self.hovered.filter(|id| !self.is_input(*id));
        self.grip = match self.hovered {
            Some(_) => self.pressed.and_then(|id| self.take_grip(id, x, y)),
            None => self.pointed_toast().and_then(|id| Some((id, Grip::new(x, self.toaster.aside(id)?, 1.0, [f32::NEG_INFINITY, f32::INFINITY])))),
        };
        self.stale |= self.pressed.is_some();
    }

    /// Returns what was clicked. The platform decides whether to [`activate`](Self::activate) it.
    pub fn pointer_released(&mut self, x: f32, y: f32) -> Option<NodeId> {
        self.stale |= self.dragged.take().is_some();
        self.pointer_moved(x, y);
        self.end_drag();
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

    /// Does what a click on a view does: runs the action of a button, changes a checkbox or a switch, or chooses a tab.
    pub fn activate(&mut self, id: NodeId) {
        self.opener = None;
        let opener = self.menu_of(id).map_or(Some(id), |menu| self.menu_button(menu));
        match self.live(id).map(|n| &n.content) {
            Some(Content::Flex(Flex { press: Some(press), .. })) => {
                let action = press.on_click.clone();
                (self.opener, self.stale) = (opener, true);
                if let Some(toast) = self.toast_of(id) {
                    self.close_toast(toast, None);
                }
                if let Some(action) = action {
                    action();
                }
            }
            Some(Content::Toggle { on, .. }) => self.turn(id, !on),
            Some(Content::Tab) => {
                let Some(list) = self.tab_list(id) else { return };
                if let Some(i) = self.nodes[&list].children.iter().position(|t| *t == id) {
                    self.choose(list, i);
                }
            }
            _ => {}
        }
    }

    fn turn(&mut self, id: NodeId, to: bool) {
        let Some(Node { content: Content::Toggle { view, on, .. }, .. }) = self.nodes.get_mut(&id) else { return };
        self.stale = true;
        match view.on_change.clone() {
            Some(report) => report(to),
            None => *on = to,
        }
    }

    /// Gives a key to what has the keyboard. Returns `false` when it has no use for it.
    pub fn press_key(&mut self, key: Key) -> bool {
        let Some(id) = self.focused.filter(|id| !self.is_input(*id)) else { return false };
        if let Some(menu) = self.menu_of(id) {
            return self.press_key_in(menu, id, key);
        }
        match (&self.nodes[&id].content, key) {
            (Content::Flex(Flex { press: Some(Press { kind: PressKind::MenuButton { .. }, .. }), .. }), Key::Down) => {
                self.activate(id);
                true
            }
            (_, Key::Tab) => self.close_menu(),
            (Content::TabList { .. }, _) => {
                let to = self.tab_for(id, key);
                to.inspect(|i| self.choose(id, *i)).is_some()
            }
            (Content::Toggle { view, .. }, Key::Enter) if view.kind == ToggleKind::Checkbox => false,
            (Content::TabPanel(_), _) => false,
            (_, Key::Enter | Key::Space) => {
                self.activate(id);
                true
            }
            _ => false,
        }
    }

    /// What has the keyboard. In a tab set, that is the chosen tab.
    pub fn focused(&self) -> Option<NodeId> {
        self.focused.map(|id| self.chosen_tab(id).unwrap_or(id))
    }

    /// Moves the keyboard to a view that takes it, or to nothing. `ring` marks one that was reached from the keyboard.
    ///
    /// A tab that is not chosen gives it to the one that is, and [`take_focus_move`](Self::take_focus_move) tells so.
    pub fn set_focus(&mut self, asked: Option<NodeId>, ring: bool) {
        let id = asked.filter(|id| self.live(*id).is_some()).map(|id| self.tab_list(id).unwrap_or(id));
        let id = id.filter(|id| self.stop_of(*id).is_some());
        self.focus_moved |= id.and_then(|id| self.chosen_tab(id)).is_some_and(|tab| asked != Some(tab));
        if id != self.focused {
            self.finish_composing();
            if self.focused.and_then(|id| self.toast_of(id)).is_none() {
                self.toaster.before = self.focused;
            }
        }
        (self.focused, self.focus_ring) = (id, ring);
        self.restart_caret();
    }

    /// Takes the keyboard away from what has it, for a press on something other than a text field.
    ///
    /// A press on an open menu or on a toast leaves it there.
    pub fn blur_at(&mut self, x: f32, y: f32) {
        if self.surface_at(x, y).is_none_or(|surface| !self.is_menu(surface) && self.toast_of(surface).is_none()) {
            self.set_focus(None, false);
        }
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
        let Some(Node { content: Content::Input { view, editor, .. }, .. }) = self.live(id) else { return };
        if let (Some(action), None) = (view.on_submit.clone(), &editor.composing) {
            action();
        }
    }

    /// Takes over what a platform's own text field holds. The field then decides the selection and scrolling.
    pub fn set_editing(&mut self, id: NodeId, new: Editing) {
        if self.live(id).is_none() {
            return;
        }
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

    /// Moves focus to the next view that takes the keyboard, in reading order, or the previous one, wrapping at the end.
    /// In a menu it closes that instead.
    pub fn move_focus(&mut self, backwards: bool) {
        if self.close_menu() {
            return;
        }
        let stops = self.stops();
        let at = stops.iter().position(|id| Some(*id) == self.focused());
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
            self.reveal(id, true);
        }
    }

    /// Where Tab stops, with what has the keyboard, which can be a panel that is no stop any more.
    fn stops(&self) -> Vec<NodeId> {
        let focused = self.focused();
        self.semantics().into_iter().filter(|s| !s.inert && (s.stop || Some(s.id) == focused)).map(|s| s.id).collect()
    }

    /// What Tab stops at for a view: itself, the chosen tab of a list, or nothing.
    fn stop_of(&self, id: NodeId) -> Option<NodeId> {
        let node = &self.nodes[&id];
        match node.content {
            Content::TabList { .. } => self.chosen_tab(id),
            Content::TabPanel(_) => (!node.children.iter().any(|c| self.has_stop(*c))).then_some(id),
            _ => is_control(node).then_some(id),
        }
    }

    fn has_stop(&self, id: NodeId) -> bool {
        let node = &self.nodes[&id];
        !matches!(node.content, Content::Layer { .. }) && (self.stop_of(id).is_some() || node.children.iter().any(|c| self.has_stop(*c)))
    }

    /// Lists what is on screen for assistive technology, as of the last frame.
    pub fn semantics(&self) -> Vec<Semantics> {
        let mut out = Vec::new();
        self.describe(self.root, None, &mut out);
        for id in &self.layers {
            let node = &self.nodes[id];
            let Content::Layer { view: layer, .. } = &node.content else { continue };
            let (role, rect) = match layer.kind {
                _ if layer.modal => (Role::Modal, self.window()),
                LayerKind::Menu => (Role::Menu, node.rect),
                _ => (Role::Layer, node.rect),
            };
            if layer.modal {
                out.iter_mut().for_each(|s: &mut Semantics| s.inert = true);
            }
            out.push(Semantics::new(*id, role, layer.label.clone(), rect));
            node.children.iter().for_each(|c| self.describe(*c, Some(*id), &mut out));
        }
        for (id, text) in self.toaster.staying() {
            let node = &self.nodes[&id];
            out.push(Semantics::new(id, Role::Status, text.to_string(), node.rect));
            node.children.iter().filter(|c| is_button(&self.nodes[c])).for_each(|c| self.describe(*c, Some(id), &mut out));
        }
        for s in &mut out {
            s.description = self.nodes[&s.id].tooltip.clone().unwrap_or_default();
            s.tooltip = (self.tooltip.owner == Some(s.id)).then_some(self.tooltip.id);
        }
        let mut stops = out.iter().filter_map(|s| self.stop_of(s.id)).collect::<Vec<_>>().into_iter().peekable();
        let newest = self.toaster.newest().filter(|_| !self.layers.iter().any(|id| self.is_modal(*id)));
        let is_reached = |s: &Semantics| s.container.is_none_or(|id| Some(id) == newest || self.toast_of(id).is_none());
        for s in &mut out {
            s.stop = stops.next_if_eq(&s.id).is_some() && s.role != Role::MenuItem && is_reached(s);
        }
        if self.tooltip.owner.is_some() {
            out.push(Semantics::new(self.tooltip.id, Role::Tooltip, self.tooltip.text.clone(), self.tooltip.rect));
        }
        out
    }

    fn describe(&self, id: NodeId, mut container: Option<NodeId>, out: &mut Vec<Semantics>) {
        let node = &self.nodes[&id];
        if let Some(kind) = press_kind(node) {
            let (role, on, open) = match kind {
                PressKind::Button => (Role::Button, None, None),
                PressKind::MenuButton { open } => (Role::Button, None, Some(open)),
                PressKind::MenuItem { chosen } => (Role::MenuItem, chosen, None),
            };
            out.push(Semantics { container, on, open, ..Semantics::new(id, role, self.label(id), node.rect) });
            return;
        }
        match &node.content {
            Content::Text { view, .. } => out.push(Semantics { container, ..Semantics::new(id, Role::Text, view.content.clone(), node.rect).in_style(view.style()) }),
            Content::Toggle { view, on, .. } => {
                let role = match view.kind {
                    ToggleKind::Checkbox => Role::Checkbox,
                    ToggleKind::Switch => Role::Switch,
                };
                out.push(Semantics { container, on: Some(*on), ..Semantics::new(id, role, view.label.clone(), node.rect) });
            }
            Content::TabList { view, .. } => {
                out.push(Semantics { container, ..Semantics::new(id, Role::TabList, view.label.clone(), node.rect) });
                for (i, (tab, name)) in node.children.iter().zip(&view.names).enumerate() {
                    let item = Semantics::new(*tab, Role::Tab, name.clone(), self.nodes[tab].rect);
                    out.push(Semantics { container: Some(id), on: Some(i == view.chosen), ..item });
                }
                return;
            }
            Content::TabPanel(name) => {
                let tab = out.iter_mut().rfind(|s| s.role == Role::Tab && s.on == Some(true));
                let pair = tab.map(|tab| {
                    tab.pair = Some(id);
                    tab.id
                });
                out.push(Semantics { container, pair, ..Semantics::new(id, Role::TabPanel, name.clone(), node.rect) });
                container = Some(id);
            }
            Content::Input { view, editor, .. } => out.push(Semantics {
                value: editor.text.clone(),
                placeholder: view.placeholder.clone(),
                container,
                ..Semantics::new(id, Role::Input, view.label.clone(), node.rect).in_style(INPUT_FONT)
            }),
            Content::Scroll { scroller, .. } | Content::List { scroller, .. } => {
                let scroll = ScrollState { offset: scroller.snapped(self.scale), ..scroller.state };
                out.push(Semantics { container, scroll, ..Semantics::new(id, Role::Scroll, String::new(), node.rect) });
                container = Some(id);
            }
            Content::Layer { .. } => return,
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
        state::clear_dirty(self.toaster.id);
        state::release(self.toaster.cell.take());
    }
}

fn present(elements: Vec<Element>, first: usize) -> impl Iterator<Item = (usize, Element)> {
    elements.into_iter().enumerate().filter(|(_, e)| !matches!(e.kind, Kind::Nothing)).map(move |(i, e)| (first + i, e))
}

fn at_hidden_ends(rows: &[NodeId], picked: impl Fn(&NodeId) -> bool, above: bool, below: bool) -> Vec<usize> {
    let start = if above { rows.iter().take_while(|r| picked(r)).count() } else { 0 };
    let end = if below { rows.iter().rev().take_while(|r| picked(r)).count() } else { 0 };
    (0..rows.len()).filter(|i| *i < start || *i >= rows.len() - end).collect()
}

fn press_kind(node: &Node) -> Option<PressKind> {
    match &node.content {
        Content::Flex(Flex { press: Some(press), .. }) => Some(press.kind),
        _ => None,
    }
}

fn is_button(node: &Node) -> bool {
    press_kind(node).is_some()
}

/// Whether it takes the keyboard. A tab list does so for its tabs.
fn is_control(node: &Node) -> bool {
    is_button(node) || matches!(node.content, Content::Input { .. } | Content::Toggle { .. } | Content::TabList { .. })
}

fn takes_clicks(node: &Node) -> bool {
    match node.content {
        Content::Tab => true,
        Content::TabList { .. } => false,
        _ => is_control(node),
    }
}
