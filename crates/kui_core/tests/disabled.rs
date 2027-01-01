mod screen;



use kui_core::{Boundary, Color, Cursor, Cx, Edit, Editing, Element, Key, NodeId, Role, State, Theme, Ui, View, button, checkbox, column, component, input, item, menu, row, switch, tab, tabs, text, themed};
use screen::*;

fn control(name: &'static str, disabled: bool, heard: &Heard<&'static str>) -> Element {
    let h = heard.clone();
    let says = move || h.borrow_mut().push(name);
    match name {
        "main" => button(name).disabled(disabled).tooltip("why").on_click(says).into_element(),
        "secondary" => button(name).secondary().disabled(disabled).tooltip("why").on_click(says).into_element(),
        "danger" => button(name).danger().disabled(disabled).tooltip("why").on_click(says).into_element(),
        "checkbox" => checkbox(name, false).disabled(disabled).tooltip("why").on_change(move |_| says()).into_element(),
        "switch" => switch(name, false).disabled(disabled).tooltip("why").on_change(move |_| says()).into_element(),
        "input" => {
            let typed = says.clone();
            input(name, "text").disabled(disabled).tooltip("why").on_change(move |_| typed()).on_submit(says).into_element()
        }
        other => panic!("no control called {other}"),
    }
}

const CONTROLS: [&str; 6] = ["main", "secondary", "danger", "checkbox", "switch", "input"];
const PRESSED: [&str; 5] = ["main", "secondary", "danger", "checkbox", "switch"];

fn between(name: &'static str, disabled: bool) -> (Ui, State<bool>, Heard<&'static str>) {
    let heard = Heard::default();
    let h = heard.clone();
    let (ui, state, _) = with_state(disabled, move |disabled| column((button("before"), control(name, disabled, &h), button("after"))).gap(20.0).padding(20.0).into_element());
    (ui, state, heard)
}

fn use_in_every_way(ui: &mut Ui, name: &str) {
    let (id, r) = (find(ui, name).id, find(ui, name).rect);
    click_at(ui, 0.0, r.x + 5.0, r.y + r.h / 2.0);
    let mut now = 0.0;
    let (x, y) = drag(ui, &mut now, (r.x + r.w - 30.0, r.y + r.h / 2.0), &[8.0, 9.0]);
    assert!(!ui.is_dragging(), "{name}");
    assert_eq!(ui.pointer_released(x, y), None, "{name}");
    ui.activate(id);
    ui.press(id);
    ui.submit(id);
    ui.set_text(id, "other".into());
    ui.frame(now);
}

#[test]
fn nothing_a_person_does_to_a_disabled_control_is_heard() {
    for name in CONTROLS {
        let (mut ui, _, heard) = between(name, true);
        let before = find(&ui, name);
        use_in_every_way(&mut ui, name);
        assert_eq!((heard.borrow().len(), find(&ui, name)), (0, before), "{name}");
        assert_eq!(ui.focused(), None, "{name} does not take the keyboard either");
    }
}

fn picture(ui: &mut Ui, now: f64) -> Vec<([f32; 4], [f32; 4])> {
    ui.frame(now).quads.iter().map(|q| (q.rect, q.color)).collect()
}

fn at_rest(ui: &mut Ui, now: &mut f64) -> Vec<([f32; 4], [f32; 4])> {
    film_of(ui, now, |ui, now| _ = ui.frame(now));
    picture(ui, *now)
}

fn hover(ui: &mut Ui, label: &str) {
    let r = find(ui, label).rect;
    ui.pointer_moved(r.x + 10.0, r.y + r.h / 2.0);
}

#[test]
fn a_disabled_control_does_not_react_to_the_pointer_but_shows_its_tooltip() {
    for name in CONTROLS {
        let (mut ui, state, _) = between(name, true);
        ui.set_reduced_motion(true);
        let before = picture(&mut ui, 0.0);
        hover(&mut ui, name);
        assert_eq!(ui.cursor(), Cursor::Default, "{name}");
        assert_eq!(picture(&mut ui, 0.1), before, "{name} under the pointer");
        assert!(role(&ui, Role::Tooltip).is_none());
        ui.frame(0.6);
        assert_eq!(find_role(&ui, Role::Tooltip).label, "why", "{name}");
        let r = find(&ui, name).rect;
        ui.pointer_pressed(r.x + 10.0, r.y + r.h / 2.0);
        assert_eq!(picture(&mut ui, 0.7), before, "{name} while it is pressed");
        ui.pointer_released(r.x + 10.0, r.y + r.h / 2.0);
        state.set(false);
        ui.frame(0.8);
        assert_ne!(ui.cursor(), Cursor::Default, "{name} once it can be used");
    }
}

#[test]
fn a_pointer_that_comes_over_a_disabled_control_moves_nothing() {
    for name in CONTROLS {
        let (mut ui, ..) = between(name, true);
        film_of(&mut ui, &mut 0.0, |ui, now| ui.frame(now).quads.len());
        hover(&mut ui, name);
        ui.frame(10.0);
        assert!(!ui.needs_frame(), "{name}");
    }
}

fn focused(ui: &Ui) -> Option<String> {
    let id = ui.focused()?;
    ui.semantics().into_iter().find(|s| s.id == id).map(|s| s.label)
}

fn stops(ui: &mut Ui, backwards: bool) -> Vec<String> {
    let mut stops = Vec::new();
    loop {
        ui.move_focus(backwards);
        ui.frame(0.0);
        let at = focused(ui).expect("something takes the keyboard");
        if stops.first() == Some(&at) {
            return stops;
        }
        stops.push(at);
    }
}

