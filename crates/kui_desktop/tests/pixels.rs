use kui_core::{Color, Cx, Theme, Ui, button, column, component, dialog, text, themed};
use kui_desktop::render_to_pixels;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/KuiSans-counter.ttf");

#[test]
fn draws_shapes_and_text_in_their_place() {
    let red = Color::rgb(255, 0, 0);
    let theme = Theme { background: Color::rgb(246, 247, 249), ..Theme::light() };
    let label = column(text("한글").size(40.0).color(Color::WHITE)).center().fill().background(red).radius(20.0);
    let mut ui = Ui::new(themed(theme, column(label).padding(20.0).fill()), vec![FONT.to_vec()]);
    let (w, h) = (400usize, 300usize);
    let pixels = render_to_pixels(&mut ui, w as u32, h as u32, 2.0);
    let at = |x: usize, y: usize| <[u8; 4]>::try_from(&pixels[(y * w + x) * 4..][..4]).unwrap();
    assert_eq!(at(5, 5), [246, 247, 249, 255], "background");
    assert_eq!(at(42, 42), [246, 247, 249, 255], "outside the rounded corner");
    assert_eq!(at(200, 45), [255, 0, 0, 255], "inside the box");
    let white = |xs: std::ops::Range<usize>| xs.flat_map(|x| (0..h).map(move |y| (x, y))).filter(|(x, y)| at(*x, *y) == [255; 4]).count();
    assert!(white(120..280) > 300, "text in the middle");
    assert_eq!(white(40..110) + white(290..360), 0, "no text at the sides");
}

#[test]
fn what_is_in_a_growing_dialog_is_cut_to_its_round_corners() {
    let (red, line) = (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
    let root = component(move |cx: &mut Cx| {
        let open = cx.state(|| false);
        let block = column(None::<&str>).padding(80.0).background(red);
        themed(Theme { border: line, ..Theme::light() }, column((button("한글").on_click(move || open.set(true)), open.get().then(|| dialog("한글", block)))))
    });
    let mut ui = Ui::new(root, vec![FONT.to_vec()]);
    ui.resize(400.0, 300.0, 2.0);
    ui.frame(0.0);
    let ask = ui.semantics()[0].id;
    ui.activate(ask);
    let edge = |ui: &mut Ui, now: f64| *ui.frame(now).quads.iter().find(|q| q.color == line.0).unwrap();
    let mut now = 0.0;
    while edge(&mut ui, now).rect[2] < 250.0 {
        now += 1.0 / 60.0;
    }
    let edge = edge(&mut ui, now);
    let [right, bottom] = [0, 1].map(|d| ((edge.rect[d] + edge.rect[d + 2]) * 2.0) as usize);
    let radius = (edge.params[0] * 2.0) as usize;
    assert!(right < 700 && radius > 25, "it is on its way: {edge:?}");

    let (w, h) = (800usize, 600usize);
    let pixels = render_to_pixels(&mut ui, w as u32, h as u32, 2.0);
    let redness = |x: usize, y: usize| i32::from(pixels[(y * w + x) * 4]) - i32::from(pixels[(y * w + x) * 4 + 1]);
    let corner = |from: usize| (from..radius).map(|d| redness(right - 1 - d, bottom - 1 - d)).collect::<Vec<_>>();
    let outside = (radius as f32 * (1.0 - 0.5f32.sqrt())) as usize;
    assert!(redness(right - 60, bottom - 4) > 60 && redness(right - 4, bottom - 60) > 60, "it reaches both edges");
    assert!(corner(0)[..outside - 1].iter().all(|r| *r < 5), "nothing is outside the round corner: {:?}", corner(0));
    assert!(corner(outside + 3).iter().all(|r| *r > 60), "it reaches the corner: {:?}", corner(0));
}
