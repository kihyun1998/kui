mod screen;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use kui_core::{Boundary, Clipboard, Cx, DoubleClick, Edit, EditWords, Key, Rect, Role, State, Theme, Ui, View, button, column, component, dialog, input, item, menu, themed};
use screen::*;

fn field(first: &'static str) -> (Ui, State<String>, Heard<String>) {
    let heard = Heard::default();
    let (kept, h) = (Heard::default(), heard.clone());
    let k = kept.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        let value = cx.state(|| first.to_string());
        k.borrow_mut().push(value);
        let h = h.clone();
        input("i", value.get()).width(300.0).on_change(move |v: String| {
            h.borrow_mut().push(v.clone());
            value.set(v);
        })
    }));
    ui.set_focus(Some(find(&ui, "i").id), false);
    let value = kept.borrow()[0];
    (ui, value, heard)
}

fn ends(ui: &mut Ui, id: kui_core::NodeId) -> [usize; 2] {
    let selection = ui.input_text(id).unwrap().selection;
    [selection.start, selection.end]
}

fn text(ui: &Ui) -> String {
    find_role(ui, Role::Input).value
}

fn edit(ui: &mut Ui, edit: Edit) -> String {
    ui.edit(edit);
    ui.frame(0.0);
    text(ui)
}

fn type_in(ui: &mut Ui, keys: &str) {
    for c in keys.chars() {
        edit(ui, Edit::Insert(c.into()));
    }
}

fn compose(ui: &mut Ui, syllables: &[&[&str]]) {
    for parts in syllables {
        for part in *parts {
            ui.compose(part, None);
            ui.frame(0.0);
        }
        ui.compose("", None);
        ui.commit(parts.last().unwrap());
        ui.frame(0.0);
    }
}

const LEFT: Edit = Edit::Left { to: Boundary::Character, select: false };
const SHIFT_LEFT: Edit = Edit::Left { to: Boundary::Character, select: true };
const BACKSPACE: Edit = Edit::DeleteBack(Boundary::Character);

#[test]
fn undo_takes_back_what_was_typed_in_one_go_and_redo_brings_it_again() {
    let (mut ui, _, heard) = field("");
    type_in(&mut ui, "abc");
    heard.borrow_mut().clear();
    assert_eq!(edit(&mut ui, Edit::Undo), "");
    assert_eq!(edit(&mut ui, Edit::Undo), "", "there is nothing more to undo");
    assert_eq!(edit(&mut ui, Edit::Redo), "abc");
    assert_eq!(edit(&mut ui, Edit::Redo), "abc", "there is nothing more to redo");
    assert_eq!(*heard.borrow(), ["", "abc"], "the app hears each once");
}

#[test]
fn composed_syllables_are_undone_as_one_run_and_never_in_part() {
    let (mut ui, _, heard) = field("");
    compose(&mut ui, &[&["ㅎ", "하", "한"], &["ㄱ", "그", "글"], &["ㅇ", "이", "입"]]);
    heard.borrow_mut().clear();
    for wanted in ["", "한글입", ""] {
        let step = if wanted.is_empty() { Edit::Undo } else { Edit::Redo };
        assert_eq!(edit(&mut ui, step), wanted);
    }
    assert_eq!(*heard.borrow(), ["", "한글입", ""]);
}

#[test]
fn undo_while_a_syllable_is_composed_leaves_no_part_of_it() {
    let (mut ui, ..) = field("");
    compose(&mut ui, &[&["ㅎ", "하", "한"]]);
    ui.compose("ㄱ", None);
    ui.compose("그", None);
    assert_eq!((edit(&mut ui, Edit::Undo).as_str(), ui.is_composing()), ("", false));
    assert_eq!(edit(&mut ui, Edit::Redo), "한", "redo does not bring the part either");

    let (mut ui, ..) = field("ab");
    edit(&mut ui, SHIFT_LEFT);
    ui.compose("ㄱ", None);
    assert_eq!((edit(&mut ui, Edit::Undo).as_str(), ui.selected_text()), ("ab", Some("b")), "what it was composed over is back");
    assert_eq!(edit(&mut ui, Edit::Redo), "ab", "there was nothing but the part");
    ui.compose("ㄱ", None);
    edit(&mut ui, Edit::Redo);
    assert!(ui.is_composing(), "a redo that has nothing to do leaves the syllable alone");
}

