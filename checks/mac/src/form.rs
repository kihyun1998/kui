use std::{cell::RefCell, time::Duration};

use kui_core::{EditWords, InputText, Role, Ui, component};
use kui_desktop::Moment;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSEvent, NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSString};

use crate::{
    hand::{DOWN, ENTER, ESCAPE, Hand, middle},
    script::{FRAME, SETTLE, Step, play},
};

const A: (&str, u16) = ("a", 0);
const C: (&str, u16) = ("c", 8);
const V: (&str, u16) = ("v", 9);
const Z: (&str, u16) = ("z", 6);
/// Digits come as they are whatever input method the person has chosen.
const DIGITS: [(&str, u16); 3] = [("1", 18), ("2", 19), ("3", 20)];
const KEYS_OF_HAN: [u16; 3] = [5, 40, 1];
const BACKSPACE: (&str, u16) = ("\u{7f}", 51);
const FIELD: &str = "이름";
const LINE: &str = "hello world again";
const COPIED: &str = "world";
const FIXED: &str = "주소";
const ADDRESS: &str = "https://github.com/kihyun1998/kui.git";

thread_local! {
    static BEFORE: RefCell<Vec<Retained<NSPasteboardItem>>> = const { RefCell::new(Vec::new()) };
}

fn board() -> Retained<NSPasteboard> {
    NSPasteboard::generalPasteboard()
}

fn copied() -> Option<String> {
    // SAFETY: AppKit sets this name before `main` and never changes it.
    board().stringForType(unsafe { NSPasteboardTypeString }).map(|text| text.to_string())
}

fn put_on_board(text: &str) {
    board().clearContents();
    // SAFETY: as above.
    board().setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

fn keep_board() {
    let keep = |item: Retained<NSPasteboardItem>| {
        let kept = NSPasteboardItem::new();
        for kind in item.types() {
            if let Some(data) = item.dataForType(&kind) {
                kept.setData_forType(&data, &kind);
            }
        }
        kept
    };
    BEFORE.set(board().pasteboardItems().into_iter().flatten().map(keep).collect());
}

fn give_board_back() {
    let before = BEFORE.take();
    if copied().is_none_or(|text| ![LINE, COPIED, ADDRESS].contains(&text.as_str())) {
        return;
    }
    board().clearContents();
    let before: Vec<_> = before.into_iter().map(ProtocolObject::<dyn NSPasteboardWriting>::from_retained).collect();
    if !before.is_empty() {
        board().writeObjects(&NSArray::from_retained_slice(&before));
    }
}

#[derive(Default)]
struct Kept {
    frames: usize,
    held: Option<InputText>,
    composes: bool,
}

impl Kept {
    fn selected(&self) -> Option<&str> {
        let InputText { text, selection, .. } = self.held.as_ref()?;
        Some(&text[selection.start.min(selection.end)..selection.start.max(selection.end)])
    }
}

fn watch(moment: Moment, ui: &mut Ui, kept: &mut Kept) {
    kept.frames += usize::from(matches!(moment, Moment::Drawn(_)));
    let field = ui.semantics().into_iter().find(|s| s.role == Role::Input && s.label == FIELD);
    kept.held = field.and_then(|field| ui.input_text(field.id));
}

fn value<'a>(h: &'a Hand) -> &'a str {
    &h.find(Role::Input, FIELD).value
}

fn on(h: &Hand, kept: &Kept, byte: usize) -> (f32, f32) {
    let (held, r) = (kept.held.as_ref().expect("the input is on screen"), h.find(Role::Input, FIELD).rect);
    let character = held.characters.iter().find(|c| c.bytes.start == byte).expect("the character is there");
    (held.left + character.x + character.width * 0.4, r.y + r.h / 2.0)
}

fn in_field(h: &Hand) -> bool {
    h.focused().is_some_and(|s| s.label == FIELD && s.role == Role::Input)
}

