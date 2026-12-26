use std::{cell::Cell, rc::Rc};

use kui_core::{Align, Cx, Role, Semantics, State, Ui, View, button, column, component, keyed, on_wake, row, text};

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

fn counter(cx: &mut Cx) -> impl View + use<> {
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
    let mut ui = screen(component(move |_| {
        o.set(o.get() + 1);
        let i = i.clone();
        component(move |cx: &mut Cx| {
            i.set(i.get() + 1);
            counter(cx)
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
        counter(cx)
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
