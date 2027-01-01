use std::time::Duration;

use kui_core::{Rect, Role, Ui, component};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSBackingStoreType, NSWindow, NSWindowStyleMask};

use crate::{
    hand::{DOWN, ENTER, ESCAPE, Hand, TAB},
    reader::{Item, Value, read},
    script::{FRAME, SETTLE, Step, play_in},
};

const WINDOW: [f32; 2] = [830.0, 620.0];
const LONG: Duration = Duration::from_millis(700);
const BUTTON: &str = "AXButton";
const TEXT: &str = "AXStaticText";
const TAB_BUTTON: &str = "AXRadioButton/AXTabButton";
const ITEM: &str = "AXMenuItem";
const CHECKBOX: &str = "AXCheckBox";
const SWITCH: &str = "AXCheckBox/AXSwitch";
const FIELD: &str = "AXTextField";
const LIST: &str = "AXList";
const MENU: &str = "AXMenu";
const DIALOG: &str = "AXWindow/AXDialog";
const TOAST: &str = "AXGroup/AXApplicationStatus";
const FAMILY: &str = "👩‍👩‍👧";

#[derive(Default)]
struct Kept {
    unasked: usize,
    offset: f64,
    row: String,
    cover: Option<Retained<NSWindow>>,
}

struct Told(Vec<Item>);

impl Told {
    fn new(h: &Hand) -> Self {
        Self(read(h))
    }

    fn get(&self, kind: &str, name: &str) -> Option<&Item> {
        self.0.iter().find(|i| i.kind == kind && i.name == name)
    }

    fn item(&self, kind: &str, name: &str) -> &Item {
        self.get(kind, name).unwrap_or_else(|| panic!("no {kind} called {name}"))
    }

    fn says(&self, text: &str) -> bool {
        self.0.iter().any(|i| i.kind == TEXT && i.value == Value::Text(text.into()))
    }

    fn inside(&self, kind: &str) -> Vec<&Item> {
        let at = self.0.iter().position(|i| i.kind == kind);
        self.0.iter().filter(|i| at.is_some() && i.parent == at).collect()
    }

    fn has(&self, kind: &str) -> bool {
        self.0.iter().any(|i| i.kind == kind)
    }

    fn is(&self, kind: &str, name: &str, on: bool) -> bool {
        self.item(kind, name).value == Value::Is(on)
    }

    fn focus_is(&self, h: &Hand, kind: &str, name: &str) -> bool {
        let focused: Vec<_> = self.0.iter().filter(|i| i.focused).collect();
        matches!(focused[..], [i] if i.kind == kind && i.name == name) && h.focused().is_some_and(|s| s.label == name)
    }
}

fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(a, b)| (a - b).abs() < 0.6)
}

fn is_in(a: Rect, b: Rect) -> bool {
    a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h
}

fn kind_of(role: Role) -> &'static str {
    match role {
        Role::Text => TEXT,
        Role::Button => BUTTON,
        Role::Input => FIELD,
        Role::Checkbox => CHECKBOX,
        Role::Switch => SWITCH,
        Role::Tab => TAB_BUTTON,
        Role::TabList => "AXTabGroup",
        Role::TabPanel => "AXGroup/AXTabPanel",
        Role::List => LIST,
        other => panic!("{other:?} is not in the window when it opens"),
    }
}

fn all_arrived(h: &Hand, told: &Told) -> bool {
    let list = h.scroll_area();
    let mut here = h.screen.iter().filter(|s| s.container != Some(list.id) || s.rect.y < list.rect.y + list.rect.h);
    here.all(|s| {
        let named = |i: &Item| if s.role == Role::Text { i.value == Value::Text(s.label.clone()) } else { i.name == s.label };
        let found = told.0.iter().filter(|i| i.kind == kind_of(s.role) && named(i) && near(i.place, s.rect)).count();
        if found != 1 {
            println!("{found} of {:?} {:?} at {:?}", s.role, s.label, s.rect);
        }
        found == 1
    })
}

fn cover(h: &Hand) -> Retained<NSWindow> {
    let main = MainThreadMarker::new().expect("the steps run on the main thread");
    // SAFETY: the window is released when `Kept` lets go of it, and not by being closed.
    unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), h.frame(), NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false);
        window.setReleasedWhenClosed(false);
        window.orderFrontRegardless();
        window
    }
}

