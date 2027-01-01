mod screen;

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

use kui_core::{Boundary, Cx, Edit, InputText, Role, Toasts, Ui, View, button, checkbox, column, component, dialog, input, item, list, menu, row, scroll, tabs, text, toast};
use screen::*;

const PADDING: f32 = 12.0;
const FAMILY: &str = "👩‍👩‍👧";

fn field(value: &str, width: f32) -> Ui {
    reporting(value, width).0
}

fn reporting(value: &str, width: f32) -> (Ui, Heard<String>) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (h, first) = (heard.clone(), value.to_string());
    let app = component(move |cx: &mut Cx| {
        let (value, h) = (cx.state(|| first.clone()), h.clone());
        let report = move |v: String| {
            h.borrow_mut().push(v.clone());
            value.set(v);
        };
        column(input("field", value.get()).width(width).on_change(report)).padding(20.0)
    });
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf").to_vec();
    let mut ui = Ui::new(app, vec![font]);
    ui.resize(400.0, 300.0, 2.0);
    ui.frame(0.0);
    let id = find(&ui, "field").id;
    ui.set_focus(Some(id), true);
    (ui, heard)
}

fn held(ui: &mut Ui) -> InputText {
    let id = find(ui, "field").id;
    ui.input_text(id).expect("an input")
}

fn characters(held: &InputText) -> Vec<&str> {
    held.characters.iter().map(|c| &held.text[c.bytes.clone()]).collect()
}

fn carets(ui: &mut Ui, count: usize) -> Vec<f32> {
    ui.edit(Edit::Left { to: Boundary::Line, select: false });
    (0..=count)
        .map(|_| {
            let x = ui.caret_rect().unwrap().x;
            ui.edit(Edit::Right { to: Boundary::Character, select: false });
            x
        })
        .collect()
}

#[test]
fn a_long_list_is_told_apart_from_an_area_that_only_scrolls() {
    let ui = screen(column((scroll(column(vec!["x"; 40])).height(100.0), list(1000, 50.0, |i| text(format!("row {i}"))))));
    let (area, rows) = (find_role(&ui, Role::Scroll), find_role(&ui, Role::List));
    assert_eq!((area.rect.h, rows.rect.h), (100.0, 200.0));
    assert_eq!((area.scroll.content, rows.scroll.content), (40.0 * f64::from(find(&ui, "x").rect.h), 50_000.0));
    assert_eq!((find(&ui, "x").container, find(&ui, "row 0").container), (Some(area.id), Some(rows.id)));
}

#[test]
fn an_input_tells_each_character_a_person_sees_and_where_it_is() {
    for (value, seen) in [("홍길동 님", vec!["홍", "길", "동", " ", "님"]), (&format!("a{FAMILY}b"), vec!["a", FAMILY, "b"])] {
        let mut ui = field(value, 200.0);
        let now = held(&mut ui);
        assert_eq!((now.text.as_str(), characters(&now), now.left), (value, seen, 20.0 + PADDING));
        let carets = carets(&mut ui, now.characters.len());
        for (c, caret) in now.characters.iter().zip(carets.windows(2)) {
            near(now.left + c.x, caret[0]);
            near(c.width, caret[1] - caret[0]);
            assert!(c.width > 1.0, "{c:?} of {value:?}");
        }
    }
}

#[test]
fn an_input_tells_what_is_selected_from_the_end_that_stays_put() {
    let mut ui = field("홍길동 님", 200.0);
    assert_eq!(held(&mut ui).selection, 13..13);
    ui.edit(Edit::Left { to: Boundary::Character, select: true });
    assert_eq!(held(&mut ui).selection, Range { start: 13, end: 10 });
}

#[test]
fn an_empty_input_tells_where_its_text_would_start() {
    let now = held(&mut field("", 200.0));
    assert_eq!((now.text.as_str(), now.selection, now.left, now.characters.len()), ("", 0..0, 20.0 + PADDING, 0));
}

#[test]
fn characters_keep_their_place_when_an_input_has_scrolled_sideways() {
    let mut ui = field(&"가나다라마".repeat(5), 120.0);
    let now = held(&mut ui);
    assert_eq!(now.characters.len(), 25);
    assert!(now.left < 0.0, "most of it is left of the input: {}", now.left);
    let last = now.characters.last().unwrap();
    near(now.left + last.x + last.width, ui.caret_rect().unwrap().x);
}

#[test]
fn a_text_from_outside_is_reported_once_and_ends_a_composition() {
    let (mut ui, heard) = reporting("안녕", 200.0);
    ui.compose("하", None);
    heard.borrow_mut().clear();
    let id = find(&ui, "field").id;
    ui.set_text(id, "홍길동\n님".into());
    ui.frame(0.1);
    let now = held(&mut ui);
    assert_eq!((now.text.as_str(), now.selection, ui.is_composing()), ("홍길동 님", 13..13, false), "one line, as when it is pasted");
    assert_eq!(*heard.borrow(), ["홍길동 님"]);
}

