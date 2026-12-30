mod screen;

use std::{cell::Cell, rc::Rc};

use kui_core::{ATLAS_SIZE, Align, Color, Cx, Element, Key, List, MenuItem, Quad, Rect, Role, ScrollStep, Semantics, State, Theme, Toasts, Ui, View, button, checkbox, column, component, dialog, input, item, layer, list, menu, row, scroll, tabs, text, themed, toast};
use screen::*;

const DANGER: Color = Color::rgb(196, 43, 43);

/// A theme whose surfaces have a red line around them, so that [`drawn`] finds them.
fn lined() -> Theme {
    Theme { border: RED, ..Theme::light() }
}

fn sides(r: Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}

fn role(ui: &Ui, role: Role) -> Option<Semantics> {
    ui.semantics().into_iter().find(|s| s.role == role)
}

fn focused(ui: &Ui) -> Option<String> {
    ui.semantics().into_iter().find(|s| Some(s.id) == ui.focused()).map(|s| s.label)
}

/// Where the surface with the red line is in each frame until nothing moves, with its opacity.
fn surfaces(ui: &mut Ui, now: &mut f64) -> Vec<[f32; 5]> {
    film(ui, now, RED)
}

/// Where that surface is one frame later.
fn step(ui: &mut Ui, now: &mut f64) -> [f32; 5] {
    *now += FRAME;
    drawn(ui, *now, RED)[0]
}

#[track_caller]
fn all_near(a: &[f32], b: &[f32]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.6), "{a:?} is not {b:?}");
}

/// Whether `values`, on whole physical pixels, go from one end to the other without turning back.
fn goes_one_way(values: impl Iterator<Item = f32> + Clone) -> bool {
    let up = values.clone().zip(values.clone().skip(1)).all(|(a, b)| b >= a - 0.51);
    let down = values.clone().zip(values.skip(1)).all(|(a, b)| b <= a + 0.51);
    up || down
}

#[test]
fn a_dangerous_button_is_white_on_its_own_red_in_both_themes() {
    for theme in [Theme::light(), Theme::dark()] {
        let mut ui = screen(themed(theme, button("a").danger()));
        assert_eq!(drawn(&mut ui, 0.0, DANGER).len(), 1);
        let ink = ui.frame(0.0).quads.iter().find(|q| q.params[2] == 1.0).unwrap().color;
        assert_eq!(ink, Color::WHITE.0);
        let r = find(&ui, "a").rect;
        ui.pointer_moved(r.x + 5.0, r.y + 5.0);
        let mut now = 0.0;
        let last = film_of(&mut ui, &mut now, |ui, now| ui.frame(now).quads[0].color).pop().unwrap();
        assert!(last[0] < DANGER.0[0] && last[1] < DANGER.0[1] && last[3] == 1.0, "it darkens under the pointer: {last:?}");
    }
}

struct Asked {
    ui: Ui,
    open: State<bool>,
    dismissed: Rc<Cell<usize>>,
    behind: Rc<Cell<usize>>,
    runs: Rc<Cell<usize>>,
}

/// A window with a button that opens a dialog, and one behind it.
fn asking() -> Asked {
    let (dismissed, behind) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (d, b) = (dismissed.clone(), behind.clone());
    let kept = Rc::new(Cell::new(None::<State<bool>>));
    let k = kept.clone();
    let (ui, open, runs) = with_state(false, move |open| {
        let (d, b, k) = (d.clone(), b.clone(), k.clone());
        let set = move |to: bool| k.get().unwrap().set(to);
        let (ask, away) = (set.clone(), set.clone());
        let question = dialog("Delete?", input("why", ""))
            .buttons((button("no").on_click(move || set(false)), button("yes").danger()))
            .on_dismiss(move || {
                d.set(d.get() + 1);
                away(false);
            });
        let page = column((button("ask").on_click(move || ask(true)), button("behind").on_click(move || b.set(b.get() + 1)), open.then_some(question))).gap(10.0);
        themed(lined(), page)
    });
    kept.set(Some(open));
    Asked { ui, open, dismissed, behind, runs }
}

#[test]
fn a_dialog_starts_on_its_first_button_keeps_the_keyboard_and_gives_it_back() {
    let mut a = asking();
    a.ui.set_focus(Some(find(&a.ui, "ask").id), true);
    a.ui.press_key(Key::Enter);
    a.ui.frame(0.0);
    assert_eq!(focused(&a.ui).as_deref(), Some("no"), "not the field before it");
    let mut seen = Vec::new();
    for backwards in [false, false, false, true, true] {
        a.ui.move_focus(backwards);
        seen.push(focused(&a.ui).unwrap());
    }
    assert_eq!(seen, ["yes", "why", "no", "why", "yes"], "it stays inside");
    assert!(a.ui.dismiss());
    a.ui.frame(0.0);
    assert_eq!((focused(&a.ui).as_deref(), a.dismissed.get()), (Some("ask"), 1));
    assert!(!a.ui.dismiss(), "it is closed once");
}

#[test]
fn a_dialog_gives_the_keyboard_to_its_button_if_nothing_had_it() {
    let mut a = asking();
    click(&mut a.ui, "ask");
    a.ui.dismiss();
    a.ui.frame(0.0);
    assert_eq!(focused(&a.ui).as_deref(), Some("ask"), "a click on a button leaves the keyboard nowhere");
    a.ui.set_focus(Some(find(&a.ui, "behind").id), true);
    click(&mut a.ui, "ask");
    a.ui.dismiss();
    a.ui.frame(0.0);
    assert_eq!(focused(&a.ui).as_deref(), Some("behind"));
}

#[test]
fn a_modal_layer_that_is_no_dialog_gives_the_keyboard_back_only_to_what_had_it() {
    let is_open = Rc::new(Cell::new(None::<State<bool>>));
    let kept = is_open.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        let open = cx.state(|| false);
        kept.set(Some(open));
        let inside = open.get().then(|| layer("inside", button("in")).modal());
        column((button("ask").on_click(move || open.set(true)), inside))
    }));
    click(&mut ui, "ask");
    assert_eq!(focused(&ui).as_deref(), Some("in"));
    is_open.get().unwrap().set(false);
    ui.frame(1.0);
    assert_eq!(focused(&ui), None);
}

#[test]
fn a_press_outside_a_dialog_closes_it_once_and_does_nothing_else() {
    let mut a = asking();
    click(&mut a.ui, "ask");
    let r = find(&a.ui, "behind").rect;
    let (x, y) = (r.x + 2.0, r.y + 2.0);
    assert!(a.ui.dismiss_at(x, y), "the press is used up");
    a.ui.frame(0.0);
    assert_eq!((a.dismissed.get(), a.behind.get(), role(&a.ui, Role::Modal)), (1, 0, None));
    assert!(!a.ui.dismiss_at(x, y));
    click(&mut a.ui, "ask");
    let inside = role(&a.ui, Role::Modal).map(|_| find(&a.ui, "Delete?")).unwrap().rect;
    assert!(!a.ui.dismiss_at(200.0, inside.y.max(140.0)) && a.dismissed.get() == 1, "a press on it is not outside");
}

#[test]
fn a_dialog_is_described_with_its_title_as_its_name() {
    let mut a = asking();
    click(&mut a.ui, "ask");
    let modal = role(&a.ui, Role::Modal).unwrap();
    assert_eq!(modal.label, "Delete?");
    assert_eq!(find(&a.ui, "no").container, Some(modal.id));
    assert!(find(&a.ui, "behind").inert);
}

/// Whether each of `shots` of a dialog is as wide and high as it is at `rest`, and lower by 14 where it cannot be seen at all.
fn rises(shots: &[[f32; 5]], rest: [f32; 5]) -> bool {
    shots.iter().all(|s| s[0] == rest[0] && s[2..4] == rest[2..4] && (s[1] - rest[1] - 14.0 * (1.0 - s[4])).abs() < 0.51)
}

#[test]
fn a_dialog_fades_in_at_its_place_while_it_rises_and_leaves_the_same_way() {
    for by_button in [true, false] {
        let mut a = asking();
        let mut now = 0.0;
        if by_button {
            click(&mut a.ui, "ask");
        } else {
            a.open.set(true);
        }
        let coming = surfaces(&mut a.ui, &mut now);
        let rest = *coming.last().unwrap();
        let [x, y, w, h, opacity] = rest;
        assert_eq!((x, w, opacity), (20.0, 360.0, 1.0));
        assert!((y + h / 2.0 - 130.0).abs() < 0.6, "20 above the middle: {y} and {h}");
        assert!(coming.len() > 10 && coming[0][4] < 0.2 && goes_one_way(coming.iter().map(|s| s[4])), "{coming:?}");
        assert!(rises(&coming, rest), "{coming:?}");
        let runs = a.runs.get();
        a.open.set(false);
        let going = surfaces(&mut a.ui, &mut now);
        assert!(going.len() > 10 && going.last().unwrap()[4] < 0.05 && goes_one_way(going.iter().map(|s| s[4])), "{going:?}");
        assert!(rises(&going, rest), "{going:?}");
        assert_eq!((drawn(&mut a.ui, now, RED).len(), a.runs.get()), (0, runs + 1), "it is gone, and no frame ran the component");
    }
}

#[test]
fn a_dialog_that_closes_on_its_way_turns_around_where_it_is() {
    let mut a = asking();
    let mut now = 0.0;
    click(&mut a.ui, "ask");
    let coming: Vec<_> = (0..8).map(|_| step(&mut a.ui, &mut now)).collect();
    let before = coming[7];
    assert!(before[4] > 0.3 && before[4] < 0.95, "half way: {before:?}");
    a.open.set(false);
    let after = step(&mut a.ui, &mut now);
    assert!((after[4] - before[4]).abs() < 0.1 && (after[1] - before[1]).abs() < 2.0, "{before:?} to {after:?}");
    (0..3).for_each(|_| _ = step(&mut a.ui, &mut now));
    let before = step(&mut a.ui, &mut now);
    a.open.set(true);
    let after = step(&mut a.ui, &mut now);
    assert!((after[4] - before[4]).abs() < 0.1 && (after[1] - before[1]).abs() < 2.0, "{before:?} to {after:?}");
    assert_eq!(surfaces(&mut a.ui, &mut now).last().unwrap()[4], 1.0);
}

#[test]
fn the_button_a_dialog_was_opened_with_stays_where_it_is() {
    let mut a = asking();
    let mut now = 0.0;
    let button = |ui: &mut Ui, now: f64| drawn(ui, now, Theme::light().text).iter().filter(|b| b[1] == 0.0 && b[4] == 1.0).count();
    click(&mut a.ui, "ask");
    a.ui.pointer_left();
    let coming = film_of(&mut a.ui, &mut now, button);
    a.open.set(false);
    let going = film_of(&mut a.ui, &mut now, button);
    assert!(coming.len() > 10 && going.len() > 10 && coming.iter().chain(&going).all(|n| *n == 1), "{coming:?} and {going:?}");
}

#[test]
fn a_dialog_dims_the_window_by_28_percent() {
    let mut a = asking();
    let dim = |ui: &mut Ui, now: f64| ui.frame(now).quads.iter().find(|q| q.rect == [0.0, 0.0, 400.0, 300.0]).map_or(0.0, |q| q.color[3]);
    click(&mut a.ui, "ask");
    let mut now = 0.0;
    let dims = film_of(&mut a.ui, &mut now, dim);
    assert!(dims[1] > 0.0 && dims[1] < 0.1 && *dims.last().unwrap() == 0.28, "{dims:?}");
}

#[test]
fn with_reduced_motion_a_dialog_is_there_and_gone_at_once() {
    let mut a = asking();
    a.ui.set_reduced_motion(true);
    let id = find(&a.ui, "ask").id;
    a.ui.activate(id);
    let first = drawn(&mut a.ui, 0.0, RED);
    assert_eq!((first.len(), first[0][2], first[0][4]), (1, 360.0, 1.0));
    a.open.set(false);
    assert_eq!(drawn(&mut a.ui, 0.0, RED).len(), 0);
    assert!(!a.ui.needs_frame());
}