fn steps() -> Vec<(Duration, Step<Kept>)> {
    let apart = Duration::from_secs_f64(NSEvent::doubleClickInterval()) + Duration::from_millis(200);
    let mut steps: Vec<(Duration, Step<Kept>)> = Vec::new();
    let mut then = |wait: Duration, step: Step<Kept>| steps.push((wait, step));
    then(FRAME, Box::new(|h, _| {
        h.keep_mouse_out();
        let r = h.find(Role::Input, FIXED).rect;
        h.click(r.x + 20.0, r.y + r.h / 2.0);
    }));
    then(SETTLE, Box::new(|h, _| {
        put_on_board(LINE);
        h.shortcut(false, A);
        DIGITS.into_iter().for_each(|key| h.key(key));
        KEYS_OF_HAN.into_iter().for_each(|key| h.strike(key));
        h.shortcut(false, V);
        h.key(BACKSPACE);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("nothing is typed, composed, pasted or deleted in a read-only input", h.find(Role::Input, FIXED).value == ADDRESS && !h.ui.is_composing());
        s.ok("its text stays selected", h.ui.selected_text() == Some(ADDRESS));
        h.shortcut(false, C);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Command-C copies it", copied().as_deref() == Some(ADDRESS));
        let r = h.find(Role::Input, FIXED).rect;
        h.right_click(r.x + 20.0, r.y + r.h / 2.0, false);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("its menu has no way to change it", h.texts(Role::MenuItem) == ["복사"]);
        h.key(ESCAPE);
    }));
    then(SETTLE, Box::new(|h, _| {
        let r = h.find(Role::Input, FIELD).rect;
        h.click(r.x + 20.0, r.y + r.h / 2.0);
    }));
    then(SETTLE, Box::new(|h, _| DIGITS.into_iter().for_each(|key| h.key(key))));
    then(SETTLE, Box::new(|h, s| {
        s.ok("keys type in an input", value(h) == "123");
        h.shortcut(false, Z);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Command-Z takes it all back in one go", value(h).is_empty() && h.screen.iter().any(|s| s.label == "이름을 적으면 여기에 바로 나옵니다"));
        h.shortcut(true, Z);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Shift-Command-Z brings it again", value(h) == "123");
        put_on_board(LINE);
        h.shortcut(false, A);
        h.shortcut(false, V);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Command-V pastes", value(h) == LINE);
        h.shortcut(false, Z);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a paste is undone on its own, with the selection back", value(h) == "123" && s.selected() == Some("123"));
        h.shortcut(true, Z);
    }));
    then(apart, Box::new(|h, s| {
        let (x, y) = on(h, s, 2);
        h.click(x, y);
        h.click(x, y);
    }));
    then(apart, Box::new(|h, s| {
        s.ok("a double click selects a word", s.selected() == Some("hello"));
        let (x, y) = on(h, s, 13);
        h.click(x, y);
        h.take(x, y);
        let (x, y) = on(h, s, 8);
        h.pull(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("dragging on selects by words", s.selected() == Some("world again"));
        let (x, y) = on(h, s, 8);
        h.let_go(x, y);
    }));
    then(apart, Box::new(|h, s| {
        let (x, y) = on(h, s, 8);
        (0..3).for_each(|_| h.click(x, y));
    }));
    then(apart, Box::new(|h, s| {
        s.ok("a triple click selects everything", s.selected() == Some(LINE));
        let (x, y) = on(h, s, 8);
        h.click(x, y);
    }));
    then(apart, Box::new(|h, s| {
        let (x, y) = on(h, s, 8);
        h.click(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("two slow clicks are single ones", s.selected() == Some(""));
        let (x, y) = on(h, s, 8);
        h.right_click(x, y, false);
    }));
    then(Duration::from_millis(700), Box::new(|h, s| {
        let (x, y) = on(h, s, 8);
        let r = h.find(Role::Menu, FIELD).rect;
        s.ok("a right click selects the word and opens a menu at the pointer", s.selected() == Some(COPIED) && (r.x - x).abs() < 1.0 && (r.y - y).abs() < 1.0);
        s.ok("the menu offers the four actions in the language of the app", h.texts(Role::MenuItem) == ["잘라내기", "복사", "붙여넣기", "모두 선택"]);
        s.frames = 0;
    }));
    then(SETTLE * 2, Box::new(|h, s| {
        s.ok("no frames while it is open", s.frames == 0);
        h.key(DOWN);
        h.key(ENTER);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Down and Enter copy, and the keyboard is in the input again", copied().as_deref() == Some(COPIED) && !h.shows(Role::Menu) && in_field(h));
        let (x, y) = on(h, s, 9);
        h.right_click(x, y, true);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a Control-click opens it too, and one on the selection keeps that", h.shows(Role::Menu) && s.selected() == Some(COPIED));
        h.key(ESCAPE);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("Escape closes it", !h.shows(Role::Menu) && in_field(h) && value(h) == LINE);
        let (x, y) = on(h, s, 9);
        h.right_click(x, y, false);
    }));
    then(SETTLE, Box::new(|h, _| h.click(5.0, 5.0)));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a press outside only closes it", !h.shows(Role::Menu) && in_field(h) && s.selected() == Some(COPIED));
        let (x, y) = on(h, s, 9);
        h.right_click(x, y, false);
    }));
    then(SETTLE, Box::new(|h, _| {
        let (x, y) = middle(h.find(Role::MenuItem, "잘라내기"));
        h.click(x, y);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("a click on an item does it", value(h) == "hello  again" && copied().as_deref() == Some(COPIED));
        h.shortcut(false, Z);
    }));
    then(SETTLE, Box::new(|h, s| {
        s.ok("and that can be undone", value(h) == LINE && s.selected() == Some(COPIED));
        give_board_back();
        s.composes = h.input_source().contains("Korean");
        if s.composes {
            KEYS_OF_HAN.into_iter().for_each(|key| h.strike(key));
        } else {
            println!("skip form: undo of a syllable that is being composed, since the chosen keyboard is {}", h.input_source());
        }
    }));
    then(SETTLE, Box::new(|h, s| {
        if s.composes {
            s.ok("the input method composes a syllable", h.ui.is_composing() && value(h) != LINE);
            h.strike_shortcut(Z.1);
        }
    }));
    then(SETTLE, Box::new(|h, s| {
        if s.composes {
            s.ok("one Command-Z takes it back while it is composed", value(h) == LINE && !h.ui.is_composing());
            h.strike(KEYS_OF_HAN[0]);
        }
    }));
    then(SETTLE, Box::new(|h, s| {
        if s.composes {
            s.ok("and the input method does not put it back", value(h) == LINE.replace(COPIED, "ㅎ"));
        }
    }));
    steps
}

pub fn run() {
    keep_board();
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        give_board_back();
        report(info);
    }));
    let font = include_bytes!("../../../assets/fonts/KuiSans-hangul.ttf");
    let mut ui = Ui::new(component(crate::example_form::form), vec![font.to_vec()]);
    ui.set_edit_words(EditWords::korean());
    play("form", ui, steps(), Kept::default(), watch);
}
