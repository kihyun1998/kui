use kui::prelude::*;

const VIEWS: [&str; 3] = ["개요", "활동", "설정"];
const ADDRESS: &str = "https://github.com/kihyun1998/kui.git";

fn heading(name: &str) -> impl View {
    text(name).size(17.0).weight(Weight::Semibold)
}

fn note(content: String) -> impl View {
    text(content).size(13.0).color(Token::Muted)
}

pub fn disabled(cx: &mut Cx) -> impl View {
    let dark = cx.state(|| false);
    let locked = cx.state(|| true);
    let heard = cx.state(|| 0);
    let invited = cx.state(|| false);
    let notices = cx.state(|| true);
    let digest = cx.state(|| false);
    let public = cx.state(|| true);
    let archived = cx.state(|| false);
    let name = cx.state(|| "한글 입력".to_string());
    let view = cx.state(|| 0);
    let off = locked.get();
    let hear = move || heard.update(|n| *n += 1);
    let set = move |to: State<bool>| {
        move |on| {
            hear();
            to.set(on);
        }
    };

    let invite = move || {
        hear();
        invited.set(true);
    };
    let buttons = card((
        heading("Button"),
        row((
            button("보내기").disabled(off).tooltip("제목을 먼저 입력하세요").on_click(hear),
            button("취소").secondary().disabled(off).on_click(hear),
            button("지우기").danger().disabled(off).on_click(hear),
            button("초대하기").secondary().disabled(invited.get()).on_click(invite),
        ))
        .gap(8.0),
    ))
    .gap(12.0);

    let toggles = card((
        heading("Checkbox · Switch"),
        checkbox("알림 받기", notices.get()).disabled(off).on_change(set(notices)),
        checkbox("요약 메일", digest.get()).disabled(off).on_change(set(digest)),
        switch("공개", public.get()).disabled(off).on_change(set(public)),
        switch("보관", archived.get()).disabled(off).on_change(set(archived)),
    ))
    .gap(8.0)
    .stretch();

    let write = move |new| {
        hear();
        name.set(new);
    };
    let inputs = card((
        heading("Input"),
        input("이름", name.get()).disabled(off).on_change(write).on_submit(hear),
        input("메모", "").placeholder("메모").disabled(off).on_change(move |_| hear()),
        input("주소", ADDRESS).read_only(true).on_change(move |_| hear()),
    ))
    .gap(12.0)
    .stretch();

    let names = VIEWS.map(|name| tab(name).disabled(off && name == VIEWS[1]));
    let choose = move |i| {
        hear();
        view.set(i);
    };
    let more = menu("더 보기", [
        item("복제").shortcut("Ctrl+D").on_choose(hear),
        item("옮기기").shortcut("Ctrl+M").disabled(off).on_choose(hear),
        item("보관").on_choose(hear),
    ]);
    let choices = card((heading("Tabs · Menu"), tabs("보기", names, view.get(), |i| note(format!("{} 내용입니다", VIEWS[i]))).on_change(choose), more)).gap(12.0);

    let looks = row((
        column(switch("잠그기", off).on_change(move |on| locked.set(on))).width(130.0).stretch(),
        column(switch("어두운 화면", dark.get()).on_change(move |on| dark.set(on))).width(160.0).stretch(),
        note(format!("들은 횟수: {}", heard.get())),
    ))
    .gap(24.0)
    .align_cross(Align::Center);
    let left = column((buttons, toggles)).gap(16.0).stretch().width(400.0);
    let right = column((inputs, choices)).gap(16.0).stretch().width(400.0);
    themed(if dark.get() { Theme::dark() } else { Theme::light() }, column((looks, row((left, right)).gap(16.0))).gap(16.0).padding(24.0).fill())
}

fn main() {
    App::new(disabled).title("kui 비활성").size(864.0, 500.0).edit_words(EditWords::korean()).font(include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf")).run();
}