#[test]
fn the_text_of_a_dialog_wraps_inside_it_and_takes_the_second_colour() {
    let long = "a b c ".repeat(40);
    let l = long.clone();
    let mut ui = screen(component(move |_: &mut Cx| -> Element { dialog("d", l.as_str()).buttons(button("no")).into_element() }));
    let r = find(&ui, &long).rect;
    assert!(r.x == 42.0 && r.w <= 316.0 && r.h > 40.0, "{r:?}");
    film(&mut ui, &mut 0.0, RED);
    let secondary = Theme::light().secondary.0;
    assert!(ui.frame(9.0).quads.iter().any(|q| q.params[2] == 1.0 && q.color == secondary));
    let no = find(&ui, "no").rect;
    near(no.x + no.w, 358.0);
    let mut own = screen(dialog("d", text("t").color(RED)));
    film(&mut own, &mut 0.0, RED);
    assert!(own.frame(9.0).quads.iter().any(|q| q.params[2] == 1.0 && q.color == RED.0), "one that has a colour keeps it");
}

/// A dialog in a window of 400 by 300, at rest, with where its surface is.
fn asked(content: impl Fn() -> Element + 'static) -> (Ui, Rect) {
    let mut ui = screen(component(move |_: &mut Cx| themed(lined(), dialog("title", content()).buttons((button("no"), button("yes"))))));
    let [x, y, w, h, _] = *film(&mut ui, &mut 0.0, RED).last().unwrap();
    (ui, Rect { x, y, w, h })
}

fn title(ui: &Ui) -> Rect {
    ui.semantics().into_iter().find(|s| s.role == Role::Text && s.label == "title").unwrap().rect
}

#[test]
fn a_dialog_that_fits_is_as_high_as_what_is_in_it() {
    let (mut ui, surface) = asked(|| text("text").into_element());
    assert_eq!(surface, Rect { x: 20.0, y: 53.0, w: 360.0, h: 22.0 + 27.0 + 6.0 + 21.0 + 20.0 + 36.0 + 22.0 });
    let content = find(&ui, "text").rect;
    assert_eq!((title(&ui).y, sides(content), find(&ui, "no").rect.y), (75.0, [42.0, 108.0, 316.0, 21.0], 149.0));
    ui.scroll_by(200.0, 110.0, 50.0, false);
    ui.frame(9.0);
    assert_eq!(find(&ui, "text").rect, content, "nothing scrolls");
}

fn long() -> String {
    "a b c ".repeat(400)
}

#[test]
fn a_dialog_that_is_taller_than_the_window_scrolls_its_text_between_its_title_and_its_buttons() {
    let (mut ui, surface) = asked(|| text(long()).into_element());
    assert!(surface.y == 8.0 && surface.h == 284.0, "it takes the window but for its margin: {surface:?}");
    let still = |ui: &Ui| [title(ui), find(ui, "no").rect, find(ui, "yes").rect];
    let before = still(&ui);
    assert!(before[0].y == 30.0 && before[1..].iter().all(|r| r.y + r.h == 270.0), "{before:?}");
    let top = find(&ui, &long()).rect.y;
    assert_eq!(top, 63.0);
    ui.scroll_by(200.0, 150.0, 100.0, false);
    ui.frame(9.0);
    assert_eq!((find(&ui, &long()).rect.y, still(&ui)), (top - 100.0, before));
    ui.scroll_by(200.0, 150.0, 1e6, false);
    ui.frame(9.1);
    let text = find(&ui, &long()).rect;
    assert_eq!(text.y + text.h, before[1].y - 20.0, "its end can be read");
    let area = role(&ui, Role::Scroll).unwrap().rect;
    let glyphs: Vec<_> = ui.frame(9.2).quads.iter().filter(|q| q.color == Theme::light().secondary.0).copied().collect();
    assert!(glyphs.len() > 50 && glyphs.iter().all(|q| q.clip[1] >= area.y && q.clip[3] <= area.y + area.h), "it is cut there");
}

#[test]
fn the_answers_of_a_tall_dialog_stay_in_view_whatever_they_are() {
    let mut ui = screen(dialog("title", text(long())).buttons((text("which?").grow(1.0), button("no").grow(1.0))));
    film(&mut ui, &mut 0.0, RED);
    for name in ["which?", "no"] {
        let r = find(&ui, name).rect;
        assert!(r.y > 200.0 && r.y + r.h <= 270.0, "{name}: {r:?}");
    }
}

#[test]
fn the_keyboard_scrolls_a_tall_dialog_from_its_buttons() {
    let (mut ui, _) = asked(|| text(long()).into_element());
    assert_eq!(focused(&ui).as_deref(), Some("no"));
    let before = find(&ui, &long()).rect.y;
    ui.scroll_step(ScrollStep::Pages(1.0));
    film(&mut ui, &mut 1.0, RED);
    let after = find(&ui, &long()).rect.y;
    assert!(after < before - 50.0, "{before} to {after}");
}

#[test]
fn the_mark_of_the_keyboard_is_whole_around_what_is_in_a_dialog() {
    let (mut ui, _) = asked(|| column((checkbox("one", false), checkbox("two", false))).stretch().into_element());
    for name in ["one", "two"] {
        ui.set_focus(Some(find(&ui, name).id), true);
        let r = find(&ui, name).rect;
        let ring = *ui.frame(9.0).quads.iter().find(|q| q.color == Theme::light().accent.0).unwrap();
        let [x, y, w, h] = ring.rect;
        assert_eq!((x, y, w, h), (r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0));
        assert!(ring.clip[0] <= x && ring.clip[1] <= y && ring.clip[2] >= x + w && ring.clip[3] >= y + h, "{ring:?}");
    }
}

#[test]
fn keys_do_not_scroll_a_dialog_behind_a_menu_or_another_modal_layer() {
    let on_top: [fn() -> Element; 2] = [|| menu("sort", [item("i0"), item("i1")]).into_element(), || layer("over", button("ok")).modal().into_element()];
    for (add, wanted) in on_top.into_iter().zip(["i0", "ok"]) {
        let (mut ui, _) = asked(move || column((add(), text(long()))).stretch().into_element());
        if wanted == "i0" {
            ui.activate(find(&ui, "sort").id);
        }
        film(&mut ui, &mut 1.0, RED);
        assert_eq!(focused(&ui).as_deref(), Some(wanted));
        let before = find(&ui, &long()).rect.y;
        ui.scroll_step(ScrollStep::Pages(1.0));
        film(&mut ui, &mut 9.0, RED);
        assert_eq!(find(&ui, &long()).rect.y, before, "{wanted} is over it");
    }
}

#[test]
fn a_platform_that_scrolls_by_itself_leaves_only_what_is_beside_the_keyboard_in_a_dialog() {
    let after = |view: Element, label: &str| {
        let mut ui = screen(view);
        film(&mut ui, &mut 0.0, RED);
        ui.set_focus(Some(find(&ui, label).id), true);
        ui.frame(0.9);
        let before = find(&ui, &long()).rect.y;
        let took = ui.scroll_dialog(ScrollStep::Lines(1.0));
        assert_eq!(ui.needs_frame(), took);
        film(&mut ui, &mut 1.0, RED);
        (took, before - find(&ui, &long()).rect.y)
    };
    let asks = |content: Element| dialog("title", content).buttons(button("no")).into_element();
    assert_eq!(after(asks(text(long()).into_element()), "no"), (true, 40.0));
    let inside = column((button("in"), text(long()))).into_element();
    assert_eq!(after(asks(inside), "in"), (false, 0.0), "the platform scrolls what is around it");
    let page = row((button("page"), column(scroll(text(long())).height(100.0)).width(200.0))).into_element();
    assert_eq!(after(page, "page"), (false, 0.0));
    let (mut ui, _) = asked(|| text(long()).into_element());
    ui.scroll_dialog(ScrollStep::End);
    film(&mut ui, &mut 1.0, RED);
    assert!(!ui.scroll_dialog(ScrollStep::Lines(1.0)), "it is at its end");
}

#[test]
fn keys_do_not_scroll_an_area_that_is_elsewhere() {
    let beside = || row((button("a"), column(scroll(text(long())).height(100.0)).width(200.0)));
    for view in [beside().into_element(), layer("plain", beside()).modal().into_element()] {
        let mut ui = screen(view);
        ui.set_focus(Some(find(&ui, "a").id), true);
        let before = find(&ui, &long()).rect.y;
        ui.scroll_step(ScrollStep::Pages(1.0));
        film(&mut ui, &mut 1.0, RED);
        assert_eq!(find(&ui, &long()).rect.y, before);
    }
}

#[test]
fn what_scrolls_in_a_dialog_is_not_put_in_a_second_area() {
    let (ui, surface) = asked(|| scroll(text(long())).into_element());
    assert_eq!((surface.h, ui.semantics().iter().filter(|s| s.role == Role::Scroll).count()), (284.0, 1));
}

#[test]
fn a_list_in_a_dialog_keeps_its_own_scrolling() {
    let (mut ui, surface) = asked(|| list(1000, 20.0, |i| text(format!("n{i}"))).into_element());
    assert_eq!((surface.h, ui.semantics().iter().filter(|s| s.role == Role::Scroll).count()), (284.0, 1));
    ui.scroll_by(200.0, 150.0, 1e6, false);
    ui.frame(9.0);
    let (last, no) = (find(&ui, "n999").rect, find(&ui, "no").rect);
    assert!(last.y + last.h <= no.y && no.y + no.h == 270.0, "{last:?} and {no:?}");
    ui.scroll_step(ScrollStep::Start);
    film(&mut ui, &mut 1.0, RED);
    assert!(find(&ui, "n0").rect.y >= title(&ui).y + title(&ui).h);
}

fn rows() -> List {
    list(1000, 20.0, |i| text(format!("n{i}")))
}

fn areas(ui: &Ui) -> Vec<Rect> {
    ui.semantics().into_iter().filter(|s| s.role == Role::Scroll).map(|s| s.rect).collect()
}

#[test]
fn only_the_list_scrolls_in_a_dialog_that_has_one_anywhere() {
    let contents: [fn() -> Element; 4] = [
        || column((input("find", ""), rows())).gap(8.0).stretch().into_element(),
        || column((input("find", ""), component(|_: &mut Cx| column(rows()).stretch()))).stretch().into_element(),
        || column((input("find", ""), tabs("view", ["one"], 0, |_| rows()))).stretch().into_element(),
        || component(|_: &mut Cx| column((input("find", ""), themed(lined(), rows()))).stretch()).into_element(),
    ];
    for (i, content) in contents.into_iter().enumerate() {
        let (mut ui, surface) = asked(content);
        assert_eq!((surface.y, surface.h, areas(&ui).len()), (8.0, 284.0, 1), "{i}");
        let still = |ui: &Ui| [title(ui), find(ui, "find").rect, find(ui, "no").rect, areas(ui)[0]];
        let before = still(&ui);
        assert!(before[1].y >= before[0].y + before[0].h && before[3].y >= before[1].y + before[1].h && before[3].y + before[3].h <= before[2].y, "{i}: {before:?}");
        for (x, y) in [(200.0, before[3].y + 5.0), (200.0, before[1].y + 5.0)] {
            ui.scroll_by(x, y, 100.0, false);
        }
        ui.frame(9.0);
        assert_eq!((find(&ui, "n6").rect.y, still(&ui)), (before[3].y + 20.0, before), "{i}: the input stays, also under the wheel");
        ui.scroll_step(ScrollStep::End);
        film(&mut ui, &mut 9.0, RED);
        let last = find(&ui, "n999").rect;
        assert!(last.y + last.h <= before[2].y && still(&ui) == before, "{i}: the keyboard on a button scrolls the list: {last:?}");
    }
}

#[test]
fn a_long_text_over_a_list_in_a_dialog_is_cut_and_its_title_and_buttons_stay_in_view() {
    let (mut ui, surface) = asked(|| column((text(long()), rows())).stretch().into_element());
    let no = find(&ui, "no").rect;
    assert_eq!((surface.y, surface.h, title(&ui).y, no.y + no.h), (8.0, 284.0, 30.0, 270.0));
    let ink = Theme::light().text.0;
    let top = title(&ui).y + title(&ui).h;
    let glyphs: Vec<_> = ui.frame(9.0).quads.iter().filter(|q| q.color == ink && q.params[2] == 1.0 && q.rect[1] > top).copied().collect();
    let cut = glyphs.iter().filter(|q| q.clip[3] <= no.y - 16.0).count();
    assert!(cut > 50 && glyphs.iter().all(|q| q.clip[3] <= no.y - 16.0 || q.rect[1] >= no.y), "{cut} of {}", glyphs.len());
}

