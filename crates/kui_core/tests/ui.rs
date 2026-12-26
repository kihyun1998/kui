use std::{cell::Cell, rc::Rc};

use kui_core::{
    Align, Boundary, Color, Cx, Edit, Editing, Role, Semantics, State, Theme, Token, Ui, View, button, column, component, input, keyed, on_wake, row, text, themed,
};

fn font() -> Vec<Vec<u8>> {
    vec![include_bytes!("../../../assets/fonts/NotoSansKR-counter.ttf").to_vec()]
}

fn screen(root: impl View) -> Ui {
    let mut ui = Ui::new(root, font());
    ui.resize(400.0, 300.0, 2.0);
    ui.frame(0.0);
    ui
}

fn labels(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().map(|s| s.label).collect()
}

fn find(ui: &Ui, label: &str) -> Semantics {
    ui.semantics().into_iter().find(|s| s.label == label).unwrap_or_else(|| panic!("no {label:?} in {:?}", labels(ui)))
}

fn click(ui: &mut Ui, label: &str) {
    let r = find(ui, label).rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.pointer_pressed(x, y);
    if let Some(id) = ui.pointer_released(x, y) {
        ui.activate(id);
    }
    ui.frame(0.0);
}

fn counter(cx: &mut Cx) -> impl View {
    let count = cx.state(|| 0);
    column((text(format!("{}회", count.get())), button("증가").on_click(move || count.update(|n| *n += 1))))
}

#[test]
fn a_click_changes_the_text() {
    let mut ui = screen(component(counter));
    assert_eq!(labels(&ui), ["0회", "증가"]);
    click(&mut ui, "증가");
    click(&mut ui, "증가");
    assert_eq!(labels(&ui), ["2회", "증가"]);
}

#[test]
fn releasing_outside_the_button_does_not_click() {
    let mut ui = screen(component(counter));
    let r = find(&ui, "증가").rect;
    ui.pointer_pressed(r.x + 5.0, r.y + 5.0);
    assert_eq!(ui.pointer_released(390.0, 290.0), None);
}

#[test]
fn only_the_changed_component_runs_again() {
    let (outer, inner) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (o, i) = (outer.clone(), inner.clone());
    let mut ui = screen(component(move |_: &mut Cx| {
        o.set(o.get() + 1);
        let i = i.clone();
        component(move |cx: &mut Cx| {
            i.set(i.get() + 1);
            counter(cx).into_element()
        })
    }));
    click(&mut ui, "증가");
    assert_eq!((outer.get(), inner.get()), (1, 2));
}

#[test]
fn animation_does_not_run_components() {
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        r.set(r.get() + 1);
        counter(cx).into_element()
    }));
    let at = find(&ui, "증가").rect;
    ui.pointer_moved(at.x + 5.0, at.y + 5.0);
    let mut frames = 0;
    while ui.needs_frame() {
        frames += 1;
        ui.frame(f64::from(frames) / 60.0);
        assert!(frames < 200, "the hover animation never settles");
    }
    assert!(frames > 5, "hover should take several frames, took {frames}");
    assert_eq!(runs.get(), 1);
}

#[test]
fn keyed_components_keep_their_state_when_reordered() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let flipped = cx.state(|| false);
        let named = |name: &'static str| {
            keyed(
                name,
                component(move |cx: &mut Cx| {
                    let n = cx.state(|| 0);
                    button(format!("{name}{}", n.get())).on_click(move || n.update(|n| *n += 1))
                }),
            )
        };
        let order = if flipped.get() { ["b", "a"] } else { ["a", "b"] };
        column((order.map(named).into_iter().collect::<Vec<_>>(), button("flip").on_click(move || flipped.update(|f| *f = !*f))))
    }));
    click(&mut ui, "a0");
    click(&mut ui, "flip");
    assert_eq!(labels(&ui), ["b0", "a1", "flip"]);
}

#[test]
fn state_inside_a_condition_stays_its_own() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let show = cx.state(|| false);
        let extra = show.get().then(|| cx.state(|| "extra".to_string()).get());
        let last = cx.state(|| "last".to_string());
        column((extra.map(text), text(last.get()), button("show").on_click(move || show.set(true))))
    }));
    click(&mut ui, "show");
    assert_eq!(labels(&ui), ["extra", "last", "show"]);
}

