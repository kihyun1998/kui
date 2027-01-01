use std::{
    ops::{ControlFlow, Deref, DerefMut},
    time::{Duration, Instant},
};

use kui_core::Ui;
use kui_desktop::{Moment, run_watched};

use crate::hand::Hand;

pub const FRAME: Duration = Duration::from_millis(16);
pub const SETTLE: Duration = Duration::from_millis(300);
pub const WINDOW: [f32; 2] = [560.0, 640.0];
const START: Duration = Duration::from_millis(1500);

pub struct Seen<T> {
    check: &'static str,
    failed: usize,
    kept: T,
}

impl<T> Seen<T> {
    pub fn ok(&mut self, name: &str, good: bool) {
        println!("{} {}: {name}", if good { "ok  " } else { "FAIL" }, self.check);
        self.failed += usize::from(!good);
    }
}

impl<T> Deref for Seen<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.kept
    }
}

impl<T> DerefMut for Seen<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.kept
    }
}

pub type Step<T> = Box<dyn FnOnce(&Hand, &mut Seen<T>)>;

pub fn play<T: 'static>(check: &'static str, ui: Ui, steps: Vec<(Duration, Step<T>)>, kept: T, watch: impl FnMut(Moment, &mut Ui, &mut T) + 'static) {
    play_in(WINDOW, check, ui, steps, kept, watch);
}

/// Like [`play`], in a window of another size.
pub fn play_in<T: 'static>(
    window: [f32; 2],
    check: &'static str,
    ui: Ui,
    steps: Vec<(Duration, Step<T>)>,
    kept: T,
    mut watch: impl FnMut(Moment, &mut Ui, &mut T) + 'static,
) {
    let mut seen = Seen { check, failed: 0, kept };
    let mut steps = steps.into_iter();
    let mut next = Instant::now() + START;
    let mut waiting = steps.next();
    run_watched(ui, "kui check".into(), window.into(), move |moment, ui, window| {
        watch(moment, ui, &mut seen.kept);
        if !matches!(moment, Moment::Waiting) || Instant::now() < next {
            return ControlFlow::Continue(());
        }
        let Some((_, step)) = waiting.take() else {
            println!("{}", if seen.failed == 0 { "all passed".to_string() } else { format!("{} failed", seen.failed) });
            std::process::exit(i32::from(seen.failed > 0));
        };
        step(&Hand::new(ui, window), &mut seen);
        waiting = steps.next();
        next = Instant::now() + waiting.as_ref().map_or(SETTLE, |(wait, _)| *wait);
        ControlFlow::Continue(())
    });
}