#[test]
fn a_dialog_goes_between_scrolling_its_content_and_leaving_that_to_a_list() {
    let (mut ui, has_list, _) = with_state(false, |has_list| {
        let content = if has_list { column((text("few"), rows())) } else { column(text(long())) };
        themed(lined(), dialog("title", content.stretch()).buttons(button("no"))).into_element()
    });
    film(&mut ui, &mut 0.0, RED);
    let top = find(&ui, &long()).rect.y;
    ui.scroll_step(ScrollStep::Pages(1.0));
    film(&mut ui, &mut 1.0, RED);
    assert!(find(&ui, &long()).rect.y < top);
    has_list.set(true);
    ui.frame(9.0);
    assert_eq!((find(&ui, "few").rect.y, find(&ui, "n0").rect.y, areas(&ui).len()), (top, top + 21.0, 1), "the way it had gone is no more");
    has_list.set(false);
    ui.frame(9.1);
    assert_eq!((find(&ui, &long()).rect.y, areas(&ui).len()), (top, 1));
    ui.scroll_step(ScrollStep::Pages(1.0));
    film(&mut ui, &mut 9.2, RED);
    assert!(find(&ui, &long()).rect.y < top, "and it scrolls again");
}

#[test]
fn a_list_in_a_layer_over_a_dialog_leaves_the_scrolling_of_the_dialog_alone() {
    let (mut ui, _) = asked(|| column((layer("over", rows().height(60.0)).below(), text(long()))).stretch().into_element());
    let top = find(&ui, &long()).rect.y;
    ui.scroll_step(ScrollStep::Pages(1.0));
    film(&mut ui, &mut 1.0, RED);
    assert!(areas(&ui).len() == 2 && find(&ui, &long()).rect.y < top, "{:?}", areas(&ui));
}

/// A window with a menu of three items, the second of which is chosen if `marked`, and what a person chose.
fn sorting(marked: bool) -> (Ui, Heard<usize>) {
    let chosen = Heard::default();
    let c = chosen.clone();
    let ui = screen(component(move |_: &mut Cx| {
        let line = |i: usize, name: &str| {
            let c = c.clone();
            let line = item(name).on_choose(move || c.borrow_mut().push(i));
            if marked { line.chosen(i == 1) } else { line }
        };
        themed(lined(), column((menu("sort", [line(0, "a"), line(1, "b"), line(2, "c")]), button("after"))).gap(150.0))
    }));
    (ui, chosen)
}

fn press(ui: &mut Ui, key: Key) -> bool {
    let used = ui.press_key(key);
    ui.frame(0.0);
    used
}

/// Opens the menu that the button called `label` has, with the keyboard.
fn open_menu(ui: &mut Ui, label: &str) {
    ui.set_focus(Some(find(ui, label).id), true);
    assert!(press(ui, Key::Enter));
    assert!(role(ui, Role::Menu).is_some(), "{:?}", ui.semantics());
}

#[test]
fn a_menu_opens_with_the_keyboard_on_the_chosen_item_or_the_first() {
    for (marked, first) in [(false, "a"), (true, "b")] {
        for key in [Some(Key::Enter), Some(Key::Space), Some(Key::Down), None] {
            let (mut ui, _) = sorting(marked);
            match key {
                Some(key) => {
                    ui.set_focus(Some(find(&ui, "sort").id), true);
                    assert!(press(&mut ui, key));
                }
                None => click(&mut ui, "sort"),
            }
            assert_eq!((focused(&ui).as_deref(), ui.take_focus_move()), (Some(first), Some(ui.focused())), "{key:?}");
        }
    }
    let (mut ui, _) = sorting(false);
    ui.set_focus(Some(find(&ui, "after").id), true);
    assert!(!press(&mut ui, Key::Down), "only a button with a menu uses it");
}

#[test]
fn the_arrows_go_around_in_a_menu_and_home_and_end_to_its_ends() {
    let (mut ui, chosen) = sorting(false);
    open_menu(&mut ui, "sort");
    let steps = [(Key::Down, "b"), (Key::Down, "c"), (Key::Down, "a"), (Key::Up, "c"), (Key::Up, "b"), (Key::Home, "a"), (Key::End, "c")];
    for (key, name) in steps {
        assert!(press(&mut ui, key));
        assert_eq!((focused(&ui).as_deref(), ui.take_focus_move()), (Some(name), Some(ui.focused())), "{key:?}");
    }
    assert!(chosen.borrow().is_empty() && role(&ui, Role::Menu).is_some());
}

#[test]
fn enter_space_and_a_click_choose_once_and_close() {
    for key in [Some(Key::Enter), Some(Key::Space), None] {
        let (mut ui, chosen) = sorting(false);
        open_menu(&mut ui, "sort");
        match key {
            Some(key) => {
                press(&mut ui, Key::Down);
                assert!(press(&mut ui, key));
            }
            None => click(&mut ui, "b"),
        }
        assert_eq!((chosen.borrow().clone(), role(&ui, Role::Menu), focused(&ui).as_deref()), (vec![1], None, Some("sort")), "{key:?}");
    }
}

#[test]
fn escape_tab_and_a_press_outside_close_a_menu_and_choose_nothing() {
    let closes: [fn(&mut Ui); 5] = [
        |ui| assert!(ui.dismiss()),
        |ui| ui.move_focus(false),
        |ui| ui.move_focus(true),
        |ui| assert!(ui.press_key(Key::Tab)),
        |ui| assert!(ui.dismiss_at(390.0, 290.0)),
    ];
    for (i, close) in closes.into_iter().enumerate() {
        let (mut ui, chosen) = sorting(false);
        open_menu(&mut ui, "sort");
        ui.take_focus_move();
        close(&mut ui);
        ui.frame(0.0);
        let sort = find(&ui, "sort").id;
        assert_eq!((role(&ui, Role::Menu), ui.focused(), ui.take_focus_move()), (None, Some(sort), Some(Some(sort))), "way {i}");
        assert!(chosen.borrow().is_empty());
        ui.move_focus(false);
        assert_eq!(focused(&ui).as_deref(), Some("after"), "Tab goes on as usual");
    }
}

#[test]
fn a_press_on_the_button_of_an_open_menu_only_closes_it() {
    let (mut ui, _) = sorting(false);
    click(&mut ui, "sort");
    let r = find(&ui, "sort").rect;
    assert!(ui.dismiss_at(r.x + 5.0, r.y + 5.0), "the press is used up, so it is no click");
    ui.frame(0.0);
    assert_eq!(role(&ui, Role::Menu), None);
}

#[test]
fn a_menu_and_its_button_are_described() {
    let (mut ui, _) = sorting(true);
    assert_eq!((find(&ui, "sort").role, find(&ui, "sort").open, find(&ui, "after").open), (Role::Button, Some(false), None));
    open_menu(&mut ui, "sort");
    assert_eq!(find(&ui, "sort").open, Some(true));
    let menu = role(&ui, Role::Menu).unwrap();
    assert_eq!((menu.label.as_str(), menu.inert), ("sort", false));
    let all = ui.semantics();
    let lines: Vec<_> = all.iter().filter(|s| s.role == Role::MenuItem).collect();
    assert_eq!(lines.iter().map(|s| (s.label.as_str(), s.on, s.stop)).collect::<Vec<_>>(), [("a", Some(false), false), ("b", Some(true), false), ("c", Some(false), false)]);
    let holder = |s: &Semantics| all.iter().find(|h| Some(h.id) == s.container).unwrap().clone();
    assert!(lines.iter().all(|s| holder(s).id == menu.id || holder(s).container == Some(menu.id)));
    let (mut plain, _) = sorting(false);
    open_menu(&mut plain, "sort");
    assert_eq!(find(&plain, "a").on, None);
}

fn menu_width(items: Vec<MenuItem>, width: Option<f32>) -> (f32, Ui) {
    let shown = menu("m", items);
    let mut ui = screen(themed(lined(), column(if let Some(width) = width { shown.width(width) } else { shown })));
    ui.resize(600.0, 300.0, 2.0);
    ui.frame(0.0);
    click(&mut ui, "m");
    film(&mut ui, &mut 0.0, RED);
    let w = role(&ui, Role::Menu).unwrap().rect.w;
    assert_eq!(drawn(&mut ui, 90.0, RED).last().unwrap()[2], w);
    (w, ui)
}

#[test]
fn a_menu_is_as_wide_as_its_widest_item_from_190_to_280() {
    assert_eq!(menu_width(vec![item("a"), item("b").shortcut("Ctrl+B")], None).0, 190.0);
    let (w, ui) = menu_width(vec![item("a"), item("a name of some length").shortcut("Ctrl+B")], None);
    assert!(w > 200.0 && w < 280.0, "{w}");
    assert_eq!(find(&ui, "a name of some length Ctrl+B").rect.h, 36.0, "what decides the width fits on one line");
    let long = "a very long name that does not fit on one line of a menu";
    let (w, ui) = menu_width(vec![item(long)], None);
    assert_eq!(w, 280.0);
    assert!(find(&ui, long).rect.h > 50.0, "it wraps");
    assert_eq!(menu_width(vec![item("a").shortcut("Ctrl+A")], Some(120.0)).0, 120.0);
    assert_eq!(menu_width(vec![item(long)], Some(400.0)).0, 400.0);
    assert_eq!(menu_width(vec![item(long)], Some(900.0)).0, 584.0, "it stays in the window");
}

fn numbers(count: usize, chosen: Option<usize>) -> Vec<MenuItem> {
    (0..count).map(|i| item(format!("n{i}")).chosen(Some(i) == chosen)).collect()
}

/// A window of 400 by 300 with a menu of `count` items whose button is at the top, in the middle or at the bottom.
fn menu_at(align: Align, count: usize, chosen: Option<usize>) -> Ui {
    let mut ui = screen(component(move |_: &mut Cx| column(menu("m", numbers(count, chosen))).align_main(align).fill()));
    ui.set_focus(Some(find(&ui, "m").id), true);
    ui.press_key(Key::Enter);
    ui
}

#[test]
fn a_menu_opens_under_its_button_or_over_it_and_scrolls_where_neither_has_room() {
    for (align, count, over) in [(Align::Start, 3, false), (Align::End, 3, true), (Align::Center, 3, false), (Align::Center, 20, false), (Align::Start, 20, false), (Align::End, 20, true)] {
        let mut ui = menu_at(align, count, None);
        ui.frame(0.0);
        let (b, m) = (find(&ui, "m").rect, role(&ui, Role::Menu).unwrap().rect);
        assert_eq!(if over { m.y + m.h + 6.0 } else { m.y - 6.0 }, if over { b.y } else { b.y + b.h }, "{align:?} {count}: {m:?} and {b:?}");
        assert!(m.y >= 8.0 && m.y + m.h <= 292.0 && m.x >= 8.0, "{m:?}");
        assert_eq!(m.h < 36.0 * count as f32, count == 20, "{m:?}");
        for key in [Key::End, Key::Up, Key::Down, Key::Down, Key::Up] {
            ui.press_key(key);
            film(&mut ui, &mut 0.0, RED);
            let line = ui.semantics().into_iter().find(|s| Some(s.id) == ui.focused()).unwrap().rect;
            assert!(line.y >= m.y - 0.01 && line.y + line.h <= m.y + m.h + 0.01, "{align:?} {count} {key:?}: {line:?} is not in {m:?}");
        }
    }
}

#[test]
fn a_long_menu_opens_with_the_chosen_item_in_view_in_its_first_frame() {
    let mut ui = menu_at(Align::Start, 40, Some(30));
    ui.set_reduced_motion(true);
    ui.frame(0.0);
    let (line, m) = (find(&ui, "n30").rect, role(&ui, Role::Menu).unwrap().rect);
    assert!(line.y >= m.y && line.y + line.h <= m.y + m.h, "{line:?} is not in {m:?}");
    assert_eq!(focused(&ui).as_deref(), Some("n30"));
    assert!(!ui.needs_frame());
}

const GLOW: Color = Color::rgb(0, 200, 0);

/// Where the highlight is: its top from the window and its opacity.
fn glow(ui: &mut Ui, now: f64) -> Vec<[f32; 2]> {
    drawn(ui, now, GLOW).iter().filter(|q| q[2] > 100.0).map(|q| [q[1], q[4]]).collect()
}

fn glowing() -> Ui {
    let theme = Theme { well: GLOW, ..Theme::light() };
    let mut ui = screen(component(move |_: &mut Cx| themed(theme.clone(), menu("m", numbers(4, None)))));
    ui.set_focus(Some(find(&ui, "m").id), true);
    ui.press_key(Key::Enter);
    ui
}