#[test]
fn a_composition_that_was_given_up_is_no_step() {
    let (mut ui, ..) = field("");
    type_in(&mut ui, "ab");
    edit(&mut ui, LEFT);
    ui.compose("ㄱ", None);
    ui.compose("", None);
    assert_eq!(edit(&mut ui, Edit::Undo), "", "the first undo already does something");
}

#[test]
fn moving_pasting_cutting_and_deleting_after_typing_begin_a_new_step() {
    let after = |steps: &[Edit], undone: &[&str]| {
        let (mut ui, ..) = field("");
        type_in(&mut ui, "abcd");
        for step in steps {
            edit(&mut ui, step.clone());
        }
        for wanted in undone {
            assert_eq!(edit(&mut ui, Edit::Undo), *wanted, "{steps:?}");
        }
    };
    let x = || Edit::Insert("x".into());
    after(&[LEFT, x()], &["abcd", ""]);
    after(&[SHIFT_LEFT, x(), x()], &["abcd", ""]);
    after(&[Edit::SelectAll, x(), x()], &["abcd", ""]);
    after(&[Edit::Paste("x".into()), x()], &["abcdx", "abcd", ""]);
    after(&[Edit::Paste("x".into()), Edit::Paste("x".into())], &["abcdx", "abcd", ""]);
    after(&[SHIFT_LEFT, Edit::Cut, x()], &["abc", "abcd", ""]);
    after(&[BACKSPACE, BACKSPACE, BACKSPACE], &["abcd", ""]);
    after(&[BACKSPACE, BACKSPACE, x(), x()], &["abcd", ""]);
    after(&[BACKSPACE, x(), BACKSPACE, BACKSPACE], &["abcx", "abcd", ""]);
    after(&[BACKSPACE, Edit::Paste("x".into())], &["abc", "abcd", ""]);
}

#[test]
fn undo_and_redo_bring_back_the_caret_and_the_selection() {
    let (mut ui, ..) = field("abcd");
    for step in [LEFT, SHIFT_LEFT, SHIFT_LEFT] {
        edit(&mut ui, step);
    }
    type_in(&mut ui, "xyz");
    let id = find(&ui, "i").id;
    edit(&mut ui, LEFT);
    assert_eq!(edit(&mut ui, Edit::Undo), "abcd");
    assert_eq!(ends(&mut ui, id), [3, 1], "from the end that stays put to the caret");
    assert_eq!(edit(&mut ui, Edit::Redo), "axyzd");
    assert_eq!(ui.input_text(id).unwrap().selection, 3..3);
}

#[test]
fn typing_after_an_undo_drops_what_could_be_redone_and_moving_does_not() {
    let (mut ui, ..) = field("");
    type_in(&mut ui, "abc");
    edit(&mut ui, Edit::Undo);
    edit(&mut ui, LEFT);
    edit(&mut ui, BACKSPACE);
    assert_eq!(edit(&mut ui, Edit::Redo), "abc", "a key that changed nothing does not count");
    edit(&mut ui, Edit::Undo);
    type_in(&mut ui, "x");
    assert_eq!(edit(&mut ui, Edit::Redo), "x");
    assert_eq!(edit(&mut ui, Edit::Undo), "");
}

#[test]
fn another_value_from_the_app_clears_the_history_and_the_same_one_does_not() {
    let (mut ui, value, _) = field("");
    type_in(&mut ui, "abc");
    edit(&mut ui, Edit::Undo);
    type_in(&mut ui, "sent");
    value.set("sent".into());
    ui.frame(0.0);
    assert_eq!(edit(&mut ui, Edit::Undo), "", "the same value changes nothing");
    edit(&mut ui, Edit::Redo);
    edit(&mut ui, LEFT);
    type_in(&mut ui, "x");
    edit(&mut ui, Edit::Undo);
    value.set(String::new());
    ui.frame(0.0);
    assert_eq!((edit(&mut ui, Edit::Undo), edit(&mut ui, Edit::Redo)), (String::new(), String::new()));
    type_in(&mut ui, "y");
    assert_eq!(edit(&mut ui, Edit::Undo), "", "it starts again from there");
}