#[test]
fn a_selection_from_outside_keeps_the_syllable_that_was_composed() {
    let (mut ui, heard) = reporting("안녕", 200.0);
    ui.compose("하", None);
    assert_eq!(*heard.borrow(), ["안녕하"]);
    let id = find(&ui, "field").id;
    ui.select_text(id, Range { start: 6, end: 3 });
    ui.frame(0.1);
    let now = held(&mut ui);
    assert_eq!((now.text.as_str(), now.selection, ui.is_composing()), ("안녕하", Range { start: 6, end: 3 }, false));
    assert_eq!((ui.selected_text(), heard.borrow().len()), (Some("녕"), 1), "the text is the same, so there is nothing more to report");
    ui.edit(Edit::Insert("영".into()));
    assert_eq!(held(&mut ui).text, "안영하");
}

#[test]
fn text_from_outside_goes_to_its_own_input_and_not_to_the_one_with_the_keyboard() {
    let mut ui = screen(column((input("a", "one"), input("b", "two"))));
    let (a, b) = (find(&ui, "a").id, find(&ui, "b").id);
    ui.set_focus(Some(a), true);
    ui.compose("x", None);
    ui.set_text(b, "three".into());
    ui.select_text(b, 0..5);
    ui.frame(0.1);
    assert_eq!((find(&ui, "a").value, find(&ui, "b").value, ui.is_composing(), ui.focused()), ("onex".into(), "three".into(), true, Some(a)));
    assert_eq!(ui.input_text(b).unwrap().selection, 0..5);
}

#[test]
fn a_row_partly_or_just_out_of_view_can_be_brought_into_view() {
    let mut ui = screen(list(1000, 40.0, |i| text(format!("row {i}"))));
    let seen = |ui: &Ui, row: &str| {
        let r = find(ui, row).rect;
        r.y >= 0.0 && r.y + r.h <= 300.0
    };
    let mut now = 0.0;
    for row in ["row 7", "row 9", "row 11"] {
        assert!(!seen(&ui, row), "{row} starts out of view");
        let id = find(&ui, row).id;
        ui.scroll_into_view(id);
        film(&mut ui, &mut now, RED);
        assert!(seen(&ui, row), "{row}: {:?}", find(&ui, row).rect);
    }
    let (gone, before) = (find(&ui, "row 11").id, find_role(&ui, Role::List).scroll.offset);
    let rows = find_role(&ui, Role::List).id;
    ui.scroll_into_view(rows);
    film(&mut ui, &mut now, RED);
    assert!(before > 0.0 && find_role(&ui, Role::List).scroll.offset == before, "the list itself is in view");
    ui.scroll_by(10.0, 10.0, 4000.0, false);
    film(&mut ui, &mut now, RED);
    ui.scroll_into_view(gone);
    film(&mut ui, &mut now, RED);
    near(find_role(&ui, Role::List).scroll.offset as f32, before as f32 + 4000.0);
}

#[test]
fn a_dialog_or_a_menu_leaves_the_area_it_was_written_in_where_it_is() {
    for role in [Role::Modal, Role::Menu] {
        let mut ui = screen(component(move |_: &mut Cx| {
            let rows = list(50, 40.0, move |i| {
                let over = (i == 0 && role == Role::Modal).then(|| dialog("Delete?", "It is gone then."));
                let sort = (i == 0 && role == Role::Menu).then(|| menu("sort", [item("a"), item("b")]));
                column((text(format!("row {i}")), over, sort))
            });
            rows.height(100.0)
        }));
        if role == Role::Menu {
            click(&mut ui, "sort");
        }
        let layer = find_role(&ui, role);
        ui.scroll_into_view(layer.id);
        film(&mut ui, &mut 1.0, RED);
        assert_eq!((find_role(&ui, Role::List).scroll.offset, find_role(&ui, role).id), (0.0, layer.id), "{role:?}");
    }
}

struct Sorting {
    ui: Ui,
    heard: Heard<&'static str>,
    toasts: Toasts,
}

impl Sorting {
    fn open(in_dialog: bool) -> Self {
        let (heard, kept) = (Heard::default(), Rc::new(Cell::new(None)));
        let (h, k) = (heard.clone(), kept.clone());
        let says = move |what: &'static str| {
            let h = h.clone();
            move || h.borrow_mut().push(what)
        };
        let mut ui = screen(component(move |cx: &mut Cx| {
            k.set(Some(cx.toasts()));
            let (turned, chose) = (says("turned"), says("chose"));
            let sort = menu("sort", [item("a").on_choose(says("a")), item("b").on_choose(says("b"))]);
            let boxed = checkbox("box", false).on_change(move |_| turned());
            let views = tabs("views", ["one", "two"], 0, |_| text("shown")).on_change(move |_| chose());
            let after = button("after").tooltip("why").on_click(says("after"));
            if in_dialog { dialog("Sort?", column((sort, after)).gap(130.0)).into_element() } else { column((row((sort, boxed, after)).gap(120.0), views)).gap(130.0).into_element() }
        }));
        click(&mut ui, "sort");
        ui.take_focus_move();
        assert!(role(&ui, Role::Menu).is_some());
        Self { ui, heard, toasts: kept.get().unwrap() }
    }

    fn press(&mut self, label: &str) {
        self.ui.press(find(&self.ui, label).id);
        self.ui.frame(0.0);
    }

    fn press_with_the_mouse(&mut self, label: &str) {
        let r = find(&self.ui, label).rect;
        if !self.ui.dismiss_at(r.x + r.w / 2.0, r.y + r.h / 2.0) {
            click(&mut self.ui, label);
        }
        self.ui.frame(0.0);
    }

    fn outcome(&mut self) -> (Vec<&'static str>, bool, Option<String>, Option<Option<u64>>) {
        let focused = self.ui.focused().and_then(|id| self.ui.semantics().into_iter().find(|s| s.id == id)).map(|s| s.label);
        let moved = self.ui.take_focus_move().map(|id| id.filter(|id| Some(*id) == self.ui.focused()).map(|_| 0));
        (self.heard.take(), role(&self.ui, Role::Menu).is_some(), focused, moved)
    }
}

