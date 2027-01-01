//! Opens an example in a real window, looks at what it draws and closes it. See `docs/agents/checks.md`.

#[allow(dead_code)]
#[path = "../../../examples/motion/src/main.rs"]
mod example_motion;
mod setting;

use std::{
    cell::Cell,
    collections::VecDeque,
    env,
    ops::ControlFlow,
    process::exit,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use kui_core::{Quad, Ui, component};
use kui_desktop::{Moment, run_watched};
use setting::Setting;

const SIZE: (f32, f32) = (560.0, 640.0);
const KNOB: [f32; 2] = [20.0, 20.0];
const TRAVEL: f32 = 24.0;
const LOOK: Duration = Duration::from_millis(700);
const PATIENCE: Duration = Duration::from_secs(10);
const LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
struct Turn {
    name: &'static str,
    set: Option<bool>,
    reduced: bool,
    patience: Duration,
}

const MOVES: Turn = Turn { name: "the example moves", set: None, reduced: false, patience: PATIENCE };

const STOPS: Turn = Turn { name: "motion is reduced once the system has answered", set: None, reduced: true, patience: PATIENCE };

const FOLLOWS: [Turn; 3] = [
    Turn { name: "motion is reduced from the first frame", set: None, reduced: true, patience: Duration::ZERO },
    Turn { name: "turning the setting off brings motion back", set: Some(false), reduced: false, patience: PATIENCE },
    Turn { name: "turning it on again reduces motion", set: Some(true), reduced: true, patience: PATIENCE },
];

struct Check {
    setting: Option<Setting>,
    turns: VecDeque<Turn>,
    opened: bool,
    began: Instant,
    pressed: Instant,
    knob: Vec<f32>,
    failed: Rc<Cell<bool>>,
}

impl Check {
    fn ok(&self, name: &str, good: bool) {
        println!("{} window: {name}", if good { "ok  " } else { "FAIL" });
        self.failed.set(self.failed.get() || !good);
    }

    fn press(&mut self, ui: &mut Ui) {
        self.knob.drain(..self.knob.len().saturating_sub(1));
        self.pressed = Instant::now();
        let switch = ui.semantics().iter().find(|s| s.label == "스위치").map(|s| s.id);
        ui.activate(switch.expect("the example has a switch"));
    }

    fn begin(&mut self, ui: &mut Ui) -> ControlFlow<()> {
        let Some(turn) = self.turns.front() else { return ControlFlow::Break(()) };
        if let (Some(on), Some(setting)) = (turn.set, &self.setting) {
            setting.reduce(on);
        }
        self.began = Instant::now();
        self.press(ui);
        ControlFlow::Continue(())
    }

    fn drawn(&mut self, quads: &[Quad], ui: &mut Ui) -> ControlFlow<()> {
        self.knob.extend(quads.iter().find(|q| q.rect[2..] == KNOB && q.params[2] == 0.0).map(|q| q.rect[0]));
        if self.opened {
            return ControlFlow::Continue(());
        }
        self.opened = true;
        self.ok(&format!("it opened and drew its first frame, after {} ms", self.began.elapsed().as_millis()), !quads.is_empty());
        self.begin(ui)
    }

    fn waiting(&mut self, ui: &mut Ui) -> ControlFlow<()> {
        let Some(turn) = self.turns.front().copied().filter(|_| self.opened && self.pressed.elapsed() > LOOK) else {
            return ControlFlow::Continue(());
        };
        let (from, to) = (self.knob.first().copied(), self.knob.last().copied());
        let between = self.knob.iter().filter(|x| Some(**x) != from && Some(**x) != to).count();
        let arrived = from.zip(to).is_some_and(|(from, to)| (from - to).abs() == TRAVEL);
        let good = arrived && (between == 0) == turn.reduced;
        if !good && self.began.elapsed() < turn.patience {
            self.press(ui);
            return ControlFlow::Continue(());
        }
        self.ok(&format!("{} ({between} frames on the way, after {} ms)", turn.name, self.began.elapsed().as_millis()), good);
        self.turns.pop_front();
        self.begin(ui)
    }
}

fn run(turns: impl IntoIterator<Item = Turn>, setting: Option<Setting>) -> bool {
    thread::spawn(|| {
        thread::sleep(LIMIT);
        println!("FAIL window: still open after {} seconds", LIMIT.as_secs());
        exit(1);
    });
    let failed = Rc::new(Cell::new(false));
    let now = Instant::now();
    let mut check = Check { setting, turns: turns.into_iter().collect(), opened: false, began: now, pressed: now, knob: Vec::new(), failed: failed.clone() };
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf");
    let ui = Ui::new(component(example_motion::moves), vec![font.to_vec()]);
    run_watched(ui, "kui check".into(), SIZE, move |moment, ui, _| match moment {
        Moment::Drawn(quads) => check.drawn(quads, ui),
        Moment::Waiting => check.waiting(ui),
    });
    println!("ok   window: it closed");
    !failed.get()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let good = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["open"] => run([], None),
        ["moves"] => run([MOVES], None),
        ["stops"] => run([STOPS], None),
        ["follows", ref names @ ..] => match Setting::named(names).filter(|_| env::var_os("GITHUB_ACTIONS").is_some()) {
            Some(setting) => {
                setting.reduce(true);
                let good = run(FOLLOWS, Some(setting.clone()));
                setting.reduce(false);
                good
            }
            None => {
                eprintln!("{}", setting::USAGE);
                exit(2);
            }
        },
        _ => {
            eprintln!("usage: cargo check-window <open|moves|stops|follows>");
            exit(2);
        }
    };
    exit(i32::from(!good));
}
