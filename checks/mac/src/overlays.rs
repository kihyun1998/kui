use std::time::Duration;

use kui_core::{Quad, Rect, Role, Theme, Ui, component};
use kui_desktop::Moment;

use crate::{
    hand::{DOWN, END, ENTER, ESCAPE, HOME, Hand, TAB, UP, middle, on_the_way},
    script::{FRAME, SETTLE, Step, play_in},
};

/// Tall enough for the whole example, with room for the toasts under it.
const WINDOW: [f32; 2] = [560.0, 780.0];
const LONG: Duration = Duration::from_millis(700);
const OPENER: &str = "이슈 지우기";
const SORT: &str = "정렬";
const SAVE: &str = "목록에 담기";
const PULLS: u8 = 8;

#[derive(Default)]
struct Kept {
    reduce_next: Option<bool>,
    frames: usize,
    /// Where and how wide the dialog was drawn in each frame.
    dialog: Vec<Rect>,
    /// How much of the dialog could be seen in each frame.
    dialog_seen: Vec<f32>,
    /// Where the highlight of the menu was in each frame.
    highlight_y: Vec<f32>,
    toast_y: Vec<f32>,
}

fn watch(moment: Moment, ui: &mut Ui, kept: &mut Kept) {
    if let Some(reduced) = kept.reduce_next.take() {
        ui.set_reduced_motion(reduced);
    }
    let Moment::Drawn(quads) = moment else { return };
    kept.frames += 1;
    let is_shape = |q: &&Quad| q.params[2] == 0.0 && q.params[1] == 0.0;
    let backdrop = quads.iter().position(|q| q.rect[2..] == WINDOW && q.color[3] < 1.0);
    if let Some(surface) = backdrop.and_then(|i| quads[i + 1..].iter().find(is_shape)) {
        let [x, y, w, h] = surface.rect;
        kept.dialog.push(Rect { x, y, w, h });
        kept.dialog_seen.push(surface.color[3]);
    }
    let well = Theme::light().well.0;
    kept.highlight_y.extend(quads.iter().filter(is_shape).find(|q| q.params[0] == 10.0 && q.rect[2] == 180.0 && q.color == well).map(|q| q.rect[1]));
    kept.toast_y.extend(quads.iter().filter(is_shape).find(|q| q.params[0] == 15.0 && q.rect[2] == 320.0).map(|q| q.rect[1]));
}

fn focused(h: &Hand, label: &str) -> bool {
    h.focused().is_some_and(|s| s.label == label)
}

fn hover(h: &Hand, label: &str) {
    let (x, y) = middle(h.find(Role::Button, label));
    h.hover(x, y);
}

/// Where a toast is taken hold of, beside its button.
fn hold(h: &Hand) -> (f32, f32) {
    let r = h.screen.iter().find(|s| s.role == Role::Status).expect("a toast is on screen").rect;
    (r.x + 40.0, r.y + r.h / 2.0)
}

/// Whether the dialog went by `rise` at one size and between nothing and all to be seen, over many frames.
fn fades(s: &Kept, rise: f32) -> bool {
    let (Some(first), Some(last)) = (s.dialog.first(), s.dialog.last()) else { return false };
    let is_one_size = s.dialog.iter().all(|r| (r.x, r.w, r.h) == (first.x, 360.0, first.h));
    let partly = s.dialog_seen.iter().filter(|seen| (0.05..0.95).contains(*seen)).count();
    let ys: Vec<f32> = s.dialog.iter().map(|r| r.y).collect();
    is_one_size && partly >= 4 && on_the_way(&ys) >= 3 && (last.y - first.y - rise).abs() < 2.0
}

