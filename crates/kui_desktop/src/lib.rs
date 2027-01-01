//! Runs kui in a desktop window, with winit for the window and wgpu for the GPU.

mod access;
mod clicks;
mod clipboard;
mod gpu;
mod keys;
mod motion;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use access::Access;
use gpu::Gpu;
pub use gpu::render_to_pixels;
use keys::{Command, MAC, command};
use kui_core::{Backend, Cursor, Key, Ui, on_wake};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::ModifiersState,
    window::{CursorIcon, Window, WindowId},
};

enum Event {
    StateChanged,
    MotionSettingChanged,
    Access(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for Event {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(event)
    }
}

/// When [`run_watched`] calls its watcher.
#[cfg(feature = "watch")]
#[derive(Clone, Copy)]
pub enum Moment<'a> {
    /// The window waits for events. This comes at least every 8 milliseconds.
    Waiting,
    /// A frame was drawn, from these shapes.
    Drawn(&'a [kui_core::Quad]),
}

#[cfg(feature = "watch")]
type Watcher = Box<dyn FnMut(Moment, &mut Ui, &Window) -> std::ops::ControlFlow<()>>;

const WHEEL_LINE: f32 = 40.0;

struct Runner {
    ui: Ui,
    title: String,
    size: (f32, f32),
    proxy: Option<EventLoopProxy<Event>>,
    window: Option<(Arc<Window>, Gpu, Access)>,
    pointer: (f32, f32),
    modifiers: ModifiersState,
    selecting: bool,
    cursor: Cursor,
    start: Instant,
    #[cfg(feature = "watch")]
    watcher: Option<Watcher>,
    #[cfg(feature = "watch")]
    closing: bool,
}

/// Opens a window and runs until it is closed.
pub fn run(ui: Ui, title: String, size: (f32, f32)) {
    start(Runner::new(ui, title, size));
}

/// Like [`run`], and lets `watcher` look at the app and act on it while it runs. It closes the window with a `Break`. For checks.
#[cfg(feature = "watch")]
pub fn run_watched(ui: Ui, title: String, size: (f32, f32), watcher: impl FnMut(Moment, &mut Ui, &Window) -> std::ops::ControlFlow<()> + 'static) {
    start(Runner { watcher: Some(Box::new(watcher)), ..Runner::new(ui, title, size) });
}

fn start(mut runner: Runner) {
    let events = EventLoop::<Event>::with_user_event().build().expect("a desktop session to open a window in");
    let (state, setting) = (events.create_proxy(), events.create_proxy());
    on_wake(move || {
        let _ = state.send_event(Event::StateChanged);
    });
    motion::on_change(move || {
        let _ = setting.send_event(Event::MotionSettingChanged);
    });
    runner.ui.set_reduced_motion(motion::is_reduced());
    runner.proxy = Some(events.create_proxy());
    events.run_app(&mut runner).expect("the event loop ends normally");
}

impl Runner {
    fn new(mut ui: Ui, title: String, size: (f32, f32)) -> Self {
        ui.set_clipboard(clipboard::System::new());
        Self {
            ui,
            title,
            size,
            proxy: None,
            window: None,
            pointer: (0.0, 0.0),
            modifiers: ModifiersState::empty(),
            selecting: false,
            cursor: Cursor::Default,
            start: Instant::now(),
            #[cfg(feature = "watch")]
            watcher: None,
            #[cfg(feature = "watch")]
            closing: false,
        }
    }

    #[cfg(feature = "watch")]
    fn watch(&mut self, moment: Moment) {
        if let (Some(watcher), Some((window, ..))) = (&mut self.watcher, &self.window) {
            self.closing |= watcher(moment, &mut self.ui, window).is_break();
        }
    }

    fn resize(&mut self) {
        let Some((window, gpu, _)) = &mut self.window else { return };
        let (size, scale) = (window.inner_size(), window.scale_factor() as f32);
        gpu.resize(size.width, size.height, scale);
        self.ui.resize(size.width as f32 / scale, size.height as f32 / scale, scale);
    }

    fn draw(&mut self) {
        let now = self.now();
        let Some((window, gpu, access)) = &mut self.window else { return };
        let composing = self.ui.is_composing();
        let frame = self.ui.frame(now);
        #[cfg(feature = "watch")]
        let quads = frame.quads.to_vec();
        let drawn = gpu.draw(&frame);
        if !drawn {
            window.request_redraw();
        }
        access.tell(&mut self.ui, window.scale_factor() as f32);
        if composing && !self.ui.is_composing() {
            keys::reset_input_method(window);
        }
        window.set_ime_allowed(self.ui.accepts_text());
        if let Some(r) = self.ui.caret_rect() {
            window.set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
        }
        #[cfg(feature = "watch")]
        if drawn {
            self.watch(Moment::Drawn(&quads));
        }
    }

    /// Runs `change`, and drops what the input method still holds if that ended a composition.
    fn change<R>(&mut self, change: impl FnOnce(&mut Ui) -> R) -> R {
        let composing = self.ui.is_composing();
        let result = change(&mut self.ui);
        if composing && !self.ui.is_composing()
            && let Some((window, ..)) = &self.window
        {
            keys::reset_input_method(window);
        }
        result
    }

