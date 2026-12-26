//! Runs kui in a desktop window, with winit for the window and wgpu for the GPU.

mod gpu;

use std::{sync::Arc, time::Instant};

use gpu::Gpu;
pub use gpu::render_to_pixels;
use kui_core::{Backend, Ui, on_wake};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, KeyEvent, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{Window, WindowId},
};

struct Wake;

struct Runner {
    ui: Ui,
    title: String,
    size: (f32, f32),
    window: Option<(Arc<Window>, Gpu)>,
    pointer: (f32, f32),
    modifiers: ModifiersState,
    start: Instant,
}

/// Opens a window and runs until it is closed.
pub fn run(ui: Ui, title: String, size: (f32, f32)) {
    let events = EventLoop::<Wake>::with_user_event().build().expect("a desktop session to open a window in");
    let proxy = events.create_proxy();
    on_wake(move || {
        let _ = proxy.send_event(Wake);
    });
    let mut runner =
        Runner { ui, title, size, window: None, pointer: (0.0, 0.0), modifiers: ModifiersState::empty(), start: Instant::now() };
    events.run_app(&mut runner).expect("the event loop ends normally");
}

impl Runner {
    fn resize(&mut self) {
        let Some((window, gpu)) = &mut self.window else { return };
        let (size, scale) = (window.inner_size(), window.scale_factor() as f32);
        gpu.resize(size.width, size.height, scale);
        self.ui.resize(size.width as f32 / scale, size.height as f32 / scale, scale);
    }

    fn draw(&mut self) {
        let Some((window, gpu)) = &mut self.window else { return };
        let frame = self.ui.frame(self.start.elapsed().as_secs_f64());
        window.pre_present_notify();
        if !gpu.draw(&frame) {
            window.request_redraw();
        }
    }

    fn key(&mut self, event: KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        match event.logical_key {
            Key::Named(NamedKey::Tab) => self.ui.move_focus(self.modifiers.shift_key()),
            Key::Named(NamedKey::Enter | NamedKey::Space) if !event.repeat => {
                if let Some(id) = self.ui.focused() {
                    self.ui.activate(id);
                }
            }
            _ => {}
        }
    }
}

impl ApplicationHandler<Wake> for Runner {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title(&self.title).with_inner_size(LogicalSize::new(self.size.0, self.size.1));
        let window = Arc::new(events.create_window(attributes).expect("a window"));
        self.window = Some((window.clone(), Gpu::new(window)));
        self.ui.restore_atlas();
        self.resize();
    }

    fn user_event(&mut self, _: &ActiveEventLoop, Wake: Wake) {}

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (x, y) = self.pointer;
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resize(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => self.key(event),
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.window.as_ref().map_or(1.0, |(w, _)| w.scale_factor());
                let at = position.to_logical::<f32>(scale);
                self.pointer = (at.x, at.y);
                self.ui.pointer_moved(at.x, at.y);
            }
            WindowEvent::CursorLeft { .. } => self.ui.pointer_left(),
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.ui.set_focus(None);
                self.ui.pointer_pressed(x, y);
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                if let Some(id) = self.ui.pointer_released(x, y) {
                    self.ui.activate(id);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some((window, _)) = &self.window
            && self.ui.needs_frame()
        {
            window.request_redraw();
        }
    }
}