#[test]
fn tab_passes_over_what_is_disabled() {
    for name in CONTROLS {
        for backwards in [false, true] {
            let (mut ui, ..) = between(name, true);
            let mut ends = vec!["before", "after"];
            let mut all = vec!["before", name, "after"];
            if backwards {
                ends.reverse();
                all.reverse();
            }
            assert_eq!(stops(&mut ui, backwards), ends, "{name}");
            let (mut ui, ..) = between(name, false);
            assert_eq!(stops(&mut ui, backwards), all, "{name}");
        }
    }
}

#[test]
fn a_control_that_becomes_disabled_keeps_the_keyboard_and_works_again_at_once() {
    for name in CONTROLS {
        for backwards in [false, true] {
            let (mut ui, state, heard) = between(name, false);
            let id = find(&ui, name).id;
            ui.set_focus(Some(id), true);
            ui.frame(0.0);
            ui.take_focus_move();
            state.set(true);
            ui.frame(0.0);
            assert_eq!((ui.focused(), ui.take_focus_move()), (Some(id), None), "{name}");
            ui.press_key(Key::Enter);
            ui.press_key(Key::Space);
            ui.submit(id);
            assert!(heard.borrow().is_empty(), "{name}");
            ui.set_focus(None, false);
            ui.set_focus(Some(id), true);
            assert_eq!(ui.focused(), Some(id), "{name} gets it back with the window");
            state.set(false);
            ui.frame(0.0);
            ui.press_key(Key::Space);
            ui.submit(id);
            assert_eq!(heard.borrow().as_slice(), [name], "{name}");
            state.set(true);
            ui.frame(0.0);
            ui.move_focus(backwards);
            assert_eq!(focused(&ui).as_deref(), Some(if backwards { "before" } else { "after" }), "{name}");
        }
    }
}

#[test]
fn a_button_that_disables_itself_keeps_the_keyboard() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let sent = cx.state(|| 0);
        row((button("send").disabled(sent.get() == 1).on_click(move || sent.update(|n| *n += 1)), text(format!("sent {}", sent.get())), button("next")))
    }));
    ui.move_focus(false);
    for _ in 0..3 {
        ui.press_key(Key::Enter);
        ui.frame(0.0);
        assert_eq!(focused(&ui).as_deref(), Some("send"));
    }
    find(&ui, "sent 1");
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("next"));
}

#[test]
fn a_panel_with_only_disabled_controls_takes_the_keyboard_itself() {
    let (mut ui, state, _) = with_state(true, |disabled| tabs("t", ["a", "b"], 0, move |_| button("in").disabled(disabled)).into_element());
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(find_role(&ui, Role::Tab).id));
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(find_role(&ui, Role::TabPanel).id));
    state.set(false);
    ui.frame(0.0);
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("in"));
}

#[test]
fn assistive_technology_is_told_what_is_disabled() {
    for name in CONTROLS {
        for disabled in [false, true] {
            let (ui, ..) = between(name, disabled);
            let s = find(&ui, name);
            assert_eq!((s.disabled, s.stop, s.read_only), (disabled, !disabled, false), "{name}");
            assert!(!find(&ui, "before").disabled);
        }
    }
}

fn some_tabs(off: [bool; 3], first: usize) -> (Ui, State<[bool; 3]>, Heard<usize>) {
    let heard = Heard::default();
    let h = heard.clone();
    let (ui, state, _) = with_state(off, move |off| {
        let h = h.clone();
        component(move |cx: &mut Cx| {
            let (chosen, h) = (cx.state(|| first), h.clone());
            let names = ["a", "b", "c"].into_iter().zip(off).map(|(name, off)| tab(name).disabled(off));
            let list = tabs("list", names, chosen.get(), |i| text(format!("in {i}"))).on_change(move |i| {
                h.borrow_mut().push(i);
                chosen.set(i);
            });
            column((button("before"), list, button("after"))).gap(10.0)
        })
        .into_element()
    });
    (ui, state, heard)
}

fn press(ui: &mut Ui, key: Key) -> bool {
    let used = ui.press_key(key);
    ui.frame(0.0);
    used
}

fn is_shown(ui: &Ui, text: &str) -> bool {
    ui.semantics().iter().any(|s| s.label == text)
}

#[test]
fn the_arrows_reach_a_disabled_tab_without_choosing_it() {
    let (mut ui, state, heard) = some_tabs([false, true, false], 0);
    ui.set_focus(Some(find(&ui, "a").id), true);
    press(&mut ui, Key::Right);
    ui.set_focus(ui.focused(), true);
    assert_eq!(focused(&ui).as_deref(), Some("b"), "the platform confirms where the keyboard went");
    press(&mut ui, Key::Left);
    for (key, at, chosen) in [(Key::Right, "b", 0), (Key::Left, "a", 0), (Key::Right, "b", 0), (Key::Enter, "b", 0), (Key::Space, "b", 0), (Key::Right, "c", 2), (Key::Left, "b", 2), (Key::End, "c", 2), (Key::Left, "b", 2), (Key::Home, "a", 0)] {
        ui.take_focus_move();
        assert!(press(&mut ui, key));
        assert_eq!(focused(&ui).as_deref(), Some(at), "{key:?}");
        assert!(is_shown(&ui, &format!("in {chosen}")), "{key:?}");
        assert!(key == Key::Enter || key == Key::Space || ui.take_focus_move() == Some(ui.focused()), "the platform hears that it went to {at}");
        let stops: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Tab && s.stop).map(|s| s.label).collect();
        assert_eq!(stops, [at], "where the keyboard is when it comes back");
    }
    assert_eq!(*heard.borrow(), [2, 0]);
    press(&mut ui, Key::Right);
    state.set([false; 3]);
    ui.frame(0.0);
    assert_eq!(focused(&ui).as_deref(), Some("b"));
    press(&mut ui, Key::Enter);
    assert_eq!((heard.borrow().as_slice(), is_shown(&ui, "in 1")), ([2, 0, 1].as_slice(), true));
}

