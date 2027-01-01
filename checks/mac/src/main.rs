//! Checks an example in a real Mac window, with macOS events made inside the app. See `docs/agents/checks.md`.

#[cfg(target_os = "macos")]
mod controls;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/controls/src/main.rs"]
mod example_controls;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/form/src/main.rs"]
mod example_form;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/list/src/main.rs"]
mod example_list;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/motion/src/main.rs"]
mod example_motion;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/overlays/src/main.rs"]
mod example_overlays;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../examples/voiceover/src/main.rs"]
mod example_voiceover;
#[cfg(target_os = "macos")]
mod form;
#[cfg(target_os = "macos")]
mod hand;
#[cfg(target_os = "macos")]
#[path = "../../knob.rs"]
mod knob;
#[cfg(target_os = "macos")]
mod list;
#[cfg(target_os = "macos")]
mod motion;
#[cfg(target_os = "macos")]
mod overlays;
#[cfg(target_os = "macos")]
mod reader;
#[cfg(target_os = "macos")]
mod script;
#[cfg(target_os = "macos")]
mod scroll;
#[cfg(target_os = "macos")]
mod voiceover;

#[cfg(target_os = "macos")]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("controls") => controls::run(),
        Some("form") => form::run(),
        Some("list") => list::run(),
        Some("motion") => motion::run(),
        Some("overlays") => overlays::run(),
        Some("scroll") => scroll::run(),
        Some("voiceover") => voiceover::run(),
        _ => {
            eprintln!("usage: cargo check-mac <controls|form|list|motion|overlays|scroll|voiceover>");
            std::process::exit(2);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("check_mac runs on macOS only");
    std::process::exit(2);
}