#[test]
fn one_highlight_slides_to_the_item_under_the_keyboard_or_the_pointer() {
    let mut ui = glowing();
    let mut now = 0.0;
    let opening = film_of(&mut ui, &mut now, glow);
    let top = |ui: &Ui, name: &str| find(ui, name).rect.y;
    let first = top(&ui, "n0");
    assert!(opening.iter().all(|g| g.iter().all(|g| (g[0] - first).abs() < 0.01)), "it comes where the keyboard is: {opening:?}");
    assert_eq!(opening.last().unwrap(), &[[first, 1.0]]);
    ui.press_key(Key::End);
    let down = film_of(&mut ui, &mut now, glow);
    let last = top(&ui, "n3");
    assert!(down.iter().all(|g| g.len() == 1 && g[0][1] == 1.0), "there is only one: {down:?}");
    assert!(down.len() > 5 && goes_one_way(down.iter().map(|g| g[0][0])) && down.last().unwrap()[0][0] == last, "{down:?}");
    let r = find(&ui, "n1").rect;
    ui.pointer_moved(r.x + 20.0, r.y + 10.0);
    assert_eq!((focused(&ui).as_deref(), ui.take_focus_move().is_some()), (Some("n1"), true), "the keyboard goes along with the pointer");
    let up = film_of(&mut ui, &mut now, glow);
    assert!(up.len() > 5 && goes_one_way(up.iter().map(|g| g[0][0])) && up.last().unwrap()[0][0] == r.y, "{up:?}");
    ui.press_key(Key::Down);
    film(&mut ui, &mut now, RED);
    ui.pointer_moved(r.x + 20.0, r.y + 10.0);
    assert_eq!(focused(&ui).as_deref(), Some("n2"), "a pointer that rests does not take it back");
    ui.pointer_moved(r.x + 21.0, r.y + 10.0);
    assert_eq!(focused(&ui).as_deref(), Some("n1"));
    ui.pointer_left();
    film(&mut ui, &mut now, RED);
    assert_eq!(glow(&mut ui, now), [[r.y, 1.0]], "it stays when the pointer leaves");
}

#[test]
fn an_item_that_goes_away_leaves_the_keyboard_in_the_menu() {
    let (mut ui, count, _) = with_state(4, |count| column(menu("m", numbers(count, None))).into_element());
    ui.set_focus(Some(find(&ui, "m").id), true);
    press(&mut ui, Key::Enter);
    press(&mut ui, Key::End);
    count.set(2);
    ui.frame(0.0);
    assert_eq!(focused(&ui).as_deref(), Some("n0"));
    count.set(0);
    ui.frame(0.0);
    assert!(ui.dismiss());
    ui.frame(0.0);
    assert_eq!(focused(&ui).as_deref(), Some("m"));
}

#[test]
fn a_menu_opens_and_closes_over_many_frames_and_turns_around_where_it_is() {
    let (mut ui, chosen) = sorting(false);
    let mut now = 0.0;
    let r = find(&ui, "sort").rect;
    open_menu(&mut ui, "sort");
    let coming = surfaces(&mut ui, &mut now);
    let end = *coming.last().unwrap();
    assert_eq!((end[0], end[1], end[2], end[4]), (8.0, r.y + r.h + 6.0, 190.0, 1.0));
    assert!(coming.len() > 10 && coming[0][2] < 110.0 && coming[0][3] < 40.0 && (2..5).all(|i| goes_one_way(coming.iter().map(|s| s[i]))), "{coming:?}");
    ui.dismiss();
    let before = (0..6).map(|_| step(&mut ui, &mut now)).last().unwrap();
    assert_eq!(role(&ui, Role::Menu), None, "what is leaving is not described");
    ui.pointer_pressed(before[0] + 20.0, before[1] + 20.0);
    assert_eq!(ui.pointer_released(before[0] + 20.0, before[1] + 20.0), None, "and takes no clicks");
    assert!(ui.press_key(Key::Enter));
    let after = step(&mut ui, &mut now);
    assert!((after[2] - before[2]).abs() < 20.0 && after[3] < end[3], "{before:?} to {after:?}");
    surfaces(&mut ui, &mut now);
    ui.dismiss();
    surfaces(&mut ui, &mut now);
    assert_eq!((drawn(&mut ui, now, RED).len(), chosen.borrow().len()), (0, 0));
}

#[test]
fn what_is_in_a_growing_menu_is_cut_to_its_rounded_corners_and_nothing_is_at_rest() {
    let (mut ui, _) = sorting(false);
    open_menu(&mut ui, "sort");
    let mut now = 0.0;
    let ink = Theme::light().text.0;
    let shot = |ui: &mut Ui, now: f64| -> (Quad, Vec<Quad>) {
        let quads = ui.frame(now).quads.to_vec();
        let edge = quads.iter().position(|q| q.params[2] == 0.0 && q.color[..3] == RED.0[..3]).unwrap();
        (quads[edge], quads[edge..].iter().filter(|q| q.params[2] == 1.0 && q.color[..3] == ink[..3]).copied().collect())
    };
    let mut cut = 0;
    while ui.needs_frame() {
        now += FRAME;
        let (edge, names) = shot(&mut ui, now);
        let [x, y, w, h] = edge.rect;
        if w >= 190.0 || names.is_empty() {
            continue;
        }
        for name in names {
            let [left, top, right, bottom] = name.clip;
            assert!(left >= x && top >= y && right <= x + w && bottom <= y + h, "{:?} is not in {:?}", name.clip, edge.rect);
            assert!(name.params[3] > 5.0, "the corners cut it: {}", name.params[3]);
        }
        cut += 1;
    }
    assert!(cut > 3, "it was seen on its way");
    let (edge, names) = shot(&mut ui, now);
    assert_eq!((edge.params[0], names.len()), (14.0, 3));
    assert!(names.iter().all(|q| q.params[3] == 0.0), "no cut at rest");
}

#[test]
fn with_reduced_motion_a_menu_is_there_and_gone_at_once() {
    let (mut ui, _) = sorting(false);
    ui.set_reduced_motion(true);
    ui.set_focus(Some(find(&ui, "sort").id), true);
    ui.press_key(Key::Enter);
    let r = find(&ui, "sort").rect;
    assert_eq!(drawn(&mut ui, 0.0, RED), [[8.0, r.y + r.h + 6.0, 190.0, 118.0, 1.0]]);
    ui.dismiss();
    assert!(drawn(&mut ui, 0.0, RED).is_empty() && !ui.needs_frame());
}

#[test]
fn opening_and_moving_in_a_menu_runs_no_component_for_a_frame() {
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let mut ui = screen(component(move |_: &mut Cx| {
        r.set(r.get() + 1);
        menu("m", numbers(4, None))
    }));
    let mut now = 0.0;
    click(&mut ui, "m");
    film(&mut ui, &mut now, RED);
    ui.press_key(Key::Down);
    film(&mut ui, &mut now, RED);
    ui.dismiss();
    film(&mut ui, &mut now, RED);
    assert_eq!((runs.get(), ui.needs_frame(), ui.wake_at()), (1, false, None));
}

#[test]
fn a_press_in_a_menu_leaves_it_the_keyboard_and_one_elsewhere_takes_it_away() {
    let (mut ui, _) = sorting(false);
    open_menu(&mut ui, "sort");
    let m = role(&ui, Role::Menu).unwrap().rect;
    ui.blur_at(m.x + 2.0, m.y + 2.0);
    assert_eq!(focused(&ui).as_deref(), Some("a"));
    ui.dismiss();
    ui.frame(0.0);
    ui.blur_at(m.x + 2.0, m.y + 2.0);
    assert_eq!(ui.focused(), None);
}

#[test]
fn a_dialog_that_an_item_opens_gives_the_keyboard_back_to_the_button_of_its_menu() {
    for by_pointer in [true, false] {
        let mut ui = screen(component(move |cx: &mut Cx| {
            let open = cx.state(|| false);
            let question = open.get().then(|| dialog("d", "t").buttons(button("no").on_click(move || open.set(false))));
            column((menu("m", [item("ask").on_choose(move || open.set(true))]), question))
        }));
        if by_pointer {
            click(&mut ui, "m");
            click(&mut ui, "ask");
        } else {
            open_menu(&mut ui, "m");
            press(&mut ui, Key::Enter);
        }
        assert_eq!(focused(&ui).as_deref(), Some("no"));
        press(&mut ui, Key::Enter);
        assert_eq!(focused(&ui).as_deref(), Some("m"));
    }
}

/// Two buttons with a tooltip and one without, in the middle of the window, without any movement.
fn explained() -> Ui {
    explained_in(Theme::light())
}

fn explained_in(theme: Theme) -> Ui {
    let line = row((button("a").tooltip("first"), button("b").tooltip("second one"), button("c"))).gap(20.0);
    let mut ui = screen(themed(theme, column(line).center().fill()));
    ui.set_reduced_motion(true);
    ui
}

fn tip(ui: &Ui) -> Option<String> {
    role(ui, Role::Tooltip).map(|s| s.label)
}

