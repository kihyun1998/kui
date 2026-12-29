mod screen;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use kui_core::{
    Cursor, Cx, Element, Key, Rect, Role, Semantics, State, Theme, Toggle, Ui, View, button, card, checkbox, column, component, input, layer, row, scroll, switch, tabs, text, themed,
};
use screen::*;

type Make = fn(&'static str, bool) -> Toggle;

const KINDS: [(Make, Role); 2] = [(checkbox, Role::Checkbox), (switch, Role::Switch)];

type Heard<T> = Rc<RefCell<Vec<T>>>;

fn is_on(ui: &Ui, label: &str) -> bool {
    find(ui, label).on.expect("it is on or off")
}

/// A toggle whose value the app holds, with the changes it heard.
fn held(make: Make, accept: bool) -> (Ui, Rc<Cell<usize>>, Heard<bool>) {
    let heard = Heard::default();
    let h = heard.clone();
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let ui = screen(component(move |cx: &mut Cx| {
        let on = cx.state(|| false);
        r.set(r.get() + 1);
        let h = h.clone();
        make("한글", on.get()).on_change(move |v| {
            h.borrow_mut().push(v);
            if accept {
                on.set(v);
            }
        })
    }));
    (ui, runs, heard)
}

#[test]
fn a_toggle_is_described_with_its_kind_its_label_and_whether_it_is_on() {
    for (make, role) in KINDS {
        let ui = screen(column((make("a", true), make("b", false))));
        let seen: Vec<_> = ui.semantics().into_iter().map(|s| (s.role, s.label, s.on)).collect();
        assert_eq!(seen, [(role, "a".to_string(), Some(true)), (role, "b".to_string(), Some(false))]);
        assert_eq!(find(&screen(button("a")), "a").on, None);
    }
}

#[test]
fn a_click_on_the_mark_or_the_label_changes_the_value_once() {
    for (make, _) in KINDS {
        for from_right in [false, true] {
            let (mut ui, runs, heard) = held(make, true);
            let r = find(&ui, "한글").rect;
            let x = if from_right { r.x + r.w - 5.0 } else { r.x + 5.0 };
            click_at(&mut ui, 0.0, x, r.y + r.h / 2.0);
            assert_eq!((heard.borrow().clone(), is_on(&ui, "한글"), runs.get()), (vec![true], true, 2));
            click_at(&mut ui, 0.0, x, r.y + r.h / 2.0);
            assert_eq!((heard.borrow().clone(), is_on(&ui, "한글"), runs.get()), (vec![true, false], false, 3));
        }
    }
}

#[test]
fn space_changes_the_one_with_the_keyboard_and_enter_only_a_switch() {
    for (make, role) in KINDS {
        let mut ui = screen(column((make("a", false), make("b", false), input("i", ""))));
        assert!(!ui.press_key(Key::Space), "nothing has the keyboard");
        ui.move_focus(false);
        ui.move_focus(false);
        assert_eq!(ui.focused(), Some(find(&ui, "b").id));
        assert!(ui.press_key(Key::Space));
        ui.frame(0.0);
        assert_eq!((is_on(&ui, "a"), is_on(&ui, "b")), (false, true));
        assert_eq!(ui.press_key(Key::Enter), role == Role::Switch);
        ui.frame(0.0);
        assert_eq!(is_on(&ui, "b"), role == Role::Checkbox);
    }
}

#[test]
fn a_refused_change_keeps_the_value_of_the_app() {
    for (make, _) in KINDS {
        let (mut ui, _, heard) = held(make, false);
        click(&mut ui, "한글");
        click(&mut ui, "한글");
        assert_eq!((heard.borrow().clone(), is_on(&ui, "한글")), (vec![true, true], false));
        let mut now = 0.0;
        while ui.needs_frame() {
            now += FRAME;
            assert_eq!(drawn(&mut ui, now, Theme::light().accent).len(), 0, "nothing moves");
        }
    }
}

#[test]
fn a_toggle_without_a_handler_keeps_its_own_value() {
    for (make, _) in KINDS {
        let (mut ui, state, _) = with_state((0, false), move |(n, on)| column((make("a", on), text(format!("n{n}")))).into_element());
        click(&mut ui, "a");
        assert!(is_on(&ui, "a"));
        state.set((1, false));
        ui.frame(0.0);
        assert!(is_on(&ui, "a"), "the app ran again with the same value");
        state.set((1, true));
        ui.frame(0.0);
        state.set((1, false));
        ui.frame(0.0);
        assert!(!is_on(&ui, "a"), "a new value from the app counts");
    }
}

#[test]
fn a_press_that_ends_outside_changes_nothing() {
    for (make, _) in KINDS {
        let (mut ui, _, heard) = held(make, true);
        let r = find(&ui, "한글").rect;
        for x in [r.x + 5.0, r.x + r.w - 5.0] {
            ui.pointer_pressed(x, r.y + r.h / 2.0);
            assert_eq!(ui.pointer_released(x, r.y + r.h + 40.0), None);
            ui.frame(0.0);
        }
        assert_eq!(heard.borrow().len(), 0);
        assert!(!is_on(&ui, "한글"));
    }
}

#[test]
fn a_switch_puts_its_track_at_the_end_and_a_long_label_wraps() {
    let long = "한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트";
    for (make, _) in KINDS {
        let ui = screen(column((make("a", false), make(long, false), text("end"))).stretch().fill());
        let (a, wrapped, end) = (find(&ui, "a").rect, find(&ui, long).rect, find(&ui, "end").rect);
        assert_eq!((a.h, a.w, wrapped.h, wrapped.w), (32.0, 400.0, 42.0, 400.0));
        assert_eq!(end.y, 74.0);
        let alone = find(&screen(row((make("a", false), text("b")))), "a").rect;
        assert!(alone.w < 80.0, "{alone:?}");
    }
}

/// Where the knob of the only switch starts, from the start of its track.
fn knob_at(ui: &mut Ui, now: f64) -> f32 {
    let quads = ui.frame(now).quads;
    let track = quads.iter().find(|q| q.rect[2..] == [40.0, 23.0]).expect("a track");
    let knob = quads.iter().find(|q| q.params[2] == 0.0 && q.rect[3] == 17.0 && q.color == Theme::light().on_accent.0).expect("a knob");
    knob.rect[0] - track.rect[0]
}

fn knobs(ui: &mut Ui, now: &mut f64) -> Vec<f32> {
    film_of(ui, now, knob_at)
}

#[test]
fn the_knob_moves_over_many_frames_and_turns_around_from_where_it_is() {
    let (mut ui, runs, _) = held(switch, true);
    let mut now = 0.0;
    let rest = knob_at(&mut ui, now);
    assert_eq!(rest, 3.0);
    let r = find(&ui, "한글").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 16.0);
    let there = knobs(&mut ui, &mut now);
    near(*there.last().unwrap(), 20.0);
    assert!(there.windows(2).all(|w| w[1] >= w[0]) && there.iter().filter(|x| **x > 4.0 && **x < 19.0).count() >= 4, "{there:?}");
    assert_eq!(runs.get(), 2, "no frame of the movement runs the component");

    click_at(&mut ui, now, r.x + 5.0, r.y + 16.0);
    let mut back = Vec::new();
    for _ in 0..4 {
        now += FRAME;
        back.push(knob_at(&mut ui, now));
    }
    let on_the_way = *back.last().unwrap();
    assert!(on_the_way > 5.0 && on_the_way < 18.0, "{back:?}");
    click_at(&mut ui, now, r.x + 5.0, r.y + 16.0);
    let again = knobs(&mut ui, &mut now);
    assert!((again[0] - on_the_way).abs() < 4.0 && again[0] < on_the_way, "it goes on before it turns: {back:?} then {again:?}");
    near(*again.last().unwrap(), 20.0);
}