#[test]
fn the_keyboard_leaves_a_disabled_tab_for_what_is_around_the_tabs_and_comes_back_to_the_chosen_one() {
    for (backwards, next) in [(false, "0"), (true, "before")] {
        let (mut ui, ..) = some_tabs([false, true, false], 0);
        ui.set_focus(Some(find(&ui, "a").id), true);
        press(&mut ui, Key::Right);
        ui.move_focus(backwards);
        let at = if next == "0" { find_role(&ui, Role::TabPanel).id } else { find(&ui, next).id };
        assert_eq!(ui.focused(), Some(at));
        ui.move_focus(!backwards);
        assert_eq!(ui.focused(), Some(ui.semantics().iter().find(|s| s.role == Role::Tab).unwrap().id));
    }
}

#[test]
fn a_press_on_a_disabled_tab_does_nothing() {
    let (mut ui, _, heard) = some_tabs([false, true, false], 0);
    let before = find(&ui, "b");
    assert!(before.disabled && !find(&ui, "c").disabled);
    click(&mut ui, "b");
    ui.press(before.id);
    ui.activate(before.id);
    ui.frame(0.0);
    assert_eq!((heard.borrow().len(), ui.cursor(), ui.focused()), (0, Cursor::Default, None));
    hover(&mut ui, "c");
    assert_eq!(ui.cursor(), Cursor::Pointer);
}

#[test]
fn a_dragged_marker_passes_over_a_disabled_tab() {
    for (from, name, by, ends) in [(0, "a", 1.0, [0, 2]), (2, "c", -1.0, [0, 2])] {
        for share in 1..20 {
            let (mut ui, _, heard) = some_tabs([false, true, false], from);
            let (start, far) = (find(&ui, name).rect, find(&ui, "c").rect.x - find(&ui, "a").rect.x);
            let mut now = 0.0;
            let (x, y) = drag(&mut ui, &mut now, (start.x + start.w / 2.0, start.y + 10.0), &[by * far * share as f32 / 20.0]);
            ui.pointer_released(x, y);
            ui.frame(now);
            let went = heard.borrow().first().copied();
            assert!(went.is_none_or(|to| ends.contains(&to) && to != from), "{share} of 20 from {name}: {went:?}");
            assert!(is_shown(&ui, &format!("in {}", went.unwrap_or(from))));
        }
    }
    let (mut ui, _, heard) = some_tabs([false, true, true], 0);
    let (start, mut now) = (find(&ui, "a").rect, 0.0);
    let (x, y) = drag(&mut ui, &mut now, (start.x + start.w / 2.0, start.y + 10.0), &[30.0, 40.0, 50.0]);
    ui.pointer_released(x, y);
    assert!(heard.borrow().is_empty(), "there is nowhere else to go");
}

#[test]
fn a_chosen_tab_that_is_disabled_shows_its_content_and_holds_its_marker() {
    let (mut ui, _, heard) = some_tabs([true, false, false], 0);
    assert!(is_shown(&ui, "in 0") && find(&ui, "a").on == Some(true));
    let (start, mut now) = (find(&ui, "a").rect, 0.0);
    let (x, y) = drag(&mut ui, &mut now, (start.x + start.w / 2.0, start.y + 10.0), &[30.0, 40.0]);
    assert!(!ui.is_dragging());
    ui.pointer_released(x, y);
    ui.move_focus(false);
    ui.move_focus(false);
    assert_eq!(focused(&ui).as_deref(), Some("a"), "the list of tabs is still a stop");
    press(&mut ui, Key::Right);
    assert_eq!((focused(&ui).as_deref(), heard.borrow().as_slice()), (Some("b"), [1].as_slice()));
    press(&mut ui, Key::Left);
    assert_eq!((focused(&ui).as_deref(), heard.borrow().as_slice()), (Some("a"), [1].as_slice()));
}

#[test]
fn a_drag_ends_when_its_control_becomes_disabled() {
    let (mut ui, state, heard) = some_tabs([false; 3], 0);
    let (start, mut now) = (find(&ui, "a").rect, 0.0);
    let (x, y) = drag(&mut ui, &mut now, (start.x + start.w / 2.0, start.y + 10.0), &[30.0, 40.0]);
    assert!(ui.is_dragging());
    state.set([false, true, false]);
    ui.frame(now);
    assert!(ui.is_dragging(), "another tab was disabled");
    state.set([true, false, false]);
    ui.frame(now);
    assert!(!ui.is_dragging());
    ui.pointer_released(x, y);
    assert!(heard.borrow().is_empty() && is_shown(&ui, "in 0"));

    let (mut ui, state, heard) = between("switch", false);
    let r = find(&ui, "switch").rect;
    let (x, y) = drag(&mut ui, &mut now, (r.x + r.w - 30.0, r.y + r.h / 2.0), &[8.0, 9.0]);
    assert!(ui.is_dragging());
    state.set(true);
    ui.frame(now);
    assert!(!ui.is_dragging());
    ui.pointer_released(x, y);
    assert!(heard.borrow().is_empty() && find(&ui, "switch").on == Some(false));
    assert_eq!(at_rest(&mut ui, &mut now), at_rest(&mut between("switch", true).0, &mut 0.0), "the knob goes back");
}

