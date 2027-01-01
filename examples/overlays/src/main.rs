use kui::prelude::*;

const ORDERS: [&str; 3] = ["최신순", "오래된순", "이름순"];

fn heading(name: &str) -> impl View {
    text(name).size(17.0).weight(Weight::Semibold)
}

fn note(content: impl Into<String>) -> impl View {
    text(content).size(13.0).color(Token::Muted)
}

pub fn overlays(cx: &mut Cx) -> impl View {
    let dark = cx.state(|| false);
    let arrow = cx.state(|| false);
    let asks = cx.state(|| false);
    let issues = cx.state(|| 3);
    let order = cx.state(|| 0);
    let done = cx.state(|| "");
    let saved = cx.state(|| 0);
    let toasts = cx.toasts();

    let delete = move || {
        asks.set(false);
        issues.update(|n| *n -= 1);
        toasts.show("이슈를 지웠습니다");
    };
    let question = dialog("이슈를 지울까요?", "지운 이슈는 되돌릴 수 없습니다. 댓글과 첨부 파일도 함께 사라집니다.")
        .buttons((button("취소").secondary().on_click(move || asks.set(false)), button("지우기").danger().on_click(delete)))
        .on_dismiss(move || asks.set(false));
    let dialogs = card((
        heading("Dialog"),
        row((button("이슈 지우기").secondary().on_click(move || asks.set(true)), note(format!("남은 이슈: {}", issues.get())))).gap(12.0).align_cross(Align::Center),
        asks.get().then_some(question),
    ))
    .gap(12.0);

    let sorting = menu("정렬", ORDERS.into_iter().enumerate().map(|(i, name)| item(name).chosen(i == order.get()).on_choose(move || order.set(i))));
    let line = |name: &'static str| item(name).on_choose(move || done.set(name));
    let more = menu("더 보기", [line("새 이슈").shortcut("Ctrl+N"), line("복제").shortcut("Ctrl+D"), line("이름이 길어서 한 줄에 다 들어가지 않는 메뉴 항목"), line("옮기기").disabled(true)]);
    let menus = card((
        heading("Dropdown menu"),
        row((sorting, more)).gap(8.0),
        note(format!("고른 순서: {}", ORDERS[order.get()])),
        note(if done.get().is_empty() { "아직 아무것도 하지 않았습니다".to_string() } else { format!("한 일: {}", done.get()) }),
    ))
    .gap(12.0);

    let tooltips = card((
        row((column(heading("Tooltip")).grow(1.0), switch("화살표", arrow.get()).on_change(move |v| arrow.set(v)))).align_cross(Align::Center),
        row((
            button("저장").secondary().tooltip("이 이슈를 저장합니다"),
            button("공유").secondary().tooltip("주소를 복사합니다"),
            button("보관").secondary().tooltip("목록에서 숨기고 보관함에 둡니다"),
        ))
        .gap(8.0),
        input("이름", "").placeholder("이름").tooltip("다른 사람에게 보이는 이름입니다"),
    ))
    .gap(12.0);

    let take_out = move || saved.update(|n| *n = (*n - 1).max(0));
    let save = move || {
        saved.update(|n| *n += 1);
        toasts.show(toast("목록에 담았습니다").action("되돌리기", take_out));
    };
    let notices = card((
        heading("Toast"),
        row((button("목록에 담기").on_click(save), button("목록에서 빼기").secondary().on_click(take_out), note(format!("담은 이슈: {}", saved.get()))))
            .gap(8.0)
            .align_cross(Align::Center),
    ))
    .gap(12.0);

    let colors = if dark.get() { Theme::dark() } else { Theme::light() };
    let theme = Theme { tooltip_arrow: if arrow.get() { 5.0 } else { 0.0 }, ..colors };
    let looks = switch("어두운 화면", dark.get()).on_change(move |v| dark.set(v));
    themed(theme, column(column((looks, dialogs, menus, tooltips, notices)).gap(16.0).stretch().width(400.0)).align_cross(Align::Center).padding(24.0).fill())
}

fn main() {
    App::new(overlays).title("kui 오버레이").size(560.0, 780.0).edit_words(EditWords::korean()).font(include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