fn rest_on(ui: &mut Ui, now: f64, label: &str) {
    let r = find(ui, label).rect;
    ui.pointer_moved(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.frame(now);
}

#[test]
fn a_tooltip_comes_after_the_pointer_has_rested_and_asks_for_no_frames_meanwhile() {
    let mut ui = explained();
    rest_on(&mut ui, 1.0, "a");
    assert_eq!((tip(&ui), ui.needs_frame(), ui.wake_at()), (None, false, Some(1.35)));
    let r = find(&ui, "a").rect;
    ui.pointer_moved(r.x + 2.0, r.y + 2.0);
    ui.frame(1.3);
    assert_eq!((tip(&ui), ui.wake_at()), (None, Some(1.35)), "moving on the button does not start again");
    ui.frame(1.35);
    assert_eq!((tip(&ui).as_deref(), ui.needs_frame(), ui.wake_at()), (Some("first"), false, None));
    let mut ui = explained();
    rest_on(&mut ui, 1.0, "a");
    ui.pointer_left();
    ui.frame(1.2);
    assert_eq!(ui.wake_at(), None, "a pointer that crosses sets off nothing");
    ui.frame(2.0);
    assert_eq!(tip(&ui), None);
}

#[test]
fn a_tooltip_comes_at_once_for_the_keyboard_and_never_takes_it() {
    let mut ui = explained();
    ui.move_focus(false);
    ui.frame(1.0);
    assert_eq!((tip(&ui).as_deref(), focused(&ui).as_deref()), (Some("first"), Some("a")));
    ui.move_focus(false);
    ui.frame(1.1);
    assert_eq!((tip(&ui).as_deref(), focused(&ui).as_deref()), (Some("second one"), Some("b")));
    ui.move_focus(false);
    ui.frame(1.2);
    assert_eq!(focused(&ui).as_deref(), Some("c"), "Tab does not stop at a tooltip");
    assert_eq!(ui.wake_at(), Some(1.29));
    ui.frame(1.29);
    assert_eq!(tip(&ui), None);
    let a = find(&ui, "a").id;
    ui.set_focus(Some(a), false);
    ui.frame(2.0);
    assert_eq!((tip(&ui), ui.wake_at()), (None, None), "a click also focuses it");
}

#[test]
fn a_tooltip_goes_on_to_a_neighbour_at_once() {
    let mut ui = explained();
    rest_on(&mut ui, 1.0, "a");
    ui.frame(1.35);
    rest_on(&mut ui, 1.4, "b");
    assert_eq!((tip(&ui).as_deref(), ui.wake_at()), (Some("second one"), None));
    ui.pointer_left();
    ui.frame(1.5);
    rest_on(&mut ui, 1.55, "a");
    assert_eq!(tip(&ui).as_deref(), Some("first"), "also over a gap between them");
    ui.pointer_left();
    ui.frame(2.0);
    ui.frame(2.09);
    rest_on(&mut ui, 3.0, "b");
    assert_eq!((tip(&ui), ui.wake_at()), (None, Some(3.35)), "once it is gone it waits again");
}

#[test]
fn a_tooltip_stays_under_the_pointer_and_goes_a_moment_after_it() {
    for theme in [Theme::light(), pointed()] {
        let mut ui = explained_in(theme);
        rest_on(&mut ui, 1.0, "a");
        ui.frame(1.35);
        let (owner, shown) = (find(&ui, "a").rect, find(&ui, "first").rect);
        ui.pointer_moved(owner.x + owner.w / 2.0, owner.y - 4.0);
        ui.frame(1.5);
        ui.frame(9.0);
        assert!(tip(&ui).is_some(), "it can be reached slowly over the gap");
        ui.pointer_moved(shown.x + 3.0, shown.y + 3.0);
        ui.frame(10.0);
        ui.frame(20.0);
        assert_eq!((tip(&ui).as_deref(), ui.wake_at()), (Some("first"), None));
        ui.pointer_moved(shown.x + 3.0, shown.y - 30.0);
        assert!(ui.needs_frame());
        ui.frame(21.0);
        assert_eq!((tip(&ui).is_some(), ui.wake_at()), (true, Some(21.09)));
        ui.pointer_moved(shown.x + 3.0, shown.y + 3.0);
        ui.frame(21.05);
        ui.frame(22.0);
        assert!(tip(&ui).is_some(), "coming back in time keeps it");
        ui.pointer_left();
        assert!(ui.needs_frame());
        ui.frame(23.0);
        ui.frame(23.09);
        assert_eq!((tip(&ui), ui.needs_frame(), ui.wake_at()), (None, false, None));
    }
}

#[test]
fn escape_and_a_press_take_a_tooltip_away_until_the_pointer_comes_again() {
    let away: [fn(&mut Ui); 3] = [
        |ui| assert!(ui.dismiss()),
        |ui| {
            let r = find(ui, "a").rect;
            ui.pointer_pressed(r.x + 5.0, r.y + 5.0);
        },
        |ui| assert!(!ui.dismiss_at(1.0, 1.0)),
    ];
    for take_away in away {
        let mut ui = explained();
        rest_on(&mut ui, 1.0, "a");
        ui.frame(1.35);
        take_away(&mut ui);
        ui.frame(1.4);
        ui.frame(3.0);
        assert_eq!((tip(&ui), ui.wake_at()), (None, None));
        assert!(!ui.dismiss(), "there is nothing left to close");
        rest_on(&mut ui, 4.0, "c");
        rest_on(&mut ui, 5.0, "a");
        ui.frame(5.35);
        assert_eq!(tip(&ui).as_deref(), Some("first"));
    }
    let mut ui = explained();
    rest_on(&mut ui, 1.0, "a");
    let r = find(&ui, "a").rect;
    ui.pointer_pressed(r.x + 5.0, r.y + 5.0);
    ui.frame(1.1);
    ui.frame(3.0);
    assert_eq!(tip(&ui), None, "a press before it came keeps it away");
    let mut ui = explained();
    ui.pointer_pressed(r.x + 5.0, r.y + 5.0);
    ui.frame(1.0);
    ui.frame(3.0);
    assert_eq!((tip(&ui), ui.wake_at()), (None, None), "also one that comes with the pointer");
    ui.pointer_released(r.x + 5.0, r.y + 5.0);
    rest_on(&mut ui, 4.0, "b");
    ui.frame(4.35);
    assert_eq!(tip(&ui).as_deref(), Some("second one"));
}

#[test]
fn a_tooltip_is_over_its_button_or_under_it_and_stays_in_the_window() {
    let line = |ui: &Ui| (find(ui, "a").rect, role(ui, Role::Tooltip).unwrap().rect);
    let mut ui = explained();
    rest_on(&mut ui, 1.0, "a");
    ui.frame(1.35);
    let (a, shown) = line(&ui);
    assert_eq!((shown.y + shown.h + 8.0, shown.h), (a.y, 28.0));
    near(shown.x + shown.w / 2.0, a.x + a.w / 2.0);
    let long = "a tooltip that is a good deal wider than its button is";
    for (align, under) in [(Align::Start, true), (Align::End, false)] {
        let mut ui = screen(column(row(button("a").tooltip(long)).align_main(align).fill()).fill());
        let mut other = screen(column(button("a").tooltip(long)).align_main(align).align_cross(align).fill());
        for ui in [&mut ui, &mut other] {
            ui.set_reduced_motion(true);
            rest_on(ui, 1.0, "a");
            ui.frame(1.35);
            let (_, r) = line(ui);
            assert!(r.x >= 6.0 && r.x + r.w <= 394.0 && r.y >= 0.0 && r.y + r.h <= 300.0 && r.w > 200.0, "{r:?}");
        }
        let (a, r) = line(&other);
        assert_eq!(r.y > a.y, under, "{r:?} beside {a:?}");
    }
    let endless = "a tooltip that is wider than the whole window ".repeat(4);
    let mut ui = screen(button("a").tooltip(endless));
    ui.move_focus(false);
    ui.frame(1.0);
    let (_, r) = line(&ui);
    assert!(r.x >= 6.0 && r.x + r.w <= 394.0, "{r:?}");
}

#[test]
fn a_tooltip_is_described_and_its_owner_refers_to_it() {
    let mut ui = explained();
    assert_eq!((find(&ui, "a").tooltip, find(&ui, "a").description.as_str(), find(&ui, "c").description.as_str()), (None, "first", ""));
    rest_on(&mut ui, 1.0, "a");
    ui.frame(1.35);
    let shown = role(&ui, Role::Tooltip).unwrap();
    assert_eq!((find(&ui, "a").tooltip, find(&ui, "b").tooltip, shown.stop, shown.inert), (Some(shown.id), None, false, false));
    rest_on(&mut ui, 1.4, "b");
    assert_eq!((find(&ui, "a").tooltip, find(&ui, "b").tooltip), (None, Some(shown.id)), "it is one that goes from one to the next");
}

#[test]
fn every_control_that_takes_the_keyboard_can_have_a_tooltip() {
    let mut ui = screen(column((
        button("a").tooltip("1"),
        checkbox("b", false).tooltip("2"),
        input("c", "").tooltip("3"),
        menu("d", [item("e")]).tooltip("4"),
        tabs("f", ["g"], 0, |_| "h").tooltip("5"),
    )));
    let mut seen = Vec::new();
    for i in 0..5 {
        ui.move_focus(false);
        ui.frame(f64::from(i));
        seen.extend(tip(&ui));
    }
    assert_eq!(seen, ["1", "2", "3", "4", "5"]);
}

#[test]
fn the_tooltip_of_tabs_belongs_to_the_whole_row() {
    let mut ui = screen(column((tabs("row", ["one", "two"], 0, |_| "h").tooltip("why"), button("after"))).padding(60.0));
    ui.set_reduced_motion(true);
    rest_on(&mut ui, 1.0, "one");
    ui.frame(1.2);
    rest_on(&mut ui, 1.3, "two");
    assert_eq!(ui.wake_at(), Some(1.35), "going on to another name does not start again");
    ui.frame(1.35);
    let (shown, row) = (find(&ui, "why"), find(&ui, "row"));
    near(shown.rect.x + shown.rect.w / 2.0, row.rect.x + row.rect.w / 2.0);
    assert_eq!((row.tooltip, row.description.as_str(), find(&ui, "two").tooltip), (Some(shown.id), "why", None));
    rest_on(&mut ui, 1.4, "one");
    ui.frame(9.0);
    assert_eq!((tip(&ui).as_deref(), ui.wake_at()), (Some("why"), None));
    click(&mut ui, "two");
    ui.frame(10.0);
    ui.frame(20.0);
    assert_eq!((tip(&ui), find(&ui, "two").on), (None, Some(true)), "a press takes it away");
}

/// Where the tooltip is drawn, with its opacity.
fn tips(ui: &mut Ui, now: f64) -> Vec<[f32; 5]> {
    drawn(ui, now, Theme::light().text).into_iter().filter(|q| q[3] == 28.0).collect()
}

#[test]
fn one_tooltip_fades_in_and_travels_between_neighbours() {
    let mut ui = explained();
    ui.set_reduced_motion(false);
    ui.move_focus(false);
    let mut now = 1.0;
    let coming = film_of(&mut ui, &mut now, tips);
    let first = coming.last().unwrap()[0];
    assert!(coming.len() > 5 && first[4] == 1.0 && coming.iter().flatten().all(|t| t[0] == first[0]), "{coming:?}");
    ui.move_focus(false);
    let going = film_of(&mut ui, &mut now, tips);
    let second = role(&ui, Role::Tooltip).unwrap().rect;
    assert!(going.iter().all(|t| t.len() == 1 && t[0][4] == 1.0), "there is one all the way: {going:?}");
    assert!(going.len() > 5 && goes_one_way(going.iter().map(|t| t[0][0])) && goes_one_way(going.iter().map(|t| t[0][2])), "{going:?}");
    all_near(&going.last().unwrap()[0][..4], &sides(second));
    assert!(ui.dismiss());
    let mut leaving = film_of(&mut ui, &mut now, |ui, now| (tips(ui, now), tip(ui)));
    assert!(leaving.len() > 5 && leaving.iter().all(|(_, described)| described.is_none()), "{leaving:?}");
    assert!(leaving.pop().unwrap().0.is_empty());
}

const ARROW: f32 = 5.0;

fn pointed() -> Theme {
    Theme { tooltip_arrow: ARROW, ..Theme::light() }
}

/// The box around the ink of each arrow of a tooltip, where no other glyph has the colour of text. Ink that is cut away does not count.
fn arrows(ui: &mut Ui, now: f64) -> Vec<Rect> {
    inks(ui, now).into_iter().map(|(around, _)| around).collect()
}

/// The box around the ink of each arrow, and how much more of that is in its lower half than in its upper one.
fn inks(ui: &mut Ui, now: f64) -> Vec<(Rect, i32)> {
    let frame = ui.frame(now);
    let ink = |q: &Quad| {
        let [left, top, right, bottom] = q.clip;
        let [u, v, w, h] = q.uv.map(|at| (at * ATLAS_SIZE as f32).round() as usize);
        let at = |x: usize, y: usize| (q.rect[0] + (x as f32 + 0.5) / 2.0, q.rect[1] + (y as f32 + 0.5) / 2.0);
        let is_ink = |x: usize, y: usize| frame.atlas[(v + y) * ATLAS_SIZE + u + x] > 100;
        let seen = (0..w).flat_map(|x| (0..h).map(move |y| (x, y))).filter(|(x, y)| is_ink(*x, *y)).map(|(x, y)| at(x, y));
        let seen: Vec<_> = seen.filter(|(x, y)| *x > left && *x < right && *y > top && *y < bottom).collect();
        let ends = |d: fn(&(f32, f32)) -> f32| seen.iter().map(d).fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)]);
        let ([x0, x1], [y0, y1]) = (ends(|p| p.0), ends(|p| p.1));
        let lower: i32 = seen.iter().map(|p| if p.1 > (y0 + y1) / 2.0 { 1 } else { -1 }).sum();
        (!seen.is_empty()).then_some((Rect { x: x0 - 0.25, y: y0 - 0.25, w: x1 - x0 + 0.5, h: y1 - y0 + 0.5 }, lower))
    };
    frame.quads.iter().filter(|q| q.params[2] == 1.0 && q.color[..3] == Theme::light().text.0[..3]).filter_map(ink).collect()
}

#[track_caller]
fn is_near(a: f32, b: f32) {
    assert!((a - b).abs() <= 0.51, "{a} is not {b}");
}

#[test]
fn a_tooltip_has_an_arrow_only_where_the_theme_asks_for_one() {
    let mut ui = explained();
    ui.move_focus(false);
    ui.frame(1.0);
    assert_eq!((tip(&ui).as_deref(), arrows(&mut ui, 1.1)), (Some("first"), vec![]));
}

#[test]
fn the_arrow_of_a_tooltip_points_at_the_middle_of_its_owner_from_the_side_it_is_on() {
    let long = "a tooltip that is a good deal wider than its button is";
    for (from_left, from_top, under) in [(150.0, 100.0, false), (30.0, 100.0, false), (150.0, 0.0, true), (30.0, 0.0, true)] {
        let space = |w: f32, h: f32| column(None::<&str>).padding(h / 2.0).width(w);
        let mut ui = screen(themed(pointed(), column((space(1.0, from_top), row((space(from_left, 0.0), button("a").tooltip(long)))))));
        ui.set_reduced_motion(true);
        ui.move_focus(false);
        ui.frame(1.0);
        let (owner, shown) = (find(&ui, "a").rect, role(&ui, Role::Tooltip).unwrap().rect);
        let [(arrow, lower)] = inks(&mut ui, 1.1)[..] else { panic!("there is one") };
        assert!(if under { lower > 20 } else { lower < -20 }, "its wide side is at the tooltip: {lower}");
        is_near(arrow.x + arrow.w / 2.0, owner.x + owner.w / 2.0);
        assert!(arrow.w >= 2.0 * ARROW - 2.0 && arrow.w <= 2.0 * ARROW + 0.5, "{arrow:?}");
        if under {
            is_near(arrow.y + arrow.h, shown.y);
            is_near(arrow.h, ARROW);
            assert!(shown.y - owner.y - owner.h == 8.0 && arrow.y > owner.y + owner.h, "{arrow:?} and {owner:?}");
        } else {
            is_near(arrow.y, shown.y + shown.h);
            is_near(arrow.h, ARROW);
            assert!(owner.y - shown.y - shown.h == 8.0 && arrow.y + arrow.h < owner.y, "{arrow:?} and {owner:?}");
        }
    }
}

