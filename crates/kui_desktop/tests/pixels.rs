use kui_core::{Color, Theme, Ui, column, text, themed};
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
