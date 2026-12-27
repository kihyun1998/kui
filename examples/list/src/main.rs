use kui::prelude::*;

const COUNT: usize = 10_000;

pub fn mail(cx: &mut Cx) -> impl View {
    let removed = cx.state(Vec::<usize>::new);
    let asked = cx.state(|| None::<usize>);
    let menu = cx.state(|| false);
    let dark = cx.state(|| false);

    let close_menu = move || menu.set(false);
    let options = column((
        button(if dark.get() { "밝게 보기" } else { "어둡게 보기" }).secondary().on_click(move || {
            dark.update(|d| *d = !*d);
            close_menu();
        }),
        button("모두 되돌리기").secondary().on_click(move || {
            removed.set(Vec::new());
            close_menu();
        }),
    ))
    .gap(8.0)
    .padding(12.0)
    .background(Token::Surface)
    .border(Token::Border)
    .radius(Radius::Control);

    let header = row((
        text(format!("받은 편지 {}통", COUNT - removed.with(Vec::len))).size(24.0),
        column((button("메뉴").secondary().on_click(move || menu.set(true)), menu.get().then(|| layer("메뉴", options).below().on_dismiss(close_menu)))),
    ))
    .gap(20.0)
    .align_cross(Align::Center);

    let rows = list(COUNT, 72.0, move |i| {
        let gone = removed.with(|r| r.contains(&i));
        let note = if gone { "지운 편지입니다".to_string() } else { format!("{}번째 편지의 내용이 여기에 나옵니다", i + 1) };
        row((
            column((text(format!("편지 {}", i + 1)).color(if gone { Token::Muted } else { Token::Text }), text(note).size(13.0).color(Token::Muted))).grow(1.0),
            (!gone).then(|| button("지우기").secondary().on_click(move || asked.set(Some(i)))),
        ))
        .gap(24.0)
        .padding(12.0)
        .align_cross(Align::Center)
    });

    let question = asked.get().map(|i| {
        let answer = column((
            text(format!("편지 {}을(를) 지울까요?", i + 1)).size(20.0),
            text("메뉴에서 되돌릴 수 있습니다.").color(Token::Muted),
            row((
                button("지우기").on_click(move || {
                    removed.update(move |r| r.push(i));
                    asked.set(None);
                }),
                button("취소").secondary().on_click(move || asked.set(None)),
            ))
            .gap(12.0),
        ))
        .gap(16.0)
        .padding(24.0)
        .background(Token::Surface)
        .radius(Radius::Panel);
        layer("편지 지우기", answer).modal().on_dismiss(move || asked.set(None))
    });

    themed(if dark.get() { Theme::dark() } else { Theme::light() }, column((header, rows, question)).gap(12.0).padding(20.0).fill())
}

fn main() {
    App::new(mail).title("kui 긴 목록").size(560.0, 640.0).font(*include_bytes!("../../../assets/fonts/NotoSansKR-hangul.ttf")).run();
}