#[test]
fn a_drag_of_the_tabs_ends_when_the_app_chooses_one_that_is_disabled() {
    for (chosen, goes_on) in [(1, false), (2, true)] {
        let heard = Heard::default();
        let h = heard.clone();
        let (mut ui, state, _) = with_state(0, move |chosen| {
            let h = h.clone();
            let names = [tab("a"), tab("b").disabled(true), tab("c")];
            tabs("list", names, chosen, |i| text(format!("in {i}"))).on_change(move |i| h.borrow_mut().push(i)).into_element()
        });
        let (start, end, mut now) = (find(&ui, "a").rect, find(&ui, "c").rect, 0.0);
        let (x, y) = drag(&mut ui, &mut now, (start.x + start.w / 2.0, start.y + 10.0), &[10.0, end.x - start.x - 10.0]);
        assert!(ui.is_dragging());
        state.set(chosen);
        ui.frame(now);
        assert_eq!(ui.is_dragging(), goes_on, "{chosen} is chosen");
        assert_eq!(ui.pointer_released(x, y), None, "it was no click");
        ui.frame(now);
        assert!(heard.borrow().is_empty() && is_shown(&ui, &format!("in {chosen}")), "{chosen} is chosen: {:?}", heard.borrow());
        let on_it = find(&ui, ["a", "b", "c"][chosen]).rect;
        assert!(at_rest(&mut ui, &mut now).iter().any(|(rect, _)| (rect[0] - on_it.x).abs() < 0.01 && (rect[2] - on_it.w).abs() < 0.01), "the marker goes to {chosen}");
    }
}

#[test]
fn a_press_ends_when_its_control_becomes_disabled() {
    for name in PRESSED {
        let (mut ui, state, _) = between(name, false);
        let r = find(&ui, name).rect;
        ui.pointer_pressed(r.x + 10.0, r.y + 10.0);
        state.set(true);
        ui.frame(0.0);
        state.set(false);
        ui.frame(0.0);
        assert_eq!(ui.pointer_released(r.x + 10.0, r.y + 10.0), None, "{name}");
    }
}

fn open_menu() -> (Ui, Heard<&'static str>) {
    let heard = Heard::default();
    let h = heard.clone();
    let mut ui = screen(component(move |_: &mut Cx| {
        let line = |name: &'static str| {
            let h = h.clone();
            item(name).shortcut("x").disabled(name == "b").on_choose(move || h.borrow_mut().push(name))
        };
        column(menu("more", [line("a"), line("b"), line("c")]))
    }));
    ui.set_focus(Some(find(&ui, "more").id), true);
    press(&mut ui, Key::Enter);
    (ui, heard)
}

fn at_item(ui: &Ui) -> Option<String> {
    focused(ui).map(|label| label.replace(" x", ""))
}

fn item_called(ui: &Ui, name: &str) -> NodeId {
    ui.semantics().into_iter().find(|s| s.role == Role::MenuItem && s.label.starts_with(name)).expect("an item").id
}

#[test]
fn the_arrows_reach_a_disabled_menu_item_which_cannot_be_chosen() {
    let (mut ui, heard) = open_menu();
    for (key, at) in [(Key::Down, "b"), (Key::Enter, "b"), (Key::Space, "b"), (Key::Down, "c"), (Key::Up, "b")] {
        assert!(press(&mut ui, key));
        assert_eq!(at_item(&ui).as_deref(), Some(at), "{key:?}");
        assert!(role(&ui, Role::Menu).is_some(), "{key:?} leaves the menu open");
    }
    let id = item_called(&ui, "b");
    assert!(ui.semantics().iter().filter(|s| s.role == Role::MenuItem).all(|s| s.disabled == (s.id == id)));
    let r = ui.semantics().into_iter().find(|s| s.id == id).unwrap().rect;
    assert!(!ui.dismiss_at(r.x + 10.0, r.y + 10.0));
    click_at(&mut ui, 0.0, r.x + 10.0, r.y + 10.0);
    assert_eq!(ui.cursor(), Cursor::Default);
    ui.press(id);
    ui.activate(id);
    ui.frame(0.0);
    assert!(heard.borrow().is_empty() && role(&ui, Role::Menu).is_some());
    press(&mut ui, Key::Down);
    press(&mut ui, Key::Enter);
    assert_eq!((heard.borrow().as_slice(), role(&ui, Role::Menu).is_some()), (["c"].as_slice(), false));
}

#[test]
fn plain_names_of_every_kind_still_make_tabs() {
    let owned = vec![String::from("a"), String::from("b")];
    for list in [
        tabs("t", ["a", "b"], 0, |_| "in").into_element(),
        tabs("t", &owned, 0, |_| "in").into_element(),
        tabs("t", owned.clone(), 0, |_| "in").into_element(),
        tabs("t", owned.iter().map(String::as_str), 0, |_| "in").into_element(),
        tabs("t", ['a', 'b'], 0, |_| "in").into_element(),
        tabs("t", [tab("a"), "b".into()], 0, |_| "in").into_element(),
    ] {
        let ui = screen(list);
        let names: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Tab).map(|s| (s.label, s.disabled)).collect();
        assert_eq!(names, [("a".into(), false), ("b".into(), false)]);
    }
}

const ADDRESS: &str = "one two";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Access {
    Free,
    ReadOnly,
    Disabled,
}

