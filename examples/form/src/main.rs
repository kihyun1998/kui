use kui::prelude::*;

const ADDRESS: &str = "https://github.com/kihyun1998/kui.git";

pub fn form(cx: &mut Cx) -> impl View {
    let dark = cx.state(|| false);
    let name = cx.state(String::new);
    let sent = cx.state(String::new);
    let send = move || sent.set(name.get());

    let greeting = match name.get() {
        n if n.is_empty() => "이름을 적으면 여기에 바로 나옵니다".to_string(),
        n => format!("{n}님, 안녕하세요"),
    };
    let result = match sent.get() {
        s if s.is_empty() => "아직 보낸 이름이 없습니다".to_string(),
        s => format!("보낸 이름: {s}"),
    };
    let card = card((
        text("한글 입력").size(24.0),
        text(greeting).color(Token::Muted),
        input("이름", name.get()).placeholder("이름").width(320.0).on_change(move |v| name.set(v)).on_submit(send),
        input("메모", "").placeholder("메모 (앱이 값을 저장하지 않는 입력창)").width(320.0),
        input("주소", ADDRESS).read_only(true).width(320.0),
        row((
            button("보내기").on_click(send),
            button(if dark.get() { "밝게" } else { "어둡게" }).secondary().on_click(move || dark.update(|d| *d = !*d)),
        ))
        .gap(12.0),
        text(result).color(Token::Muted),
    ))
    .gap(16.0)
    .padding(28.0);

    themed(if dark.get() { Theme::dark() } else { Theme::light() }, column(card).center().fill())
}

fn main() {
    App::new(form).title("kui 입력").size(520.0, 480.0).edit_words(EditWords::korean()).font(include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