#[test]
fn an_input_that_keeps_its_own_text_forgets_only_for_a_new_value() {
    let (mut ui, value, _) = with_state("a", |v| input("i", v).width(300.0).into_element());
    ui.set_focus(Some(find(&ui, "i").id), false);
    type_in(&mut ui, "b");
    value.set("a");
    ui.frame(0.0);
    assert_eq!((edit(&mut ui, Edit::Undo), edit(&mut ui, Edit::Redo)), ("a".into(), "ab".into()));
    value.set("ab");
    ui.frame(0.0);
    assert_eq!((edit(&mut ui, Edit::Undo), edit(&mut ui, Edit::Redo)), ("a".into(), "ab".into()), "the app says what is already there");
    value.set("c");
    ui.frame(0.0);
    assert_eq!((edit(&mut ui, Edit::Undo), edit(&mut ui, Edit::Redo)), ("c".into(), "c".into()));
}

#[test]
fn a_text_from_assistive_technology_is_a_step_of_its_own() {
    let (mut ui, ..) = field("");
    type_in(&mut ui, "ab");
    ui.set_text(find(&ui, "i").id, "spoken".into());
    type_in(&mut ui, "c");
    for wanted in ["spoken", "ab", ""] {
        assert_eq!(edit(&mut ui, Edit::Undo), wanted);
    }
}

#[test]
fn undo_goes_back_a_hundred_steps() {
    let (mut ui, ..) = field("");
    for _ in 0..102 {
        ui.edit(Edit::Paste("x".into()));
    }
    for _ in 0..100 {
        ui.edit(Edit::Undo);
    }
    assert_eq!(edit(&mut ui, Edit::Undo), "xx");
}

fn on(ui: &mut Ui, byte: usize) -> (f32, f32) {
    let s = find_role(ui, Role::Input);
    let held = ui.input_text(s.id).unwrap();
    let after = held.characters.last().map_or(0.0, |c| c.x + c.width) + 30.0;
    let x = held.characters.iter().find(|c| c.bytes.start == byte).map_or(after, |c| c.x + c.width * 0.4);
    (held.left + x, s.rect.y + s.rect.h / 2.0)
}

thread_local! {
    static CLOCK: Cell<f64> = const { Cell::new(0.0) };
}

fn presses(ui: &mut Ui, byte: usize, count: usize) {
    let (x, y) = on(ui, byte);
    CLOCK.set(CLOCK.get() + 10.0);
    for i in 0..count {
        assert!(ui.place_caret(x, y, false, CLOCK.get() + 0.2 * i as f64));
        ui.frame(0.0);
    }
}

fn drag_to(ui: &mut Ui, byte: usize) -> Option<&str> {
    let (x, _) = on(ui, byte);
    ui.select_to(x);
    ui.frame(0.0);
    ui.selected_text()
}

#[test]
fn a_double_click_selects_the_word_under_the_pointer() {
    for (value, byte, word) in [
        ("hello world", 0, "hello"),
        ("hello world", 4, "hello"),
        ("hello world", 6, "world"),
        ("hello world", 11, "world"),
        ("안녕하세요 여러분", 12, "안녕하세요"),
        ("안녕하세요 여러분", 16, "여러분"),
        ("a, b", 1, ","),
    ] {
        let (mut ui, ..) = field(value);
        presses(&mut ui, byte, 1);
        assert_eq!(ui.selected_text(), None);
        presses(&mut ui, byte, 2);
        assert_eq!(ui.selected_text(), Some(word), "{value:?} at {byte}");
    }
    let (mut ui, ..) = field("");
    presses(&mut ui, 0, 2);
    assert_eq!(ui.selected_text(), None);
}

#[test]
fn dragging_after_a_double_click_goes_on_by_words_both_ways() {
    let (mut ui, ..) = field("one two three four");
    presses(&mut ui, 9, 2);
    assert_eq!(drag_to(&mut ui, 11), Some("three"));
    let id = find(&ui, "i").id;
    assert_eq!(ui.input_text(id).unwrap().selection, 8..13, "the caret is at its end");
    assert_eq!(drag_to(&mut ui, 14), Some("three four"));
    assert_eq!(drag_to(&mut ui, 5), Some("two three"));
    assert_eq!(drag_to(&mut ui, 1), Some("one two three"));
    assert_eq!(drag_to(&mut ui, 8), Some("three"));
    drag_to(&mut ui, 5);
    assert_eq!(ends(&mut ui, id), [13, 4], "the word it began with stays selected");
    presses(&mut ui, 5, 1);
    assert_eq!(drag_to(&mut ui, 7), Some("wo"), "after a single click it goes by characters");
}

