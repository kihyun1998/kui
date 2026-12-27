use std::time::{Duration, Instant};

use kui_core::{Role, Ui, component};
use kui_desktop::{Moment, run_watched};

use crate::hand::{ENTER, ESCAPE, Glide, Hand, TAB};

const FRAME: Duration = Duration::from_millis(16);
const SETTLE: Duration = Duration::from_millis(300);
const LIST: (f32, f32) = (250.0, 350.0);
const ROW_PADDING: f32 = 12.0;
const SWIPES: usize = 10;
const GLIDES: usize = 40;

type Step = Box<dyn FnOnce(&Hand, &mut Seen)>;

#[derive(Default)]
struct Seen {
    failed: usize,
    offset: f64,
    button: Option<u64>,
}

impl Seen {
    fn ok(&mut self, name: &str, good: bool) {
        println!("{} list: {name}", if good { "ok  " } else { "FAIL" });
        self.failed += usize::from(!good);
    }
}

fn steps() -> Vec<(Duration, Step)> {
    let mut steps: Vec<(Duration, Step)> = Vec::new();
    let mut then = |wait: Duration, step: Step| steps.push((wait, step));
    then(FRAME, Box::new(|h, s| {
        let list = h.screen.iter().find(|s| s.role == Role::Scroll).expect("a list is on screen").rect;
        let ends = h.screen.iter().filter(|s| s.role == Role::Button && s.label == "지우기").map(|b| b.rect.x + b.rect.w);
        let ends: Vec<_> = ends.collect();
        s.ok("the button of every row ends at the right edge", ends.len() > 5 && ends.iter().all(|e| (e - (list.x + list.w - ROW_PADDING)).abs() < 0.1));
    }));
    for _ in 0..SWIPES {
        then(FRAME, Box::new(|h, _| h.trackpad(LIST.0, LIST.1, 40, Glide::Fingers)));
    }
    then(SETTLE, Box::new(|h, s| {
        s.offset = h.offset();
        s.ok("the trackpad scrolls", s.offset == 400.0);
    }));
    for i in 0..GLIDES {
        let glide = if i == 0 { Glide::Begins } else { Glide::GoesOn };
        then(FRAME, Box::new(move |h, _| h.trackpad(LIST.0, LIST.1, (40.0 * 0.9f32.powi(i as i32)) as i32, glide)));
    }
    then(SETTLE, Box::new(|h, s| {
        s.ok("it glides on after the fingers lift", h.offset() > s.offset + 300.0);
        h.trackpad(LIST.0, LIST.1, -5000, Glide::Fingers);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("it stops at the top", h.offset() == 0.0);
        h.press("지우기", 1);
    }));
    for name in ["a click opens the dialog with the keyboard inside", "Tab stays inside", "Tab stays inside again"] {
        then(SETTLE, Box::new(move |h, s| {
            s.ok(name, h.keyboard_is_in_modal());
            h.key(TAB);
        }));
    }
    then(SETTLE, Box::new(|h, _| h.key(ESCAPE)));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Escape closes it", !h.shows(Role::Modal));
        h.press("지우기", 1);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("it opens again", h.shows(Role::Modal));
        h.click(40.0, 600.0);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click outside closes it", !h.shows(Role::Modal));
        h.press("메뉴", 0);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("the menu opens", h.shows(Role::Layer));
        h.press("지우기", 4);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click on another button only closes the menu", !h.shows(Role::Layer) && !h.shows(Role::Modal));
        h.press("지우기", 4);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("the next click works", h.shows(Role::Modal));
        h.key(ESCAPE);
    }));
    for _ in 0..3 {
        then(SETTLE, Box::new(|h, _| h.key(TAB)));
    }
    then(SETTLE, Box::new(|h, s| {
        s.button = h.focused().filter(|b| b.label == "지우기").map(|b| b.id);
        s.ok("Tab reaches the button of a row", s.button.is_some());
        h.key(ENTER);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Enter opens the dialog", h.keyboard_is_in_modal());
        h.key(ESCAPE);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("closing it gives the keyboard back to that button", s.button.is_some() && h.ui.focused() == s.button && !h.shows(Role::Modal));
    }));
    steps
}

pub fn ui() -> Ui {
    let font = include_bytes!("../../../assets/fonts/NotoSansKR-hangul.ttf");
    Ui::new(component(crate::example_list::mail), vec![font.to_vec()])
}

pub fn run() {
    let mut steps = steps().into_iter();
    let mut seen = Seen::default();
    let mut next = Instant::now() + Duration::from_millis(1500);
    let mut waiting = steps.next();
    run_watched(ui(), "kui check".into(), (560.0, 640.0), move |moment, ui, window| {
        if moment != Moment::Waiting || Instant::now() < next {
            return;
        }
        let Some((_, step)) = waiting.take() else {
            println!("{}", if seen.failed == 0 { "all passed".to_string() } else { format!("{} failed", seen.failed) });
            std::process::exit(i32::from(seen.failed > 0));
        };
        step(&Hand::new(ui, window), &mut seen);
        waiting = steps.next();
        next = Instant::now() + waiting.as_ref().map_or(SETTLE, |(wait, _)| *wait);
    });
}
