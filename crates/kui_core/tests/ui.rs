mod screen;

use std::{cell::Cell, rc::Rc};

use kui_core::{
    Align, Boundary, Color, Cursor, Cx, Edit, Editing, Motion, Role, ScrollStep, Semantics, State, Theme, Token, Ui, View, Weight, button, column, component, input, keyed, layer, list,
    on_wake, row, scroll, text, themed,
};
use screen::*;

const LINE: f32 = 21.0;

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
    assert!(r.w <= 90.0 && r.h > LINE * 2.0, "{r:?}");
}

#[test]
fn a_heavier_weight_draws_thicker_and_wider_text() {
    let ink = |weight: Weight| {
        let mut ui = screen(column(text("한글 abc").size(40.0).weight(weight)));
        let width = ui.semantics()[0].rect.w;
        let frame = ui.frame(0.0);
        let sum: u64 = frame.atlas.iter().map(|a| u64::from(*a)).sum();
        (width, sum)
    };
    let [regular, medium, semibold] = [Weight::Regular, Weight::Medium, Weight::Semibold].map(ink);
    assert!(regular.0 < medium.0 && medium.0 < semibold.0, "{regular:?} {medium:?} {semibold:?}");
    assert!(regular.1 < medium.1 && medium.1 < semibold.1, "{regular:?} {medium:?} {semibold:?}");
}