#[test]
fn the_arrow_of_a_tooltip_stays_between_its_round_corners() {
    for at_end in [false, true] {
        let long = "a tooltip that is a good deal wider than its button is";
        let line = column(button("i").tooltip(long)).align_cross(if at_end { Align::End } else { Align::Start }).align_main(Align::Center).fill();
        let mut ui = screen(themed(pointed(), line));
        ui.set_reduced_motion(true);
        ui.move_focus(false);
        ui.frame(1.0);
        let (owner, shown) = (find(&ui, "i").rect, role(&ui, Role::Tooltip).unwrap().rect);
        let [arrow] = arrows(&mut ui, 1.1)[..] else { panic!("there is one") };
        let middle = if at_end { shown.x + shown.w - 9.0 - ARROW } else { shown.x + 9.0 + ARROW };
        is_near(arrow.x + arrow.w / 2.0, middle);
        let wanted = owner.x + owner.w / 2.0;
        assert!(if at_end { wanted > middle } else { wanted < middle }, "the owner is further out: {owner:?} and {shown:?}");
    }
}

#[test]
fn the_arrow_goes_along_when_a_tooltip_travels() {
    let line = row((button("a").tooltip("first"), button("b").tooltip("a tooltip that is a good deal wider than its button is"))).gap(150.0);
    let mut ui = screen(themed(pointed(), column(line).padding(60.0)));
    ui.move_focus(false);
    let mut now = 1.0;
    let both = |ui: &mut Ui, now: f64| (tips(ui, now), arrows(ui, now));
    let coming = film_of(&mut ui, &mut now, both);
    let first = coming.last().unwrap().1[0];
    is_near(first.x + first.w / 2.0, find(&ui, "a").rect.x + find(&ui, "a").rect.w / 2.0);
    ui.move_focus(false);
    let going = film_of(&mut ui, &mut now, both);
    assert!(going.len() > 5 && going.iter().all(|(body, arrow)| body.len() == 1 && arrow.len() == 1), "{going:?}");
    assert!(goes_one_way(going.iter().map(|(_, arrow)| arrow[0].x)), "{going:?}");
    for (body, arrow) in &going {
        let (body, arrow) = (body[0], arrow[0]);
        assert!(arrow.x >= body[0] + 8.0 && arrow.x + arrow.w <= body[0] + body[2] - 8.0, "{arrow:?} is not between the corners of {body:?}");
        is_near(arrow.y, body[1] + body[3]);
    }
    let last = going.last().unwrap().1[0];
    is_near(last.x + last.w / 2.0, find(&ui, "b").rect.x + find(&ui, "b").rect.w / 2.0);
}

#[test]
fn the_arrow_goes_in_on_one_side_and_out_on_the_other_when_a_tooltip_changes_sides() {
    let space = |h: f32| column(None::<&str>).padding(h / 2.0);
    let mut ui = screen(themed(pointed(), column((button("top").tooltip("first"), space(120.0), button("low").tooltip("second")))));
    ui.move_focus(false);
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    ui.move_focus(false);
    let reach = |ui: &mut Ui, now: f64| {
        let (body, arrows) = (tips(ui, now)[0], arrows(ui, now));
        assert!(arrows.len() < 2, "{arrows:?}");
        arrows.first().map_or(0.0, |a| {
            let is_under = a.y > body[1] + 14.0;
            is_near(if is_under { a.y } else { a.y + a.h }, if is_under { body[1] + body[3] } else { body[1] });
            if is_under { a.h } else { -a.h }
        })
    };
    let reached = film_of(&mut ui, &mut now, reach);
    assert!(goes_one_way(reached.iter().copied()) && reached.windows(2).all(|p| p[1] - p[0] < 3.0), "{reached:?}");
    is_near(*reached.last().unwrap(), ARROW);
    assert!(reached[0] < -2.0, "{reached:?}");
}

#[test]
fn a_tooltip_covers_what_is_under_it_and_goes_with_its_button() {
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    let (mut ui, there, _) = with_state(true, move |there| {
        let c = c.clone();
        column((there.then(|| button("a").tooltip("first")), button("over").on_click(move || c.set(c.get() + 1)))).into_element()
    });
    ui.set_reduced_motion(true);
    rest_on(&mut ui, 1.0, "a");
    ui.frame(1.35);
    let shown = find(&ui, "first").rect;
    let over = find(&ui, "over").rect;
    let (x, y) = (shown.x + 5.0, shown.y + shown.h - 5.0);
    assert!(shown.contains(x, y) && over.contains(x, y), "{shown:?} and {over:?}");
    ui.pointer_moved(x, y);
    ui.frame(1.4);
    assert!(tip(&ui).is_some());
    assert_eq!(ui.cursor(), kui_core::Cursor::Default);
    assert!(ui.dismiss_at(x, y), "a press on it is used up");
    ui.frame(1.45);
    rest_on(&mut ui, 1.5, "over");
    rest_on(&mut ui, 2.0, "a");
    ui.frame(2.35);
    ui.pointer_moved(x, y);
    click_at(&mut ui, 2.4, x, y);
    assert_eq!((clicks.get(), tip(&ui)), (0, None));
    rest_on(&mut ui, 2.5, "over");
    rest_on(&mut ui, 3.0, "a");
    ui.frame(3.35);
    assert!(tip(&ui).is_some());
    there.set(false);
    ui.frame(3.4);
    assert_eq!((tip(&ui), ui.needs_frame(), ui.wake_at()), (None, false, None));
}

/// A window with a button and what shows notices in it.
fn noticing() -> (Ui, Toasts) {
    let kept = Rc::new(Cell::new(None));
    let k = kept.clone();
    let ui = screen(component(move |cx: &mut Cx| {
        k.set(Some(cx.toasts()));
        themed(lined(), column(button("page")))
    }));
    (ui, kept.get().unwrap())
}

fn notices(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().filter(|s| s.role == Role::Status).map(|s| s.label).collect()
}

#[test]
fn a_toast_comes_up_in_the_middle_of_the_bottom_and_leaves_after_its_time() {
    let (mut ui, toasts) = noticing();
    let mut now = 1.0;
    toasts.show("a");
    assert!(ui.needs_frame());
    let coming = surfaces(&mut ui, &mut now);
    assert_eq!(*coming.last().unwrap(), [40.0, 224.0, 320.0, 50.0, 1.0]);
    assert!(coming.len() > 10 && coming[0][1] > 270.0 && coming[0][4] < 0.2, "{coming:?}");
    assert!(goes_one_way(coming.iter().map(|s| s[1])) && goes_one_way(coming.iter().map(|s| s[4])), "{coming:?}");
    assert_eq!((notices(&ui), focused(&ui)), (vec!["a".to_string()], None));
    assert_eq!(find(&ui, "a").rect, Rect { x: 40.0, y: 224.0, w: 320.0, h: 50.0 });
    let leaves = ui.wake_at().unwrap();
    assert!((leaves - 5.5).abs() < 0.02 && !ui.needs_frame(), "{leaves}");
    ui.frame(leaves - 0.01);
    assert_eq!((notices(&ui).len(), ui.needs_frame()), (1, false));
    now = leaves;
    ui.frame(now);
    assert_eq!((notices(&ui).len(), ui.needs_frame()), (0, true), "what is leaving is not described");
    let going = surfaces(&mut ui, &mut now);
    assert!(going.len() > 10 && goes_one_way(going.iter().map(|s| s[1])) && going.last().unwrap()[4] < 0.05, "{going:?}");
    assert_eq!((drawn(&mut ui, now, RED).len(), ui.needs_frame(), ui.wake_at()), (0, false, None));
}

#[test]
fn the_time_of_a_toast_stops_under_the_pointer_and_starts_again() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show("a");
    ui.frame(1.0);
    assert_eq!(ui.wake_at(), Some(5.5));
    ui.pointer_moved(60.0, 240.0);
    assert!(ui.needs_frame());
    ui.frame(5.0);
    assert_eq!((ui.wake_at(), ui.needs_frame()), (None, false));
    ui.frame(50.0);
    assert_eq!(notices(&ui), ["a"]);
    ui.pointer_moved(60.0, 100.0);
    assert!(ui.needs_frame());
    ui.frame(51.0);
    assert_eq!(ui.wake_at(), Some(55.5));
    ui.pointer_moved(60.0, 240.0);
    ui.frame(52.0);
    ui.pointer_left();
    assert!(ui.needs_frame());
    ui.frame(60.0);
    ui.frame(64.5);
    assert!(notices(&ui).is_empty() && !ui.needs_frame());
}

#[test]
fn the_time_of_a_toast_stops_while_its_button_has_the_keyboard() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a").action("undo", || ()));
    ui.frame(1.0);
    ui.move_focus(false);
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("undo"), "it comes after the page");
    ui.frame(2.0);
    ui.frame(20.0);
    assert_eq!((notices(&ui).len(), ui.wake_at()), (1, None));
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("page"));
    ui.frame(21.0);
    assert_eq!(ui.wake_at(), Some(25.5));
}

#[test]
fn newer_toasts_are_in_front_and_the_fifth_sends_the_oldest_away() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    for name in ["a", "b", "c", "d"] {
        toasts.show(name);
    }
    let stack = drawn(&mut ui, 1.0, RED);
    let expected = [(3.0, 0.4), (2.0, 1.0), (1.0, 1.0), (0.0, 1.0)].map(|(z, seen)| {
        let w = 320.0 * (1.0 - 0.045 * z);
        [(400.0 - w) / 2.0, 224.0 - 11.0 * z, w, 50.0, seen]
    });
    assert_eq!(stack.len(), 4);
    for (seen, wanted) in stack.iter().zip(expected) {
        assert!(seen.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 0.51), "{seen:?} is not {wanted:?}");
        near(seen[4], wanted[4]);
    }
    assert_eq!(notices(&ui), ["a", "b", "c", "d"]);
    ui.frame(2.0);
    toasts.show("e");
    ui.frame(3.0);
    assert_eq!(notices(&ui), ["b", "c", "d", "e"]);
    assert_eq!((drawn(&mut ui, 3.0, RED).len(), ui.wake_at()), (4, Some(5.5)));
    ui.frame(5.5);
    assert_eq!((notices(&ui), ui.wake_at()), (vec!["e".to_string()], Some(7.5)));
}

#[test]
fn only_the_edge_of_an_older_toast_is_drawn() {
    let (mut ui, toasts) = noticing();
    let inside = |ui: &mut Ui, now: f64| ui.frame(now).quads.iter().filter(|q| q.rect[1] > 200.0 && q.params[1] == 0.0).count();
    toasts.show(toast("a").action("undo", || ()));
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    let one = inside(&mut ui, now);
    toasts.show(toast("a").action("undo", || ()));
    film(&mut ui, &mut now, RED);
    let edge = drawn(&mut ui, now, RED).len() - 1;
    assert_eq!((edge, inside(&mut ui, now)), (1, one + 2), "its line and its ground, and nothing in it that could cover them");
}

#[test]
fn only_the_newest_toast_takes_the_pointer_and_tab() {
    let (mut ui, toasts) = noticing();
    let ran = Heard::default();
    ui.set_reduced_motion(true);
    for i in 0..2 {
        let ran = ran.clone();
        toasts.show(toast(format!("t{i}")).action(format!("u{i}"), move || ran.borrow_mut().push(i)));
    }
    ui.frame(1.0);
    assert_eq!((find(&ui, "u0").stop, find(&ui, "u1").stop), (false, true));
    let top = find(&ui, "t1").rect;
    ui.pointer_moved(top.x + 100.0, top.y - 5.0);
    ui.frame(1.1);
    assert_eq!(ui.wake_at(), Some(5.5), "the edge of an older one holds nothing");
    click(&mut ui, "u1");
    assert_eq!((ran.borrow().clone(), notices(&ui)), (vec![1], vec!["t0".to_string()]));
    let front = drawn(&mut ui, 1.2, RED);
    assert_eq!((front.len(), front[0][1], front[0][2]), (1, 224.0, 320.0), "the one behind it comes to the front");
    click(&mut ui, "u0");
    assert_eq!((ran.borrow().clone(), notices(&ui).len()), (vec![1, 0], 0));
}

