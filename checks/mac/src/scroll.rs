use std::{
    hint::black_box,
    ops::ControlFlow,
    time::{Duration, Instant},
};

use kui_desktop::{Moment, run_watched};

const FRAMES: usize = 2000;
const WARM_UP: usize = 30;
const LENGTH: Duration = Duration::from_secs(6);
const TURN: usize = 200;

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn part(sorted: &[f64], share: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * share) as usize]
}

fn kui_alone() {
    let mut ui = crate::list::ui();
    ui.resize(560.0, 640.0, 2.0);
    ui.frame(0.0);
    let mut times: Vec<_> = (0..FRAMES)
        .map(|i| {
            ui.scroll_by(250.0, 350.0, 100.0, false);
            let begin = Instant::now();
            black_box(ui.frame(i as f64 / 60.0).quads.len());
            milliseconds(begin.elapsed())
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("kui's own work: median {:.2} ms, p99 {:.2} ms a frame", part(&times, 0.5), part(&times, 0.99));
}

/// Scrolls 10,000 rows for a few seconds and prints how even the frames are.
pub fn run() {
    kui_alone();
    let begin = Instant::now();
    let mut drawn: Vec<Instant> = Vec::new();
    run_watched(crate::list::ui(), "kui check".into(), (560.0, 640.0), move |moment, ui, _| {
        let is_drawn = matches!(moment, Moment::Drawn(_));
        if is_drawn {
            drawn.push(Instant::now());
        }
        if is_drawn || drawn.is_empty() {
            let down = (drawn.len() / TURN).is_multiple_of(2);
            ui.scroll_by(250.0, 350.0, if down { 100.0 } else { -100.0 }, false);
        }
        if begin.elapsed() < LENGTH {
            return ControlFlow::Continue(());
        }
        let mut gaps: Vec<_> = drawn.windows(2).skip(WARM_UP).map(|w| milliseconds(w[1] - w[0])).collect();
        if gaps.is_empty() {
            println!("FAIL scroll: the window drew {} frames; is it covered?", drawn.len());
            std::process::exit(1);
        }
        let fps = 1000.0 * gaps.len() as f64 / gaps.iter().sum::<f64>();
        gaps.sort_by(f64::total_cmp);
        println!("window: {} frames, {fps:.1} fps, p99 gap {:.1} ms, longest {:.1} ms", gaps.len(), part(&gaps, 0.99), part(&gaps, 1.0));
        std::process::exit(0);
    });
}