#[test]
fn with_reduced_motion_the_first_frame_shows_the_end() {
    let accent = Theme::light().accent;
    let mut ui = screen(column((switch("한글", false), checkbox("a", false))));
    ui.set_reduced_motion(true);
    for label in ["한글", "a"] {
        let r = find(&ui, label).rect;
        ui.pointer_pressed(r.x + 3.0, r.y + 16.0);
        let id = ui.pointer_released(r.x + 3.0, r.y + 16.0).unwrap();
        ui.activate(id);
    }
    assert_eq!(knob_at(&mut ui, 0.0), 20.0);
    assert!(!ui.needs_frame());
    assert!(drawn(&mut ui, 0.0, accent).iter().any(|b| b[2] == 17.0 && b[4] == 1.0), "the box is filled");
}

/// The clip and strength of the only check mark.
fn tick(ui: &mut Ui, now: f64) -> Option<(f32, f32)> {
    let white = Theme::light().on_accent.0;
    ui.frame(now).quads.iter().find(|q| q.params[2] == 1.0 && q.color[..3] == white[..3]).map(|q| (q.clip[2].min(q.rect[0] + q.rect[2]) - q.rect[0], q.color[3]))
}

#[test]
fn the_check_mark_is_drawn_from_its_start_to_its_end() {
    let mut ui = screen(checkbox("한글", false));
    assert_eq!(tick(&mut ui, 0.0), None);
    click(&mut ui, "한글");
    let (mut now, mut seen) = (0.0, Vec::new());
    while ui.needs_frame() {
        now += FRAME;
        seen.extend(tick(&mut ui, now));
    }
    assert!(seen.len() > 6 && seen.windows(2).all(|w| w[1].0 >= w[0].0), "{seen:?}");
    let last = *seen.last().unwrap();
    assert!(seen[0].0 < last.0 / 2.0 && last.0 > 9.0 && last.1 == 1.0, "{seen:?}");
    click(&mut ui, "한글");
    while ui.needs_frame() {
        now += FRAME;
        ui.frame(now);
    }
    assert_eq!(tick(&mut ui, now), None);
}

#[test]
fn what_is_off_has_the_outline_that_stands_out() {
    for t in [Theme::light(), Theme::dark()] {
        for (make, role) in KINDS {
            let mut ui = screen(themed(t.clone(), make("한글", false)));
            let width = if role == Role::Switch { 40.0 } else { 17.0 };
            let marks: Vec<_> = drawn(&mut ui, 0.0, t.control_outline).iter().map(|b| (b[2], b[4])).collect();
            assert_eq!(marks, [(width, 1.0)]);
        }
    }
}

#[test]
fn the_keyboard_is_shown_around_a_toggle_that_was_reached_with_it() {
    let accent = Theme::light().accent;
    for (make, _) in KINDS {
        let mut ui = screen(column((make("한글", false), button("b"))).padding(20.0));
        let r = find(&ui, "한글").rect;
        let around = |b: &[f32; 5]| b[2] > r.w && b[3] > r.h;
        assert!(!drawn(&mut ui, 0.0, accent).iter().any(around));
        ui.move_focus(false);
        assert!(drawn(&mut ui, 0.0, accent).iter().any(around));
        let quads = ui.frame(0.0).quads;
        let ring = quads.iter().position(|q| q.color == accent.0).unwrap();
        assert_eq!(quads[ring + 1].color, Theme::light().background.0, "what is behind shows between them");
        ui.move_focus(false);
        assert!(!drawn(&mut ui, 0.0, accent).iter().any(|b| b[2] > r.w && b[1] < r.y), "the button has it");
        ui.set_focus(Some(find(&ui, "한글").id), false);
        assert!(!drawn(&mut ui, 0.0, accent).iter().any(around));
    }
}

/// Presses the knob of the only switch and moves the pointer by each of `steps` pixels, with a frame after each.
fn drag_knob(ui: &mut Ui, now: &mut f64, steps: &[f32]) -> (f32, f32) {
    let r = find(ui, "한글").rect;
    let from_end = if is_on(ui, "한글") { 10.0 } else { 30.0 };
    drag(ui, now, (r.x + r.w - from_end, r.y + 16.0), steps)
}

#[test]
fn a_dragged_knob_follows_the_pointer_and_lands_on_the_nearer_side() {
    for (steps, wanted) in [([2.0, 2.0, 2.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], false), ([2.0, 2.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], true)] {
        let (mut ui, _, heard) = held(switch, true);
        let mut now = 0.0;
        let (x, y) = drag_knob(&mut ui, &mut now, &steps);
        let dragged: f32 = steps.iter().sum();
        let mut settled = 0.0;
        for _ in 0..40 {
            now += FRAME;
            settled = knob_at(&mut ui, now);
        }
        near(settled, 3.0 + dragged / 17.0 * 12.0);
        assert!(!ui.needs_frame(), "a hand that rests draws nothing");
        assert_eq!((heard.borrow().len(), is_on(&ui, "한글")), (0, false), "it changes when it is let go");
        assert_eq!(ui.pointer_released(x, y), None, "a drag is not a click");
        ui.frame(now);
        assert_eq!((heard.borrow().clone(), is_on(&ui, "한글")), (if wanted { vec![true] } else { vec![] }, wanted));
        let end = *knobs(&mut ui, &mut now).last().unwrap();
        near(end, if wanted { 20.0 } else { 3.0 });
    }
}

