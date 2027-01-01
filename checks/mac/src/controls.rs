use std::time::Duration;

use kui_core::{Cursor, Quad, Rect, Role, Theme, Ui, component};
use kui_desktop::Moment;

use crate::{
    hand::{END, ENTER, HOME, Hand, LEFT, RIGHT, SPACE, TAB, on_the_way},
    reader::{self, Item},
    script::{FRAME, SETTLE, Step, play},
};

const LONG: Duration = Duration::from_millis(700);
const DARK: &str = "어두운 화면";
const AGREED: &str = "알림에 동의합니다";
const SEND: &str = "보내기";
const PULLS: u8 = 8;

#[derive(Default)]
struct Kept {
    reduce_next: Option<bool>,
    frames: usize,
    knob_x: Vec<f32>,
    marker_x: Vec<f32>,
    /// Each value the switch for the dark theme had, without repeats.
    dark: Vec<bool>,
}

fn watch(moment: Moment, ui: &mut Ui, kept: &mut Kept) {
    if let Some(reduced) = kept.reduce_next.take() {
        ui.set_reduced_motion(reduced);
    }
    let Moment::Drawn(quads) = moment else { return };
    let start_of = |found: &dyn Fn(&&Quad) -> bool| quads.iter().filter(|q| q.params[2] == 0.0).find(found).map(|q| q.rect[0]);
    kept.frames += 1;
    kept.knob_x.extend(start_of(&|q| q.rect[3] == 17.0 && q.rect[2] < 23.0 && q.color == Theme::light().on_accent.0 && q.rect[0] > 300.0));
    kept.marker_x.extend(start_of(&|q| q.rect[3] == 34.0 && q.params[1] == 0.0));
    let dark = ui.semantics().iter().find(|s| s.label == DARK).and_then(|s| s.on);
    if dark != kept.dark.last().copied() {
        kept.dark.extend(dark);
    }
}

fn is_on(h: &Hand, role: Role, label: &str) -> bool {
    h.find(role, label).on == Some(true)
}

fn middle(r: Rect) -> f32 {
    r.y + r.h / 2.0
}

/// The middle of the knob of the switch for the dark theme, at either end.
fn knob(h: &Hand, on: bool) -> (f32, f32) {
    let r = h.find(Role::Switch, DARK).rect;
    (r.x + r.w - if on { 11.5 } else { 28.5 }, middle(r))
}

fn chosen(h: &Hand, name: &str) -> bool {
    let panel = h.screen.iter().find(|s| s.role == Role::TabPanel);
    is_on(h, Role::Tab, name) && panel.is_some_and(|p| p.label == name)
}

fn told_of_send(h: &Hand) -> Item {
    reader::read(h).into_iter().find(|item| item.name == SEND).expect("macOS is told of the button")
}

fn sent_none(h: &Hand) -> bool {
    h.texts(Role::Text).iter().any(|text| text == "0번 보냈습니다")
}