fn address(access: Access, handled: bool) -> (Ui, State<Access>, Heard<String>, Board) {
    let heard = Heard::default();
    let h = heard.clone();
    let (mut ui, state, _) = with_state(access, move |access| {
        let h = h.clone();
        component(move |cx: &mut Cx| {
            let (text, h, sent) = (cx.state(|| ADDRESS.to_string()), h.clone(), h.clone());
            let field = input("address", if handled { text.get() } else { ADDRESS.into() })
                .read_only(access == Access::ReadOnly)
                .disabled(access == Access::Disabled)
                .on_submit(move || sent.borrow_mut().push("sent".into()));
            let field = if handled {
                field.on_change(move |new| {
                    h.borrow_mut().push(new.clone());
                    text.set(new);
                })
            } else {
                field
            };
            column((field, button("after"))).gap(10.0).padding(20.0)
        })
        .into_element()
    });
    let board = Board::with("pasted");
    ui.set_clipboard(board.clone());
    (ui, state, heard, board)
}

const WRITES: [fn(&mut Ui, NodeId); 14] = [
    |ui, _| _ = ui.edit(Edit::Insert("x".into())),
    |ui, _| _ = ui.edit(Edit::Paste("x".into())),
    |ui, _| _ = ui.edit(Edit::Cut),
    |ui, _| _ = ui.edit(Edit::DeleteBack(Boundary::Character)),
    |ui, _| _ = ui.edit(Edit::DeleteForward(Boundary::Word)),
    |ui, _| _ = ui.edit(Edit::Undo),
    |ui, _| _ = ui.edit(Edit::Redo),
    |ui, _| ui.compose("하", Some(3)),
    |ui, _| ui.commit("하"),
    |ui, _| ui.cut(),
    |ui, _| ui.paste(),
    |ui, id| ui.set_text(id, "x".into()),
    |ui, id| ui.set_editing(id, Editing { text: "x".into(), selection: 0..1, composing: None, scroll: 0.0 }),
    |ui, id| ui.set_editing(id, Editing { text: "one 하two".into(), selection: 7..7, composing: Some(4..7), scroll: 0.0 }),
];

#[test]
fn nothing_writes_into_an_input_that_is_disabled_or_read_only() {
    for access in [Access::ReadOnly, Access::Disabled] {
        for handled in [true, false] {
            for (i, write) in WRITES.iter().enumerate() {
                let (mut ui, state, heard, _) = address(Access::Free, handled);
                let id = find(&ui, "address").id;
                ui.set_focus(Some(id), true);
                ui.edit(Edit::Right { to: Boundary::Line, select: false });
                ui.edit(Edit::Insert("!".into()));
                ui.edit(Edit::Undo);
                ui.select_text(id, 0..3);
                heard.borrow_mut().clear();
                state.set(access);
                ui.frame(0.0);
                write(&mut ui, id);
                ui.frame(0.0);
                let now = ui.input_text(id).unwrap();
                assert_eq!((now.text.as_str(), heard.borrow().len(), ui.is_composing()), (ADDRESS, 0, false), "write {i}, {access:?}");
                state.set(Access::Free);
                ui.frame(0.0);
                ui.edit(Edit::Redo);
                assert_eq!(ui.input_text(id).unwrap().text, "one two!", "write {i}, {access:?} leaves what can be undone alone");
            }
        }
    }
}

#[test]
fn a_read_only_input_can_be_reached_selected_and_copied() {
    let (mut ui, _, heard, board) = address(Access::ReadOnly, true);
    let seen = find(&ui, "address");
    assert!(seen.read_only && !seen.disabled && seen.stop);
    ui.move_focus(false);
    assert_eq!((ui.focused(), ui.selected_text()), (Some(seen.id), Some(ADDRESS)), "Tab selects it all");
    ui.edit(Edit::Left { to: Boundary::Line, select: false });
    ui.edit(Edit::Right { to: Boundary::Word, select: true });
    ui.copy();
    assert_eq!(board.copied().as_deref(), Some("one"));
    let (r, mut xs) = (seen.rect, vec![]);
    for character in ui.input_text(seen.id).unwrap().characters {
        xs.push(ui.input_text(seen.id).unwrap().left + character.x);
    }
    assert_eq!(xs[0], r.x, "the text starts where the line below it does");
    assert!(ui.place_caret(xs[4] + 0.5, r.y + 10.0, false, 0.0));
    ui.select_to(r.x + r.w);
    ui.copy();
    assert_eq!(board.copied().as_deref(), Some("two"));
    ui.place_caret(xs[1], r.y + 10.0, false, 5.0);
    ui.place_caret(xs[1], r.y + 10.0, false, 5.1);
    assert_eq!(ui.selected_text(), Some("one"), "a double click");
    assert!(ui.is_in_input() && !ui.accepts_text(), "no input method is asked for it");
    hover(&mut ui, "address");
    assert_eq!(ui.cursor(), Cursor::Text);
    ui.submit(seen.id);
    assert_eq!(*heard.borrow(), ["sent"], "Enter still does what it does");
}

#[test]
fn a_disabled_input_takes_no_press_and_gives_nothing_away() {
    let (mut ui, state, _, board) = address(Access::Disabled, true);
    let r = find(&ui, "address").rect;
    assert!(!ui.place_caret(r.x + 20.0, r.y + 10.0, false, 0.0) && !ui.open_edit_menu(r.x + 20.0, r.y + 10.0, true));
    assert_eq!((ui.focused(), role(&ui, Role::Menu)), (None, None));
    state.set(Access::Free);
    ui.frame(0.0);
    let id = find(&ui, "address").id;
    ui.set_focus(Some(id), true);
    ui.edit(Edit::SelectAll);
    assert!(ui.is_in_input() && ui.accepts_text());
    state.set(Access::Disabled);
    ui.frame(0.0);
    ui.copy();
    assert_eq!((board.copied().as_deref(), ui.is_in_input(), ui.accepts_text()), (Some("pasted"), false, false));
    ui.select_to(r.x);
    assert!(!ui.edit(Edit::Left { to: Boundary::Line, select: false }));
    ui.select_text(id, 1..2);
    ui.set_editing(id, Editing { text: ADDRESS.into(), selection: 1..2, composing: None, scroll: 0.0 });
    assert_eq!(ui.input_text(id).unwrap().selection, 0..7);
    let shown = ui.frame(0.0).quads.iter().filter(|q| q.color[..3] == Theme::light().accent.0[..3] && q.rect[3] == 21.0).count();
    assert_eq!(shown, 0, "nor is the selection shown");
}