#[test]
fn the_speed_of_a_drag_decides_where_it_lands_and_goes_on() {
    let release_with = |steps: &[f32], reduced: bool| {
        let (mut ui, _, heard) = held(switch, true);
        ui.set_reduced_motion(reduced);
        let mut now = 0.0;
        let (x, y) = drag_knob(&mut ui, &mut now, steps);
        let before = knob_at(&mut ui, now);
        ui.pointer_released(x, y);
        now += FRAME;
        let after = knob_at(&mut ui, now);
        (heard.borrow().clone(), after - before)
    };
    let release = |steps: &[f32]| release_with(steps, false);
    for reduced in [false, true] {
        let (thrown, _) = release_with(&[1.0, 2.0, 2.0, 2.0], reduced);
        assert_eq!(thrown, [true], "thrown from before the middle, reduced motion: {reduced}");
    }
    let still = [0.0; 20];
    let (_, fast) = release(&[&still[..], &[2.0, 4.0, 4.0]].concat());
    let (_, slow) = release(&[&still[..], &[10.0], &still[..]].concat());
    assert!(fast > slow + 0.5, "{fast} and {slow}");
    let (mut ui, ..) = held(switch, true);
    let mut now = 0.0;
    let (x, y) = drag_knob(&mut ui, &mut now, &[5.0, 10.0]);
    ui.pointer_released(x, y);
    let end = knobs(&mut ui, &mut now);
    assert!(end.iter().all(|x| *x <= 20.0), "it stays inside its track: {end:?}");
    let (rested, _) = release(&[1.0, 2.0, 2.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(rested, [], "a hand that rested before letting go has no speed");
}

#[test]
fn a_drag_the_app_refuses_goes_back() {
    let (mut ui, _, heard) = held(switch, false);
    let mut now = 0.0;
    let (x, y) = drag_knob(&mut ui, &mut now, &[5.0, 8.0]);
    ui.pointer_released(x, y);
    let end = *knobs(&mut ui, &mut now).last().unwrap();
    assert_eq!((heard.borrow().clone(), is_on(&ui, "한글")), (vec![true], false));
    near(end, 3.0);
}

#[test]
fn a_drag_stays_with_its_switch_outside_it_and_ends_when_the_pointer_leaves() {
    let (mut ui, _, heard) = held(switch, true);
    let mut now = 0.0;
    let (x, _) = drag_knob(&mut ui, &mut now, &[5.0]);
    assert!(ui.is_dragging());
    ui.pointer_moved(x + 100.0, 250.0);
    let mut at = 0.0;
    for _ in 0..40 {
        now += FRAME;
        at = knob_at(&mut ui, now);
    }
    near(at, 15.0);
    assert_eq!(ui.cursor(), Cursor::Pointer, "what is under the pointer now does not count");
    ui.pointer_left();
    assert!(!ui.is_dragging());
    ui.frame(now);
    assert_eq!(heard.borrow().clone(), [true]);
    assert_eq!(ui.pointer_released(x, 250.0), None);
}

#[test]
fn the_label_of_a_switch_and_a_checkbox_do_not_drag() {
    for (make, role) in KINDS {
        let (mut ui, _, heard) = held(make, true);
        let r = find(&ui, "한글").rect;
        let x = if role == Role::Switch { r.x + 5.0 } else { r.x + 8.0 };
        ui.pointer_pressed(x, r.y + 16.0);
        ui.pointer_moved(x + 8.0, r.y + 16.0);
        assert!(!ui.is_dragging());
        let id = ui.pointer_released(x + 8.0, r.y + 16.0).expect("a click");
        ui.activate(id);
        assert_eq!(heard.borrow().clone(), [true]);
    }
}

const NAMES: [&str; 3] = ["ab", "한글", "abcdef"];

/// A tab set whose choice the app holds, with the choices it heard.
fn held_tabs(accept: bool) -> (Ui, Rc<Cell<usize>>, Heard<usize>) {
    let heard = Heard::default();
    let h = heard.clone();
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let ui = screen(component(move |cx: &mut Cx| {
        let chosen = cx.state(|| 0);
        r.set(r.get() + 1);
        let h = h.clone();
        column((
            button("before"),
            tabs("보기", NAMES, chosen.get(), |i| button(format!("in {i}"))).on_change(move |i| {
                h.borrow_mut().push(i);
                if accept {
                    chosen.set(i);
                }
            }),
            button("after"),
        ))
    }));
    (ui, runs, heard)
}

fn chosen(ui: &Ui) -> String {
    let on: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Tab && s.on == Some(true)).map(|s| s.label).collect();
    assert_eq!(on.len(), 1, "one tab is chosen: {on:?}");
    on[0].clone()
}

#[test]
fn tabs_are_described_with_their_list_and_the_panel_of_the_chosen_one() {
    let (mut ui, ..) = held_tabs(true);
    for (i, name) in NAMES.into_iter().enumerate() {
        click(&mut ui, name);
        let seen = ui.semantics();
        let list = find(&ui, "보기");
        assert_eq!((list.role, list.on), (Role::TabList, None));
        let tab_items: Vec<_> = seen.iter().filter(|s| s.role == Role::Tab).collect();
        assert_eq!(tab_items.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), NAMES);
        assert_eq!(tab_items.iter().map(|s| s.on).collect::<Vec<_>>(), [0, 1, 2].map(|j| Some(i == j)));
        assert!(tab_items.iter().all(|s| s.container == Some(list.id)));
        let panels: Vec<_> = seen.iter().filter(|s| s.role == Role::TabPanel).collect();
        assert_eq!(panels.len(), 1);
        assert_eq!((panels[0].label.as_str(), panels[0].pair), (name, Some(tab_items[i].id)));
        assert_eq!(tab_items.iter().map(|s| s.pair).collect::<Vec<_>>(), [0, 1, 2].map(|j| (i == j).then_some(panels[0].id)));
        assert_eq!(find(&ui, &format!("in {i}")).container, Some(panels[0].id));
        assert_eq!(panels[0].container, None);
    }
}

#[test]
fn only_the_content_of_the_chosen_tab_exists() {
    let (mut ui, runs, heard) = held_tabs(true);
    assert_eq!(labels(&ui).iter().filter(|l| l.starts_with("in ")).collect::<Vec<_>>(), ["in 0"]);
    click(&mut ui, "abcdef");
    assert_eq!(labels(&ui).iter().filter(|l| l.starts_with("in ")).collect::<Vec<_>>(), ["in 2"]);
    assert_eq!((heard.borrow().clone(), runs.get()), (vec![2], 2));
    click(&mut ui, "abcdef");
    assert_eq!(heard.borrow().len(), 1, "the chosen one is not a change");
}

#[test]
fn tabs_have_the_measures_of_the_design_and_take_no_more_than_their_names_need() {
    let ui = screen(column((tabs("t", NAMES, 0, |_| boxed(RED, 20.0, 50.0)), text("end"))).stretch().fill());
    let list = find(&ui, "t").rect;
    let all = NAMES.map(|n| find(&ui, n).rect);
    assert_eq!((all[0].x, all[0].y, all[0].h, list.h), (3.0, 3.0, 34.0, 40.0));
    assert_eq!((all[1].x, all[2].x), (all[0].x + all[0].w, all[1].x + all[1].w));
    assert_eq!(list.w, all.iter().map(|r| r.w).sum::<f32>() + 6.0);
    assert!(all[0].w > 45.0 && all[0].w < 60.0 && all[0].w.fract() == 0.0, "{all:?}");
    assert_eq!(find(&ui, "end").rect.y, 40.0 + 12.0 + 50.0);
}

