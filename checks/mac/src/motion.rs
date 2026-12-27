use std::time::Duration;

use kui_core::{Role, Ui, component};
use kui_desktop::Moment;
use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};

use crate::{
    hand::ESCAPE,
    script::{FRAME, SETTLE, Step, WINDOW, play},
};

const LONG: Duration = Duration::from_millis(900);
const KNOB: [f32; 2] = [20.0, 20.0];

struct Kept {
    reduce_next: Option<bool>,
    frames: usize,
    knob_x: Vec<f32>,
    backdrop: Vec<f32>,
    dialog: Vec<bool>,
}

impl Kept {
    fn look(&mut self) {
        self.frames = 0;
        self.knob_x.clear();
        self.backdrop.clear();
        self.dialog.clear();
    }

    fn on_the_way(&self) -> usize {
        let ends = [self.knob_x.iter().copied().fold(f32::MAX, f32::min), self.knob_x.iter().copied().fold(f32::MIN, f32::max)];
        self.knob_x.iter().filter(|x| ends.iter().all(|e| (*x - e).abs() > 2.0)).count()
    }

    fn distance(&self) -> f32 {
        self.knob_x.last().zip(self.knob_x.first()).map_or(0.0, |(a, b)| (a - b).abs())
    }
}

fn watch(moment: Moment, ui: &mut Ui, kept: &mut Kept) {
    if let Some(reduced) = kept.reduce_next.take() {
        ui.set_reduced_motion(reduced);
    }
    let Moment::Drawn(quads) = moment else { return };
    kept.frames += 1;
    kept.knob_x.extend(quads.iter().find(|q| q.rect[2..] == KNOB && q.params[2] == 0.0).map(|q| q.rect[0]));
    kept.backdrop.push(quads.iter().find(|q| q.rect[2..] == WINDOW).map_or(0.0, |q| q.color[3]));
    kept.dialog.push(ui.semantics().iter().any(|s| s.role == Role::Modal));
}

fn steps() -> Vec<(Duration, Step<Kept>)> {
    let mut steps: Vec<(Duration, Step<Kept>)> = Vec::new();
    let mut then = |wait: Duration, step: Step<Kept>| steps.push((wait, step));
    then(FRAME, Box::new(|_, s| s.reduce_next = Some(false)));
    then(FRAME, Box::new(|h, s| {
        s.look();
        h.press("스위치", 0);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("the knob of the switch moves over many frames", s.on_the_way() >= 4 && s.distance() == 24.0);
        h.press("대화상자 열기", 0);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("the dialog opens with the keyboard inside", h.keyboard_is_in_modal() && s.backdrop.last() == Some(&0.45));
        s.look();
        h.key(ESCAPE);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("closing it takes it away from a screen reader at once", s.dialog.first() == Some(&false) && !s.dialog.contains(&true));
        s.ok("it is still drawn then", s.backdrop.first().is_some_and(|d| *d > 0.0));
        s.ok("the keyboard has left it", h.focused().is_none_or(|f| f.container.is_none()));
        s.ok("it fades over several frames and is gone", s.backdrop.iter().filter(|d| **d > 0.0 && **d < 0.45).count() >= 3 && s.backdrop.last() == Some(&0.0));
        s.look();
    }));
    then(SETTLE * 2, Box::new(|_, s| {
        s.ok("no frames once everything has settled", s.frames == 0);
        s.reduce_next = Some(true);
    }));
    then(FRAME, Box::new(|h, s| {
        s.look();
        h.press("스위치", 0);
    }));
    then(LONG, Box::new(|_, s| {
        s.ok("with reduced motion the knob jumps", s.on_the_way() == 0 && !s.knob_x.is_empty());
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: AppKit's own notification, posted without an object.
        unsafe { center.postNotificationName_object(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification, None) };
    }));
    then(SETTLE, Box::new(|h, s| {
        s.look();
        h.press("스위치", 0);
    }));
    then(LONG, Box::new(|_, s| {
        let reduced = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        s.ok(&format!("a notice from macOS brings back its own setting, which is {}", if reduced { "on" } else { "off" }), (s.on_the_way() < 4) == reduced && !s.knob_x.is_empty());
    }));
    steps
}

pub fn run() {
    let font = include_bytes!("../../../assets/fonts/NotoSansKR-hangul.ttf");
    let ui = Ui::new(component(crate::example_motion::moves), vec![font.to_vec()]);
    let kept = Kept { reduce_next: None, frames: 0, knob_x: Vec::new(), backdrop: Vec::new(), dialog: Vec::new() };
    play("motion", ui, steps(), kept, watch);
}
