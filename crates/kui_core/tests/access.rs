mod screen;

use std::{cell::RefCell, ops::Range, rc::Rc};

use kui_core::{Boundary, Cx, Edit, InputText, Role, Ui, column, component, dialog, input, item, list, menu, scroll, text};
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
