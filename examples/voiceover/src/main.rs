use kui::prelude::*;

const ORDERS: [&str; 3] = ["최신순", "오래된순", "이름순"];
const VIEWS: [&str; 3] = ["지구본", "지도", "하루"];
const ROWS: usize = 10_000;

fn part(name: &str, content: impl View) -> impl View {
    card((text(name).size(15.0).weight(Weight::Semibold), content)).gap(10.0)
}

fn note(content: String) -> impl View {
    text(content).size(13.0).color(Token::Muted)
}

pub fn voiceover(cx: &mut Cx) -> impl View {
    let saved = cx.state(|| 0);
    let issues = cx.state(|| 3);
    let asks = cx.state(|| false);
    let order = cx.state(|| 0);
    let view = cx.state(|| 0);
    let notices = cx.state(|| true);
    let sound = cx.state(|| false);
    let name = cx.state(|| "홍길동 님".to_string());
    let toasts = cx.toasts();

    let delete = move || {
        asks.set(false);
        issues.update(|n| *n -= 1);
    };
    let question = dialog("이슈를 지울까요?", "지운 이슈는 되돌릴 수 없습니다.")
        .buttons((button("취소").secondary().on_click(move || asks.set(false)), button("지우기").danger().on_click(delete)))
        .on_dismiss(move || asks.set(false));
    let buttons = part("버튼, 툴팁, 대화상자", column((
        row((
            button("저장").secondary().tooltip("이 이슈를 저장합니다").on_click(move || saved.update(|n| *n += 1)),
            button("이슈 지우기").secondary().on_click(move || asks.set(true)),
            asks.get().then_some(question),
        ))
        .gap(8.0),
        note(format!("저장한 횟수: {}, 남은 이슈: {}", saved.get(), issues.get())),
    )).gap(10.0));

    let sorting = menu("정렬", ORDERS.into_iter().enumerate().map(|(i, name)| item(name).chosen(i == order.get()).on_choose(move || order.set(i))));
    let menus = part("메뉴", row((sorting, note(format!("고른 순서: {}", ORDERS[order.get()])))).gap(12.0).align_cross(Align::Center));
    let views = part("탭", tabs("보기", VIEWS, view.get(), |i| text(format!("{} 내용입니다", VIEWS[i]))).on_change(move |i| view.set(i)));
    let toggles = part("체크박스, 스위치", row((
        checkbox("알림 받기", notices.get()).on_change(move |v| notices.set(v)),
        switch("소리", sound.get()).on_change(move |v| sound.set(v)),
    ))
    .gap(20.0));

    let field = part("입력란", column((
        input("이름", name.get()).placeholder("이름을 적으세요").on_change(move |v| name.set(v)),
        note(format!("적은 이름: {}", name.get())),
    )).gap(10.0));
    let take = move || toasts.show(toast("목록에 담았습니다").action("되돌리기", || {}));
    let toasting = part("토스트", button("목록에 담기").on_click(take));
    let rows = part("긴 목록", list(ROWS, 32.0, |i| text(format!("{}번 줄", i + 1)).size(13.0)).height(160.0));

    let left = column((buttons, menus, views, toggles)).gap(12.0).stretch().width(380.0);
    let right = column((field, toasting, rows)).gap(12.0).stretch().width(380.0);
    themed(Theme::light(), column(row((left, right)).gap(12.0)).align_cross(Align::Center).padding(20.0).fill())
}

fn main() {
    App::new(voiceover).title("kui VoiceOver").size(830.0, 620.0).edit_words(EditWords::korean()).font(include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