#[test]
fn tab_stops_once_and_the_arrows_go_around() {
    let (mut ui, _, heard) = held_tabs(true);
    let mut stops = Vec::new();
    for _ in 0..4 {
        ui.move_focus(false);
        let at = ui.focused().unwrap();
        stops.push(ui.semantics().into_iter().find(|s| s.id == at).unwrap().label);
    }
    assert_eq!(stops, ["before", "ab", "in 0", "after"]);
    assert!(!ui.press_key(Key::Left) && !ui.press_key(Key::Home), "a button has no use for them");
    ui.set_focus(Some(find(&ui, "ab").id), true);
    ui.take_focus_move();
    for (key, name) in [(Key::Right, "한글"), (Key::Right, "abcdef"), (Key::Right, "ab"), (Key::Left, "abcdef"), (Key::Left, "한글"), (Key::Home, "ab"), (Key::End, "abcdef")] {
        assert!(ui.press_key(key));
        ui.frame(0.0);
        let id = find(&ui, name).id;
        assert_eq!((chosen(&ui).as_str(), ui.focused()), (name, Some(id)));
        assert_eq!(ui.take_focus_move(), Some(Some(id)), "the platform hears where the keyboard went");
    }
    assert_eq!(heard.borrow().clone(), [1, 2, 0, 2, 1, 0, 2]);
    assert!(ui.press_key(Key::Space) && ui.press_key(Key::Enter));
    assert_eq!(heard.borrow().len(), 7);
}

#[test]
fn the_app_can_refuse_a_tab_and_the_keyboard_stays_with_the_chosen_one() {
    let (mut ui, _, heard) = held_tabs(false);
    click(&mut ui, "한글");
    assert_eq!((heard.borrow().clone(), chosen(&ui).as_str()), (vec![1], "ab"));
    ui.set_focus(Some(find(&ui, "한글").id), false);
    let first = Some(find(&ui, "ab").id);
    assert_eq!((ui.focused(), ui.take_focus_move()), (first, Some(first)));
    ui.press_key(Key::Right);
    ui.frame(0.0);
    assert_eq!((heard.borrow().clone(), chosen(&ui).as_str(), ui.focused()), (vec![1, 1], "ab", first));
}

#[test]
fn tabs_without_a_handler_keep_their_own_choice() {
    let (mut ui, state, _) = with_state((0, 0), |(n, first)| column((tabs("t", NAMES, first, |i| text(format!("in {i}"))), text(format!("n{n}")))).into_element());
    click(&mut ui, "한글");
    assert_eq!(chosen(&ui), "한글");
    state.set((1, 0));
    ui.frame(0.0);
    assert_eq!(chosen(&ui), "한글", "the app ran again with the same choice");
    state.set((1, 2));
    ui.frame(0.0);
    assert_eq!(chosen(&ui), "abcdef");
    find(&ui, "in 2");
}

#[test]
fn a_choice_past_the_end_is_the_last_and_no_names_show_nothing() {
    let ui = screen(tabs("t", NAMES, 9, |i| text(format!("in {i}"))));
    assert_eq!(chosen(&ui), "abcdef");
    find(&ui, "in 2");
    let mut ui = screen(column((tabs("t", None::<&str>, 0, |i| text(format!("in {i}"))), text("end"))));
    assert_eq!(labels(&ui), ["t", "end"]);
    ui.move_focus(false);
    assert_eq!(ui.focused(), None);
    assert!(!ui.press_key(Key::Right));
}

#[test]
fn a_press_on_a_tab_that_ends_outside_changes_nothing() {
    let (mut ui, _, heard) = held_tabs(true);
    let r = find(&ui, "한글").rect;
    ui.pointer_pressed(r.x + 10.0, r.y + 10.0);
    assert!(!ui.is_dragging());
    assert_eq!(ui.pointer_released(r.x + 10.0, r.y + 200.0), None);
    ui.frame(0.0);
    assert_eq!((heard.borrow().len(), chosen(&ui).as_str()), (0, "ab"));
}

/// Where the marker is and how wide, from the start of the list.
fn marker_at(ui: &mut Ui, now: f64) -> [f32; 2] {
    let list = find(ui, "보기").rect;
    let marker = ui.frame(now).quads.iter().rfind(|q| q.params[2] == 0.0 && q.rect[3] == 34.0 && q.color == Theme::light().surface.0).expect("a marker").rect;
    [marker[0] - list.x, marker[2]]
}

fn markers(ui: &mut Ui, now: &mut f64) -> Vec<[f32; 2]> {
    film_of(ui, now, marker_at)
}

fn box_of(ui: &Ui, name: &str) -> [f32; 2] {
    let (list, tab) = (find(ui, "보기").rect, find(ui, name).rect);
    [tab.x - list.x, tab.w]
}

#[track_caller]
fn both_near(a: [f32; 2], b: [f32; 2]) {
    assert!((a[0] - b[0]).abs() < 0.51 && (a[1] - b[1]).abs() < 0.51, "{a:?} is not {b:?}");
}

#[test]
fn the_marker_moves_over_many_frames_and_turns_around_from_where_it_is() {
    let (mut ui, runs, _) = held_tabs(true);
    let (from, to) = (box_of(&ui, "ab"), box_of(&ui, "abcdef"));
    let mut now = 0.0;
    both_near(marker_at(&mut ui, now), from);
    let r = find(&ui, "abcdef").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 5.0);
    let there = markers(&mut ui, &mut now);
    both_near(*there.last().unwrap(), to);
    assert!(there.windows(2).all(|w| w[1][0] >= w[0][0]), "{there:?}");
    assert!(there.iter().filter(|m| m[0] > from[0] + 5.0 && m[0] < to[0] - 5.0).count() >= 4, "{there:?}");
    assert_eq!(runs.get(), 2, "no frame of the movement runs the component");

    let r = find(&ui, "ab").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 5.0);
    let mut at = [0.0; 2];
    for _ in 0..4 {
        now += FRAME;
        at = marker_at(&mut ui, now);
    }
    let r = find(&ui, "abcdef").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 5.0);
    let again = markers(&mut ui, &mut now);
    assert!(again[0][0] < at[0] && at[0] - again[0][0] < 40.0, "it goes on before it turns: {at:?} then {again:?}");
    both_near(*again.last().unwrap(), to);
}

#[test]
fn new_content_comes_from_the_side_of_its_tab_and_the_old_goes_at_once() {
    let red = |i: usize| boxed(RED, 20.0 + i as f32, 20.0);
    for (from, to, side) in [(0, "abcdef", 1.0), (2, "ab", -1.0)] {
        let mut ui = screen(tabs("t", NAMES, from, red));
        let mut now = 0.0;
        assert_eq!(drawn(&mut ui, now, RED).iter().map(|b| (b[0], b[4])).collect::<Vec<_>>(), [(0.0, 1.0)], "the first content is there at once");
        let mut choose = |ui: &mut Ui, name: &str| {
            let r = find(ui, name).rect;
            click_at(ui, now, r.x + 5.0, r.y + 5.0);
            let mut shots = Vec::new();
            while ui.needs_frame() {
                now += FRAME;
                let reds = drawn(ui, now, RED);
                assert!(reds.len() <= 1, "{reds:?}");
                shots.extend(reds);
            }
            shots
        };
        choose(&mut ui, "한글");
        let shots = choose(&mut ui, to);
        assert!(shots[0][0] * side > 10.0 && shots[0][0] * side <= 26.0 && shots[0][4] < 0.5, "{shots:?}");
        let last = shots.last().unwrap();
        assert_eq!((last[0], last[4]), (0.0, 1.0));
    }
}