fn steps() -> Vec<(Duration, Step<Kept>)> {
    let mut steps: Vec<(Duration, Step<Kept>)> = Vec::new();
    let mut then = |wait: Duration, step: Step<Kept>| {
        steps.push((wait, Box::new(|h, _| h.claim_keyboard())));
        steps.push((FRAME, step));
    };
    then(FRAME, Box::new(|h, s| s.unasked = Told::new(h).0.len()));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("nothing was described before the first time it was asked for", s.unasked == 1 && t.0.len() > 20);
        s.ok("everything arrives with its kind, its name and its place", all_arrived(h, &t) && !t.has("AXUnknown"));
        s.ok("a tooltip that is not shown is the help of its button", t.item(BUTTON, "저장").help == "이 이슈를 저장합니다" && !h.shows(Role::Tooltip));
        s.ok("the chosen tab, the checkbox and the switch tell their state", t.is(TAB_BUTTON, "지구본", true) && t.is(TAB_BUTTON, "지도", false) && t.is(CHECKBOX, "알림 받기", true) && t.is(SWITCH, "소리", false));
        s.ok("nothing has the focus", !t.0.iter().any(|i| i.focused));
        t.item(BUTTON, "정렬").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        let items = t.inside(MENU);
        let on: Vec<_> = items.iter().map(|i| (i.name.as_str(), i.value.clone())).collect();
        s.ok("a press opens the menu, with its items right inside it", on == [("최신순", Value::Is(true)), ("오래된순", Value::Is(false)), ("이름순", Value::Is(false))] && items.iter().all(|i| i.kind == ITEM));
        s.ok("the area that scrolls in it is no step", !t.has("AXUnknown"));
        s.ok("the focus is on the chosen item", t.focus_is(h, ITEM, "최신순"));
        h.key(DOWN);
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("the focus follows an arrow key", t.focus_is(h, ITEM, "오래된순"));
        t.item(BUTTON, "저장").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press outside the menu only closes it", !t.has(MENU) && t.says("저장한 횟수: 0, 남은 이슈: 3") && t.says("고른 순서: 최신순"));
        s.ok("and the focus goes back to its button", t.focus_is(h, BUTTON, "정렬"));
        t.item(BUTTON, "정렬").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press opens it again", t.has(MENU) && t.focus_is(h, ITEM, "최신순"));
        t.item(BUTTON, "정렬").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press on its own button closes it as well", !t.has(MENU) && t.focus_is(h, BUTTON, "정렬"));
        t.item(BUTTON, "정렬").press();
    }));
    then(LONG, Box::new(|h, _| {
        Told::new(h).item(ITEM, "이름순").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press chooses an item and closes the menu", t.says("고른 순서: 이름순") && !t.has(MENU));
        s.ok("the focus is back on its button", t.focus_is(h, BUTTON, "정렬"));
        s.ok("only the chosen tab takes the focus, as in kui", t.item(TAB_BUTTON, "지구본").takes_keyboard() && !t.item(TAB_BUTTON, "지도").takes_keyboard());
        t.item(TAB_BUTTON, "지도").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press chooses a tab", t.is(TAB_BUTTON, "지도", true) && t.is(TAB_BUTTON, "지구본", false) && t.says("지도 내용입니다"));
        s.ok("and gives it the focus", t.focus_is(h, TAB_BUTTON, "지도"));
        t.item(CHECKBOX, "알림 받기").press();
        t.item(SWITCH, "소리").press();
        t.item(BUTTON, "저장").press();
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press turns the checkbox and the switch", t.is(CHECKBOX, "알림 받기", false) && t.is(SWITCH, "소리", true));
        s.ok("a press runs a button once", t.says("저장한 횟수: 1, 남은 이슈: 3"));
        h.key(TAB);
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("the focus follows Tab", t.focus_is(h, BUTTON, "이슈 지우기"));
        t.item(FIELD, "이름").set_text(&format!("이몽룡 {FAMILY} 님"));
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        let (text, field) = (format!("이몽룡 {FAMILY} 님"), t.item(FIELD, "이름"));
        s.ok("the text of an input can be set, and the app hears of it", field.value == Value::Text(text.clone()) && t.says(&format!("적은 이름: {text}")));
        let [(first, a), (second, b), (emoji, c)] = [0, 1, 6].map(|i| field.character(h, i));
        s.ok("it tells each character a person sees", (first.as_str(), second.as_str(), emoji.as_str(), field.length()) == ("이", "몽", FAMILY, 14));
        let follow = (a.x + a.w - b.x).abs() < 0.6 && b.x < c.x && a.w > 5.0 && (a.x - field.place.x - 12.0).abs() < 0.6;
        s.ok("and where it is", follow && [a, b, c].iter().all(|r| is_in(*r, field.place)));
        field.focus();
        field.select(1, 2);
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        let field = t.item(FIELD, "이름");
        s.ok("the selection of an input can be set", field.selected() == "몽룡" && h.ui.selected_text() == Some("몽룡") && t.focus_is(h, FIELD, "이름"));
        field.set_text(&format!("a{}", "\u{301}".repeat(300)));
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        let field = t.item(FIELD, "이름");
        s.ok("a character with hundreds of marks is no trouble", field.length() == 301);
        field.set_text("");
    }));
    then(SETTLE, Box::new(|h, s| {
        let t = Told::new(h);
        let field = t.item(FIELD, "이름");
        s.ok("an empty input tells its placeholder", field.value == Value::Text(String::new()) && field.length() == 0 && field.placeholder() == "이름을 적으세요");
        t.item(BUTTON, "목록에 담기").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        let button: Vec<_> = t.inside(TOAST).iter().map(|i| i.name.clone()).collect();
        s.ok("a toast arrives with its button", t.get(TOAST, "목록에 담았습니다").is_some() && button == ["되돌리기"]);
        s.ok("and leaves the focus where it was", t.focus_is(h, BUTTON, "목록에 담기"));
        t.item(BUTTON, "이슈 지우기").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        let question = t.item(DIALOG, "이슈를 지울까요?");
        let drawn = h.screen.iter().find(|s| s.role == Role::Modal).and_then(|s| s.surface).expect("the dialog is open");
        s.ok("a press opens the dialog, as big as it is drawn", question.is_modal() && near(question.place, drawn) && t.says("지운 이슈는 되돌릴 수 없습니다."));
        let outside: Vec<_> = t.0.iter().filter(|i| i.parent == Some(0)).map(|i| i.kind.as_str()).collect();
        s.ok("nothing behind it is there, and the toast is", outside == [DIALOG, TOAST]);
        s.ok("the area that scrolls in it is no step", !t.has("AXUnknown"));
        s.ok("the focus is on its first answer", t.focus_is(h, BUTTON, "취소"));
        t.item(BUTTON, "지우기").press();
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("a press answers it once", !t.has(DIALOG) && t.says("저장한 횟수: 1, 남은 이슈: 2"));
        s.ok("the focus is back on the button that opened it", t.focus_is(h, BUTTON, "이슈 지우기"));
        h.key(ENTER);
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("it opens from the keyboard as well", Told::new(h).focus_is(h, BUTTON, "취소"));
        h.key(ESCAPE);
    }));
    then(LONG, Box::new(|h, s| {
        let t = Told::new(h);
        s.ok("and Escape closes it", !t.has(DIALOG) && t.focus_is(h, BUTTON, "이슈 지우기"));
        s.offset = h.offset();
    }));
    for _ in 0..3 {
        then(FRAME, Box::new(|h, s| {
            let t = Told::new(h);
            let (list, rows) = (h.scroll_area().rect, t.inside(LIST));
            let next = rows.last().expect("the list has rows");
            s.ok("the row after the last in view is there to go to", !is_in(next.place, list));
            s.row = if let Value::Text(row) = &next.value { row.clone() } else { String::new() };
            next.scroll_into_view();
        }));
        then(LONG, Box::new(|h, s| {
            let t = Told::new(h);
            let row = t.inside(LIST).into_iter().find(|i| i.value == Value::Text(s.row.clone())).map(|i| i.place);
            s.ok("going to it scrolls it into view", h.offset() > s.offset && row.is_some_and(|r| is_in(r, h.scroll_area().rect)));
            s.offset = h.offset();
        }));
    }
    then(FRAME, Box::new(|h, s| s.cover = Some(cover(h))));
    then(LONG, Box::new(|h, s| {
        s.ok("another window covers this one", h.is_covered());
        Told::new(h).item(BUTTON, "저장").press();
    }));
    then(LONG, Box::new(|h, s| {
        s.ok("it can be read and used while it is covered", h.is_covered() && Told::new(h).says("저장한 횟수: 2, 남은 이슈: 2"));
        s.cover.take().inspect(|window| window.orderOut(None));
    }));
    steps
}

pub fn run() {
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf");
    let ui = Ui::new(component(crate::example_voiceover::voiceover), vec![font.to_vec()]);
    play_in(WINDOW, "voiceover", ui, steps(), Kept::default(), |_, _, _| {});
}