#[test]
fn updates_nested_or_after_removal_are_safe() {
    let kept: Rc<Cell<Option<State<i32>>>> = Rc::default();
    let k = kept.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        let shown = cx.state(|| true);
        let k = k.clone();
        let child = shown.get().then(|| {
            component(move |cx: &mut Cx| {
                let n = cx.state(|| 0);
                k.set(Some(n));
                text(format!("n{}", n.get()))
            })
        });
        column((child, button("hide").on_click(move || shown.set(false))))
    }));
    let n = kept.get().unwrap();
    n.update(move |v| {
        *v += 1;
        n.update(|v| *v *= 10);
    });
    ui.frame(0.0);
    assert_eq!(labels(&ui)[0], "n10");
    click(&mut ui, "hide");
    n.set(5);
    ui.frame(0.0);
    assert_eq!(labels(&ui), ["hide"]);
    assert!(!ui.needs_frame());
}

#[test]
fn a_change_outside_a_frame_wakes_the_platform_once() {
    let woken = Rc::new(Cell::new(0));
    let w = woken.clone();
    on_wake(move || w.set(w.get() + 1));
    let kept: Rc<Cell<Option<State<i32>>>> = Rc::default();
    let k = kept.clone();
    let mut ui = screen(component(move |cx: &mut Cx| {
        let n = cx.state(|| 0);
        k.set(Some(n));
        text(n.get().to_string())
    }));
    kept.get().unwrap().set(1);
    kept.get().unwrap().set(2);
    assert_eq!(woken.get(), 1);
    assert!(ui.needs_frame());
    ui.frame(0.0);
    assert_eq!(labels(&ui), ["2"]);
}

#[test]
fn layout_centres_and_spaces_children() {
    let ui = screen(column((text("a"), row((text("b"), text("c"))).gap(10.0))).gap(20.0).center().fill());
    let (a, b, c) = (find(&ui, "a").rect, find(&ui, "b").rect, find(&ui, "c").rect);
    let near = |x: f32, y: f32| assert!((x - y).abs() < 0.01, "{x} is not {y}");
    near(a.x + a.w / 2.0, 200.0);
    near(b.y - (a.y + a.h), 20.0);
    near(c.x - (b.x + b.w), 10.0);
    near((a.y + b.y + b.h) / 2.0, 150.0);
    let ui = screen(column(text("a")).align_cross(Align::End).align_main(Align::End).fill());
    let a = find(&ui, "a").rect;
    near(a.x + a.w, 400.0);
    near(a.y + a.h, 300.0);
}

#[test]
fn long_text_wraps_inside_the_width() {
    let mut ui = Ui::new(column(text("한글 테스트 한글 테스트 한글테스트한글테스트")), font());
    ui.resize(90.0, 300.0, 1.0);
    ui.frame(0.0);
    let r = ui.semantics()[0].rect;
    assert!(r.w <= 90.0 && r.h > 16.0 * 1.5 * 2.0, "{r:?}");
}

#[test]
fn focus_moves_through_buttons_and_wraps() {
    let mut ui = screen(row((button("a"), text("x"), button("b"))));
    let (a, b) = (find(&ui, "a").id, find(&ui, "b").id);
    let mut seen = Vec::new();
    for back in [false, false, false, true] {
        ui.move_focus(back);
        seen.push(ui.focused());
    }
    assert_eq!(seen, [Some(a), Some(b), Some(a), Some(b)]);
    assert!(ui.semantics().iter().any(|s| s.role == Role::Text));
}

fn value(ui: &Ui) -> String {
    ui.semantics().into_iter().find(|s| s.role == Role::Input).expect("an input").value
}

fn focus_input(ui: &mut Ui) {
    let id = ui.semantics().into_iter().find(|s| s.role == Role::Input).expect("an input").id;
    ui.set_focus(Some(id), false);
}

fn name_form(cx: &mut Cx) -> impl View {
    let name = cx.state(String::new);
    let sent = cx.state(|| 0);
    column((
        input("name", name.get()).on_change(move |v| name.set(v)).on_submit(move || sent.update(|n| *n += 1)),
        text(format!("hello {}", name.get())),
        text(format!("sent {}", sent.get())),
    ))
}

#[test]
fn the_app_sees_a_syllable_while_it_is_composed() {
    let mut ui = screen(component(name_form));
    focus_input(&mut ui);
    let mut seen = Vec::new();
    for step in ["ㅎ", "하", "한"] {
        ui.compose(step, None);
        ui.frame(0.0);
        seen.push(labels(&ui)[1].clone());
    }
    assert_eq!(seen, ["hello ㅎ", "hello 하", "hello 한"]);
    let id = ui.focused().unwrap();
    ui.submit(id);
    ui.frame(0.0);
    assert_eq!(labels(&ui)[2], "sent 0", "Enter that finishes a syllable must not submit");
    ui.commit("한");
    ui.submit(id);
    ui.frame(0.0);
    assert_eq!((value(&ui), labels(&ui)[2].clone()), ("한".into(), "sent 1".into()));
}