    fn scale(&self) -> f64 {
        self.window.as_ref().map_or(1.0, |(window, ..)| window.scale_factor())
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn key(&mut self, event: KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        match command(&event, self.modifiers, self.ui.is_in_input()) {
            Some(Command::Edit(edit)) => {
                self.change(|ui| ui.edit(edit));
            }
            Some(Command::MoveFocus { backwards }) => self.change(|ui| ui.move_focus(backwards)),
            Some(Command::Submit) if !event.repeat => {
                if let Some(id) = self.ui.focused() {
                    self.ui.submit(id);
                }
            }
            Some(Command::Press { key: Key::Enter | Key::Space, .. }) if event.repeat => {}
            Some(Command::Press { key, or }) => {
                if let (false, Some(step)) = (self.ui.press_key(key), or) {
                    self.ui.scroll_step(step);
                }
            }
            Some(Command::Dismiss) => {
                self.ui.dismiss();
            }
            Some(Command::Scroll(step)) => self.ui.scroll_step(step),
            Some(Command::Copy) => self.ui.copy(),
            Some(Command::Cut) => self.change(Ui::cut),
            Some(Command::Paste) => self.change(Ui::paste),
            _ => {}
        }
    }

    fn ime(&mut self, event: Ime) {
        match event {
            Ime::Enabled => {}
            Ime::Preedit(text, caret) => self.ui.compose(&text, caret.map(|(_, end)| end)),
            Ime::Commit(text) => self.ui.commit(&text),
            Ime::Disabled => self.ui.finish_composing(),
        }
    }
}

impl ApplicationHandler<Event> for Runner {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title(&self.title).with_inner_size(LogicalSize::new(self.size.0, self.size.1)).with_visible(false);
        let window = Arc::new(events.create_window(attributes).expect("a window"));
        let proxy = self.proxy.clone().expect("the proxy is set before the event loop runs");
        let access = Access::new(events, &window, proxy);
        window.set_visible(true);
        self.window = Some((window.clone(), Gpu::new(window, events.owned_display_handle()), access));
        self.ui.restore_atlas();
        self.resize();
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
        match event {
            Event::StateChanged => {}
            Event::MotionSettingChanged => self.ui.set_reduced_motion(motion::is_reduced()),
            Event::Access(event) => match event.window_event {
                accesskit_winit::WindowEvent::ActionRequested(request) => self.change(|ui| access::perform(request, ui)),
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    if let Some((window, _, access)) = &mut self.window {
                        access.forget();
                        access.tell(&mut self.ui, window.scale_factor() as f32);
                    }
                }
                accesskit_winit::WindowEvent::AccessibilityDeactivated => self.window.iter_mut().for_each(|(.., access)| access.forget()),
            },
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some((window, _, access)) = &mut self.window {
            access.follow(window, &event);
        }
        let (x, y) = self.pointer;
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resize(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                // On macOS an input method ends a syllable on a shortcut, and winit then keeps that key to itself.
                if MAC && self.modifiers.super_key() && self.ui.is_composing() {
                    self.change(Ui::finish_composing);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(event),
            WindowEvent::Ime(event) => self.ime(event),
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.change(Ui::finish_composing);
                }
                self.ui.set_active(focused);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = position.to_logical::<f32>(self.scale());
                self.pointer = (at.x, at.y);
                self.ui.pointer_moved(at.x, at.y);
                if self.selecting {
                    self.ui.select_to(at.x);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.scale();
                match delta {
                    MouseScrollDelta::PixelDelta(by) => self.ui.scroll_by(x, y, -by.to_logical::<f32>(scale).y, false),
                    MouseScrollDelta::LineDelta(_, lines) => self.ui.scroll_by(x, y, -lines * WHEEL_LINE, true),
                }
            }
            WindowEvent::CursorLeft { .. } => self.ui.pointer_left(),
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if button == MouseButton::Right || MAC && button == MouseButton::Left && self.modifiers.control_key() => {
                self.selecting = false;
                self.change(|ui| ui.open_edit_menu(x, y, MAC));
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                if self.ui.dismiss_at(x, y) || self.ui.grab_scrollbar(x, y) {
                    return;
                }
                let (extend, now) = (self.modifiers.shift_key(), self.now());
                self.ui.set_double_click(clicks::rule(self.scale() as f32));
                self.selecting = self.change(|ui| ui.place_caret(x, y, extend, now));
                if !self.selecting {
                    self.change(|ui| ui.blur_at(x, y));
                    self.ui.pointer_pressed(x, y);
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                self.selecting = false;
                if let Some(id) = self.ui.pointer_released(x, y) {
                    self.ui.activate(id);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        #[cfg(feature = "watch")]
        self.watch(Moment::Waiting);
        let Some((window, ..)) = &self.window else { return };
        if self.cursor != self.ui.cursor() {
            self.cursor = self.ui.cursor();
            window.set_cursor(match self.cursor {
                Cursor::Default => CursorIcon::Default,
                Cursor::Pointer => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
            });
        }
        let blink = self.ui.wake_at().map(|at| self.start + Duration::from_secs_f64(at));
        let due = blink.is_some_and(|at| at <= Instant::now());
        if self.ui.needs_frame() || due {
            window.request_redraw();
        }
        events.set_control_flow(match blink {
            Some(at) if !due => ControlFlow::WaitUntil(at),
            _ => ControlFlow::Wait,
        });
        #[cfg(feature = "watch")]
        if self.watcher.is_some() {
            events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(8)));
        }
        #[cfg(feature = "watch")]
        if self.closing {
            events.exit();
        }
    }
}
