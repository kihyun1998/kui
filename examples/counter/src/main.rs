use kui::prelude::*;

fn counter(cx: &mut Cx) -> impl View + use<> {
    let count = cx.state(|| 0);
    column((
        text(format!("{}회", count.get())).size(48.0),
        text("버튼을 눌러 보세요").color(Color::rgb(107, 115, 130)),
        row((
            button("증가").on_click(move || count.update(|n| *n += 1)),
            button("감소").on_click(move || count.update(|n| *n -= 1)),
            button("처음으로").on_click(move || count.set(0)),
        ))
        .gap(12.0),
    ))
    .gap(16.0)
    .center()
    .fill()
}

fn main() {
    App::new(counter).title("kui 카운터").font(*include_bytes!("../../../assets/fonts/NotoSansKR-counter.ttf")).run();
}
