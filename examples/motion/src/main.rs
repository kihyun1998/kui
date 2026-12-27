use kui::{Flex, prelude::*};

const TABS: [&str; 3] = ["오늘", "이번 주", "이번 달"];
const TAB_WIDTH: f32 = 110.0;
const TAB_GAP: f32 = 8.0;

fn block(width: f32, height: f32, color: Token) -> Flex {
    column(None::<&str>).width(width).padding(height / 2.0).background(color)
}

fn switch(on: bool) -> impl View {
    row(block(20.0, 20.0, Token::OnAccent).radius(10.0).animate())
        .align_main(if on { Align::End } else { Align::Start })
        .width(52.0)
        .padding(4.0)
        .background(if on { Token::Accent } else { Token::Muted })
        .radius(14.0)
        .animate()
}

pub fn moves(cx: &mut Cx) -> impl View {
    let on = cx.state(|| false);
    let tab = cx.state(|| 0);
    let note = cx.state(|| false);
    let asked = cx.state(|| false);
    let toasts = cx.state(Vec::<usize>::new);
    let sent = cx.state(|| 0);

    let switching = row((button("스위치").secondary().on_click(move || on.update(|o| *o = !*o)), switch(on.get()))).gap(16.0).align_cross(Align::Center);

    let names = TABS.iter().enumerate().map(|(i, name)| column(button(*name).secondary().on_click(move || tab.set(i))).stretch().width(TAB_WIDTH));
    let line = row((column(None::<&str>).width(tab.get() as f32 * (TAB_WIDTH + TAB_GAP)), block(TAB_WIDTH, 3.0, Token::Accent).animate()));
    let tabs = column((row(names.collect::<Vec<_>>()).gap(TAB_GAP), line)).gap(6.0);

    let details = note.get().then(|| text("나타날 때는 아래에서 올라오고, 사라질 때는 다시 내려갑니다.").color(Token::Muted).appear(Motion::slide(0.0, 16.0)));
    let card = column((
        row((text("메모").size(20.0).grow(1.0), button(if note.get() { "접기" } else { "펼치기" }).secondary().on_click(move || note.update(|n| *n = !*n))))
            .align_cross(Align::Center),
        details,
    ))
    .stretch()
    .gap(12.0)
    .padding(16.0)
    .width(480.0)
    .background(Token::Surface)
    .border(Token::Border)
    .radius(Radius::Panel)
    .animate();

    let actions = row((
        button("알림 보내기").on_click(move || {
            let id = sent.get();
            sent.set(id + 1);
            toasts.update(move |t| t.push(id));
        }),
        button("대화상자 열기").secondary().on_click(move || asked.set(true)),
    ))
    .gap(12.0)
    .animate();

    let toast = |id: usize| {
        let close = button("닫기").secondary().on_click(move || toasts.update(move |t| t.retain(|t| *t != id)));
        let view = row((text(format!("알림 {}", id + 1)).grow(1.0), close))
            .align_cross(Align::Center)
            .width(220.0)
            .padding(10.0)
            .background(Token::Surface)
            .border(Token::Border)
            .radius(Radius::Control);
        keyed(id, view.animate().appear(Motion::slide(60.0, 0.0)))
    };
    let stack = layer("알림", column(toasts.get().into_iter().map(toast).collect::<Vec<_>>()).gap(8.0).animate()).corner();

    let close = move || asked.set(false);
    let answer = column((text("움직이며 열리고 닫힙니다").size(20.0), button("닫기").on_click(close)))
        .gap(16.0)
        .padding(24.0)
        .background(Token::Surface)
        .radius(Radius::Panel);
    let dialog = asked.get().then(|| layer("대화상자", answer).modal().on_dismiss(close).appear(Motion::slide(0.0, 24.0)));

    column((text("움직임").size(24.0), switching, tabs, card, actions, stack, dialog)).gap(20.0).padding(24.0).fill()
}

fn main() {
    App::new(moves).title("kui 움직임").size(560.0, 640.0).font(*include_bytes!("../../../assets/fonts/NotoSansKR-hangul.ttf")).run();
}