#[test]
fn content_goes_on_coming_in_when_the_app_runs_again() {
    let (mut ui, state, _) = with_state(0, |n| column((tabs("t", NAMES, 0, |_| boxed(RED, 20.0, 20.0)), text(format!("n{n}")))).into_element());
    let mut now = 0.0;
    let r = find(&ui, "한글").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 5.0);
    let mut x = 0.0;
    for n in 1..5 {
        state.set(n);
        now += FRAME;
        x = drawn(&mut ui, now, RED)[0][0];
    }
    assert!(x > 3.0 && x < 25.0, "{x}");
}

#[test]
fn with_reduced_motion_the_first_frame_shows_the_chosen_tab() {
    let (mut ui, ..) = held_tabs(true);
    ui.set_reduced_motion(true);
    let r = find(&ui, "abcdef").rect;
    click_at(&mut ui, 0.0, r.x + 5.0, r.y + 5.0);
    assert!(!ui.needs_frame());
    let to = box_of(&ui, "abcdef");
    both_near(marker_at(&mut ui, 0.0), to);
}

/// Takes the marker, which must be on `name`, and moves it by each of `steps` pixels, with a frame after each.
fn drag_marker(ui: &mut Ui, now: &mut f64, name: &str, steps: &[f32]) -> (f32, f32) {
    let r = find(ui, name).rect;
    drag(ui, now, (r.x + r.w / 2.0, r.y + 17.0), steps)
}

#[test]
fn a_dragged_marker_takes_the_names_along_and_the_content_changes_when_it_is_let_go() {
    let (mut ui, _, heard) = held_tabs(true);
    let mut now = 0.0;
    let (first, second) = (box_of(&ui, "ab"), box_of(&ui, "한글"));
    let way = second[0] + second[1] / 2.0 - first[0] - first[1] / 2.0;
    let still = [0.0; 20];
    let (x, y) = drag_marker(&mut ui, &mut now, "ab", &[&[way / 4.0; 3][..], &still].concat());
    assert!(ui.is_dragging());
    let at = marker_at(&mut ui, now);
    let wide = first[1] + (second[1] - first[1]) * 0.75;
    both_near(at, [first[0] + first[1] / 2.0 + way * 0.75 - wide / 2.0, wide]);
    let t = Theme::light();
    let ink = |ui: &mut Ui, r: Rect| {
        let quads = ui.frame(now).quads;
        quads.iter().find(|q| q.params[2] == 1.0 && r.contains(q.rect[0] + 1.0, q.rect[1] + 1.0)).expect("ink").color
    };
    let [one, two, three] = NAMES.map(|name| find(&ui, name).rect).map(|r| ink(&mut ui, r));
    assert_eq!(three, t.secondary.0);
    let mixed = |share: f32| t.secondary.mix(t.accent_text, share).0;
    assert!(one.iter().zip(mixed(0.25)).chain(two.iter().zip(mixed(0.75))).all(|(a, b)| (a - b).abs() < 0.02), "{one:?} {two:?}");
    assert_eq!((heard.borrow().len(), chosen(&ui).as_str()), (0, "ab"));
    find(&ui, "in 0");

    assert_eq!(ui.pointer_released(x, y), None, "a drag is not a click");
    ui.frame(now);
    assert_eq!((heard.borrow().clone(), chosen(&ui).as_str()), (vec![1], "한글"));
    find(&ui, "in 1");
    both_near(*markers(&mut ui, &mut now).last().unwrap(), second);
}

#[test]
fn the_marker_stays_inside_its_list_and_a_throw_goes_further() {
    let (mut ui, _, heard) = held_tabs(true);
    let mut now = 0.0;
    let (x, y) = drag_marker(&mut ui, &mut now, "ab", &[-50.0, -50.0]);
    let first = box_of(&ui, "ab");
    both_near(marker_at(&mut ui, now), first);
    ui.pointer_released(x, y);
    ui.frame(now);
    assert_eq!(heard.borrow().len(), 0);
    let release = |steps: &[f32]| {
        let (mut ui, _, heard) = held_tabs(true);
        let mut now = 0.0;
        let (x, y) = drag_marker(&mut ui, &mut now, "ab", steps);
        ui.pointer_released(x, y);
        let all = markers(&mut ui, &mut now);
        let end = box_of(&ui, "abcdef");
        assert!(all.iter().all(|m| m[0] + m[1] <= end[0] + end[1] + 0.51), "{all:?}");
        heard.borrow().clone()
    };
    assert_eq!(release(&[8.0, 8.0]), [1]);
    assert_eq!(release(&[8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), []);
    assert_eq!(release(&[30.0, 40.0, 40.0]), [2]);

    let (mut ui, _, heard) = held_tabs(true);
    let r = find(&ui, "abcdef").rect;
    click_at(&mut ui, now, r.x + 5.0, r.y + 5.0);
    markers(&mut ui, &mut now);
    let (x, y) = drag_marker(&mut ui, &mut now, "abcdef", &[-30.0, -40.0, -40.0]);
    ui.pointer_released(x, y);
    let all = markers(&mut ui, &mut now);
    assert!(all.iter().all(|m| m[0] >= first[0] - 0.51), "{all:?}");
    assert_eq!(heard.borrow().clone(), [2, 0]);
}

#[test]
fn a_throw_counts_the_middle_of_a_marker_that_grows() {
    let mut ui = screen(tabs("보기", ["a", "한글 테스트 한글 테스트 한글 테스트"], 0, |i| text(format!("in {i}"))));
    let mut now = 0.0;
    let [a, b] = ui.semantics().iter().filter(|s| s.role == Role::Tab).map(|s| s.rect.x + s.rect.w / 2.0).collect::<Vec<_>>()[..] else { panic!("two tabs") };
    let (x, y) = drag_marker(&mut ui, &mut now, "a", &[(b - a) * 0.1, (b - a) * 0.1, (b - a) * 0.1]);
    ui.pointer_released(x, y);
    ui.frame(now);
    find(&ui, "in 1");
}

#[test]
fn only_the_marker_can_be_dragged_and_leaving_the_window_lands_it() {
    let (mut ui, _, heard) = held_tabs(true);
    let mut now = 0.0;
    drag_marker(&mut ui, &mut now, "abcdef", &[-20.0]);
    assert!(!ui.is_dragging());
    ui.pointer_left();
    let list = find(&ui, "보기").rect;
    ui.pointer_moved(list.x + 1.0, list.y + 1.0);
    assert_eq!(ui.cursor(), Cursor::Default, "the edge around the names is nothing to click");
    let (_, y) = drag_marker(&mut ui, &mut now, "ab", &[60.0]);
    assert!(ui.is_dragging() && y > 0.0);
    ui.pointer_left();
    ui.frame(now);
    assert_eq!((ui.is_dragging(), heard.borrow().clone()), (false, vec![1]));
}

#[test]
fn the_keyboard_is_shown_around_the_marker() {
    let (mut ui, ..) = held_tabs(true);
    let accent = Theme::light().accent;
    assert!(drawn(&mut ui, 0.0, accent).is_empty());
    ui.set_focus(Some(find(&ui, "ab").id), true);
    let (list, tab) = (find(&ui, "보기").rect, find(&ui, "ab").rect);
    let ring = drawn(&mut ui, 0.0, accent)[0];
    assert!(ring[0] < tab.x && ring[0] + ring[2] > tab.x + tab.w && ring[2] < list.w, "{ring:?}");
    ui.set_focus(Some(find(&ui, "ab").id), false);
    assert!(drawn(&mut ui, 0.0, accent).is_empty());
}

#[test]
fn a_card_is_a_frame_with_a_line_and_a_soft_shadow_around_its_content() {
    for t in [Theme::light(), Theme::dark()] {
        let mut ui = screen(themed(t.clone(), column(card((text("a"), text("b"))).gap(4.0)).padding(40.0)));
        let (a, b) = (find(&ui, "a").rect, find(&ui, "b").rect);
        assert_eq!(([a.x, a.y], b.y), ([58.0, 58.0], a.y + a.h + 4.0));
        let quads: Vec<_> = ui.frame(0.0).quads.iter().filter(|q| q.params[2] == 0.0).copied().collect();
        let n = quads.len();
        let (line, inside) = (quads[n - 2], quads[n - 1]);
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001);
        assert_eq!((line.rect[..2].to_vec(), line.params[0], inside.params[0]), (vec![40.0, 40.0], 20.0, 19.0));
        assert_eq!(line.rect[2] - 2.0, inside.rect[2]);
        assert!(near(inside.color, t.surface.0) && near(line.color, t.border.0), "{line:?} {inside:?}");
        let shadows = &quads[..n - 2];
        assert!(!shadows.is_empty() && shadows.iter().all(|s| s.params[1] > 0.0 && s.color[..3] == t.shadow.0[..3] && s.color[3] < 0.3), "{shadows:?}");
        assert!(shadows.iter().any(|s| s.rect[1] + s.rect[3] > line.rect[1] + line.rect[3]), "it falls below the card");
    }
}