#[test]
fn a_press_outside_an_open_menu_only_closes_it_as_one_with_the_mouse_does() {
    for label in ["after", "box", "two", "sort"] {
        let (mut mouse, mut asked) = (Sorting::open(false), Sorting::open(false));
        mouse.press_with_the_mouse(label);
        asked.press(label);
        let outcome = asked.outcome();
        assert_eq!(outcome, (vec![], false, Some("sort".into()), Some(Some(0))), "{label}");
        assert_eq!(outcome, mouse.outcome(), "{label}");
    }
}

#[test]
fn the_press_after_that_gives_the_keyboard_and_runs_once() {
    for (label, runs) in [("after", "after"), ("box", "turned"), ("two", "chose")] {
        let mut s = Sorting::open(false);
        s.press(label);
        s.press(label);
        let (heard, open, focused, _) = s.outcome();
        let keyboard = if label == "two" { "one" } else { label };
        assert_eq!((heard, open, focused.as_deref()), (vec![runs], false, Some(keyboard)), "the app leaves the first tab chosen");
    }
    let mut s = Sorting::open(false);
    s.press("sort");
    s.press("sort");
    assert!(s.outcome().1, "it opens again");
}

#[test]
fn a_press_on_an_item_or_on_a_toast_runs_it_as_one_with_the_mouse_does() {
    for (label, open) in [("b", false), ("undo", true)] {
        let (mut mouse, mut asked) = (Sorting::open(false), Sorting::open(false));
        for s in [&mut mouse, &mut asked] {
            let heard = s.heard.clone();
            s.toasts.show(toast("done").action("undo", move || heard.borrow_mut().push("undo")));
            s.ui.frame(0.0);
        }
        mouse.press_with_the_mouse(label);
        asked.press(label);
        let (outcome, by_mouse) = (asked.outcome(), mouse.outcome());
        assert_eq!((&outcome.0, outcome.1, &outcome.2), (&by_mouse.0, by_mouse.1, &by_mouse.2), "{label}");
        assert_eq!((outcome.0, outcome.1), (vec![label], open));
    }
}

#[test]
fn a_press_beside_a_menu_in_a_dialog_closes_the_menu_and_not_the_dialog() {
    let mut s = Sorting::open(true);
    s.press("after");
    assert_eq!((s.outcome().0, role(&s.ui, Role::Menu), role(&s.ui, Role::Modal).is_some()), (vec![], None, true));
    s.press("after");
    assert_eq!(s.outcome().0, ["after"]);
}

#[test]
fn a_tooltip_does_not_take_the_press_that_closes_a_menu() {
    let mut s = Sorting::open(false);
    s.ui.set_focus(Some(find(&s.ui, "after").id), true);
    s.ui.frame(0.0);
    assert!(role(&s.ui, Role::Tooltip).is_some() && role(&s.ui, Role::Menu).is_some());
    s.press("after");
    assert_eq!((s.outcome().0, role(&s.ui, Role::Menu), role(&s.ui, Role::Tooltip)), (vec![], None, None));
}

#[test]
fn a_press_on_what_is_gone_leaves_the_menu_open() {
    let mut s = Sorting::open(false);
    s.ui.press(u64::MAX);
    s.ui.frame(0.0);
    assert_eq!(s.outcome(), (vec![], true, Some("a".into()), None));
}

#[test]
fn a_press_behind_a_dialog_that_only_its_buttons_close_does_nothing() {
    let heard: Heard<&str> = Heard::default();
    let h = heard.clone();
    let mut ui = screen(component(move |_: &mut Cx| {
        let h = h.clone();
        column((button("behind").on_click(move || h.borrow_mut().push("behind")), dialog("Delete?", "It is gone then.").buttons(button("no"))))
    }));
    let (behind, no) = (find(&ui, "behind"), find(&ui, "no").id);
    assert!(ui.dismiss_at(behind.rect.x + 2.0, behind.rect.y + 2.0), "one with the mouse is used up");
    ui.press(behind.id);
    ui.frame(0.0);
    assert_eq!((heard.take(), ui.focused(), role(&ui, Role::Modal).is_some()), (vec![], Some(no), true));
}