#[test]
fn a_pointer_that_moves_while_a_syllable_is_composed_leaves_no_part_of_it() {
    let (mut ui, ..) = field("");
    let (x, y) = on(&mut ui, 0);
    ui.place_caret(x, y, false, 0.0);
    for part in ["ㅎ", "하", "한"] {
        ui.compose(part, None);
        ui.frame(0.0);
        ui.select_to(x + 1.0);
    }
    assert!(ui.is_composing());
    ui.commit("한");
    ui.frame(0.0);
    assert_eq!((text(&ui).as_str(), edit(&mut ui, Edit::Undo).as_str()), ("한", ""));
    assert_eq!(edit(&mut ui, Edit::Redo), "한");
}

#[test]
fn a_triple_click_selects_everything_and_a_drag_leaves_it() {
    let (mut ui, ..) = field("one two three");
    for count in [3, 4] {
        presses(&mut ui, 5, count);
        assert_eq!(ui.selected_text(), Some("one two three"));
        assert_eq!(drag_to(&mut ui, 1), Some("one two three"));
    }
}

#[test]
fn clicks_too_far_apart_in_time_or_place_are_single() {
    let rule = DoubleClick { seconds: 0.5, reach: [6.0, 3.0] };
    for (wait, [dx, dy], is_double) in [
        (0.5, [5.0, 2.0], true),
        (0.5, [-5.0, -2.0], true),
        (0.51, [0.0, 0.0], false),
        (0.1, [6.0, 0.0], false),
        (0.1, [-6.0, 0.0], false),
        (0.1, [0.0, 3.0], false),
        (0.1, [0.0, -3.0], false),
    ] {
        let (mut ui, ..) = field("hello world");
        ui.set_double_click(rule);
        let (x, y) = on(&mut ui, 2);
        ui.place_caret(x, y, false, 1.0);
        ui.place_caret(x + dx, y + dy, false, 1.0 + wait);
        assert_eq!(ui.selected_text().is_some(), is_double, "{wait} s and {dx}, {dy} away");
    }
    let (mut ui, ..) = field("hello world");
    ui.set_double_click(rule);
    let (x, y) = on(&mut ui, 2);
    for i in 0..3 {
        ui.place_caret(x + 4.0 * i as f32, y, false, 1.0 + 0.1 * f64::from(i));
    }
    assert_eq!(ui.selected_text(), None, "the third press is too far from the first");
}

#[test]
fn presses_on_two_inputs_are_no_double_click() {
    let mut ui = screen(column((input("i", "hello"), input("j", "world"))));
    let edge = find(&ui, "j").rect;
    assert!(ui.place_caret(edge.x + 20.0, edge.y - 1.0, false, 1.0));
    assert!(ui.place_caret(edge.x + 20.0, edge.y + 1.0, false, 1.1));
    assert_eq!((ui.focused(), ui.selected_text()), (Some(find(&ui, "j").id), None));
}

#[test]
fn a_press_elsewhere_or_with_shift_is_no_part_of_a_double_click() {
    let mut ui = screen(column((input("i", "hello world"), button("b"))));
    let ((x, y), b) = (on(&mut ui, 2), find(&ui, "b").rect);
    ui.place_caret(x, y, false, 1.0);
    ui.pointer_pressed(b.x + 5.0, b.y + 5.0);
    ui.pointer_released(b.x + 5.0, b.y + 5.0);
    ui.place_caret(x, y, false, 1.1);
    assert_eq!(ui.selected_text(), None);
    let (end, _) = on(&mut ui, 7);
    for at in [1.2, 1.3] {
        ui.place_caret(end, y, true, at);
        assert_eq!(ui.selected_text(), Some("llo w"), "shift stretches the selection each time");
    }
}

#[derive(Clone, Default)]
struct Board(Rc<RefCell<Option<String>>>);

impl Clipboard for Board {
    fn text(&mut self) -> Option<String> {
        self.0.borrow().clone()
    }