#[test]
fn an_app_can_refuse_a_change() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let digits = cx.state(String::new);
        input("digits", digits.get()).on_change(move |v| digits.set(v.chars().filter(char::is_ascii_digit).collect()))
    }));
    focus_input(&mut ui);
    for c in ["1", "a", "2"] {
        ui.edit(Edit::Insert(c.into()));
        ui.frame(0.0);
    }
    assert_eq!(value(&ui), "12");
}

#[test]
fn an_input_without_on_change_keeps_its_own_text() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let n = cx.state(|| 0);
        column((input("free", "a"), button(format!("n{}", n.get())).on_click(move || n.update(|n| *n += 1))))
    }));
    focus_input(&mut ui);
    ui.edit(Edit::Insert("b".into()));
    click(&mut ui, "n0");
    assert_eq!((value(&ui), labels(&ui)[1].clone()), ("ab".into(), "n1".into()));
}

#[test]
fn a_click_and_a_drag_select_the_text_between() {
    let mut ui = screen(column(input("i", "abcdef").width(200.0)));
    let r = ui.semantics()[0].rect;
    let y = r.y + r.h / 2.0;
    assert!(ui.place_caret(r.x + 1.0, y, false));
    assert_eq!(ui.selected_text(), None);
    ui.select_to(r.x + 500.0);
    assert_eq!(ui.selected_text(), Some("abcdef"));
    assert!(!ui.place_caret(r.x, r.y + r.h + 50.0, false));
}

#[test]
fn a_long_value_scrolls_to_keep_the_caret_inside() {
    let mut ui = screen(column(input("i", "").width(120.0)));
    let r = ui.semantics()[0].rect;
    focus_input(&mut ui);
    let inside = |ui: &Ui| {
        let c = ui.caret_rect().unwrap();
        assert!(c.x >= r.x && c.x + c.w <= r.x + r.w, "{c:?} is outside {r:?}");
    };
    ui.edit(Edit::Insert("a long line of text that does not fit".into()));
    ui.frame(0.0);
    inside(&ui);
    ui.edit(Edit::Left { to: Boundary::Line, select: false });
    ui.frame(0.0);
    inside(&ui);
}

#[test]
fn a_browser_field_can_drive_an_input() {
    let mut ui = screen(component(name_form));
    let id = ui.semantics()[0].id;
    ui.set_focus(Some(id), false);
    ui.set_editing(id, Editing { text: "한글".into(), selection: 6..6, composing: Some(3..6), scroll: 0.0 });
    ui.frame(0.0);
    assert_eq!((labels(&ui)[1].as_str(), ui.is_composing()), ("hello 한글", true));
    ui.set_editing(id, Editing { text: "한글".into(), selection: 0..6, composing: None, scroll: 0.0 });
    assert_eq!(ui.selected_text(), Some("한글"));
}

#[test]
fn the_caret_blinks_only_while_an_input_has_the_keyboard() {
    let mut ui = screen(component(name_form));
    assert_eq!(ui.wake_at(), None);
    focus_input(&mut ui);
    ui.frame(1.0);
    let quads = |ui: &mut Ui, at: f64| ui.frame(at).quads.len();
    while ui.needs_frame() {
        ui.frame(1.1);
        ui.frame(1.15);
    }
    let on = quads(&mut ui, 1.2);
    let next = ui.wake_at().unwrap();
    assert_eq!(quads(&mut ui, next), on - 1);
    ui.set_active(false);
    ui.frame(3.0);
    assert_eq!(ui.wake_at(), None);
}

#[test]
fn a_theme_reaches_the_window_and_everything_inside_it() {
    let odd = Theme { accent: Color::rgb(1, 2, 3), background: Color::rgb(9, 9, 9), ..Theme::dark() };
    let box_of = |c: Token| column("a").background(c).padding(4.0);
    let mut ui = Ui::new(component({
        let odd = odd.clone();
        move |_: &mut Cx| themed(odd.clone(), column((box_of(Token::Accent), themed(Theme::light(), box_of(Token::Accent)))))
    }), font());
    ui.resize(200.0, 200.0, 1.0);
    let frame = ui.frame(0.0);
    assert_eq!(frame.background, odd.background);
    let boxes: Vec<_> = frame.quads.iter().filter(|q| q.params[2] == 0.0).map(|q| q.color).collect();
    assert_eq!(boxes, [odd.accent.0, Theme::light().accent.0]);
}