#[test]
fn a_syllable_is_finished_when_its_input_cannot_be_written_in_any_more() {
    for access in [Access::ReadOnly, Access::Disabled] {
        let (mut ui, state, heard, _) = address(Access::Free, true);
        ui.set_focus(Some(find(&ui, "address").id), true);
        ui.edit(Edit::Right { to: Boundary::Line, select: false });
        ui.compose("하", Some(3));
        ui.frame(0.0);
        assert!(ui.is_composing());
        state.set(access);
        ui.frame(0.0);
        assert!(!ui.is_composing(), "{access:?}");
        ui.compose("한", Some(3));
        ui.commit("한");
        ui.frame(0.0);
        assert_eq!((find(&ui, "address").value.as_str(), heard.borrow().as_slice()), ("one two하", ["one two하".to_string()].as_slice()), "{access:?}");
    }
}

fn menu_items(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().filter(|s| s.role == Role::MenuItem).map(|s| s.label).collect()
}

#[test]
fn the_menu_of_a_read_only_input_only_offers_what_reads() {
    for mac in [false, true] {
        let (mut ui, state, _, board) = address(Access::ReadOnly, true);
        let (r, id) = (find(&ui, "address").rect, find(&ui, "address").id);
        ui.select_text(id, 0..3);
        ui.set_focus(Some(id), false);
        assert!(ui.open_edit_menu(r.x + 3.0, r.y + 10.0, mac));
        ui.frame(0.0);
        assert_eq!(menu_items(&ui).len(), 2, "{:?}", menu_items(&ui));
        press(&mut ui, Key::Enter);
        assert_eq!(board.copied().as_deref(), Some("one"));
        ui.open_edit_menu(r.x + 3.0, r.y + 10.0, mac);
        ui.frame(0.0);
        press(&mut ui, Key::End);
        press(&mut ui, Key::Enter);
        assert_eq!(ui.selected_text(), Some(ADDRESS));
        ui.select_text(id, 0..3);
        ui.open_edit_menu(r.x + 3.0, r.y + 10.0, mac);
        ui.frame(0.0);
        state.set(Access::Disabled);
        ui.frame(0.0);
        ui.frame(0.0);
        assert_eq!((menu_items(&ui).len(), ui.focused()), (0, Some(id)), "the menu goes when the input is disabled");
    }
}

#[test]
fn a_press_on_a_disabled_control_that_has_the_keyboard_leaves_it_there() {
    for name in CONTROLS {
        let (mut ui, state, _) = between(name, false);
        let (id, r) = (find(&ui, name).id, find(&ui, name).rect);
        ui.set_focus(Some(id), true);
        state.set(true);
        ui.frame(0.0);
        ui.blur_at(r.x + 10.0, r.y + 10.0);
        assert_eq!(ui.focused(), Some(id), "{name}");
        ui.blur_at(1.0, 1.0);
        assert_eq!(ui.focused(), None, "{name}");
    }
}

fn own_theme() -> Theme {
    Theme {
        surface: Color::rgb(255, 255, 255),
        text: Color::rgb(0, 0, 0),
        muted: Color::rgb(100, 0, 0),
        well: Color::rgb(0, 100, 0),
        border: Color::rgb(0, 0, 100),
        input_outline: Color::rgb(100, 100, 0),
        input_outline_hovered: Color::rgb(0, 100, 100),
        ..Theme::light()
    }
}

const PALE: Color = Color([0.91, 0.91, 0.91, 1.0]);
const MID: Color = Color([0.64, 0.64, 0.64, 1.0]);

fn in_own_theme(control: Element) -> Ui {
    let mut ui = screen(themed(own_theme(), column(control).padding(20.0)));
    ui.set_reduced_motion(true);
    ui
}

fn seen(ui: &mut Ui) -> [Vec<Color>; 2] {
    let quads = ui.frame(0.0).quads;
    [true, false].map(|ink| {
        let mut colors: Vec<Color> = vec![];
        for quad in quads.iter().filter(|q| (q.params[2] == 1.0) == ink && q.color[3] > 0.0) {
            if !colors.iter().any(|c| is_same(*c, Color(quad.color))) {
                colors.push(Color(quad.color));
            }
        }
        colors
    })
}

fn is_same(a: Color, b: Color) -> bool {
    a.0.iter().zip(b.0).all(|(a, b)| (a - b).abs() < 0.003)
}

fn assert_seen(name: &str, ui: &mut Ui, inks: &[Color], fills: &[Color]) {
    for (seen, wanted) in seen(ui).iter().zip([inks, fills]) {
        assert!(seen.len() == wanted.len() && wanted.iter().all(|w| seen.iter().any(|s| is_same(*s, *w))), "{name}: {seen:?} are not {wanted:?}");
    }
}