    fn set_text(&mut self, text: &str) -> bool {
        *self.0.borrow_mut() = Some(text.into());
        true
    }

    fn has_text(&mut self) -> bool {
        self.0.borrow().is_some()
    }
}

fn with_board(value: &'static str, copied: Option<&str>) -> (Ui, Board) {
    let (mut ui, ..) = field(value);
    let board = Board(Rc::new(RefCell::new(copied.map(Into::into))));
    ui.set_clipboard(board.clone());
    (ui, board)
}

fn items(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().filter(|s| s.role == Role::MenuItem).map(|s| s.label).collect()
}

fn right_click(ui: &mut Ui, byte: usize, mac: bool) -> bool {
    let (x, y) = on(ui, byte);
    let opened = ui.open_edit_menu(x, y, mac);
    ui.frame(0.0);
    opened
}

fn select(ui: &mut Ui, selection: std::ops::Range<usize>) {
    ui.select_text(find_role(ui, Role::Input).id, selection);
    ui.frame(0.0);
}

fn choose(ui: &mut Ui, name: &str) {
    let id = find(ui, name).id;
    while ui.focused() != Some(id) {
        assert!(ui.press_key(Key::Down));
    }
    assert!(ui.press_key(Key::Enter));
    ui.frame(0.0);
}

#[test]
fn the_keys_cut_copy_and_paste_through_the_clipboard() {
    let (mut ui, board) = with_board("hello world", None);
    ui.cut();
    ui.copy();
    ui.paste();
    assert_eq!((text(&ui).as_str(), board.0.borrow().as_deref()), ("hello world", None), "nothing is selected and nothing copied");
    select(&mut ui, 0..5);
    ui.copy();
    assert_eq!((text(&ui).as_str(), board.0.borrow().as_deref()), ("hello world", Some("hello")));
    select(&mut ui, 5..11);
    ui.cut();
    assert_eq!((text(&ui).as_str(), board.0.borrow().as_deref()), ("hello", Some(" world")));
    ui.paste();
    ui.paste();
    ui.frame(0.0);
    assert_eq!(text(&ui), "hello world world");
}

#[test]
fn a_right_click_offers_only_what_can_be_used() {
    for (value, selected, copied, offered) in [
        ("hello world", Some(0..5), Some("x"), &["Cut", "Copy", "Paste", "Select all"][..]),
        ("hello world", Some(0..5), None, &["Cut", "Copy", "Select all"]),
        ("hello world", Some(0..11), Some("x"), &["Cut", "Copy", "Paste"]),
        ("hello world", None, Some("x"), &["Paste", "Select all"]),
        ("hello world", None, None, &["Select all"]),
        ("", None, Some("x"), &["Paste"]),
        ("", None, None, &[]),
    ] {
        let (mut ui, _) = with_board(value, copied);
        if let Some(selected) = selected.clone() {
            select(&mut ui, selected);
        }
        assert_eq!(right_click(&mut ui, 1, false), !offered.is_empty());
        assert_eq!((items(&ui), role(&ui, Role::Menu).is_some()), (offered.iter().map(|s| s.to_string()).collect(), !offered.is_empty()), "{value:?} {selected:?} {copied:?}");
    }
}

#[test]
fn choosing_does_it_closes_the_menu_and_leaves_the_keyboard_in_the_input() {
    for (name, left, selected, copied) in [
        ("Cut", " world", None, "hello"),
        ("Copy", "hello world", Some("hello"), "hello"),
        ("Paste", "x world", None, "x"),
        ("Select all", "hello world", Some("hello world"), "x"),
    ] {
        for by_pointer in [false, true] {
            let (mut ui, board) = with_board("hello world", Some("x"));
            select(&mut ui, 0..5);
            right_click(&mut ui, 1, false);
            if by_pointer { click(&mut ui, name) } else { choose(&mut ui, name) }
            assert_eq!((text(&ui).as_str(), ui.selected_text(), board.0.borrow().as_deref()), (left, selected, Some(copied)), "{name}");
            assert_eq!((role(&ui, Role::Menu), ui.focused()), (None, Some(find(&ui, "i").id)), "{name}");
            type_in(&mut ui, "y");
            assert!(text(&ui).contains('y'), "typing goes on in the input");
        }
    }
}