#[test]
fn a_drag_that_comes_back_to_its_start_is_still_no_click() {
    let (mut ui, _, heard) = held(switch, true);
    let mut now = 0.0;
    let (x, y) = drag_knob(&mut ui, &mut now, &[3.0, -3.0]);
    assert!(!ui.is_dragging(), "a hand that shakes does not drag");
    assert!(ui.pointer_released(x, y).is_some());
    let (x, y) = drag_knob(&mut ui, &mut now, &[8.0, -8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(ui.is_dragging());
    near(knob_at(&mut ui, now), 3.0);
    assert_eq!((ui.pointer_released(x, y), heard.borrow().len()), (None, 0));
}

#[test]
fn a_control_can_go_away_while_it_is_dragged() {
    let (mut ui, shown, _) = with_state(true, |shown| column((shown.then(|| switch("한글", false)), button("b"))).into_element());
    let mut now = 0.0;
    let (x, y) = drag_knob(&mut ui, &mut now, &[4.0]);
    assert!(ui.is_dragging());
    shown.set(false);
    ui.frame(now);
    assert!(!ui.is_dragging());
    assert_eq!(ui.pointer_released(x, y), None);
}

#[test]
fn a_tab_set_can_lose_its_tabs_while_it_has_the_keyboard() {
    let (mut ui, count, _) = with_state(3, |count| tabs("t", NAMES.into_iter().take(count), 2, |i| text(format!("in {i}"))).into_element());
    ui.move_focus(false);
    ui.take_focus_move();
    count.set(2);
    ui.frame(0.0);
    let second = find(&ui, "한글").id;
    assert_eq!((chosen(&ui).as_str(), ui.focused(), ui.take_focus_move()), ("한글", Some(second), Some(Some(second))));
    count.set(0);
    ui.frame(0.0);
    assert!(!ui.press_key(Key::Right) && !ui.press_key(Key::Home));
    assert_eq!(labels(&ui), ["t"]);
}

#[test]
fn a_change_elsewhere_does_not_move_the_keyboard() {
    let (mut ui, state, _) = with_state((0, 0), |(n, i)| column((tabs("t", NAMES, i, |_| text("in")).on_change(|_| {}), button(format!("n{n}")))).into_element());
    ui.move_focus(false);
    state.set((1, 0));
    ui.frame(0.0);
    assert_eq!(ui.take_focus_move(), None, "the same tab is chosen");
    ui.set_focus(Some(find(&ui, "n1").id), false);
    state.set((1, 2));
    ui.frame(0.0);
    assert_eq!((ui.take_focus_move(), ui.focused()), (None, Some(find(&ui, "n1").id)));
}

#[test]
fn a_long_label_leaves_room_for_what_is_beside_it() {
    let long = "한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트";
    for (make, _) in KINDS {
        let ui = screen(row((make(long, false), button("b"))));
        let b = find(&ui, "b").rect;
        assert!(b.x + b.w <= 400.0 && find(&ui, long).rect.w > 100.0, "{b:?}");
    }
}

#[test]
fn a_checkbox_and_a_switch_in_the_same_place_do_not_share_their_value() {
    let (mut ui, first, _) = with_state(true, |first| column(if first { checkbox("a", false) } else { switch("a", false) }).into_element());
    click(&mut ui, "a");
    assert!(is_on(&ui, "a"));
    first.set(false);
    ui.frame(0.0);
    assert!(!is_on(&ui, "a"));
}

#[test]
fn a_panel_belongs_to_its_own_tabs_and_not_to_others() {
    let ui = screen(column((tabs("one", NAMES, 0, |_| tabs("two", ["x", "y"], 1, |_| text("in"))), text("end"))));
    let pair = |label: &str, role| ui.semantics().into_iter().find(|s| s.label == label && s.role == role).unwrap();
    for name in ["ab", "y"] {
        let (tab, panel) = (pair(name, Role::Tab), pair(name, Role::TabPanel));
        assert_eq!((tab.pair, panel.pair), (Some(panel.id), Some(tab.id)));
    }
    assert_eq!(find(&ui, "two").container, Some(pair("ab", Role::TabPanel).id));
}

#[test]
fn a_handler_that_comes_later_brings_back_the_value_of_the_app() {
    for (make, _) in KINDS {
        let (mut ui, heard, _) = with_state(false, move |heard| {
            let (toggle, names) = (make("a", false), tabs("t", NAMES, 0, |_| text("in")));
            let both = if heard { (toggle.on_change(|_| {}), names.on_change(|_| {})) } else { (toggle, names) };
            column(both).into_element()
        });
        click(&mut ui, "a");
        click(&mut ui, "한글");
        assert_eq!((is_on(&ui, "a"), chosen(&ui).as_str()), (true, "한글"));
        heard.set(true);
        ui.frame(0.0);
        assert_eq!((is_on(&ui, "a"), chosen(&ui).as_str()), (false, "ab"));
    }
}

/// Lets the hand rest for `frames`, in which only what must be drawn is.
fn rest(ui: &mut Ui, now: &mut f64, frames: usize) {
    for _ in 0..frames {
        *now += FRAME;
        if ui.needs_frame() {
            ui.frame(*now);
        }
    }
}

#[test]
fn a_throw_after_a_rest_goes_as_far_as_one_without() {
    for frames in [0, 1, 5, 21, 60] {
        let (mut ui, _, heard) = held(switch, true);
        let mut now = 0.0;
        let (mut x, y) = drag_knob(&mut ui, &mut now, &[4.0, -3.0]);
        rest(&mut ui, &mut now, frames);
        for _ in 0..3 {
            x += 2.0;
            ui.pointer_moved(x, y);
            rest(&mut ui, &mut now, 1);
        }
        ui.pointer_released(x, y);
        assert_eq!(heard.borrow().clone(), [true], "the switch rested for {frames} frames");

        let (mut ui, _, heard) = held_tabs(true);
        let (mut x, y) = drag_marker(&mut ui, &mut now, "ab", &[4.0, -3.0]);
        rest(&mut ui, &mut now, frames);
        for _ in 0..3 {
            x += 6.0;
            ui.pointer_moved(x, y);
            rest(&mut ui, &mut now, 1);
        }
        ui.pointer_released(x, y);
        assert_eq!(heard.borrow().clone(), [1], "the marker rested for {frames} frames");
    }
}

#[test]
fn a_drag_ends_when_there_are_other_tabs() {
    for (before, left) in [(3, 2), (2, 3), (3, 0)] {
        let (mut ui, count, _) = with_state(before, |count| tabs("보기", NAMES.into_iter().take(count), 0, |i| text(format!("in {i}"))).into_element());
        let mut now = 0.0;
        let (x, y) = drag_marker(&mut ui, &mut now, "ab", &[60.0]);
        assert!(ui.is_dragging());
        count.set(left);
        now += FRAME;
        ui.frame(now);
        assert!(!ui.is_dragging());
        assert_eq!(ui.pointer_released(x, y), None, "it was no click");
        if left > 0 {
            let first = box_of(&ui, "ab");
            let back = markers(&mut ui, &mut now);
            assert!(back.iter().filter(|m| m[0] > first[0] + 5.0).count() >= 3, "it goes back over many frames: {back:?}");
            both_near(*back.last().unwrap(), first);
            assert_eq!(chosen(&ui), "ab");
        }
    }
}

#[test]
fn a_drag_goes_on_when_only_other_tabs_change() {
    let (mut ui, count, _) = with_state(2, |count| {
        let others = ["하나", "둘", "셋"].into_iter().take(count);
        column((tabs("보기", NAMES, 0, |i| text(format!("in {i}"))), tabs("다른 보기", others, 0, |i| text(format!("other {i}"))))).into_element()
    });
    let mut now = 0.0;
    drag_marker(&mut ui, &mut now, "ab", &[60.0]);
    let held = marker_at(&mut ui, now);
    count.set(3);
    now += FRAME;
    ui.frame(now);
    find(&ui, "셋");
    assert!(ui.is_dragging());
    assert_eq!(marker_at(&mut ui, now), held);
}

/// A tab set called "보기" with these names and this choice, which both can change.
fn named_tabs(names: &'static [&'static str], chosen: usize) -> (Ui, State<(&'static [&'static str], usize)>) {
    let (ui, state, _) = with_state((names, chosen), |(names, chosen)| tabs("보기", names.iter().copied(), chosen, |i| text(format!("in {i}"))).on_change(|_| {}).into_element());
    (ui, state)
}