#[test]
fn what_is_disabled_is_grey_in_the_colours_of_the_theme() {
    let t = own_theme();
    let of = |control: Element| in_own_theme(control);
    assert_seen("main", &mut of(button("a").disabled(true).into_element()), &[t.muted], &[t.input_outline, PALE]);
    assert_seen("danger", &mut of(button("a").danger().disabled(true).into_element()), &[t.muted], &[t.input_outline, PALE]);
    assert_seen("secondary", &mut of(button("a").secondary().disabled(true).into_element()), &[t.muted], &[t.input_outline, t.well]);
    assert_seen("checkbox", &mut of(checkbox("a", false).disabled(true).into_element()), &[t.muted], &[t.input_outline_hovered, PALE]);
    assert_seen("ticked checkbox", &mut of(checkbox("a", true).disabled(true).into_element()), &[t.muted, t.surface], &[MID]);
    assert_seen("switch", &mut of(switch("a", false).disabled(true).into_element()), &[t.muted], &[t.input_outline_hovered, PALE, t.surface]);
    assert_seen("switch that is on", &mut of(switch("a", true).disabled(true).into_element()), &[t.muted], &[MID, t.surface]);
    assert_seen("input", &mut of(input("a", "a").disabled(true).into_element()), &[t.muted], &[t.border, t.well]);
    let faint = Color([0.28 + 0.72 * 100.0 / 255.0, 0.28, 0.28, 1.0]);
    assert_seen("empty input", &mut of(input("a", "").placeholder("a").disabled(true).into_element()), &[faint], &[t.border, t.well]);
    let mut ui = of(tabs("t", [tab("a"), tab("b").disabled(true)], 0, |_| column(None::<&str>)).into_element());
    let names = seen(&mut ui)[0].clone();
    assert!(names.len() == 2 && is_same(names[0], t.accent_text) && is_same(names[1], t.muted), "{names:?}");
    let mut ui = of(menu("more", [item("a").shortcut("b").disabled(true)]).into_element());
    let button = seen(&mut ui);
    click(&mut ui, "more");
    let open = seen(&mut ui);
    let mut ticks = of(menu("more", [item("a").chosen(true), item("").chosen(false).disabled(true)]).into_element());
    click(&mut ticks, "more");
    assert!(!seen(&mut ticks)[0].contains(&t.muted), "an item that is not chosen has no tick, also when it is disabled");
    assert!(!button[0].contains(&t.muted) && open[0].contains(&t.muted) && !open[0].contains(&t.secondary), "{open:?}");
}

#[test]
fn a_read_only_input_is_text_over_a_line() {
    let t = own_theme();
    let mut ui = in_own_theme(input("a", "text").read_only(true).into_element());
    assert_seen("read-only", &mut ui, &[t.text], &[t.input_outline]);
    let r = find(&ui, "a").rect;
    let line = |ui: &mut Ui, color: Color| ui.frame(0.0).quads.iter().filter(|q| is_same(Color(q.color), color)).map(|q| q.rect).collect::<Vec<_>>();
    assert_eq!(line(&mut ui, t.input_outline), [[r.x, r.y + r.h - 1.0, r.w, 1.0]]);
    hover(&mut ui, "a");
    assert_seen("read-only under the pointer", &mut ui, &[t.text], &[t.input_outline]);
    ui.set_focus(Some(find(&ui, "a").id), true);
    assert_seen("read-only with the keyboard", &mut ui, &[t.text], &[t.accent]);
    assert_eq!(line(&mut ui, t.accent), [[r.x, r.y + r.h - 1.0, r.w, 1.0]], "and no caret, since nothing can be typed there");
    let mut ui = in_own_theme(input("a", "text").read_only(true).disabled(true).into_element());
    assert_seen("read-only and disabled", &mut ui, &[t.muted], &[t.border]);
}

#[test]
fn a_disabled_menu_item_has_a_line_for_the_keyboard_and_nothing_for_the_pointer() {
    let t = own_theme();
    let mut ui = in_own_theme(menu("more", [item("a"), item("b").disabled(true), item("c")]).into_element());
    click(&mut ui, "more");
    let lines = |ui: &mut Ui| drawn(ui, 0.0, t.input_outline).len();
    let highlights = |ui: &mut Ui| drawn(ui, 0.0, t.well).len();
    hover(&mut ui, "a");
    let (line, fill) = (lines(&mut ui), highlights(&mut ui));
    hover(&mut ui, "b");
    assert_eq!((lines(&mut ui), highlights(&mut ui)), (line, fill - 1), "under the pointer");
    hover(&mut ui, "c");
    assert_eq!((lines(&mut ui), highlights(&mut ui)), (line, fill));
    press(&mut ui, Key::Up);
    assert_eq!((focused(&ui).as_deref(), lines(&mut ui), highlights(&mut ui)), (Some("b"), line + 1, fill - 1), "with the keyboard");
}

#[test]
fn the_keyboard_is_shown_around_a_disabled_tab_it_went_to() {
    let (mut ui, ..) = some_tabs([false, true, false], 0);
    ui.set_reduced_motion(true);
    let accent = Theme::light().accent;
    for name in ["a", "b"] {
        if name == "a" { ui.set_focus(Some(find(&ui, "a").id), false) } else { _ = press(&mut ui, Key::Right) }
        let (r, rings) = (find(&ui, name).rect, drawn(&mut ui, 0.0, accent));
        match name {
            "a" => assert!(rings.is_empty(), "the pointer chose it"),
            _ => {
                assert!(rings.len() == 1 && rings[0][0] < r.x && rings[0][0] > r.x - 6.0 && rings[0][2] > r.w, "{rings:?} around {r:?}");
                let (chosen, quads) = (find(&ui, "a").rect, ui.frame(0.0).quads);
                let last = |found: &dyn Fn(&[f32; 4]) -> bool| quads.iter().rposition(|q| q.params[2] == 0.0 && found(&q.rect)).unwrap();
                let (ring, marker) = (last(&|at| at[0] == rings[0][0]), last(&|at| at[0] == chosen.x && at[2] == chosen.w));
                assert!(ring > marker, "the marker beside it does not cover it");
            }
        }
    }
}