#[test]
fn escape_tab_and_a_press_outside_close_the_menu_and_change_nothing() {
    let ways: [fn(&mut Ui); 4] = [
        |ui| assert!(ui.dismiss()),
        |ui| ui.move_focus(false),
        |ui| assert!(ui.dismiss_at(390.0, 290.0)),
        |ui| assert!(ui.open_edit_menu(390.0, 290.0, false), "a right click there is used up as well"),
    ];
    for (i, close) in ways.into_iter().enumerate() {
        let (mut ui, board) = with_board("hello world", Some("x"));
        select(&mut ui, 0..5);
        right_click(&mut ui, 1, false);
        close(&mut ui);
        ui.frame(0.0);
        assert_eq!((role(&ui, Role::Menu), ui.focused(), ui.selected_text()), (None, Some(find(&ui, "i").id), Some("hello")), "way {i}");
        assert_eq!((text(&ui).as_str(), board.0.borrow().as_deref()), ("hello world", Some("x")));
        assert!(right_click(&mut ui, 1, false) && items(&ui).len() == 4, "it opens again");
    }
}

#[test]
fn a_right_click_outside_the_selection_selects_a_word_on_a_mac_and_moves_the_caret_elsewhere() {
    let caret = |ui: &mut Ui| {
        let id = find(ui, "i").id;
        ui.input_text(id).unwrap().selection
    };
    let (mut ui, _) = with_board("hello world", None);
    select(&mut ui, 6..11);
    right_click(&mut ui, 1, false);
    assert_eq!(caret(&mut ui), 1..1, "before the selection");
    for (mac, byte, wanted) in [
        (true, 7, 6..11),
        (false, 7, 7..7),
        (true, 1, 0..5),
        (false, 1, 0..5),
        (true, 5, 5..5),
        (true, 11, 11..11),
        (false, 11, 11..11),
    ] {
        let (mut ui, _) = with_board("hello world", Some("x"));
        select(&mut ui, 0..5);
        right_click(&mut ui, byte, mac);
        assert_eq!(caret(&mut ui), wanted, "mac {mac}, at {byte}");
    }
    let (mut ui, _) = with_board("hello world", Some("x"));
    select(&mut ui, 0..5);
    ui.set_focus(None, false);
    right_click(&mut ui, 1, false);
    assert_eq!(caret(&mut ui), 1..1, "a selection that is not shown is not kept");
    ui.dismiss();
    ui.frame(0.0);
    assert_eq!(ui.focused(), Some(find(&ui, "i").id), "the click gave the input the keyboard");
}

#[test]
fn a_right_click_keeps_the_syllable_that_was_composed() {
    let (mut ui, _) = with_board("", None);
    ui.compose("하", None);
    let (x, y) = on(&mut ui, 0);
    ui.open_edit_menu(x, y, false);
    assert!(!ui.is_composing(), "at once, so that the input method is told");
    ui.frame(0.0);
    assert_eq!(text(&ui), "하");
}

#[test]
fn a_right_click_on_anything_else_does_nothing() {
    let mut ui = screen(component(|_: &mut Cx| column((input("i", "hello"), menu("m", [item("a")]), dialog("d", "t").buttons(button("no")).on_dismiss(|| panic!("the dialog stays"))))));
    ui.set_clipboard(Board(Rc::new(RefCell::new(Some("x".into())))));
    let [behind, no] = ["i", "no"].map(|name| find(&ui, name).rect);
    for r in [behind, no, Rect { x: 395.0, y: 295.0, w: 0.0, h: 0.0 }] {
        assert!(!ui.open_edit_menu(r.x + 2.0, r.y + 2.0, false));
    }
    ui.frame(0.0);
    assert_eq!((role(&ui, Role::Menu), find(&ui, "no").id), (None, ui.focused().unwrap()));
    let mut ui = screen(column((input("i", "hello"), button("b"))));
    let (i, b) = (find(&ui, "i"), find(&ui, "b").rect);
    ui.set_focus(Some(i.id), false);
    assert!(!ui.open_edit_menu(b.x + 2.0, b.y + 2.0, false));
    assert_eq!(ui.focused(), Some(i.id), "a button under it does not get the keyboard");
}

#[test]
fn without_a_clipboard_only_select_all_is_offered() {
    let (mut ui, ..) = field("hello world");
    select(&mut ui, 0..5);
    right_click(&mut ui, 1, false);
    assert_eq!(items(&ui), ["Select all"]);
}