fn steps() -> Vec<(Duration, Step<Kept>)> {
    let mut steps: Vec<(Duration, Step<Kept>)> = Vec::new();
    let mut then = |wait: Duration, step: Step<Kept>| steps.push((wait, step));
    then(FRAME, Box::new(|h, s| {
        s.reduce_next = Some(false);
        reader::read(h);
        h.press(SEND, 0);
        let r = h.find(Role::Button, SEND).rect;
        h.hover(r.x + 10.0, middle(r));
    }));
    then(SETTLE, Box::new(|h, s| {
        let told = told_of_send(h);
        s.ok("macOS is told that a button is disabled, and cannot press it", !told.is_enabled() && !told.press());
        s.ok("the cursor over it stays the usual one", h.ui.cursor() == Cursor::Default);
        let r = h.find(Role::Input, "이름").rect;
        h.click(r.x + 20.0, middle(r));
        h.key(TAB);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Tab passes over it", h.focused().is_some_and(|f| f.label == "처음으로"));
        let r = h.find(Role::Checkbox, AGREED).rect;
        h.click(r.x + 8.0, middle(r));
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click on the box ticks it", is_on(h, Role::Checkbox, AGREED));
        s.ok("the disabled button heard nothing, and can be used now", sent_none(h) && told_of_send(h).is_enabled());
        let r = h.find(Role::Checkbox, AGREED).rect;
        h.click(r.x + 60.0, middle(r));
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click on its label takes the tick away", !is_on(h, Role::Checkbox, AGREED));
        h.key(TAB);
        h.key(SPACE);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Space ticks it", is_on(h, Role::Checkbox, AGREED));
        h.key(ENTER);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Enter does not", is_on(h, Role::Checkbox, AGREED));
        s.knob_x.clear();
        let (x, y) = knob(h, false);
        h.click(x, y);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("a click turns the switch on, and its knob moves over many frames", is_on(h, Role::Switch, DARK) && on_the_way(&s.knob_x) >= 4);
        s.dark.clear();
        s.dark.push(true);
        let (x, y) = knob(h, true);
        h.take(x, y);
    }));
    for i in 1..=PULLS {
        then(FRAME, Box::new(move |h, _| {
            let (x, y) = knob(h, true);
            h.pull(x - 17.0 * f32::from(i) / f32::from(PULLS), y);
        }));
    }
    then(SETTLE, Box::new(|h, s| {
        s.ok("a dragged switch waits until it is let go", h.ui.is_dragging() && is_on(h, Role::Switch, DARK));
        let (x, y) = knob(h, false);
        h.let_go(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("then it changes once", s.dark == [true, false]);
        s.marker_x.clear();
        let r = h.find(Role::Tab, "하루").rect;
        h.click(r.x + 10.0, middle(r));
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("a click chooses a tab, and the marker moves over many frames", chosen(h, "하루") && on_the_way(&s.marker_x) >= 4);
        (0..5).for_each(|_| h.key(TAB));
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Tab reaches the chosen tab", h.focused().is_some_and(|f| f.label == "하루"));
        h.key(RIGHT);
    }));
    for (name, key, wanted) in [("Right goes around to the first tab", LEFT, "지구본"), ("Left goes around to the last", HOME, "하루"), ("Home goes to the first", END, "지구본")] {
        then(SETTLE, Box::new(move |h, s| {
            s.ok(name, chosen(h, wanted) && h.focused().is_some_and(|f| f.label == wanted));
            h.key(key);
        }));
    }
    then(LONG, Box::new(|h, s| {
        s.ok("End goes to the last", chosen(h, "하루"));
        h.key(TAB);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Tab goes on to a panel with only text", h.focused().is_some_and(|f| f.role == Role::TabPanel));
        let r = h.find(Role::Tab, "하루").rect;
        h.take(r.x + r.w / 2.0, middle(r));
    }));
    for i in 1..=PULLS {
        then(FRAME, Box::new(move |h, _| {
            let [to, from] = ["지구본", "하루"].map(|name| h.find(Role::Tab, name).rect);
            h.pull(from.x + from.w / 2.0 + (to.x - from.x) * f32::from(i) / f32::from(PULLS), middle(from));
        }));
    }
    then(SETTLE, Box::new(|h, s| {
        s.ok("while the marker is dragged the content stays", h.ui.is_dragging() && chosen(h, "하루"));
        let r = h.find(Role::Tab, "지구본").rect;
        h.let_go(r.x, middle(r));
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("it changes when the marker is let go", chosen(h, "지구본"));
        s.frames = 0;
    }));
    then(SETTLE * 2, Box::new(|_, s| {
        s.ok("no frames once everything has settled", s.frames == 0);
        s.reduce_next = Some(true);
    }));
    then(FRAME, Box::new(|h, s| {
        s.knob_x.clear();
        let (x, y) = knob(h, false);
        h.click(x, y);
    }));
    then(LONG, Box::new(|h, s| s.ok("with reduced motion the knob jumps", is_on(h, Role::Switch, DARK) && !s.knob_x.is_empty() && on_the_way(&s.knob_x) == 0)));
    steps
}

pub fn run() {
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf");
    let ui = Ui::new(component(crate::example_controls::controls), vec![font.to_vec()]);
    play("controls", ui, steps(), Kept::default(), watch);
}