#[test]
fn the_colours_move_when_a_control_is_disabled_and_when_it_is_not_any_more() {
    let heard = Heard::default();
    for name in CONTROLS {
        for reduced in [false, true] {
            let h = heard.clone();
            let (mut ui, state, _) = with_state(false, move |disabled| column(control(name, disabled, &h)).padding(20.0).into_element());
            ui.set_reduced_motion(reduced);
            let mut now = 0.0;
            let look = |ui: &mut Ui, now: f64| ui.frame(now).quads.iter().filter(|q| q.color[3] > 0.0).map(|q| q.color).collect::<Vec<_>>();
            let usual = look(&mut ui, now);
            for to in [true, false] {
                state.set(to);
                let shots = film_of(&mut ui, &mut now, look);
                let changes = shots.windows(2).filter(|w| w[0] != w[1]).count();
                assert_eq!(changes > 5, !reduced, "{name}, reduced {reduced}, to {to}: {changes}");
                assert!(!reduced || changes == 0, "{name} at once");
                assert_eq!(*shots.last().unwrap() == usual, !to, "{name}");
            }
        }
    }
}

#[test]
fn the_menu_of_an_input_closes_when_that_can_be_written_in_no_more() {
    let (mut ui, state, heard, _) = address(Access::Free, true);
    let (r, id) = (find(&ui, "address").rect, find(&ui, "address").id);
    ui.select_text(id, 0..3);
    ui.set_focus(Some(id), false);
    assert!(ui.open_edit_menu(r.x + 14.0, r.y + 10.0, true));
    ui.frame(0.0);
    assert_eq!(menu_items(&ui).len(), 4);
    state.set(Access::ReadOnly);
    ui.frame(0.0);
    ui.frame(0.0);
    assert_eq!((menu_items(&ui).len(), ui.focused()), (0, Some(id)));
    press(&mut ui, Key::Enter);
    assert_eq!((find(&ui, "address").value.as_str(), heard.borrow().len()), (ADDRESS, 0));
}

#[test]
fn an_input_without_a_caret_asks_for_no_frames() {
    let (mut ui, state, ..) = address(Access::Free, true);
    ui.set_focus(Some(find(&ui, "address").id), false);
    let mut now = 0.0;
    for access in [Access::Free, Access::ReadOnly, Access::Free, Access::Disabled] {
        state.set(access);
        for _ in 0..120 {
            now += 1.0 / 60.0;
            ui.frame(now);
        }
        assert_eq!((ui.needs_frame(), ui.wake_at().is_some()), (false, access == Access::Free), "{access:?}");
    }
}

fn chosen_by_the_app(names: usize, chosen: usize) -> (Ui, State<(usize, usize)>) {
    let (ui, state, _) = with_state((names, chosen), |(names, chosen)| {
        let names = (0..names).map(|i| tab(["a", "b", "c"][i]).disabled(i < 2)).collect::<Vec<_>>();
        tabs("list", names, chosen, |i| text(format!("in {i}"))).on_change(|_| {}).into_element()
    });
    (ui, state)
}

#[test]
fn the_keyboard_goes_with_the_choice_from_a_chosen_tab_that_is_disabled() {
    for by_arrow in [false, true] {
        let (mut ui, state) = chosen_by_the_app(3, 0);
        let ids: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Tab).map(|s| s.id).collect();
        ui.set_focus(Some(ids[0]), true);
        if by_arrow {
            press(&mut ui, Key::Right);
            assert_eq!(ui.focused(), Some(ids[1]));
            press(&mut ui, Key::Left);
        }
        assert_eq!(ui.focused(), Some(ids[0]));
        state.set((3, 2));
        ui.frame(0.0);
        assert_eq!(ui.focused(), Some(ids[2]), "by arrow: {by_arrow}");
    }
}

#[test]
fn the_keyboard_goes_with_the_choice_from_a_tab_the_arrows_reached_once_that_is_chosen() {
    let (mut ui, state, _) = with_state((true, 0), |(off, chosen)| {
        let names = [tab("a"), tab("b").disabled(off), tab("c")];
        tabs("list", names, chosen, |i| text(format!("in {i}"))).on_change(|_| {}).into_element()
    });
    ui.set_focus(Some(find(&ui, "a").id), true);
    press(&mut ui, Key::Right);
    for (next, wanted) in [((true, 0), "b"), ((false, 0), "b"), ((false, 1), "b"), ((false, 2), "c")] {
        state.set(next);
        ui.frame(0.0);
        assert_eq!(focused(&ui).as_deref(), Some(wanted), "{next:?}");
    }
}

#[test]
fn the_keyboard_goes_back_to_the_chosen_tab_when_the_disabled_one_it_is_on_goes() {
    let (mut ui, state) = chosen_by_the_app(2, 0);
    let ids: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Tab).map(|s| s.id).collect();
    ui.set_focus(Some(ids[0]), true);
    press(&mut ui, Key::Right);
    assert_eq!((ui.focused(), ui.take_focus_move()), (Some(ids[1]), Some(Some(ids[1]))));
    state.set((1, 0));
    ui.frame(0.0);
    assert_eq!((ui.focused(), ui.take_focus_move()), (Some(ids[0]), Some(Some(ids[0]))));
}