#[test]
fn a_right_click_is_no_part_of_a_double_click() {
    let (mut ui, _) = with_board("hello world", None);
    let (x, y) = on(&mut ui, 1);
    ui.place_caret(x, y, false, 1.0);
    right_click(&mut ui, 1, false);
    assert!(ui.dismiss());
    ui.frame(0.0);
    ui.place_caret(x, y, false, 1.2);
    assert_eq!(ui.selected_text(), None);
}

#[test]
fn a_right_click_takes_the_tooltip_of_the_input_away() {
    let mut ui = screen(input("i", "hello").tooltip("a name"));
    let r = find(&ui, "i").rect;
    let tip = |ui: &Ui| role(ui, Role::Tooltip).is_some();
    ui.pointer_moved(r.x + 20.0, r.y + 10.0);
    for now in [1.0, 2.0, 3.0] {
        ui.frame(now);
    }
    assert!(tip(&ui));
    assert!(ui.open_edit_menu(r.x + 20.0, r.y + 10.0, false));
    for now in [3.1, 4.0, 5.0] {
        ui.frame(now);
    }
    assert!(!tip(&ui) && role(&ui, Role::Menu).is_some());
}

#[test]
fn a_right_click_never_opens_a_second_menu() {
    let menus = |ui: &Ui| ui.semantics().into_iter().filter(|s| s.role == Role::Menu).count();
    let (mut ui, _) = with_board("hello", None);
    let (x, y) = on(&mut ui, 1);
    assert!(ui.open_edit_menu(x, y, false));
    assert!(ui.open_edit_menu(390.0, 290.0, false), "before the menu is drawn for the first time");
    ui.frame(0.0);
    assert_eq!(menus(&ui), 0);

    let mut ui = screen(column((input("i", "hello"), input("j", "world"))).gap(150.0));
    let i = find(&ui, "i").rect;
    ui.open_edit_menu(i.x + 20.0, i.y + 10.0, false);
    ui.frame(0.0);
    let j = find(&ui, "j");
    ui.set_focus(Some(j.id), false);
    ui.frame(0.0);
    assert_eq!(menus(&ui), 1, "assistive technology moved the keyboard away from it");
    assert!(ui.open_edit_menu(j.rect.x + 20.0, j.rect.y + 10.0, false));
    ui.frame(0.0);
    assert_eq!(menus(&ui), 0);
}

#[test]
fn presses_that_come_before_the_next_frame_find_the_menu_as_it_is() {
    for reduced in [false, true] {
        for drawn in [false, true] {
            let (mut ui, _) = with_board("hello", None);
            ui.set_reduced_motion(reduced);
            let (x, y) = on(&mut ui, 1);
            ui.open_edit_menu(x, y, false);
            if drawn {
                ui.frame(0.0);
            }
            assert!(ui.dismiss_at(390.0, 290.0));
            assert!(!ui.dismiss_at(390.0, 290.0) && !ui.dismiss(), "it is closed already");
            assert!(ui.open_edit_menu(x, y, false));
            ui.frame(0.0);
            assert_eq!(items(&ui), ["Select all"]);
        }
    }
}

#[test]
fn a_right_click_beside_an_open_dropdown_menu_closes_it() {
    let mut ui = screen(column((menu("m", [item("a")]), input("i", "hello"))).gap(150.0));
    click(&mut ui, "m");
    assert_eq!(items(&ui), ["a"]);
    assert!(right_click(&mut ui, 1, false), "the press is used up");
    assert_eq!(role(&ui, Role::Menu), None);
}

#[test]
fn the_menu_speaks_the_language_the_app_chose() {
    let names = |words: EditWords| {
        let (mut ui, _) = with_board("hello world", Some("x"));
        ui.set_edit_words(words);
        select(&mut ui, 0..5);
        right_click(&mut ui, 1, false);
        items(&ui)
    };
    assert_eq!(names(EditWords::korean()), ["잘라내기", "복사", "붙여넣기", "모두 선택"]);
    assert_eq!(names(EditWords { cut: "Ausschneiden".into(), ..EditWords::default() }), ["Ausschneiden", "Copy", "Paste", "Select all"]);
}

const EDGE: kui_core::Color = RED;

