#![allow(dead_code)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use kui_core::{Clipboard, Color, Cx, Key, Role, Semantics, State, Ui, View, column, component};

pub const FRAME: f64 = 1.0 / 60.0;
pub const RED: Color = Color::rgb(255, 0, 0);

/// What the handlers of an app were called with, one after another.
pub type Heard<T> = Rc<RefCell<Vec<T>>>;

#[derive(Clone, Default)]
pub struct Board(Rc<RefCell<Option<String>>>);

impl Board {
    pub fn with(text: &str) -> Self {
        Self(Rc::new(RefCell::new(Some(text.into()))))
    }

    pub fn copied(&self) -> Option<String> {
        self.0.borrow().clone()
    }
}

impl Clipboard for Board {
    fn text(&mut self) -> Option<String> {
        self.0.borrow().clone()
    }

    fn set_text(&mut self, text: &str) -> bool {
        *self.0.borrow_mut() = Some(text.into());
        true
    }

    fn has_text(&mut self) -> bool {
        self.0.borrow().is_some()
    }
}

pub fn font() -> Vec<Vec<u8>> {
    vec![include_bytes!("../../../../assets/fonts/KuiSans-counter.ttf").to_vec()]
}

pub fn screen(root: impl View) -> Ui {
    let mut ui = Ui::new(root, font());
    ui.resize(400.0, 300.0, 2.0);
    ui.frame(0.0);
    ui
}

pub fn labels(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().map(|s| s.label).collect()
}

pub fn find(ui: &Ui, label: &str) -> Semantics {
    ui.semantics().into_iter().find(|s| s.label == label).unwrap_or_else(|| panic!("no {label:?} in {:?}", labels(ui)))
}

pub fn role(ui: &Ui, role: Role) -> Option<Semantics> {
    ui.semantics().into_iter().find(|s| s.role == role)
}

pub fn find_role(ui: &Ui, wanted: Role) -> Semantics {
    role(ui, wanted).unwrap_or_else(|| panic!("no {wanted:?} on screen"))
}

pub fn focused(ui: &Ui) -> Option<String> {
    let id = ui.focused()?;
    ui.semantics().into_iter().find(|s| s.id == id).map(|s| s.label)
}

pub fn menu_items(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().filter(|s| s.role == Role::MenuItem).map(|s| s.label).collect()
}

pub fn areas(ui: &Ui) -> Vec<Semantics> {
    ui.semantics().into_iter().filter(|s| matches!(s.role, Role::Scroll | Role::List)).collect()
}

pub fn press(ui: &mut Ui, key: Key) -> bool {
    let used = ui.press_key(key);
    ui.frame(0.0);
    used
}

pub fn click(ui: &mut Ui, label: &str) {
    let r = find(ui, label).rect;
    click_at(ui, 0.0, r.x + r.w / 2.0, r.y + r.h / 2.0);
}

pub fn click_at(ui: &mut Ui, now: f64, x: f32, y: f32) {
    ui.pointer_pressed(x, y);
    if let Some(id) = ui.pointer_released(x, y) {
        ui.activate(id);
    }
    ui.frame(now);
}

/// Presses at a point and moves the pointer by each of `steps` pixels, with a frame after each. Returns where it is then.
pub fn drag(ui: &mut Ui, now: &mut f64, (mut x, y): (f32, f32), steps: &[f32]) -> (f32, f32) {
    ui.pointer_pressed(x, y);
    for step in steps {
        x += step;
        ui.pointer_moved(x, y);
        *now += FRAME;
        ui.frame(*now);
    }
    (x, y)
}

#[track_caller]
pub fn near(x: f32, y: f32) {
    assert!((x - y).abs() < 0.01, "{x} is not {y}");
}

pub fn boxed(color: Color, w: f32, h: f32) -> kui_core::Flex {
    column(None::<&str>).padding(h / 2.0).width(w).background(color)
}

pub fn drawn(ui: &mut Ui, now: f64, color: Color) -> Vec<[f32; 5]> {
    let quads = ui.frame(now).quads.iter().filter(|q| q.params[2] == 0.0 && q.color[..3] == color.0[..3]);
    quads.map(|q| [q.rect[0], q.rect[1], q.rect[2], q.rect[3], q.color[3]]).collect()
}

pub fn film(ui: &mut Ui, now: &mut f64, color: Color) -> Vec<[f32; 5]> {
    film_of(ui, now, |ui, now| drawn(ui, now, color).first().copied()).into_iter().flatten().collect()
}

/// What `read` sees in each frame until nothing moves.
pub fn film_of<T: std::fmt::Debug>(ui: &mut Ui, now: &mut f64, mut read: impl FnMut(&mut Ui, f64) -> T) -> Vec<T> {
    let mut shots = Vec::new();
    while ui.needs_frame() {
        *now += FRAME;
        shots.push(read(ui, *now));
        assert!(shots.len() < 200 && *now < 100.0, "it never settles: {:?}", shots.last());
    }
    shots
}

pub fn with_state<T: Clone + 'static>(first: T, render: impl Fn(T) -> kui_core::Element + 'static) -> (Ui, State<T>, Rc<Cell<usize>>) {
    let (kept, runs) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(0)));
    let (k, r) = (kept.clone(), runs.clone());
    let ui = screen(component(move |cx: &mut Cx| {
        let state = cx.state(|| first.clone());
        k.set(Some(state));
        r.set(r.get() + 1);
        render(state.get())
    }));
    (ui, kept.get().unwrap(), runs)
}
