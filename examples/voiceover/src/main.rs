// PROTOTYPE, throwaway: what VoiceOver says about each kui component through AccessKit.

use kui::prelude::*;

const ORDERS: [&str; 3] = ["최신순", "오래된순", "이름순"];
const PAGES: [&str; 3] = ["지구본", "지도", "하루"];

fn part(name: &str, content: impl View) -> impl View {
    card((text(name).size(15.0).weight(Weight::Semibold), content)).gap(10.0)
}

fn screen(cx: &mut Cx) -> impl View {
    let asks = cx.state(|| false);
    let order = cx.state(|| 0);
    let page = cx.state(|| 0);
    let name = cx.state(|| "홍길동 님".to_string());
    let toasts = cx.toasts();

    let question = dialog("이슈를 지울까요?", "지운 이슈는 되돌릴 수 없습니다.")
        .buttons((button("취소").secondary().on_click(move || asks.set(false)), button("지우기").danger().on_click(move || asks.set(false))))
        .on_dismiss(move || asks.set(false));
    let sorting = menu("정렬", ORDERS.into_iter().enumerate().map(|(i, name)| item(name).chosen(i == order.get()).on_choose(move || order.set(i))));

    let left = column((
        part("1. 버튼, 툴팁, 대화상자", row((
            button("저장").secondary().tooltip("이 이슈를 저장합니다"),
            button("이슈 지우기").secondary().on_click(move || asks.set(true)),
            asks.get().then_some(question),
        )).gap(8.0)),
        part("2. 메뉴", row((sorting, text(format!("고른 순서: {}", ORDERS[order.get()])).size(13.0))).gap(12.0).align_cross(Align::Center)),
        part("3. 탭", tabs("보기", PAGES, page.get(), |i| text(format!("{} 내용입니다", PAGES[i]))).on_change(move |i| page.set(i))),
        part("4. 체크박스, 스위치", row((checkbox("알림 받기", true), switch("소리", false))).gap(20.0)),
    ))
    .gap(12.0)
    .stretch()
    .width(380.0);
    let right = column((
        part("5. 입력란", input("이름", name.get()).placeholder("이름을 적으세요").on_change(move |v| name.set(v))),
        part("6. 토스트", button("목록에 담기").on_click(move || toasts.show(toast("목록에 담았습니다").action("되돌리기", || {})))),
        part("7. 긴 목록, 10,000줄", list(10_000, 32.0, |i| text(format!("{}번 줄", i + 1)).size(13.0)).height(192.0)),
    ))
    .gap(12.0)
    .stretch()
    .width(380.0);
    themed(Theme::light(), column(row((left, right)).gap(12.0)).align_cross(Align::Center).padding(20.0).fill())
}

fn main() {
    App::new(screen).title("kui VoiceOver 시제품").size(830.0, 600.0).font(*include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