fn placed(top: f32) -> Ui {
    let theme = Theme { border: EDGE, ..Theme::light() };
    let mut ui = screen(themed(theme, column((boxed(kui_core::Color::WHITE, 10.0, top), input("i", "hello").width(400.0)))));
    ui.set_clipboard(Board(Rc::new(RefCell::new(Some("x".into())))));
    ui
}

#[test]
fn the_menu_opens_at_the_pointer_and_stays_in_the_window() {
    let size = [190.0, 82.0];
    for (top, x, y, at) in [
        (8.0, 30.0, 20.0, [30.0, 20.0]),
        (8.0, 380.0, 20.0, [202.0, 20.0]),
        (240.0, 250.0, 250.0, [202.0, 250.0 - size[1]]),
    ] {
        let mut ui = placed(top);
        assert!(ui.open_edit_menu(x, y, false));
        let mut now = 0.0;
        let shots = film(&mut ui, &mut now, EDGE);
        let end = *shots.last().unwrap();
        assert_eq!(end, [at[0], at[1], size[0], size[1], 1.0], "at {x}, {y}");
        let ways = |i: usize| shots.iter().filter(|s| s[i] > shots[0][i] + 1.0 && s[i] < end[i] - 1.0).count();
        assert!(shots[0][3] < 40.0 && ways(2) >= 4 && ways(3) >= 4, "it grows over many frames: {shots:?}");
        for s in &shots {
            assert!(s[0] - 1.0 <= x && x <= s[0] + s[2] + 1.0 && s[1] - 1.0 <= y && y <= s[1] + s[3] + 1.0, "it grows from the pointer: {s:?}");
        }
        ui.dismiss();
        assert!(film(&mut ui, &mut now, EDGE).iter().filter(|s| s[4] > 0.1 && s[4] < 0.9).count() >= 2, "it fades out");
        assert!(drawn(&mut ui, now, EDGE).is_empty() && !ui.needs_frame());
    }
    let mut ui = placed(8.0);
    ui.resize(400.0, 130.0, 2.0);
    ui.frame(0.0);
    ui.open_edit_menu(30.0, 40.0, false);
    ui.frame(0.0);
    let r = role(&ui, Role::Menu).unwrap().rect;
    assert_eq!((r.y, r.h), (40.0, 82.0), "it is no shorter than it has to be");
}

#[test]
fn the_input_looks_focused_and_shows_its_selection_while_its_menu_is_open() {
    let (mut ui, _) = with_board("hello world", None);
    select(&mut ui, 0..5);
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    let accent = |ui: &mut Ui, now: f64| {
        let r = find_role(ui, Role::Input).rect;
        let seen = drawn(ui, now, Theme::light().accent);
        seen.into_iter().filter(|q| q[1] < r.y + r.h && q[3] > 20.0).collect::<Vec<_>>()
    };
    let before = accent(&mut ui, now);
    assert!(before.len() >= 2, "the outline and the selection: {before:?}");
    right_click(&mut ui, 1, false);
    film(&mut ui, &mut now, RED);
    assert!(role(&ui, Role::Menu).is_some());
    assert_eq!(accent(&mut ui, now), before);
}

#[test]
fn an_input_that_goes_away_takes_its_menu_along() {
    let (mut ui, shown, _) = with_state(true, |shown| column((shown.then(|| input("i", "hello")), button("b"))).into_element());
    right_click(&mut ui, 1, false);
    assert!(role(&ui, Role::Menu).is_some());
    shown.set(false);
    ui.frame(0.0);
    assert_eq!((role(&ui, Role::Menu), ui.focused(), ui.dismiss()), (None, None, false));
}

#[test]
fn the_menu_stays_open_while_the_app_draws_again() {
    let (mut ui, other, _) = with_state(0u32, |other| column((input("i", "hello"), button(format!("b{other}")))).into_element());
    ui.set_clipboard(Board(Rc::new(RefCell::new(Some("x".into())))));
    right_click(&mut ui, 1, false);
    other.set(1);
    ui.frame(0.0);
    assert_eq!((find(&ui, "b1").role, items(&ui)), (Role::Button, vec!["Paste".to_string(), "Select all".to_string()]));
    choose(&mut ui, "Select all");
    assert_eq!(ui.selected_text(), Some("hello"));
}