#[test]
fn a_marker_whose_place_is_gone_is_at_once_where_the_chosen_tab_is_now() {
    let long: &[&str] = &["ab", "한글", "abcdef", "ab한글", "테스트"];
    let shorter: &[&str] = &["a", "b", "ab", "aa", "bb"];
    for (chosen, left, now_chosen) in [(4, &long[..2], 1), (2, &long[1..3], 1), (3, &long[..4], 0), (4, shorter, 4)] {
        let (mut ui, state) = named_tabs(long, chosen);
        state.set((left, now_chosen));
        let mut now = 0.0;
        let seen = markers(&mut ui, &mut now);
        let there = box_of(&ui, left[now_chosen]);
        seen.into_iter().for_each(|at| both_near(at, there));
    }
}

#[test]
fn when_names_come_the_marker_moves_to_the_chosen_tab() {
    let (mut ui, state) = named_tabs(&NAMES[..2], 1);
    let from = marker_at(&mut ui, 0.0);
    state.set((&NAMES, 2));
    let mut now = 0.0;
    let there = markers(&mut ui, &mut now);
    let to = box_of(&ui, "abcdef");
    assert!(there.iter().filter(|m| m[0] > from[0] + 5.0 && m[0] < to[0] - 5.0).count() >= 4, "{there:?}");
    both_near(*there.last().unwrap(), to);
}

#[track_caller]
fn never_inside_out(ui: &mut Ui, now: &mut f64) {
    let widths = film_of(ui, now, |ui, now| ui.frame(now).quads.iter().map(|q| q.rect[2]).fold(f32::MAX, f32::min));
    assert!(widths.len() > 4 && widths.iter().all(|w| *w >= 0.0), "{widths:?}");
}

#[test]
fn the_marker_never_has_a_negative_width() {
    let (mut ui, ..) = held_tabs(true);
    let mut now = 0.0;
    let (x, y) = drag_marker(&mut ui, &mut now, "ab", &[400.0]);
    ui.pointer_released(x, y);
    never_inside_out(&mut ui, &mut now);

    let long = &["한글 테스트 한글 테스트", "한글 테스트 한글", "ab"];
    let (mut ui, state) = named_tabs(long, 0);
    state.set((long, 2));
    for _ in 0..4 {
        now += FRAME;
        ui.frame(now);
    }
    state.set((&["a", "b", "ab"], 2));
    never_inside_out(&mut ui, &mut now);
}

/// The colours of everything drawn, in order. The first is that of the animated text above the control.
fn colours(ui: &mut Ui, now: f64) -> Vec<[f32; 4]> {
    let quads = ui.frame(now).quads;
    let first = quads.iter().position(|q| q.params[2] == 1.0).expect("the text");
    [first].into_iter().chain((0..quads.len()).filter(|i| *i != first)).map(|i| quads[i].color).collect()
}

/// A control below an animated text, in the light theme or in a dark one with the same background.
fn recoloured(control: impl Fn() -> Element + 'static) -> (Ui, State<bool>) {
    let (ui, dark, _) = with_state(false, move |dark| {
        let theme = if dark { Theme { background: Theme::light().background, ..Theme::dark() } } else { Theme::light() };
        themed(theme, column((text("a").animate(), control())).gap(10.0).padding(20.0))
    });
    (ui, dark)
}