fn steps() -> Vec<(Duration, Step<Kept>)> {
    let mut steps: Vec<(Duration, Step<Kept>)> = Vec::new();
    let mut then = |wait: Duration, step: Step<Kept>| steps.push((wait, step));
    then(FRAME, Box::new(|h, s| {
        s.reduce_next = Some(false);
        h.press(OPENER, 0);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("a dialog fades in at its size while it rises, over many frames", fades(s, -14.0) && s.dialog_seen.last() == Some(&1.0));
        s.ok("its first button has the keyboard", h.keyboard_is_in_modal() && focused(h, "취소"));
        s.frames = 0;
    }));
    then(SETTLE * 2, Box::new(|h, s| {
        s.ok("no frames while it is open", s.frames == 0);
        h.key(TAB);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Tab stays inside", focused(h, "지우기"));
        s.dialog.clear();
        s.dialog_seen.clear();
        h.key(ESCAPE);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("Escape closes it, and it leaves the same way", !h.shows(Role::Modal) && fades(s, 14.0));
        s.ok("the keyboard returns to its button", focused(h, OPENER));
        h.key(ENTER);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("Enter opens it again", h.shows(Role::Modal));
        s.toast_y.clear();
        h.press("지우기", 0);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("its button closes it and a toast comes up over many frames", !h.shows(Role::Modal) && h.texts(Role::Status) == ["이슈를 지웠습니다"] && on_the_way(&s.toast_y) >= 4);
        h.press(SORT, 0);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("a click opens a menu on the chosen item", h.shows(Role::Menu) && focused(h, "최신순") && h.find(Role::Button, SORT).open == Some(true));
        s.highlight_y.clear();
        h.key(UP);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("Up goes around to the last, and the highlight slides there", focused(h, "이름순") && on_the_way(&s.highlight_y) >= 4);
        h.key(DOWN);
    }));
    for (name, key, wanted) in [("Down goes around to the first", END, "최신순"), ("End goes to the last", HOME, "이름순"), ("Home goes to the first", DOWN, "최신순")] {
        then(SETTLE, Box::new(move |h, s| {
            s.ok(name, focused(h, wanted));
            h.key(key);
        }));
    }
    then(SETTLE, Box::new(|h, s| {
        s.ok("Down goes on", focused(h, "오래된순"));
        h.key(ENTER);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Enter chooses, and the keyboard returns", !h.shows(Role::Menu) && focused(h, SORT) && h.texts(Role::Text).iter().any(|t| t == "고른 순서: 오래된순"));
        h.key(DOWN);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Down opens it", h.shows(Role::Menu) && focused(h, "오래된순"));
        h.key(TAB);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Tab closes it and goes no further", !h.shows(Role::Menu) && focused(h, SORT));
        h.press(SORT, 0);
    }));
    then(SETTLE, Box::new(|h, _| {
        let (x, y) = middle(h.find(Role::MenuItem, "이름순"));
        h.click(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click chooses", !h.shows(Role::Menu) && h.texts(Role::Text).iter().any(|t| t == "고른 순서: 이름순"));
        h.press("더 보기", 0);
    }));
    then(SETTLE, Box::new(|h, _| h.key(END)));
    then(SETTLE, Box::new(|h, s| {
        s.ok("the keys reach a disabled item", h.focused().is_some_and(|f| f.label == "옮기기" && f.disabled));
        h.key(ENTER);
        let (x, y) = middle(h.find(Role::MenuItem, "옮기기"));
        h.click(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("neither Enter nor a click chooses it", h.shows(Role::Menu) && h.texts(Role::Text).iter().any(|t| t == "아직 아무것도 하지 않았습니다"));
        h.key(ESCAPE);
    }));
    then(SETTLE, Box::new(|h, _| {
        hover(h, "저장");
    }));
    then(Duration::from_millis(200), Box::new(|h, s| s.ok("a tooltip waits", !h.shows(Role::Tooltip))));
    then(LONG, Box::new(|h, s| {
        s.ok("and then shows", h.texts(Role::Tooltip) == ["이 이슈를 저장합니다"]);
        s.frames = 0;
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("no frames while it shows", s.frames == 0);
        hover(h, "공유");
    }));
    then(Duration::from_millis(100), Box::new(|h, s| {
        s.ok("it goes on to a neighbour at once", h.texts(Role::Tooltip) == ["주소를 복사합니다"]);
        h.key(ESCAPE);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Escape takes it away", !h.shows(Role::Tooltip));
        h.hover(5.0, 5.0);
    }));
    then(Duration::from_millis(4000), Box::new(|h, s| {
        s.ok("a toast leaves by itself", !h.shows(Role::Status));
        h.press(SAVE, 0);
        h.hover(5.0, 5.0);
    }));
    then(Duration::from_millis(900), Box::new(|_, s| s.frames = 0));
    then(Duration::from_millis(1000), Box::new(|h, s| {
        s.ok("no frames while its time runs", s.frames == 0 && h.shows(Role::Status));
        h.press("되돌리기", 0);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("its action runs and closes it", !h.shows(Role::Status) && h.texts(Role::Text).iter().any(|t| t == "담은 이슈: 0"));
        h.press(SAVE, 0);
    }));
    then(LONG, Box::new(|h, _| {
        let (x, y) = hold(h);
        h.take(x, y);
    }));
    for i in 1..=PULLS {
        then(FRAME, Box::new(move |h, _| {
            let (x, y) = hold(h);
            h.pull(x + 20.0 * f32::from(i), y);
        }));
    }
    then(SETTLE, Box::new(|h, s| {
        s.ok("a toast that is dragged is still there", h.ui.is_dragging() && h.shows(Role::Status));
        let (x, y) = hold(h);
        h.let_go(x + 160.0, y);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("it leaves when it is let go far enough", !h.shows(Role::Status) && h.texts(Role::Text).iter().any(|t| t == "담은 이슈: 1"));
        h.hover(5.0, 5.0);
    }));
    then(LONG, Box::new(|_, s| s.frames = 0));
    then(SETTLE * 2, Box::new(|_, s| {
        s.ok("no frames once everything has settled", s.frames == 0);
        s.reduce_next = Some(true);
    }));
    then(FRAME, Box::new(|h, s| {
        s.dialog.clear();
        h.press(OPENER, 0);
    }));
    then(LONG, Box::new(|h, s| s.ok("with reduced motion the dialog is there at once", h.shows(Role::Modal) && !s.dialog.is_empty() && s.dialog.iter().all(|r| *r == s.dialog[0]))));
    steps
}

pub fn run() {
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf");
    let ui = Ui::new(component(crate::example_overlays::overlays), vec![font.to_vec()]);
    play_in(WINDOW, "overlays", ui, steps(), Kept::default(), watch);
}