/// Shows a notice with a button called after it, and keeps what was undone.
fn show_undoable(toasts: Toasts, undone: &Heard<String>, name: &str) {
    let (undone, own) = (undone.clone(), name.to_string());
    toasts.show(toast(name).action(format!("undo {name}"), move || undone.borrow_mut().push(own.clone())));
}

#[test]
fn a_toast_that_has_the_keyboard_stays_in_front_and_a_newer_one_comes_in_behind_it() {
    let (mut ui, toasts) = noticing();
    let undone = Heard::default();
    ui.set_reduced_motion(true);
    show_undoable(toasts, &undone, "a");
    ui.frame(1.0);
    ui.set_focus(Some(find(&ui, "undo a").id), true);
    let ring = |ui: &mut Ui, now: f64| drawn(ui, now, Theme::light().accent).len();
    let alone = ring(&mut ui, 1.1);
    show_undoable(toasts, &undone, "b");
    let front = [40.0, 224.0, 320.0, 50.0, 1.0];
    let stack = drawn(&mut ui, 1.2, RED);
    assert!(stack.len() == 2 && stack[1] == front && stack[0][1] == 213.0 && stack[0][2] < 320.0, "{stack:?}");
    assert_eq!((ring(&mut ui, 1.3), focused(&ui).as_deref()), (alone, Some("undo a")), "it can be seen where the keyboard is");
    assert_eq!((find(&ui, "undo a").stop, find(&ui, "undo b").stop), (false, true), "Tab goes on to the newer one");
    let r = find(&ui, "undo a").rect;
    let (x, y) = (r.x + 5.0, r.y + 5.0);
    ui.set_focus(Some(find(&ui, "page").id), true);
    let stack = drawn(&mut ui, 1.4, RED);
    assert!(stack.len() == 2 && stack[1] == front && stack[0][1] == 213.0, "{stack:?}");
    click_at(&mut ui, 1.5, x, y);
    assert_eq!(undone.borrow().clone(), ["b"], "the newest is in front again");
    show_undoable(toasts, &undone, "c");
    ui.frame(1.6);
    ui.set_focus(Some(find(&ui, "undo a").id), true);
    ui.frame(1.7);
    click_at(&mut ui, 1.8, x, y);
    assert_eq!(undone.borrow().clone(), ["b", "a"], "the pointer gets the one it sees");
}

/// A window at rest where the toast "a", which came at 1.0, has the keyboard.
fn with_the_keyboard_on_a_toast() -> (Ui, Toasts) {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a").action("undo", || ()));
    ui.frame(1.0);
    ui.set_focus(Some(find(&ui, "undo").id), true);
    ui.frame(1.1);
    (ui, toasts)
}

#[test]
fn the_time_of_a_toast_that_came_in_behind_starts_when_it_comes_to_the_front() {
    let (mut ui, toasts) = with_the_keyboard_on_a_toast();
    toasts.show("b");
    ui.frame(1.2);
    assert_eq!((ui.wake_at(), ui.needs_frame()), (None, false), "it waits without a frame");
    ui.frame(20.0);
    assert_eq!(notices(&ui), ["a", "b"]);
    ui.set_focus(Some(find(&ui, "page").id), true);
    ui.frame(21.0);
    assert_eq!(ui.wake_at(), Some(25.5));
    ui.frame(25.4);
    assert_eq!(notices(&ui), ["a", "b"]);
    ui.frame(25.5);
    assert!(notices(&ui).is_empty() && !ui.needs_frame());
}

#[test]
fn each_toast_that_came_in_behind_gets_its_whole_time_in_front() {
    let (mut ui, toasts) = with_the_keyboard_on_a_toast();
    toasts.show("b");
    toasts.show("c");
    ui.frame(1.2);
    ui.set_focus(Some(find(&ui, "page").id), true);
    ui.frame(10.0);
    assert_eq!(ui.wake_at(), Some(14.5));
    ui.frame(14.5);
    assert_eq!((notices(&ui), ui.wake_at(), ui.needs_frame()), (vec!["b".to_string()], Some(19.0), false));
    ui.frame(19.0);
    assert!(notices(&ui).is_empty() && ui.wake_at().is_none());
}

#[test]
fn the_time_of_a_toast_that_was_in_front_runs_on_behind_another() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a").action("undo", || ()));
    ui.frame(1.0);
    toasts.show("b");
    ui.frame(2.0);
    ui.set_focus(Some(find(&ui, "undo").id), true);
    ui.frame(3.0);
    assert_eq!(ui.wake_at(), Some(6.5), "b was in front before the keyboard came to a");
    ui.frame(6.5);
    assert_eq!(notices(&ui), ["a"]);
}

#[test]
fn the_time_of_a_toast_that_was_held_starts_again_also_behind_another() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a").action("undo", || ()));
    toasts.show("b");
    ui.pointer_moved(60.0, 240.0);
    ui.frame(1.0);
    ui.pointer_moved(60.0, 240.0);
    ui.frame(2.0);
    ui.set_focus(Some(find(&ui, "undo").id), true);
    ui.frame(3.0);
    assert_eq!(ui.wake_at(), Some(7.5), "b was held by the pointer until a came to the front");
}

#[test]
fn the_fifth_toast_sends_the_oldest_away_that_has_not_the_keyboard() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a").action("undo", || ()));
    ui.frame(1.0);
    ui.set_focus(Some(find(&ui, "undo").id), true);
    for (i, name) in ["b", "c", "d", "e"].into_iter().enumerate() {
        toasts.show(name);
        ui.frame(1.1 + i as f64 / 10.0);
    }
    assert_eq!((notices(&ui).join(""), focused(&ui).as_deref()), ("acde".to_string(), Some("undo")));
}

#[test]
fn a_toast_behind_takes_on_the_height_of_the_one_in_front() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    toasts.show(toast("a b c ".repeat(20)).action("undo", || ()));
    ui.frame(1.0);
    let high = drawn(&mut ui, 1.1, RED)[0][3];
    assert!(high > 60.0, "it has more than one line: {high}");
    ui.set_focus(Some(find(&ui, "undo").id), true);
    toasts.show("b");
    ui.frame(1.2);
    let stack = drawn(&mut ui, 1.3, RED);
    assert_eq!((stack.len(), stack[0][3], stack[1][3]), (2, high, high), "{stack:?}");
}

#[test]
fn a_toast_behind_the_one_with_the_keyboard_comes_up_and_changes_places_with_it() {
    let (mut ui, toasts) = noticing();
    let mut now = 1.0;
    toasts.show(toast("a").action("undo", || ()));
    film(&mut ui, &mut now, RED);
    ui.set_focus(Some(find(&ui, "undo").id), true);
    toasts.show("b");
    let both = |ui: &mut Ui, now: f64| drawn(ui, now, RED);
    let coming = film_of(&mut ui, &mut now, both);
    let front = [40.0, 224.0, 320.0, 50.0, 1.0];
    assert!(coming.len() > 10 && coming.iter().all(|s| *s.last().unwrap() == front), "the one in front does not move: {coming:?}");
    let behind: Vec<_> = coming.iter().filter(|s| s.len() == 2).map(|s| s[0]).collect();
    assert!(behind.iter().all(|s| s[2] == behind[0][2]) && behind[0][2] < 310.0 && goes_one_way(behind.iter().map(|s| s[1])), "{behind:?}");
    ui.set_focus(None, false);
    let swapping = film_of(&mut ui, &mut now, both);
    assert!(swapping.len() > 10 && swapping.iter().all(|s| s.len() == 2 && s[1][2] >= s[0][2]), "the wider one is in front all the way: {swapping:?}");
    assert_eq!(swapping.last().unwrap()[1], front);
}

#[test]
fn an_action_runs_once_and_closes_its_toast() {
    let (mut ui, toasts) = noticing();
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    toasts.show(toast("a").action("undo", move || {
        r.set(r.get() + 1);
        toasts.show("done");
    }));
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    let undo = find(&ui, "undo");
    assert_eq!((undo.role, undo.container), (Role::Button, Some(find(&ui, "a").id)));
    ui.set_focus(Some(find(&ui, "page").id), true);
    ui.move_focus(false);
    ui.take_focus_move();
    assert!(ui.press_key(Key::Enter));
    ui.activate(undo.id);
    assert!(!ui.press_key(Key::Enter) || focused(&ui).as_deref() == Some("page"));
    ui.frame(now);
    assert_eq!((runs.get(), notices(&ui)), (1, vec!["done".to_string()]));
    assert_eq!((focused(&ui).as_deref(), ui.take_focus_move()), (Some("page"), Some(ui.focused())), "the keyboard goes back");
    let (x, y) = (undo.rect.x + 3.0, undo.rect.y + 3.0);
    click_at(&mut ui, now, x, y);
    assert_eq!(runs.get(), 1, "what is leaving takes no clicks");
}

/// Drags a toast from its text by `steps` and lets go. Returns where it is drawn from then on.
fn push_aside(steps: &[f32], reduced: bool) -> (Ui, Vec<[f32; 5]>, f64) {
    let (mut ui, toasts) = noticing();
    toasts.show(toast("a").action("undo", || ()));
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    ui.set_reduced_motion(reduced);
    let end = drag(&mut ui, &mut now, (70.0, 250.0), steps);
    let held = drawn(&mut ui, now, RED)[0];
    near(held[0], 40.0 + steps.iter().sum::<f32>());
    ui.pointer_released(end.0, end.1);
    ui.pointer_left();
    let path = surfaces(&mut ui, &mut now);
    (ui, path, now)
}

#[test]
fn a_toast_that_is_pushed_far_enough_leaves_on_that_side() {
    let still = [0.0; 30];
    for side in [1.0, -1.0] {
        let far: Vec<_> = [side * 30.0; 4].into_iter().chain(still).collect();
        let (mut ui, path, now) = push_aside(&far, false);
        assert!(notices(&ui).is_empty());
        assert!(path.len() > 5 && goes_one_way(path.iter().map(|s| s[0])) && path.last().unwrap()[4] < 0.05, "{path:?}");
        assert!((path.last().unwrap()[0] - 40.0) * side > 200.0, "{path:?}");
        assert_eq!((drawn(&mut ui, now, RED).len(), ui.wake_at()), (0, None));
        let near: Vec<_> = [side * 25.0; 4].into_iter().chain(still).collect();
        let (ui, path, now) = push_aside(&near, false);
        assert_eq!(notices(&ui), ["a"]);
        assert!(path.len() > 5 && goes_one_way(path.iter().map(|s| s[0])), "{path:?}");
        assert_eq!(path.last().unwrap()[..2], [40.0, 224.0]);
        assert!(ui.wake_at().is_some_and(|at| at > now + 3.5 && at < now + 4.5), "its time started again");
        for reduced in [false, true] {
            let (ui, ..) = push_aside(&[side * 12.0; 5], reduced);
            assert!(notices(&ui).is_empty(), "a flick counts with its speed, reduced motion: {reduced}");
        }
    }
}

#[test]
fn a_toast_that_is_held_does_not_leave_and_a_drag_is_no_click() {
    let (mut ui, toasts) = noticing();
    toasts.show(toast("a").action("undo", || panic!("it was dragged, not clicked")));
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    let undo = find(&ui, "undo").rect;
    drag(&mut ui, &mut now, (70.0, 250.0), &[10.0, 10.0]);
    ui.pointer_moved(90.0, 20.0);
    assert!(ui.is_dragging());
    for _ in 0..2 {
        now += 60.0;
        ui.frame(now);
    }
    assert_eq!(notices(&ui), ["a"], "also when the pointer is no longer over it");
    assert_eq!(ui.pointer_released(undo.x + 2.0, undo.y + 2.0), None);
    drag(&mut ui, &mut now, (undo.x + 5.0, undo.y + 5.0), &[-30.0, -30.0]);
    assert!(!ui.is_dragging(), "its button does not move it");
}