type Control = (&'static str, fn() -> Element);

const ANIMATED: [Control; 9] = [
    ("checkbox", || checkbox("b", false).animate()),
    ("ticked checkbox", || checkbox("b", true).animate()),
    ("switch", || switch("b", false).animate()),
    ("switch that is on", || switch("b", true).animate()),
    ("tabs", || tabs("t", NAMES, 1, |_| column(None::<&str>)).animate()),
    ("button", || button("b").animate()),
    ("quiet button", || button("b").secondary().animate()),
    ("empty input", || input("i", "").placeholder("b").animate()),
    ("input", || input("i", "b").animate()),
];

#[test]
fn the_colours_inside_an_animated_control_move_to_a_new_theme_as_those_of_text_do() {
    for (name, control) in ANIMATED {
        let (mut ui, dark) = recoloured(control);
        let mut now = 0.0;
        let start = colours(&mut ui, now);
        dark.set(true);
        let shots = film_of(&mut ui, &mut now, colours);
        let end = shots.last().unwrap();
        assert!(shots.len() > 6 && start.iter().zip(end).skip(1).any(|(a, b)| a != b), "{name}: {shots:?}");
        for shot in &shots {
            let share = (shot[0][0] - start[0][0]) / (end[0][0] - start[0][0]);
            for ((from, to), at) in start.iter().zip(end).zip(shot) {
                let there: Vec<_> = from.iter().zip(to).map(|(a, b)| a + (b - a) * share).collect();
                assert!(there.iter().zip(at).all(|(a, b)| (a - b).abs() < 0.01), "{name}: at {share} of the way {at:?} is not {there:?}");
            }
        }
    }
}

#[test]
fn a_theme_that_changes_back_on_the_way_turns_the_colours_of_a_control_around_with_those_of_text() {
    let (mut ui, dark) = recoloured(|| checkbox("b", false).animate());
    let mut now = 0.0;
    for (frame, to) in [(0, Some(true)), (1, None), (2, None), (3, Some(false)), (4, None), (5, None), (6, Some(true)), (7, None)] {
        to.inspect(|to| dark.set(*to));
        now += FRAME;
        let inks: Vec<_> = ui.frame(now).quads.iter().filter(|q| q.params[2] == 1.0).map(|q| q.color).collect();
        let [text, label] = inks[..] else { panic!("{inks:?}") };
        assert!(text.iter().zip(label).all(|(a, b)| (a - b).abs() < 0.001), "frame {frame}: {text:?} is not {label:?}");
        assert!(frame == 0 || text[0] > Theme::light().text.0[0] && text[0] < Theme::dark().text.0[0], "it is on its way: {text:?}");
    }
}

#[test]
fn only_a_control_that_asks_moves_to_a_new_theme() {
    for control in [|| checkbox("b", true).into_element(), || tabs("t", NAMES, 1, |_| "b").into_element(), || button("b").into_element(), || input("i", "b").into_element()] {
        let (mut ui, dark) = recoloured(control);
        dark.set(true);
        let mut now = 0.0;
        let shots = film_of(&mut ui, &mut now, colours);
        assert!(shots.len() > 6 && shots.iter().all(|s| s[1..] == shots.last().unwrap()[1..]), "{shots:?}");
    }
    let (mut ui, dark) = recoloured(|| tabs("t", NAMES, 1, |_| "b").animate());
    let content = |ui: &mut Ui, now: f64| *colours(ui, now).last().unwrap();
    assert_eq!(content(&mut ui, 0.0), Theme::light().text.0);
    dark.set(true);
    assert_eq!(content(&mut ui, 0.0), Theme::dark().text.0, "what the app put in the panel did not ask");
}

fn panel(ui: &Ui) -> Semantics {
    ui.semantics().into_iter().find(|s| s.role == Role::TabPanel).expect("a panel")
}

/// What Tab stops at from the start to the end, by role and label.
fn stops(ui: &mut Ui) -> Vec<(Role, String)> {
    ui.set_focus(None, false);
    let mut seen: Vec<Semantics> = Vec::new();
    loop {
        ui.move_focus(false);
        let Some(at) = ui.semantics().into_iter().find(|s| Some(s.id) == ui.focused()) else { break };
        if seen.first().is_some_and(|s| s.id == at.id) {
            break;
        }
        assert!(at.stop, "{at:?}");
        seen.push(at);
    }
    let all: Vec<_> = ui.semantics().into_iter().filter(|s| s.stop).map(|s| s.id).collect();
    assert_eq!(all, seen.iter().map(|s| s.id).collect::<Vec<_>>(), "a platform hears of the same stops");
    seen.into_iter().map(|s| (s.role, s.label)).collect()
}

#[test]
fn tab_reaches_a_panel_only_when_nothing_in_it_takes_the_keyboard() {
    type Content = fn(usize) -> Element;
    let contents: [(Content, &[(Role, &str)]); 6] = [
        (|_| text("in").into_element(), &[(Role::TabPanel, "ab")]),
        (|_| column(None::<&str>).into_element(), &[(Role::TabPanel, "ab")]),
        (|_| column((text("in"), scroll(column((text("in"), checkbox("c", false)))))).into_element(), &[(Role::Checkbox, "c")]),
        (|_| component(|_: &mut Cx| input("i", "")), &[(Role::Input, "i")]),
        (|_| tabs("t", ["x"], 0, |_| "in").into_element(), &[(Role::Tab, "x"), (Role::TabPanel, "x")]),
        (|_| column((text("in"), layer("l", button("b")))).into_element(), &[(Role::TabPanel, "ab"), (Role::Button, "b")]),
    ];
    for (content, inside) in contents {
        let mut ui = screen(tabs("보기", NAMES, 0, content));
        let wanted = [&[(Role::Tab, "ab")], inside].concat();
        assert_eq!(stops(&mut ui), wanted.into_iter().map(|(role, name)| (role, name.to_string())).collect::<Vec<_>>());
    }
}

#[test]
fn a_panel_with_the_keyboard_is_marked_and_leaves_its_keys_alone() {
    let mut ui = screen(column((tabs("보기", NAMES, 0, |_| text("in")), button("after"))).padding(20.0));
    let accent = Theme::light().accent;
    ui.move_focus(false);
    ui.move_focus(false);
    let r = panel(&ui);
    assert_eq!(ui.focused(), Some(r.id));
    let ring = drawn(&mut ui, 0.0, accent)[0];
    assert!(ring[0] < r.rect.x && ring[1] < r.rect.y && ring[0] + ring[2] > r.rect.x + r.rect.w && ring[1] + ring[3] > r.rect.y + r.rect.h, "{ring:?}");
    for key in [Key::Enter, Key::Space, Key::Left, Key::Right, Key::Home, Key::End] {
        assert!(!ui.press_key(key), "{key:?} scrolls or does nothing");
    }
    assert_eq!(chosen(&ui), "ab");
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(find(&ui, "after").id));
    ui.move_focus(true);
    assert_eq!(ui.focused(), Some(r.id));
    ui.set_focus(Some(r.id), false);
    assert!(drawn(&mut ui, 0.0, accent).is_empty(), "a click shows no mark");
    ui.pointer_moved(r.rect.x + 2.0, r.rect.y + 2.0);
    assert_eq!((ui.cursor(), ui.pointer_released(r.rect.x + 2.0, r.rect.y + 2.0)), (Cursor::Default, None), "it is nothing to click");
}

#[test]
fn a_panel_that_gets_something_to_focus_lets_the_keyboard_go_on_into_it() {
    let (mut ui, loaded, _) = with_state(false, |loaded| column((button("before"), tabs("보기", NAMES, 0, move |_| column((text("in"), loaded.then(|| button("in 0"))))), button("after"))).into_element());
    let panel = panel(&ui).id;
    ui.set_focus(Some(panel), true);
    loaded.set(true);
    ui.frame(0.0);
    assert_eq!(ui.focused(), Some(panel), "it stays until it is moved");
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(find(&ui, "in 0").id));
    ui.move_focus(true);
    assert_eq!(ui.focused(), Some(find(&ui, "ab").id));
    ui.set_focus(Some(panel), true);
    assert_eq!(ui.focused(), None);
}