#[test]
fn weights_of_one_text_are_kept_apart() {
    let mut ui = screen(column((text("ab").size(40.0), text("ab").size(40.0).weight(Weight::Semibold))));
    let cells: Vec<_> = ui.frame(0.0).quads.iter().filter(|q| q.params[2] == 1.0).map(|q| q.uv).collect();
    assert_eq!(cells.len(), 4);
    assert!(cells[0] != cells[2] && cells[1] != cells[3], "{cells:?}");
    assert!(ui.semantics()[0].rect.w < ui.semantics()[1].rect.w);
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

type Shape = ([f32; 4], f32, [f32; 4]);

fn shapes(ui: &mut Ui, now: f64) -> Vec<Shape> {
    ui.frame(now).quads.iter().filter(|q| q.params[2] == 0.0).map(|q| (q.rect, q.params[0], q.color)).collect()
}

fn settle(ui: &mut Ui, now: &mut f64) {
    film(ui, now, RED);
}

#[test]
fn buttons_are_ink_or_a_well_and_give_way_when_pressed() {
    let t = Theme::light();
    let mut ui = screen(row((button("a"), button("b").secondary())).gap(20.0));
    let (a, b) = (find(&ui, "a").rect, find(&ui, "b").rect);
    assert_eq!((a.h, b.h), (36.0, 36.0));
    let at_rest = shapes(&mut ui, 0.0);
    assert_eq!(at_rest.iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(), [(11.0, t.text.0), (11.0, t.well.0)], "no outline and no shadow");
    ui.pointer_pressed(a.x + 5.0, a.y + 5.0);
    let mut now = 0.0;
    settle(&mut ui, &mut now);
    let (rect, _, color) = shapes(&mut ui, now)[0];
    near(rect[2], at_rest[0].0[2] * 0.97);
    near(rect[3], 36.0 * 0.97);
    assert!(color[0] > t.text.0[0] + 0.1, "it is lighter under the pointer: {color:?}");
    assert_eq!(find(&ui, "a").rect, a);
}

#[test]
fn the_outline_of_an_input_grows_and_a_band_comes_around_it() {
    for band in [2.0, 0.0, 5.0] {
        let t = Theme { focus_band: band, ..Theme::light() };
        let mut ui = screen(themed(t.clone(), column(input("i", "")).padding(20.0)));
        let r = find(&ui, "i").rect;
        assert_eq!(r.h, 40.0);
        let (outline, inside) = (|w: f32| [r.x + w, r.y + w, r.w - 2.0 * w, r.h - 2.0 * w], t.surface.0);
        assert_eq!(shapes(&mut ui, 0.0), [(outline(0.0), 11.0, t.input_outline.0), (outline(1.0), 10.0, inside)]);
        let mut now = 0.0;
        ui.pointer_moved(r.x + 5.0, r.y + 5.0);
        settle(&mut ui, &mut now);
        assert_eq!(shapes(&mut ui, now)[0].2, t.input_outline_hovered.0);
        focus_input(&mut ui);
        settle(&mut ui, &mut now);
        let mut expected = vec![(outline(0.0), 11.0, t.accent.0), (outline(1.5), 9.5, inside)];
        if band > 0.0 {
            expected.insert(0, (outline(-band), 11.0 + band, t.accent.alpha(0.14).0));
        }
        for ((rect, radius, color), wanted) in shapes(&mut ui, now).into_iter().zip(expected) {
            assert_eq!((rect, radius), (wanted.0, wanted.1));
            assert!(color.iter().zip(wanted.2).all(|(a, b)| (a - b).abs() < 0.001), "{color:?} is not {wanted:?}");
        }
    }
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

fn rows(ui: &Ui) -> Vec<String> {
    ui.semantics().into_iter().filter(|s| s.role == Role::Text).map(|s| s.label).collect()
}

#[test]
fn a_long_list_builds_only_the_rows_in_view() {
    let built = Rc::new(Cell::new(0));
    let b = built.clone();
    let mut ui = screen(list(10_000, 50.0, move |i| {
        b.set(b.get() + 1);
        text(format!("row {i}"))
    }));
    assert_eq!(built.get(), 9, "300 pixels of 50 each, one half seen and two spare");
    ui.scroll_by(10.0, 10.0, 50.0, false);
    ui.frame(0.0);
    assert_eq!(built.get(), 10, "scrolling by a row builds one row");
    ui.scroll_step(ScrollStep::End);
    ui.pointer_moved(10.0, 10.0);
    ui.scroll_step(ScrollStep::End);
    for i in 0..200 {
        ui.frame(f64::from(i) / 60.0);
    }
    assert_eq!(rows(&ui).last().unwrap(), "row 9999");
    let last = ui.semantics().into_iter().next_back().unwrap().rect;
    assert!((last.y - 250.0).abs() < 0.01, "the last row ends at the bottom: {last:?}");
    assert!(rows(&ui).len() < 12);
}

#[test]
fn a_list_shows_new_data_and_shrinks() {
    let mut ui = screen(component(|cx: &mut Cx| {
        let n = cx.state(|| 100);
        column((button("cut").on_click(move || n.set(3)), list(n.get(), 50.0, move |i| text(format!("{i} of {}", n.get())))))
    }));
    ui.scroll_by(10.0, 200.0, 4000.0, false);
    click(&mut ui, "cut");
    assert_eq!(rows(&ui), ["0 of 3", "1 of 3", "2 of 3"]);
}

#[test]
fn a_footer_keeps_its_space_below_a_list() {
    let ui = screen(column((text("head"), list(1000, 40.0, |i| text(i.to_string())), text("foot"))));
    let foot = find(&ui, "foot").rect;
    assert!((foot.y + foot.h - 300.0).abs() < 0.01, "{foot:?}");
}

#[test]
fn what_is_scrolled_away_cannot_be_clicked_or_drawn() {
    let mut ui = screen(column((scroll(column((0..20).map(|i| button(format!("b{i}"))).collect::<Vec<_>>())).height(100.0), text("under"))));
    let hidden = find(&ui, "b5").rect;
    ui.pointer_pressed(hidden.x + 5.0, hidden.y + 5.0);
    assert_eq!(ui.pointer_released(hidden.x + 5.0, hidden.y + 5.0), None);
    let frame = ui.frame(0.0);
    assert!(frame.quads.iter().filter(|q| q.clip[3] == 100.0).all(|q| q.rect[1] < 120.0));
    ui.scroll_by(5.0, 50.0, 200.0, false);
    ui.frame(0.0);
    assert!(find(&ui, "b5").rect.y < 100.0);
}

#[test]
fn an_inner_area_passes_the_wheel_on_at_its_end() {
    let inner = scroll(column(vec!["x"; 10])).height(100.0);
    let mut ui = screen(scroll(column((inner, column(vec!["y"; 40])))));
    let offsets = |ui: &Ui| ui.semantics().iter().filter(|s| s.role == Role::Scroll).map(|s| s.scroll.offset).collect::<Vec<_>>();
    ui.scroll_by(5.0, 50.0, 1000.0, false);
    ui.frame(0.0);
    assert_eq!(offsets(&ui), [0.0, 10.0 * f64::from(LINE) - 100.0]);
    ui.scroll_by(5.0, 50.0, 30.0, false);
    ui.frame(0.0);
    assert_eq!(offsets(&ui), [30.0, 10.0 * f64::from(LINE) - 100.0]);
}

#[test]
fn dragging_the_scrollbar_reaches_the_end() {
    let mut ui = screen(list(1000, 50.0, |i| text(i.to_string())));
    assert!(ui.grab_scrollbar(395.0, 5.0));
    ui.pointer_moved(200.0, 400.0);
    ui.pointer_released(200.0, 400.0);
    ui.frame(0.0);
    assert_eq!(rows(&ui).last().unwrap(), "999");
    assert_eq!(ui.take_scroll_moves().len(), 1);
    assert_eq!(ui.take_scroll_moves().len(), 0);
}

#[test]
fn tab_brings_a_hidden_button_into_view() {
    let mut ui = screen(list(100, 50.0, |i| button(format!("b{i}"))));
    for i in 0..20 {
        ui.move_focus(false);
        for f in 0..60 {
            ui.frame(f64::from(i) * 2.0 + f64::from(f) / 60.0);
        }
    }
    let r = find(&ui, "b19").rect;
    assert!(ui.focused() == Some(find(&ui, "b19").id) && r.y >= 0.0 && r.y + r.h <= 300.0, "{r:?}");
}

fn with_dialog(cx: &mut Cx) -> impl View {
    let open = cx.state(|| false);
    let hits = cx.state(|| 0);
    column((
        button("open").on_click(move || open.set(true)),
        button(format!("behind {}", hits.get())).on_click(move || hits.update(|h| *h += 1)),
        open.get().then(|| layer("ask", column((button("yes"), button("no")))).modal().on_dismiss(move || open.set(false))),
    ))
    .gap(10.0)
}

fn open_dialog() -> Ui {
    let mut ui = screen(component(with_dialog));
    ui.move_focus(false);
    click(&mut ui, "open");
    ui
}

#[test]
fn a_modal_layer_keeps_the_keyboard_and_gives_it_back() {
    let mut ui = open_dialog();
    let (yes, no, open) = (find(&ui, "yes").id, find(&ui, "no").id, find(&ui, "open"));
    assert!(open.inert);
    assert_eq!((ui.focused(), ui.take_focus_move()), (Some(yes), Some(Some(yes))));
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(no));
    ui.move_focus(false);
    assert_eq!(ui.focused(), Some(yes), "Tab stays inside");
    assert!(ui.dismiss());
    ui.frame(0.0);
    assert_eq!(ui.focused(), Some(open.id));
    assert!(!ui.dismiss());
}

#[test]
fn a_press_outside_a_modal_layer_only_closes_it() {
    let mut ui = open_dialog();
    let behind = find(&ui, "behind 0").rect;
    let (x, y) = (behind.x + 5.0, behind.y + 5.0);
    ui.pointer_moved(x, y);
    assert_eq!(ui.cursor(), Cursor::Default);
    assert!(ui.dismiss_at(x, y));
    ui.frame(0.0);
    assert!(labels(&ui).contains(&"behind 0".to_string()) && !labels(&ui).contains(&"yes".to_string()));
    assert!(!ui.dismiss_at(x, y));
}

#[test]
fn a_menu_opens_below_its_button_or_above_at_the_bottom_edge() {
    let menu = |align| {
        let anchored = column((button("menu"), layer("m", column(vec!["item"; 4])).below()));
        screen(column(anchored).align_main(align).fill())
    };
    let ui = menu(Align::Start);
    let layer = |ui: &Ui| ui.semantics().into_iter().find(|s| s.role == Role::Layer).unwrap().rect;
    let (anchor, m) = (find(&ui, "menu").rect, layer(&ui));
    assert!(m.y >= anchor.y + anchor.h && m.x >= 8.0);
    let ui = menu(Align::End);
    let (anchor, m) = (find(&ui, "menu").rect, layer(&ui));
    assert!(m.y + m.h <= anchor.y, "{m:?} should be over {anchor:?}");
}

#[test]
fn a_layer_takes_no_space_and_is_not_cut_by_scrolling() {
    let gap = |extra: bool| {
        let ui = screen(scroll(column((text("a"), extra.then(|| layer("l", text("pop")).below()), text("b"))).gap(20.0)).height(60.0));
        find(&ui, "b").rect.y
    };
    assert_eq!(gap(true), gap(false));
}

#[test]
fn a_growing_child_pushes_the_next_one_to_the_edge_and_keeps_its_height() {
    let ui = screen(column((row((text("left").grow(1.0), button("b"))), text("under"))));
    let alone = screen(column((button("b"), text("under"))));
    let (b, natural) = (find(&ui, "b").rect, find(&alone, "b").rect);
    near(b.x + b.w, 400.0);
    near(b.w, natural.w);
    near(find(&ui, "under").rect.y, find(&alone, "under").rect.y);
}

#[test]
fn growing_children_share_what_is_left_in_proportion() {
    let ui = screen(row((button("a").grow(1.0), column("c").width(70.0), component(|_: &mut Cx| column("b").grow(2.0)), text("end"))).gap(10.0));
    let (a, c, b, end) = (find(&ui, "a").rect, find(&ui, "c").rect, find(&ui, "b").rect, find(&ui, "end").rect);
    let share = (400.0 - 30.0 - 70.0 - end.w) / 3.0;
    near(a.w, share);
    near(c.x, share + 10.0);
    near(b.x, c.x + 70.0 + 10.0);
    near(end.x, b.x + 2.0 * share + 10.0);
    let ui = screen(column((column("top").grow(1.0), column("low").grow(3.0))));
    near(find(&ui, "low").rect.y, 75.0);
}

const LONG: &str = "한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트 한글 테스트";

#[test]
fn long_text_wraps_beside_a_button_that_keeps_its_size() {
    let natural = find(&screen(button("테스트")), "테스트").rect;
    for grow in [0.0, 1.0] {
        let ui = screen(row((component(move |_: &mut Cx| column(text(LONG)).grow(grow)), button("테스트"))).gap(10.0));
        let (words, b) = (find(&ui, LONG).rect, find(&ui, "테스트").rect);
        assert!(words.h > LINE * 1.5, "{words:?} is one line");
        assert!(b.x + b.w <= 400.01 && b.x >= words.x + words.w + 9.99, "{b:?} after {words:?}");
        assert_eq!((b.w, b.h), (natural.w, natural.h));
    }
}

#[test]
fn stretched_children_all_get_the_width_of_their_column() {
    let items = || (button("a"), button("회 버튼을"), component(|_: &mut Cx| button("테스트")));
    let widest = find(&screen(column(items())), "회 버튼을").rect;
    let ui = screen(column((column(items()).gap(4.0).padding(12.0).stretch(), text("under"))));
    for (i, label) in ["a", "회 버튼을", "테스트"].into_iter().enumerate() {
        let r = find(&ui, label).rect;
        near(r.x, 12.0);
        near(r.w, widest.w);
        near(r.h, widest.h);
        near(r.y, 12.0 + i as f32 * (widest.h + 4.0));
    }
}

#[test]
fn a_set_width_wins_over_stretching() {
    let boxed = |label: &str| column(button(label)).stretch();
    let own = (input("d", "").width(120.0), boxed("e").width(50.0), boxed("f").max_width(200.0));
    let ui = screen(column((button("a"), input("b", ""), text("c"), own)).stretch().fill());
    assert_eq!(["a", "b", "c", "d", "e", "f"].map(|l| find(&ui, l).rect.w), [400.0, 400.0, 400.0, 120.0, 50.0, 200.0]);
}

#[test]
fn a_set_width_stays_and_a_largest_width_shrinks_with_the_window() {
    let full = |label: &str| column(button(label)).stretch();
    let mut ui = Ui::new(column((full("set").width(200.0), full("most").max_width(300.0).fill())), font());
    let mut widths = |window: f32| {
        ui.resize(window, 300.0, 1.0);
        ui.frame(0.0);
        ["set", "most"].map(|l| find(&ui, l).rect.w)
    };
    assert_eq!(widths(400.0), [200.0, 300.0]);
    assert_eq!(widths(150.0), [200.0, 150.0]);
    let ui = screen(column((column("a").max_width(300.0), row(("b", "c")).max_width(5.0))));
    assert!(find(&ui, "a").rect.w < 20.0, "a largest width does not make a container wider");
}

#[test]
fn what_a_child_cannot_take_goes_to_the_others() {
    let small = column("small").grow(1.0).max_width(40.0);
    let ui = screen(row((text("a").grow(1.0), small, scroll(column("s").width(30.0)), text("b").grow(1.0))));
    near(find(&ui, "a").rect.w, 165.0);
    near(find(&ui, "b").rect.w, 165.0);
    near(find(&ui, "b").rect.x, 165.0 + 40.0 + 30.0);
    let boxed = |label: &str, share: f32, most: f32| column(button(label)).stretch().grow(share).max_width(most);
    let ui = screen(row((boxed("c", 1.0, 60.0), boxed("d", 4.0, 200.0), text("e").grow(1.0))).width(310.0));
    assert_eq!(["c", "d", "e"].map(|l| find(&ui, l).rect.w), [55.0, 200.0, 55.0]);
}

#[test]
fn space_is_shared_out_inside_a_scrolling_area() {
    let ui = screen(scroll(column((
        row((text("left").grow(1.0), button("edge"))),
        column((text("top").grow(1.0), text("low"))),
        column((text("one").grow(1.0), column(("three", "y", "z")).grow(1.0))),
        column((button("a"), button("회 버튼을"))).stretch(),
        row((column(vec!["x"; 3]), button("tall"))).stretch(),
        row((component(|_: &mut Cx| column(text(LONG)).grow(1.0)), button("beside"))),
    ))));
    let at = |label: &str| find(&ui, label).rect;
    near(at("edge").x + at("edge").w, 400.0);
    near(at("low").y, at("top").y + LINE);
    near(at("a").y, at("three").y + 3.0 * LINE);
    near(at("a").w, at("회 버튼을").w);
    near(at("tall").h, 3.0 * LINE);
    near(at("beside").x + at("beside").w, 400.0);
    assert!(at(LONG).h > LINE);
}

#[test]
fn space_is_shared_out_inside_a_list_row() {
    let mut ui = screen(list(100, 50.0, |i| {
        let menu = column((button(format!("a{i}")), button(format!("테스트{i}")))).stretch();
        row((component(move |_: &mut Cx| column(text(format!("t{i}"))).grow(1.0)), button(format!("b{i}")), menu)).padding(10.0)
    }));
    ui.scroll_by(10.0, 10.0, 1000.0, false);
    ui.frame(0.0);
    let at = |label: &str| find(&ui, label).rect;
    near(at("테스트21").x + at("테스트21").w, 390.0);
    near(at("a21").w, at("테스트21").w);
    near(at("b21").x + at("b21").w, at("a21").x);
    near(at("t21").y, 60.0);
}

#[test]
fn stretching_does_not_build_the_rows_of_a_list_again() {
    let built = Rc::new(Cell::new(0));
    let b = built.clone();
    let rows = move |i: usize| {
        b.set(b.get() + 1);
        text(i.to_string())
    };
    let tall = column(vec!["x"; 40]);
    let mut ui = screen(scroll(column(row((list(1000, 50.0, rows), tall)).stretch()).stretch()));
    let first = built.get();
    ui.resize(400.0, 301.0, 2.0);
    ui.frame(0.0);
    ui.frame(0.0);
    assert_eq!(built.get(), first);
    near(ui.semantics().iter().filter(|s| s.role == Role::Scroll).nth(1).unwrap().rect.h, 40.0 * LINE);
}

#[test]
fn a_stretched_label_stays_on_one_line() {
    for i in 0..400 {
        let pad = i as f32 * 0.137;
        let ui = screen(row(column(column(("회 버튼을 테스트", "a")).padding(pad).stretch()).padding(pad / 3.0).stretch()));
        assert_eq!(find(&ui, "회 버튼을 테스트").rect.h, LINE, "with {pad} around it");
    }
}

#[test]
fn what_has_a_set_size_keeps_it_beside_long_text() {
    let ui = screen(row((text(LONG), column("set").width(100.0).grow(1.0), row((button("a"), button("b"))))));
    let at = |label: &str| find(&ui, label).rect;
    let b = find(&screen(button("b")), "b").rect;
    assert!((at("b").w, at("b").h) == (b.w, b.h) && at("b").x + b.w <= 400.01, "{:?}", at("b"));
    near(at("a").x - at("set").x, 100.0);
    let ui = screen(row((column(column("wide").width(50.0)).max_width(20.0), text("next"))));
    near(find(&ui, "next").rect.x, 20.0);
}

#[test]
fn stretched_scrolling_areas_take_the_whole_size() {
    let areas = |ui: &Ui| ui.semantics().into_iter().filter(|s| s.role == Role::Scroll).map(|s| s.rect).collect::<Vec<_>>();
    let tall = column("tall").padding(60.0);
    let across = areas(&screen(row((list(2, 20.0, |i| text(i.to_string())), scroll(text("s")), tall)).stretch()));
    assert_eq!(across.iter().map(|r| r.h).collect::<Vec<_>>(), [120.0 + LINE; 2]);
    let down = areas(&screen(column((scroll(column("s").width(50.0)), column("w").width(300.0))).stretch()));
    assert_eq!(down[0].w, 300.0);
}

#[test]
fn a_stretched_height_counts_text_at_its_final_width() {
    let mut ui = Ui::new(row((column((text(LONG), column("w").width(300.0))).stretch(), button("b"))).stretch(), font());
    ui.resize(200.0, 300.0, 1.0);
    ui.frame(0.0);
    near(find(&ui, "b").rect.h, find(&ui, LONG).rect.h + LINE);
}

#[test]
fn deeply_nested_stretching_is_measured_in_time() {
    let nested = (0..20).fold(column("deep").into_element(), |inner, _| row(column(inner).stretch()).stretch().into_element());
    near(find(&screen(nested), "deep").rect.y, 0.0);
}

#[test]
fn an_input_takes_its_share_unless_its_width_is_set() {
    let ui = screen(row((input("free", "").grow(1.0), input("set", "").width(90.0).grow(1.0), button("b"))));
    let at = |label: &str| find(&ui, label).rect;
    near(at("b").x + at("b").w, 400.0);
    near(at("set").w, 90.0);
    near(at("free").w, 400.0 - 90.0 - at("b").w);
}

#[test]
fn a_click_does_not_move_the_text_of_a_stretched_input() {
    let mut ui = screen(column((input("i", LONG.repeat(3)), column("w").width(390.0))).stretch());
    focus_input(&mut ui);
    ui.edit(Edit::Left { to: Boundary::Line, select: false });
    ui.frame(0.0);
    let r = find(&ui, "i").rect;
    assert!(ui.place_caret(r.x + 340.0, r.y + 10.0, false));
    let before = ui.caret_rect();
    ui.frame(0.0);
    assert!(before.is_some_and(|c| c.x > 300.0));
    assert_eq!(ui.caret_rect(), before);
}

fn areas(ui: &Ui) -> Vec<Semantics> {
    ui.semantics().into_iter().filter(|s| s.role == Role::Scroll).collect()
}

#[test]
fn stretching_leaves_scrolling_areas_their_size_and_their_end() {
    let lines = |n: usize| scroll(column(vec!["x"; n]));
    let heights = |first: usize, stretched: bool| {
        let both = row((column((lines(first), lines(1))), column("side").width(50.0)));
        let mut ui = screen(if stretched { both.stretch() } else { both });
        ui.scroll_by(5.0, 5.0, 1000.0, false);
        ui.frame(0.0);
        let (long, short) = (areas(&ui)[0].clone(), areas(&ui)[1].clone());
        near((long.scroll.offset + f64::from(long.rect.h)) as f32, first as f32 * LINE);
        [long.rect.h, short.rect.h]
    };
    for stretched in [false, true] {
        assert_eq!(heights(20, stretched), [300.0 - LINE, LINE]);
        assert_eq!(heights(8, stretched), [8.0 * LINE, LINE]);
    }
    let words = "테스트 한글 테스트 한글";
    let ui = screen(column((row((scroll(text(words)), scroll("s"))), text("u"))).stretch());
    assert_eq!(find(&ui, words).rect.h, LINE);
}

#[test]
fn growing_children_of_a_stretched_column_do_not_overlap_when_scrolled() {
    let pair = column((column(vec!["a"; 1]).grow(1.0), column(vec!["b"; 3]).grow(2.0), text("end")));
    let ui = screen(scroll(column((row((pair, button("b"))).stretch(), text("under")))));
    let texts: Vec<_> = ui.semantics().into_iter().filter(|s| s.role == Role::Text && s.label != "b").collect();
    let last_b = ui.semantics().into_iter().rfind(|s| s.role == Role::Text && s.label == "b").unwrap().rect;
    assert_eq!(texts.iter().map(|s| s.rect.y).collect::<Vec<_>>(), [0.0, 4.5 * LINE, 5.5 * LINE]);
    near(last_b.y + last_b.h, 4.5 * LINE);
}

#[test]
fn a_set_height_does_not_change_how_width_is_shared() {
    let ui = screen(row((column("a").grow(1.0), list(2, 20.0, |i| text(i.to_string())).height(100.0))));
    let r = areas(&ui)[0].rect;
    assert_eq!((r.x, r.w), (200.0, 200.0));
    let ui = screen(column((list(20, 20.0, |i| text(i.to_string())).height(200.0), text("rest").grow(1.0))));
    assert_eq!((areas(&ui)[0].rect.h, find(&ui, "rest").rect.h), (200.0, 100.0));
}

#[test]
fn a_limited_child_takes_what_a_scrolling_area_leaves() {
    let row_of = |most: f32, inside: f32| {
        let ui = screen(row((column(button("a")).stretch().grow(1.0).max_width(most), scroll(column("s").width(inside)), button("b").grow(1.0))));
        (find(&ui, "a").rect.w, areas(&ui)[0].rect.w, find(&ui, "b").rect.w)
    };
    assert_eq!(row_of(150.0, 30.0), (150.0, 30.0, 220.0));
    assert_eq!(row_of(40.0, 100.0), (40.0, 100.0, 260.0));
}

#[test]
fn an_input_with_a_set_width_keeps_it_beside_long_text() {
    let ui = screen(row((text(LONG), input("i", "").width(120.0))).gap(10.0));
    near(find(&ui, "i").rect.w, 120.0);
}

#[test]
fn stretched_children_stay_inside_a_largest_width() {
    let ui = screen(row((column((column("wide").width(120.0), button("a"))).padding(5.0).stretch().max_width(80.0), button("b"))));
    assert_eq!((find(&ui, "a").rect.w, find(&ui, "b").rect.x), (70.0, 80.0));
}

#[test]
fn widths_shares_and_wrapping_hold_inside_scrolling_areas_and_list_rows() {
    let full = |label: &str| column(button(label)).stretch();
    let cases = move |i: usize| match i {
        0 => row((button("one").grow(1.0), button("two").grow(2.0))),
        1 => row((full("set").width(200.0), full("most").fill().max_width(150.0))),
        _ => row((text(LONG).grow(1.0), button("b"))),
    };
    for ui in [screen(scroll(column((cases(0), cases(1), cases(2))))), screen(list(3, 60.0, cases))] {
        let at = |label: &str| find(&ui, label).rect;
        near(at("one").w, 400.0 / 3.0);
        near(at("two").w, 800.0 / 3.0);
        assert_eq!((at("set").w, at("most").w), (200.0, 150.0));
        assert!(at(LONG).h > LINE);
        near(at("b").x + at("b").w, 400.0);
    }
}

#[test]
fn a_removed_view_goes_the_way_it_came() {
    let (mut ui, shown, runs) = with_state(false, |shown| {
        column((shown.then(|| boxed(RED, 40.0, 20.0).appear(Motion::slide(0.0, 30.0))), text("after"))).into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    shown.set(true);
    let coming = film(&mut ui, &mut now, RED);
    let [first, last] = [coming[0], *coming.last().unwrap()];
    assert!(first[4] < 0.5 && first[1] > 10.0, "it starts faint and below: {first:?}");
    assert_eq!(last, [0.0, 0.0, 40.0, 20.0, 1.0]);
    assert!(coming.len() > 10, "{}", coming.len());

    shown.set(false);
    let going = film(&mut ui, &mut now, RED);
    assert!(going.len() > 3, "{going:?}");
    assert!(going.windows(2).all(|w| w[1][4] <= w[0][4] && w[1][1] >= w[0][1]), "it fades and sinks: {going:?}");
    assert!(going.last().unwrap()[4] < 0.3, "{going:?}");
    assert_eq!(drawn(&mut ui, now, RED), [] as [[f32; 5]; 0]);
    assert_eq!(find(&ui, "after").rect.y, 0.0, "it takes no space");
    assert_eq!(runs.get(), 3, "a component runs once per change");
}

#[test]
fn a_leaving_view_takes_no_clicks_no_keyboard_and_is_not_read_out() {
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    let (mut ui, shown, _) = with_state(true, move |shown| {
        let (c, s) = (c.clone(), c.clone());
        column((shown.then(|| {
            column((input("name", "").on_submit(move || s.set(s.get() + 1)), button("go").on_click(move || c.set(c.get() + 1)))).padding(5.0).background(RED).appear(Motion::fade())
        }),))
        .into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    let (go, name) = (find(&ui, "go"), find(&ui, "name"));
    let (x, y) = (go.rect.x + 5.0, go.rect.y + 5.0);
    ui.set_focus(Some(name.id), true);
    ui.compose("하", None);
    ui.pointer_pressed(x, y);
    shown.set(false);
    assert_eq!(drawn(&mut ui, now, RED).len(), 1, "it is still drawn");
    assert_eq!(labels(&ui), [] as [&str; 0]);
    assert_eq!((ui.focused(), ui.accepts_text(), ui.cursor()), (None, false, Cursor::Default));
    assert_eq!(ui.pointer_released(x, y), None);
    ui.pointer_pressed(x, y);
    assert_eq!(ui.pointer_released(x, y), None);
    ui.move_focus(false);
    ui.set_focus(Some(name.id), true);
    assert_eq!(ui.focused(), None);
    ui.activate(go.id);
    ui.submit(name.id);
    ui.set_editing(name.id, Editing { text: "late".into(), ..Editing::default() });
    assert_eq!(clicks.get(), 0);
    shown.set(true);
    ui.frame(now);
    assert_eq!(find(&ui, "name").value, "하");
    ui.set_focus(Some(name.id), true);
    assert!(ui.focused().is_some() && !ui.is_composing(), "the syllable was finished when it left");
}

#[test]
fn a_view_that_comes_back_turns_around() {
    let (mut ui, shown, _) = with_state(true, |shown| {
        column((shown.then(|| component(|cx: &mut Cx| {
            let count = cx.state(|| 0);
            row((boxed(RED, 40.0, 20.0), button(format!("n{}", count.get())).on_click(move || count.update(|n| *n += 1)))).appear(Motion::slide(50.0, 0.0))
        })), boxed(Color::WHITE, 40.0, 20.0)))
        .into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    click(&mut ui, "n0");
    shown.set(false);
    let mut before = [0.0; 5];
    for _ in 0..3 {
        now += FRAME;
        before = drawn(&mut ui, now, RED)[0];
    }
    assert!(before[4] < 0.9 && before[4] > 0.2, "half way out: {before:?}");
    shown.set(true);
    let back = film(&mut ui, &mut now, RED);
    assert!((back[0][4] - before[4]).abs() < 0.2 && (back[0][0] - before[0]).abs() < 10.0, "from {before:?} to {:?}", back[0]);
    assert!(back[0][4] < before[4], "it keeps its speed at first: {before:?} to {:?}", back[0]);
    assert_eq!(*back.last().unwrap(), [0.0, 0.0, 40.0, 20.0, 1.0]);
    assert_eq!(labels(&ui), ["n1"], "it is the same view, with its state");
}

#[test]
fn a_layer_fades_out_and_gives_the_keyboard_back_at_once() {
    let mut ui = open_dialog();
    let mut now = 0.0;
    film(&mut ui, &mut now, Color::rgb(13, 20, 51));
    let backdrop = |ui: &mut Ui, now: f64| ui.frame(now).quads.iter().find(|q| q.rect == [0.0, 0.0, 400.0, 300.0]).map_or(0.0, |q| q.color[3]);
    assert_eq!(backdrop(&mut ui, now), 0.45);
    assert!(ui.dismiss());
    now += FRAME;
    backdrop(&mut ui, now);
    now += FRAME;
    let faint = backdrop(&mut ui, now);
    assert!(faint > 0.1 && faint < 0.45, "{faint}");
    assert_eq!(ui.focused(), Some(find(&ui, "open").id));
    assert!(!find(&ui, "open").inert && !ui.dismiss() && !ui.dismiss_at(200.0, 250.0));
    let behind = find(&ui, "behind 0").rect;
    ui.pointer_moved(behind.x + 5.0, behind.y + 5.0);
    assert_eq!(ui.cursor(), Cursor::Pointer);
    ui.pointer_left();
    film(&mut ui, &mut now, RED);
    assert_eq!(backdrop(&mut ui, now), 0.0);
}

#[test]
fn what_is_inside_a_leaving_layer_goes_with_it() {
    let (mut ui, shown, _) = with_state(true, |shown| {
        let menu = layer("inner", boxed(RED, 30.0, 30.0)).below();
        column(shown.then(|| layer("outer", column((text("in"), menu))))).into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    shown.set(false);
    let going = film(&mut ui, &mut now, RED);
    assert!(going.len() > 3 && going.last().unwrap()[4] < 0.3, "{going:?}");
    assert!(ui.semantics().is_empty());
    assert_eq!(drawn(&mut ui, now, RED).len(), 0);
}

#[test]
fn a_missing_view_keeps_the_place_of_the_ones_after_it() {
    let (mut ui, shown, _) = with_state(false, |shown| column((shown.then(|| input("first", "")), input("second", ""))).into_element());
    let second = find(&ui, "second");
    ui.set_focus(Some(second.id), false);
    ui.commit("가");
    shown.set(true);
    ui.frame(0.0);
    assert_eq!((labels(&ui), ui.focused()), (vec!["first".into(), "second".into()], Some(second.id)));
    assert_eq!(find(&ui, "second").value, "가");
}

#[test]
fn a_removed_row_goes_but_scrolled_rows_come_at_once() {
    let (mut ui, first, _) = with_state(0, |first| {
        list(1000, 50.0, move |i| keyed(i + first, boxed(if i + first == 1 { RED } else { Color::WHITE }, 40.0, 20.0).appear(Motion::fade()))).into_element()
    });
    assert_eq!(drawn(&mut ui, 0.0, RED), [[0.0, 50.0, 40.0, 20.0, 1.0]]);
    assert!(!ui.needs_frame());
    ui.scroll_by(5.0, 5.0, 1000.0, false);
    assert!(drawn(&mut ui, 0.0, Color::WHITE).iter().all(|b| b[4] == 1.0));
    ui.scroll_by(5.0, 5.0, -990.0, false);
    ui.frame(0.0);
    first.set(2);
    let mut now = 0.0;
    let going = film(&mut ui, &mut now, RED);
    assert!(going.len() > 3 && going.iter().all(|b| b[1] == 40.0), "{going:?}");
}

fn knob(on: bool) -> kui_core::Element {
    let knob = boxed(RED, 20.0, 20.0).animate();
    row(knob).align_main(if on { Align::End } else { Align::Start }).width(100.0).background(Color::WHITE).into_element()
}

#[test]
fn an_animated_view_moves_to_its_new_place() {
    let (mut ui, on, runs) = with_state(false, knob);
    let mut now = 0.0;
    assert_eq!(drawn(&mut ui, now, RED)[0][0], 0.0);
    assert!(!ui.needs_frame(), "it does not move when it is first put on screen");
    on.set(true);
    let xs: Vec<_> = film(&mut ui, &mut now, RED).iter().map(|b| b[0]).collect();
    assert_eq!((xs[0], *xs.last().unwrap()), (0.0, 80.0));
    assert!(xs.windows(2).all(|w| (w[1] - w[0]).abs() < 20.0) && xs.len() > 15 && xs.len() < 60, "{xs:?}");
    assert_eq!(runs.get(), 2, "no frame of the animation runs the component");
}

/// How many frames it takes to get within a tenth of the end.
fn frames_to_the_end(values: &[f32]) -> usize {
    let (first, last) = (values[0], *values.last().unwrap());
    values.iter().position(|v| (v - last).abs() < 0.1 * (first - last).abs()).unwrap()
}

#[test]
fn a_press_is_faster_than_a_move_and_a_move_than_an_opening_and_none_goes_too_far() {
    let mut now = 0.0;
    let mut ui = screen(button("a"));
    ui.pointer_pressed(5.0, 5.0);
    let mut press = Vec::new();
    while ui.needs_frame() {
        now += FRAME;
        press.push(shapes(&mut ui, now)[0].0[2]);
    }
    let (mut ui, on, _) = with_state(false, knob);
    on.set(true);
    let moving: Vec<_> = film(&mut ui, &mut now, RED).iter().map(|b| b[0]).collect();
    let (mut ui, shown, _) = with_state(false, |shown| column(shown.then(|| boxed(RED, 40.0, 20.0).appear(Motion::slide(0.0, 80.0)))).into_element());
    shown.set(true);
    let opening: Vec<_> = film(&mut ui, &mut now, RED).iter().map(|b| b[1]).collect();
    let times = [&press, &moving, &opening].map(|v| frames_to_the_end(v));
    assert!(times[0] < times[1] && times[1] < times[2], "{times:?}");
    assert!(press.iter().all(|w| *w >= *press.last().unwrap()), "{press:?}");
    assert!(moving.iter().all(|x| *x <= 80.0), "{moving:?}");
    assert!(opening.iter().all(|y| *y >= 0.0), "{opening:?}");
}

#[test]
fn text_and_outlines_change_colour_as_smoothly_as_backgrounds() {
    let blue = Color::rgb(0, 0, 255);
    let (mut ui, on, runs) = with_state(false, move |on| {
        let color = if on { blue } else { RED };
        let framed = |border: Option<Color>| {
            let plain = column(None::<&str>).padding(10.0).background(Color::WHITE);
            if let Some(color) = border { plain.border(color).animate() } else { plain.animate() }
        };
        column((text("a").color(color).animate(), framed(Some(color)), framed(on.then_some(blue)))).into_element()
    });
    let look = |ui: &mut Ui, now: f64| {
        let quads = ui.frame(now).quads;
        let ink = quads.iter().find(|q| q.params[2] == 1.0).unwrap().color;
        let outlines: Vec<_> = quads.iter().filter(|q| q.params[2] == 0.0 && q.rect[2] == 20.0).map(|q| q.color).collect();
        (ink, outlines[0], outlines[1])
    };
    assert_eq!(look(&mut ui, 0.0), (RED.0, RED.0, Color::WHITE.0));
    on.set(true);
    assert_eq!(look(&mut ui, 0.0), (RED.0, RED.0, Color::WHITE.0), "it starts where it was");
    look(&mut ui, FRAME);
    look(&mut ui, 2.0 * FRAME);
    let (ink, outline, new) = look(&mut ui, 3.0 * FRAME);
    for color in [ink, outline] {
        assert!(color[0] > 0.1 && color[0] < 0.9 && color[2] > 0.1 && color[2] < 0.9, "{color:?}");
    }
    assert!(new[0] > 0.1 && new[0] < 0.9 && new[2] == 1.0 && new[3] == 1.0, "an outline that comes goes over from the background: {new:?}");
    let mut now = 3.0 * FRAME;
    while ui.needs_frame() {
        now += FRAME;
        ui.frame(now);
    }
    assert_eq!(look(&mut ui, now), (blue.0, blue.0, blue.0));
    assert_eq!(runs.get(), 2);
}

#[test]
fn a_target_that_changes_on_the_way_keeps_position_and_speed() {
    let (mut ui, on, _) = with_state(false, knob);
    let (mut now, mut xs) = (0.0, Vec::new());
    on.set(true);
    for i in 0..12 {
        if i == 6 {
            on.set(false);
        }
        now += FRAME;
        xs.push(drawn(&mut ui, now, RED)[0][0]);
    }
    let speed: Vec<_> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(speed[4] > 5.0, "it is on its way: {xs:?}");
    assert!(speed[5] > 0.0, "it goes on before it turns: {xs:?}");
    assert!((speed[5] - speed[4]).abs() < 11.0, "{speed:?}");
    assert!(*speed.last().unwrap() < 0.0, "{speed:?}");
    assert_eq!(film(&mut ui, &mut now, RED).last().unwrap()[0], 0.0);
}

#[test]
fn an_animated_view_changes_size_opacity_and_colour_smoothly() {
    let (blue, clear) = (Color::rgb(0, 0, 255), Color::TRANSPARENT);
    let (mut ui, big, _) = with_state(false, move |big| {
        let size = if big { 200.0 } else { 100.0 };
        let shape = boxed(if big { blue } else { RED }, size, size).animate();
        let fading = boxed(if big { Color::WHITE } else { clear }, 10.0, 10.0).opacity(if big { 1.0 } else { 0.5 }).animate();
        column((shape, fading)).into_element()
    });
    big.set(true);
    let mut seen = Vec::new();
    for i in 0..80 {
        let frame = ui.frame(f64::from(i) * FRAME);
        let at = |x: f32, q: &&kui_core::Quad| q.rect[2] == x;
        let shape = frame.quads.iter().find(|q| q.rect[2] >= 100.0).unwrap();
        let faint = frame.quads.iter().find(|q| at(10.0, q)).map_or([0.0; 4], |q| q.color);
        seen.push((shape.rect, shape.color, faint));
    }
    let (first, middle, last) = (seen[0], seen[4], seen[79]);
    assert_eq!((first.0[2], first.0[3], first.1), (100.0, 100.0, RED.0));
    assert!(middle.0[2] > 110.0 && middle.0[2] < 190.0 && middle.0[2] == middle.0[3], "{middle:?}");
    assert!(middle.1[0] > 0.1 && middle.1[2] > 0.1 && middle.1[0] < 0.9, "{middle:?}");
    assert!(middle.2[3] > 0.05 && middle.2[3] < 0.95, "{middle:?}");
    assert!(middle.2[..3].iter().all(|c| *c > 0.99), "a colour that starts clear does not pass through black: {middle:?}");
    assert_eq!((last.0[2], last.1, last.2), (200.0, blue.0, Color::WHITE.0));
    assert!(!ui.needs_frame());
}

#[test]
fn no_frame_is_drawn_after_the_last_change() {
    let (mut ui, on, _) = with_state(false, |on| boxed(RED, 10.0, 10.0).opacity(if on { 1.0 } else { 0.5 }).animate().into_element());
    let mut now = 0.0;
    ui.frame(now);
    on.set(true);
    let shots = film(&mut ui, &mut now, RED);
    let [.., before, last] = shots[..] else { panic!("{shots:?}") };
    assert!(before != last && last[4] == 1.0, "{before:?} {last:?}");
}

#[test]
fn a_view_without_animate_jumps() {
    let shade = |ui: &mut Ui| ui.frame(0.0).quads.iter().find(|q| q.rect[2] == 7.0).unwrap().color;
    let grey = Color([0.4, 0.4, 0.4, 0.5]);
    let (mut ui, on, _) = with_state(false, move |on| boxed(if on { grey } else { RED }, 7.0, 7.0).into_element());
    assert_eq!(shade(&mut ui), RED.0);
    on.set(true);
    assert!(shade(&mut ui).iter().zip(grey.0).all(|(a, b)| (a - b).abs() < 0.001));

    let (mut ui, on, _) = with_state(false, |on| {
        row(boxed(RED, if on { 60.0 } else { 20.0 }, 20.0).opacity(if on { 0.5 } else { 1.0 })).align_main(if on { Align::End } else { Align::Start }).width(100.0).into_element()
    });
    on.set(true);
    assert_eq!(drawn(&mut ui, 0.0, RED), [[40.0, 0.0, 60.0, 20.0, 0.5]]);
    assert!(!ui.needs_frame());
}

#[test]
fn an_animated_view_goes_along_with_scrolling_resizing_and_its_container() {
    let (mut ui, extra, _) = with_state(false, |extra| {
        let end = row(boxed(RED, 20.0, 20.0).animate()).align_main(Align::End).fill();
        scroll(column((extra.then(|| boxed(Color::WHITE, 10.0, 40.0)), column(end).width(100.0), column(vec!["x"; 40])))).into_element()
    });
    extra.set(true);
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][1], 40.0, "its container moved");
    ui.scroll_by(5.0, 5.0, 25.0, false);
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][1], 15.0, "scrolling");
    assert!(!ui.needs_frame());

    let mut ui = screen(row(boxed(RED, 20.0, 20.0).animate()).align_main(Align::End).fill());
    ui.resize(300.0, 300.0, 2.0);
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][0], 280.0, "resizing the window");
    assert!(!ui.needs_frame());
}

#[test]
fn animated_views_inside_each_other_move_as_one() {
    let (mut ui, open, _) = with_state(false, |open| {
        let card = column((open.then(|| boxed(Color::WHITE, 40.0, 60.0)), component(|_: &mut Cx| boxed(RED, 40.0, 20.0)).animate())).animate();
        column(card).align_main(Align::Center).fill().into_element()
    });
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][1], 140.0);
    open.set(true);
    let mut now = 0.0;
    let ys: Vec<_> = film(&mut ui, &mut now, RED).iter().map(|b| b[1]).collect();
    assert_eq!((ys[0], *ys.last().unwrap()), (140.0, 170.0));
    assert!(ys.iter().all(|y| *y >= 140.0 && *y < 175.0), "{ys:?}");
}

#[test]
fn a_view_leaves_from_where_it_was_while_the_others_close_up() {
    let (mut ui, first, _) = with_state(true, |first| {
        let toast = |color| boxed(color, 50.0, 40.0).animate().appear(Motion::fade());
        let toasts = column((first.then(|| keyed("a", toast(RED))), keyed("b", toast(Color::WHITE)))).animate();
        layer("toasts", toasts).corner().into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    assert_eq!(drawn(&mut ui, now, RED)[0][1], 200.0);
    first.set(false);
    let mut both = Vec::new();
    for _ in 0..4 {
        now += FRAME;
        both.push((drawn(&mut ui, now, RED)[0][1], drawn(&mut ui, now, Color::WHITE)[0][1]));
    }
    let frame = ui.frame(now);
    let at = |color: Color| frame.quads.iter().position(|q| q.color[..3] == color.0[..3]);
    assert!(at(RED) < at(Color::WHITE), "it goes behind the others");
    assert!(both.iter().all(|(a, b)| (a - 200.0).abs() < 0.6 && (b - 240.0).abs() < 0.6), "{both:?}");
}

#[test]
fn a_leaving_view_stays_in_place_while_its_column_moves() {
    let (mut ui, first, _) = with_state(true, |first| {
        let above = (!first).then(|| boxed(Color::WHITE, 50.0, 100.0));
        let moving = column((first.then(|| boxed(RED, 50.0, 40.0).appear(Motion::fade())), text("after"))).animate();
        column((above, moving)).into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    let before = drawn(&mut ui, now, RED)[0][1];
    first.set(false);
    let going = film(&mut ui, &mut now, RED);
    assert!(going.len() > 3, "{going:?}");
    assert!(going.iter().all(|b| (b[1] - before).abs() < 0.6), "from {before}: {going:?}");
}

#[test]
fn an_animated_layer_moves_what_is_in_it() {
    let (mut ui, wide, _) = with_state(false, |wide| column(layer("card", boxed(RED, if wide { 200.0 } else { 100.0 }, 40.0)).animate()).into_element());
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    wide.set(true);
    let shots = film(&mut ui, &mut now, RED);
    assert_eq!((shots[0], *shots.last().unwrap()), ([150.0, 130.0, 100.0, 40.0, 1.0], [100.0, 130.0, 200.0, 40.0, 1.0]));
    assert!(shots.iter().all(|b| (b[0] + b[2] / 2.0 - 200.0).abs() < 0.6), "it stays in the middle: {shots:?}");
}

#[test]
fn a_leaving_menu_stays_with_its_button() {
    let (mut ui, open, _) = with_state(true, |open| {
        let menu = open.then(|| layer("menu", boxed(RED, 30.0, 30.0)).below());
        column(((!open).then(|| boxed(Color::WHITE, 10.0, 50.0)), column((button("b"), menu)).animate())).into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    let y = drawn(&mut ui, now, RED)[0][1];
    open.set(false);
    now += FRAME;
    assert_eq!(drawn(&mut ui, now, RED)[0][1], y);
    now += FRAME;
    let later = drawn(&mut ui, now, RED)[0][1];
    assert!(later > y && later < y + 50.0, "{y} to {later}");
}

#[test]
fn reduced_motion_goes_straight_to_the_target() {
    let (mut ui, on, runs) = with_state(false, |on| {
        let toast = on.then(|| boxed(Color::rgb(0, 255, 0), 40.0, 20.0).appear(Motion::slide(0.0, 30.0)));
        let dialog = on.then(|| layer("l", boxed(Color::rgb(0, 0, 255), 40.0, 20.0)));
        column((knob(on), toast, dialog, button("b"), scroll(column(vec!["x"; 40])))).into_element()
    });
    ui.set_reduced_motion(true);
    on.set(true);
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][0], 80.0);
    assert_eq!(drawn(&mut ui, 0.0, Color::rgb(0, 255, 0)), [[0.0, 20.0, 40.0, 20.0, 1.0]]);
    assert_eq!(drawn(&mut ui, 0.0, Color::rgb(0, 0, 255))[0][4], 1.0);
    assert!(!ui.needs_frame());
    let b = find(&ui, "b").rect;
    ui.pointer_moved(b.x + 5.0, b.y + 5.0);
    ui.scroll_by(5.0, 200.0, 40.0, true);
    ui.frame(0.0);
    assert_eq!(ui.semantics().iter().find(|s| s.role == Role::Scroll).unwrap().scroll.offset, 40.0);
    assert!(!ui.needs_frame(), "hovering and a wheel do not start an animation either");
    on.set(false);
    assert_eq!(drawn(&mut ui, 0.0, Color::rgb(0, 255, 0)).len() + drawn(&mut ui, 0.0, Color::rgb(0, 0, 255)).len(), 0);
    assert!(!ui.needs_frame());

    on.set(true);
    ui.set_reduced_motion(false);
    assert_eq!(drawn(&mut ui, 1.0, RED)[0][0], 0.0);
    assert!(ui.needs_frame());
    ui.set_reduced_motion(true);
    assert!(ui.needs_frame());
    assert_eq!(drawn(&mut ui, 1.1, RED)[0][0], 80.0, "asking for it on the way ends the way");
    assert!(!ui.needs_frame());
    assert_eq!(runs.get(), 4);
}

#[test]
fn a_leaving_component_does_not_run_and_is_dropped_when_it_is_gone() {
    let (kept, runs) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(0)));
    let (k, r, value) = (kept.clone(), runs.clone(), Rc::new(()));
    let v = value.clone();
    let (mut ui, shown, _) = with_state(true, move |shown| {
        let (k, r, v) = (k.clone(), r.clone(), v.clone());
        let child = move |cx: &mut Cx| {
            let n = cx.state(|| 0);
            let v = v.clone();
            cx.state(move || v);
            k.set(Some(n));
            r.set(r.get() + 1);
            column((text(format!("n{}", n.get())), boxed(RED, 10.0, 10.0))).appear(Motion::fade())
        };
        column(shown.then(|| component(child))).into_element()
    });
    let mut now = 0.0;
    film(&mut ui, &mut now, RED);
    let n: State<i32> = kept.get().unwrap();
    let (before, holders) = (runs.get(), Rc::strong_count(&value));
    n.set(1);
    shown.set(false);
    ui.frame(now);
    n.set(2);
    ui.frame(now);
    assert_eq!(runs.get(), before);
    shown.set(true);
    ui.frame(now);
    assert_eq!((labels(&ui), runs.get()), (vec!["n2".to_string()], before + 1));
    shown.set(false);
    film(&mut ui, &mut now, RED);
    assert!(Rc::strong_count(&value) < holders, "its state is dropped");
    n.set(3);
    assert!(!ui.needs_frame());
}

#[test]
fn a_view_comes_back_in_its_own_place() {
    let (mut ui, shown, _) = with_state([true, true], |[a, b]| {
        column((a.then(|| text("a").appear(Motion::fade())), b.then(|| text("b").appear(Motion::fade())))).into_element()
    });
    film(&mut ui, &mut 0.0, RED);
    let b = find(&ui, "b").id;
    shown.set([false, false]);
    ui.frame(9.0);
    shown.set([false, true]);
    ui.frame(9.0);
    assert_eq!(find(&ui, "b").id, b);
}

#[test]
fn a_centred_layer_moves_with_its_own_motion_and_not_with_its_container() {
    let (mut ui, state, _) = with_state((false, false), |(shown, moved)| {
        let dialog = shown.then(|| component(|_: &mut Cx| layer("l", boxed(RED, 40.0, 20.0))).appear(Motion::slide(0.0, 30.0)));
        column((moved.then(|| boxed(Color::WHITE, 10.0, 50.0)), column(dialog).animate())).into_element()
    });
    let mut now = 0.0;
    state.set((true, false));
    let coming = film(&mut ui, &mut now, RED);
    assert!(coming[0][1] > 145.0 && coming.last().unwrap()[1] == 140.0, "{coming:?}");
    state.set((true, true));
    assert!(film(&mut ui, &mut now, RED).iter().all(|b| b[1] == 140.0));
}

#[test]
fn what_scrolls_or_hangs_inside_a_moving_view_starts_where_it_was() {
    for hangs in [false, true] {
        let (mut ui, moved, _) = with_state(false, move |moved| {
            let inside = column((moved.then(|| boxed(Color::WHITE, 10.0, 20.0)), boxed(RED, 40.0, 10.0).animate()));
            let holder = if hangs { layer("l", inside).below().into_element() } else { scroll(inside).height(80.0).into_element() };
            column((moved.then(|| boxed(Color::WHITE, 10.0, 40.0)), column((text("x"), holder)).animate())).into_element()
        });
        let mut now = 0.0;
        film(&mut ui, &mut now, RED);
        let before = drawn(&mut ui, now, RED)[0];
        moved.set(true);
        let shots = film(&mut ui, &mut now, RED);
        assert_eq!((shots[0], shots.last().unwrap()[1]), (before, before[1] + 60.0), "hangs: {hangs}");
    }
}

#[test]
fn a_box_that_changes_size_cuts_what_is_in_it() {
    let clips = |back: Color| {
        let (mut ui, big, _) = with_state(false, move |big| column((boxed(RED, 10.0, 20.0), big.then(|| boxed(Color::rgb(0, 0, 255), 10.0, 80.0)))).background(back).animate().into_element());
        big.set(true);
        ui.frame(0.0);
        ui.frame(FRAME * 3.0);
        let quads = ui.frame(FRAME * 6.0).quads;
        let cut = quads.iter().find(|q| q.color == [0.0, 0.0, 1.0, 1.0]).unwrap().clip[3];
        (cut, quads.iter().find(|q| q.color == back.0).map(|q| q.rect[3]))
    };
    let (cut, height) = clips(Color::WHITE);
    assert!(cut > 20.0 && cut < 100.0 && Some(cut) == height, "{cut} and {height:?}");
    assert!(clips(Color::TRANSPARENT).0 > 1000.0, "without a background there is no box to stay in");
}

#[test]
fn a_shrinking_box_never_turns_inside_out() {
    let (mut ui, gone, _) = with_state(false, |gone| boxed(RED, if gone { 0.0 } else { 300.0 }, 20.0).animate().into_element());
    gone.set(true);
    let widths: Vec<_> = film(&mut ui, &mut 0.0, RED).iter().map(|b| b[2]).collect();
    assert!(widths.iter().all(|w| *w >= 0.0) && widths[3] > 0.0, "{widths:?}");
}

#[test]
fn only_the_view_that_asks_is_animated() {
    let (mut ui, on, _) = with_state(false, |on| {
        row(boxed(RED, 20.0, 20.0)).align_main(if on { Align::End } else { Align::Start }).width(100.0).animate()
    });
    on.set(true);
    assert_eq!(drawn(&mut ui, 0.0, RED)[0][0], 80.0);
    assert!(!ui.needs_frame());
}

#[test]
fn a_scrolled_row_stays_the_same_view_when_the_data_changes() {
    let (mut ui, version, _) = with_state(0, |version| list(1000, 50.0, move |i| row((button(format!("b{i}")), text(format!("v{version}"))))).into_element());
    ui.scroll_by(5.0, 5.0, 1000.0, false);
    ui.frame(0.0);
    let id = find(&ui, "b21").id;
    ui.set_focus(Some(id), false);
    version.set(1);
    ui.frame(0.0);
    assert_eq!((find(&ui, "b21").id, ui.focused()), (id, Some(id)));
}

#[test]
fn the_last_frame_of_a_scroll_shows_where_it_ends() {
    for reduced in [false, true] {
        let mut ui = screen(scroll(column((0..60).map(|i| button(format!("b{i}"))).collect::<Vec<_>>())));
        ui.set_reduced_motion(reduced);
        let mut now = 0.0;
        for step in 1..4 {
            ui.scroll_by(5.0, 5.0, 4.0, true);
            film(&mut ui, &mut now, RED);
            assert_eq!(find(&ui, "b0").rect.y, -4.0 * step as f32, "reduced: {reduced}");
        }
        ui.move_focus(true);
        film(&mut ui, &mut now, RED);
        let last = find(&ui, "b59").rect;
        assert!(last.y > 200.0 && last.y + last.h <= 300.0, "reduced: {reduced}, {last:?}");
    }
    let mut ui = screen(list(1000, 50.0, |i| text(format!("row {i}"))));
    ui.set_reduced_motion(true);
    ui.pointer_moved(5.0, 5.0);
    ui.scroll_step(ScrollStep::End);
    ui.frame(0.0);
    assert!(!ui.needs_frame());
    assert_eq!(rows(&ui).last().unwrap(), "row 999", "the rows at the end are built");
}

fn numbered(rows: Vec<usize>) -> kui_core::Element {
    list(rows.len(), 50.0, move |i| {
        let n = rows[i];
        let color = Color([n as f32 / 200.0, 0.0, 1.0, 1.0]);
        keyed(n, row((boxed(color, 40.0, 20.0), button(format!("b{n}")))).appear(Motion::slide(30.0, 0.0)))
    })
    .into_element()
}

fn row_opacity(ui: &mut Ui, now: f64, n: usize) -> Vec<f32> {
    drawn(ui, now, Color([n as f32 / 200.0, 0.0, 1.0, 1.0])).iter().map(|b| b[4]).collect()
}

#[test]
fn rows_come_and_go_with_the_data_at_the_end_of_a_list() {
    let change = |from: Vec<usize>, to: Vec<usize>, scrolled: f32| {
        let (mut ui, rows, _) = with_state(from, numbered);
        ui.scroll_by(5.0, 5.0, scrolled, false);
        ui.frame(0.0);
        rows.set(to);
        let mut now = 0.0;
        for _ in 0..3 {
            now += FRAME;
            ui.frame(now);
        }
        ui
    };
    let now = 3.0 * FRAME;
    let mut ui = change(vec![1, 2, 3, 4], vec![2, 3, 4], 0.0);
    assert!(row_opacity(&mut ui, now, 1)[0] < 0.9, "1 goes");
    assert_eq!(row_opacity(&mut ui, now, 4), [1.0], "4 stays");
    let mut ui = change(vec![1, 2, 3, 4], vec![1, 2, 3], 0.0);
    assert!(row_opacity(&mut ui, now, 4)[0] < 0.9, "the last one goes");
    let mut ui = change(vec![1, 2, 3], vec![1, 2, 3, 9], 0.0);
    assert!(row_opacity(&mut ui, now, 9)[0] < 0.9, "one added at the end comes");
    let mut ui = change(vec![1, 2, 3, 4], vec![9, 1, 2, 3, 4], 0.0);
    assert!(row_opacity(&mut ui, now, 9)[0] < 0.9, "one added at the start comes");
    assert_eq!(row_opacity(&mut ui, now, 4), [1.0], "4 is drawn once");
    let mut ui = change((0..100).collect(), (0..100).filter(|n| *n != 96).collect(), 9000.0);
    assert_eq!(row_opacity(&mut ui, now, 99), [1.0], "the end of a long list");

    let mut ui = change((0..100).collect(), (0..100).filter(|n| !(2..6).contains(n)).collect(), 0.0);
    assert!(row_opacity(&mut ui, now, 2)[0] < 0.9);
    assert_eq!(row_opacity(&mut ui, now, 9), [1.0], "a row that moves up into view is there at once");
    let mut ui = change((0..100).collect(), (150..155).chain(0..100).collect(), 1000.0);
    assert!((10..30).all(|n| row_opacity(&mut ui, now, n).iter().all(|o| *o == 1.0)), "a row that is pushed out of view does not go");
    let mut ui = change((0..100).collect(), (5..100).collect(), 1000.0);
    assert!((10..40).all(|n| row_opacity(&mut ui, now, n).iter().all(|o| *o == 1.0)), "nor one that is pulled out of it");
}

#[test]
fn the_last_row_keeps_its_state_when_an_earlier_one_is_removed() {
    let (mut ui, rows, _) = with_state(vec![1, 2, 3], numbered);
    let id = find(&ui, "b3").id;
    ui.set_focus(Some(id), false);
    rows.set(vec![2, 3]);
    ui.frame(0.0);
    assert_eq!((find(&ui, "b3").id, ui.focused()), (id, Some(id)));
}

#[test]
fn a_leaving_menu_made_by_a_component_stays_with_its_button() {
    for wrapped in [false, true] {
        let (mut ui, open, _) = with_state(true, move |open| {
            let menu = open.then(|| {
                let menu = component(|_: &mut Cx| layer("menu", boxed(RED, 30.0, 30.0)).below());
                if wrapped { themed(Theme::dark(), menu) } else { menu }
            });
            column(((!open).then(|| boxed(Color::WHITE, 10.0, 50.0)), column((button("b"), menu)).animate())).into_element()
        });
        let mut now = 0.0;
        film(&mut ui, &mut now, RED);
        let y = drawn(&mut ui, now, RED)[0][1];
        open.set(false);
        now += FRAME;
        assert_eq!(drawn(&mut ui, now, RED)[0][1], y);
    }
}

#[test]
fn what_comes_back_tells_the_platform_where_it_is() {
    let (mut ui, shown, _) = with_state(true, |shown| {
        let inside = move || column((input("long", ""), scroll(column(vec!["x"; 40])).height(100.0)));
        column(shown.then(|| layer("l", inside()))).into_element()
    });
    ui.frame(0.0);
    let id = |ui: &Ui, role: Role| ui.semantics().into_iter().find(|s| s.role == role).unwrap().id;
    let (area, field) = (id(&ui, Role::Scroll), id(&ui, Role::Input));
    ui.set_scroll(area, 300.0);
    ui.set_editing(field, Editing { text: "x".repeat(80), scroll: 200.0, ..Editing::default() });
    for now in [1.0, 1.02] {
        ui.frame(now);
    }
    ui.take_scroll_moves();
    shown.set(false);
    ui.frame(1.04);
    shown.set(true);
    ui.frame(1.06);
    assert_eq!(ui.take_scroll_moves(), [(area, 300.0)]);
    ui.set_focus(Some(field), false);
    let (caret, field) = (ui.caret_rect().unwrap(), find(&ui, "long").rect);
    assert!(caret.x >= field.x, "a new text field starts at the left: {caret:?} in {field:?}");
}