#[test]
fn a_toast_shows_over_a_dialog_and_leaves_the_keyboard_there() {
    let kept = Rc::new(Cell::new(None));
    let k = kept.clone();
    let undone = Rc::new(Cell::new(0));
    let u = undone.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        let (toasts, u) = (cx.toasts(), u.clone());
        k.set(Some(toasts));
        column(dialog("d", "t").buttons((button("no"), button("yes"))).on_dismiss(move || u.set(u.get() + 100)))
    }));
    let u = undone.clone();
    kept.get().unwrap().show(toast("a").action("undo", move || u.set(u.get() + 1)));
    ui.frame(1.0);
    ui.set_reduced_motion(true);
    ui.frame(1.1);
    let undo = find(&ui, "undo");
    assert_eq!((undo.stop, undo.inert, focused(&ui).as_deref()), (false, false, Some("no")));
    ui.move_focus(false);
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("no"));
    let (x, y) = (undo.rect.x + 5.0, undo.rect.y + 5.0);
    assert!(!ui.dismiss_at(x, y), "a press on it is not one outside the dialog");
    ui.blur_at(x, y);
    click_at(&mut ui, 1.2, x, y);
    assert_eq!((undone.get(), notices(&ui).len(), focused(&ui).as_deref()), (1, 0, Some("no")));
}

#[test]
fn a_toast_wraps_a_long_text_and_fits_a_narrow_window() {
    let (mut ui, toasts) = noticing();
    ui.resize(240.0, 300.0, 2.0);
    ui.set_reduced_motion(true);
    let long = "a notice that is too long for one line of a toast";
    toasts.show(toast(long).action("undo", || ()));
    let r = drawn(&mut ui, 1.0, RED)[0];
    assert!(r[0] == 8.0 && r[2] == 224.0 && r[3] > 60.0, "{r:?}");
    near(r[1] + r[3], 274.0);
    let undo = find(&ui, "undo").rect;
    assert!(undo.x + undo.w <= r[0] + r[2] - 8.0 && undo.x > 100.0, "{undo:?}");
    toasts.show("b");
    let stack = drawn(&mut ui, 1.1, RED);
    assert_eq!(stack[0][3], 50.0, "an older one is as high as the newest, so that only its edge shows: {stack:?}");
}

#[test]
fn a_toast_runs_no_component_and_none_outlives_its_window() {
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        r.set(r.get() + 1);
        let toasts = cx.toasts();
        button("show").on_click(move || toasts.show("a"))
    }));
    let mut now = 1.0;
    click(&mut ui, "show");
    film(&mut ui, &mut now, RED);
    assert_eq!((runs.get(), notices(&ui).len()), (1, 1));
    let (other, toasts) = noticing();
    drop(other);
    toasts.show("late");
    ui.frame(now);
    assert_eq!((notices(&ui).len(), ui.needs_frame()), (1, false));
}

#[test]
fn a_menu_over_its_button_grows_up_from_it() {
    let line = |i: usize| item(format!("n{i}"));
    let mut ui = screen(themed(lined(), column(menu("m", (0..3).map(line))).align_main(Align::End).fill()));
    click(&mut ui, "m");
    let button = find(&ui, "m").rect;
    let first = drawn(&mut ui, FRAME, RED)[0];
    assert!((first[1] + first[3] - (button.y - 6.0)).abs() < 1.0 && first[3] < 40.0, "{first:?} does not start at {button:?}");
    let coming = surfaces(&mut ui, &mut FRAME.clone());
    assert!(coming.iter().all(|s| (s[1] + s[3] - (button.y - 6.0)).abs() < 1.0), "{coming:?}");
}

#[test]
fn the_chosen_item_has_its_own_colour_and_a_mark_and_no_item_has_a_ring() {
    let theme = Theme { accent_text: GLOW, accent: RED, ..Theme::light() };
    let counted = |chosen: Option<usize>| {
        let theme = theme.clone();
        let mut ui = screen(component(move |_: &mut Cx| themed(theme.clone(), menu("m", numbers(3, chosen)))));
        ui.set_reduced_motion(true);
        ui.set_focus(Some(find(&ui, "m").id), true);
        ui.press_key(Key::Enter);
        ui.frame(0.0);
        ui.frame(0.1);
        let glyphs = ui.frame(0.2).quads.iter().filter(|q| q.color == GLOW.0).count();
        (glyphs, drawn(&mut ui, 0.3, RED).len())
    };
    assert_eq!((counted(None), counted(Some(1))), ((0, 0), (3, 0)), "the two characters of its name, and a check mark");
}

#[test]
fn a_tooltip_moves_with_its_button_and_goes_when_that_is_scrolled_away() {
    let rows = column((button("a").tooltip("first"), column(None::<&str>).padding(300.0))).padding(60.0);
    let mut ui = screen(scroll(rows));
    ui.move_focus(false);
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    let before = tips(&mut ui, now)[0];
    ui.scroll_by(100.0, 100.0, 10.0, false);
    let after = tips(&mut ui, now + FRAME)[0];
    assert_eq!((after[0], after[1]), (before[0], before[1] - 10.0), "it does not lag behind");
    ui.scroll_by(100.0, 100.0, 200.0, false);
    now += 1.0;
    ui.frame(now);
    assert_eq!(tip(&ui), None);
}

#[test]
fn a_tooltip_that_was_gone_comes_where_it_belongs_and_does_not_travel_there() {
    let mut ui = explained();
    ui.set_reduced_motion(false);
    ui.move_focus(false);
    let mut now = 1.0;
    film(&mut ui, &mut now, RED);
    ui.dismiss();
    film(&mut ui, &mut now, RED);
    ui.move_focus(false);
    let coming = film_of(&mut ui, &mut now, tips);
    let end = coming.last().unwrap()[0];
    assert!(coming.len() > 5 && coming.iter().flatten().all(|t| t[0] == end[0] && t[2] == end[2]), "{coming:?}");
}

#[test]
fn another_button_between_a_tooltip_and_its_own_does_not_hold_it() {
    let mut ui = screen(column((button("other"), button("a").tooltip("first"))).padding(40.0));
    rest_on(&mut ui, 1.0, "a");
    ui.frame(1.35);
    let (a, shown) = (find(&ui, "a").rect, find(&ui, "first").rect);
    let (x, y) = (shown.x + shown.w / 2.0, a.y - 4.0);
    assert!(shown.y + shown.h < y && find(&ui, "other").rect.contains(x, y));
    ui.pointer_moved(x, y);
    ui.frame(1.4);
    ui.frame(1.5);
    assert_eq!(tip(&ui), None);
}

#[test]
fn only_a_menu_with_a_chosen_item_keeps_room_for_a_mark() {
    let line = |i: usize| item(format!("an item with the name n{i} in it"));
    let (plain, mut without) = menu_width((0..3).map(line).collect(), None);
    let (marked, mut with) = menu_width((0..3).map(|i| line(i).chosen(false)).collect(), None);
    assert_eq!((plain > 190.0, marked - plain), (true, 31.0));
    let glyphs = |ui: &mut Ui| ui.frame(0.0).quads.iter().filter(|q| q.params[2] != 0.0 && q.color[3] > 0.0).count();
    assert_eq!(glyphs(&mut with), glyphs(&mut without), "one that is not chosen has no mark");
}

#[test]
fn the_keyboard_goes_back_from_a_toast_to_the_page_also_after_another_toast() {
    let (mut ui, toasts) = noticing();
    ui.set_reduced_motion(true);
    let show = |name: &str| toasts.show(toast(name).action(format!("undo {name}"), || ()));
    show("a");
    ui.frame(1.0);
    ui.set_focus(Some(find(&ui, "page").id), true);
    ui.move_focus(false);
    show("b");
    ui.frame(1.1);
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("undo b"));
    ui.press_key(Key::Enter);
    ui.frame(1.2);
    assert_eq!((focused(&ui).as_deref(), notices(&ui)), (Some("page"), vec!["a".to_string()]));
}

/// A window with an area of 130 pixels that scrolls and has `view` in it, 80 pixels from its top.
fn in_an_area(view: impl Fn() -> Element + 'static) -> Ui {
    let space = |height: f32| column(None::<&str>).padding(height / 2.0);
    screen(themed(lined(), scroll(column((space(80.0), view(), space(300.0)))).height(130.0)))
}

#[test]
fn a_menu_that_opens_in_an_area_that_scrolls_does_not_move_it() {
    let mut ui = in_an_area(|| menu("sort", numbers(4, None)).into_element());
    let before = find(&ui, "sort").rect;
    open_menu(&mut ui, "sort");
    for _ in 0..3 {
        assert!(press(&mut ui, Key::Down));
        film(&mut ui, &mut 1.0, RED);
        assert_eq!(find(&ui, "sort").rect, before);
    }
    assert!(find(&ui, &focused(&ui).unwrap()).rect.y > 130.0, "the item is outside of the area");
}

#[test]
fn a_tooltip_in_a_dialog_stays_wherever_the_dialog_is_written() {
    let mut ui = in_an_area(|| dialog("d", "t").buttons(button("no").tooltip("why")).into_element());
    film(&mut ui, &mut 0.0, RED);
    assert!(find(&ui, "no").rect.y > 130.0, "it is outside of the area");
    ui.move_focus(false);
    for i in 0..5 {
        ui.frame(9.0 + f64::from(i));
        assert_eq!(tip(&ui).as_deref(), Some("why"), "frame {i}");
    }
}

#[test]
fn a_tooltip_travels_to_a_neighbour_with_the_same_text() {
    let mut ui = screen(row((button("a").tooltip("same"), button("b").tooltip("same"))).gap(80.0).padding(60.0));
    ui.move_focus(false);
    let mut now = 1.0;
    let first = film_of(&mut ui, &mut now, tips).pop().unwrap()[0];
    ui.move_focus(false);
    let going = film_of(&mut ui, &mut now, tips);
    let last = going.last().unwrap()[0];
    assert!(going.len() > 5 && last[0] > first[0] + 80.0 && going[0][0][0] < first[0] + 40.0, "{going:?}");
    assert!(goes_one_way(going.iter().map(|t| t[0][0])), "{going:?}");
}

#[test]
fn the_keyboard_goes_back_to_the_page_when_the_toast_that_had_it_is_gone_too() {
    for stays in [true, false] {
        let kept = Rc::new(Cell::new(None));
        let k = kept.clone();
        let (mut ui, open, _) = with_state(false, move |open| {
            let k = k.clone();
            let page = component(move |cx: &mut Cx| {
                k.set(Some(cx.toasts()));
                button("page")
            });
            column((page, open.then(|| dialog("d", "t").buttons(button("no"))))).into_element()
        });
        ui.set_reduced_motion(true);
        kept.get().unwrap().show(toast("a").action("undo", || ()));
        ui.frame(1.0);
        ui.set_focus(Some(find(&ui, "page").id), true);
        ui.move_focus(false);
        assert_eq!(focused(&ui).as_deref(), Some("undo"));
        open.set(true);
        ui.frame(2.0);
        ui.frame(2.1);
        assert_eq!(focused(&ui).as_deref(), Some("no"));
        ui.move_focus(false);
        if !stays {
            ui.frame(9.0);
        }
        assert_eq!(notices(&ui).len(), usize::from(stays));
        open.set(false);
        ui.frame(9.1);
        assert_eq!(focused(&ui).as_deref(), Some(if stays { "undo" } else { "page" }));
    }
}

#[test]
fn tab_closes_a_menu_without_items_too() {
    for close in [|ui: &mut Ui| assert!(ui.press_key(Key::Tab)), |ui: &mut Ui| ui.move_focus(false)] {
        let mut ui = screen(column((menu("m", []), button("after"))).gap(60.0));
        open_menu(&mut ui, "m");
        let [button, after] = ["m", "after"].map(|name| Some(find(&ui, name).id));
        ui.set_focus(after, true);
        assert!(!press(&mut ui, Key::Tab) && role(&ui, Role::Menu).is_some(), "Tab elsewhere is not for the menu");
        ui.set_focus(button, true);
        close(&mut ui);
        ui.frame(0.0);
        assert_eq!((role(&ui, Role::Menu), focused(&ui).as_deref()), (None, Some("m")));
        assert!(!ui.press_key(Key::Tab), "a closed one leaves Tab alone");
        ui.move_focus(false);
        assert_eq!(focused(&ui).as_deref(), Some("after"));
    }
}

#[test]
fn the_keyboard_goes_nowhere_when_what_had_it_before_a_dialog_is_gone() {
    let (mut ui, step, _) = with_state(0, |step| {
        column((button("one"), (step < 2).then(|| button("two")), (step == 1).then(|| dialog("d", "t").buttons(button("no"))))).into_element()
    });
    for name in ["one", "two"] {
        ui.set_focus(Some(find(&ui, name).id), true);
    }
    step.set(1);
    ui.frame(0.0);
    assert_eq!(focused(&ui).as_deref(), Some("no"));
    step.set(2);
    ui.frame(0.1);
    assert_eq!(focused(&ui), None, "and not to what had it earlier");
}
