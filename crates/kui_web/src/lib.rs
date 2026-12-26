//! Runs kui in a browser. `js/kui.js` owns the canvas and the hidden DOM, and calls the functions exported here.

use std::{cell::RefCell, fmt::Write, mem::size_of_val};

use kui_core::{Backend, Frame, Role, Ui, on_wake};

#[link(wasm_import_module = "kui")]
unsafe extern "C" {
    fn wake();
    fn resize_canvas(width: u32, height: u32, scale: f32);
    fn upload_atlas(rows: *const u8, start: u32, end: u32);
    fn draw_quads(quads: *const u8, bytes: usize, count: u32, r: f32, g: f32, b: f32);
    fn describe(json: *const u8, bytes: usize);
    fn set_title(title: *const u8, bytes: usize);
}

struct Canvas;

impl Backend for Canvas {
    fn resize(&mut self, width: u32, height: u32, scale: f32) {
        // SAFETY: `kui.js` supplies the import and takes only numbers.
        unsafe { resize_canvas(width, height, scale) }
    }

    fn draw(&mut self, frame: &Frame) -> bool {
        let [r, g, b, _] = frame.background.0;
        // SAFETY: `kui.js` reads the given ranges before returning, while `frame` keeps them alive.
        unsafe {
            if let Some(rows) = frame.atlas_dirty {
                upload_atlas(frame.atlas.as_ptr(), rows.start as u32, rows.end as u32);
            }
            draw_quads(frame.quads.as_ptr().cast(), size_of_val(frame.quads), frame.quads.len() as u32, r, g, b);
        }
        true
    }
}

struct Page {
    ui: Ui,
    described: String,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

fn with_ui<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with_borrow_mut(|page| f(page.as_mut().expect("kui.js calls `main` first")))
}

/// Hands the screen to `kui.js`, which draws it when the browser is ready for a frame.
pub fn run(ui: Ui, title: String) {
    // SAFETY: `kui.js` copies the title before returning, and `wake` takes nothing.
    unsafe { set_title(title.as_ptr(), title.len()) }
    on_wake(|| unsafe { wake() });
    PAGE.with_borrow_mut(|page| *page = Some(Page { ui, described: String::new() }));
}

#[unsafe(no_mangle)]
extern "C" fn kui_resize(width: f32, height: f32, scale: f32) {
    with_ui(|p| {
        Canvas.resize((width * scale).round() as u32, (height * scale).round() as u32, scale);
        p.ui.resize(width, height, scale);
    });
}

#[unsafe(no_mangle)]
extern "C" fn kui_restore() {
    with_ui(|p| p.ui.restore_atlas());
}

/// Draws a frame and returns whether another one is needed.
#[unsafe(no_mangle)]
extern "C" fn kui_frame(milliseconds: f64) -> u32 {
    with_ui(|p| {
        Canvas.draw(&p.ui.frame(milliseconds / 1000.0));
        let json = semantics_json(&p.ui);
        if json != p.described {
            // SAFETY: `kui.js` decodes the text before returning.
            unsafe { describe(json.as_ptr(), json.len()) }
            p.described = json;
        }
        u32::from(p.ui.needs_frame())
    })
}

#[unsafe(no_mangle)]
extern "C" fn kui_pointer(kind: u32, x: f32, y: f32) -> u32 {
    with_ui(|p| {
        match kind {
            0 => p.ui.pointer_moved(x, y),
            1 => p.ui.pointer_pressed(x, y),
            2 => {
                p.ui.pointer_released(x, y);
            }
            _ => p.ui.pointer_left(),
        }
        u32::from(p.ui.needs_frame())
    })
}

#[unsafe(no_mangle)]
extern "C" fn kui_activate(id: f64) {
    with_ui(|p| p.ui.activate(id as u64));
}

#[unsafe(no_mangle)]
extern "C" fn kui_focus(id: f64) {
    with_ui(|p| p.ui.set_focus((id > 0.0).then_some(id as u64)));
}

fn semantics_json(ui: &Ui) -> String {
    let mut out = String::from("[");
    for (i, s) in ui.semantics().iter().enumerate() {
        let role = match s.role {
            Role::Text => "text",
            Role::Button => "button",
        };
        let comma = if i > 0 { "," } else { "" };
        let (r, id) = (s.rect, s.id);
        let _ = write!(out, "{comma}[{id},\"{role}\",{},{},{},{},{},\"", r.x, r.y, r.w, r.h, s.font_size);
        for c in s.label.chars() {
            match c {
                '"' | '\\' => out.extend(['\\', c]),
                c if c < ' ' => {
                    let _ = write!(out, "\\u{:04x}", c as u32);
                }
                c => out.push(c),
            }
        }
        out.push_str("\"]");
    }
    out.push(']');
    out
}
