use kui::prelude::*;

const VIEWS: [&str; 3] = ["지구본", "지도", "하루"];

fn heading(name: &str) -> impl View {
    text(name).size(17.0).weight(Weight::Semibold)
}

fn about(view: usize) -> impl View {
    let note = ["둥근 지구에서 봅니다.", "펼친 지도에서 봅니다.\n태평양이 가운데에 옵니다.", "이슈마다 하루의 흐름을 봅니다."][view];
    column((text(note).color(Token::Secondary), (view == 1).then(|| checkbox("국경 표시", true)))).gap(8.0)
}

pub fn controls(cx: &mut Cx) -> impl View {
    let dark = cx.state(|| false);
    let agreed = cx.state(|| false);
    let view = cx.state(|| 0);
    let sent = cx.state(|| 0);

    let choices = card((
        heading("Checkbox · Switch"),
        checkbox("알림에 동의합니다", agreed.get()).on_change(move |v| agreed.set(v)),
        checkbox("소식도 받습니다", true),
        switch("어두운 화면", dark.get()).on_change(move |v| dark.set(v)),
        switch("소리", true),
    ))
    .gap(8.0)
    .stretch();

    let views = card((
        heading("Tabs"),
        tabs("보기", VIEWS, view.get(), about).on_change(move |i| view.set(i)),
        text(format!("고른 보기: {}", VIEWS[view.get()])).size(13.0).color(Token::Muted),
    ))
    .gap(12.0);

    let form = card((
        heading("Button · Input"),
        input("이름", "").placeholder("이름"),
        row((button("보내기").disabled(!agreed.get()).on_click(move || sent.update(|n| *n += 1)), button("처음으로").secondary().on_click(move || sent.set(0)))).gap(8.0),
        text(match (agreed.get(), sent.get()) {
            (false, _) => "알림에 동의하면 보낼 수 있습니다".to_string(),
            (true, n) => format!("{n}번 보냈습니다"),
        })
        .size(13.0)
        .color(Token::Muted),
    ))
    .gap(12.0);

    themed(if dark.get() { Theme::dark() } else { Theme::light() }, column(column((choices, views, form)).gap(16.0).stretch().width(400.0)).center().fill())
}

fn main() {
    App::new(controls).title("kui 컨트롤").size(560.0, 720.0).edit_words(EditWords::korean()).font(include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
