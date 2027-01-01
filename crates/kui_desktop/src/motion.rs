#[cfg(target_os = "macos")]
pub use mac::{is_reduced, on_change};
#[cfg(not(any(windows, target_os = "macos")))]
pub use portal::{is_reduced, on_change};
#[cfg(windows)]
pub use windows::{is_reduced, on_change};

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};

    pub fn is_reduced() -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    pub fn on_change(action: impl Fn() + Send + Sync + 'static) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let block = RcBlock::new(move |_| action());
        // SAFETY: without a queue the block runs on the thread that posts, and `action` may run on any. The centre keeps the block.
        unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification), None, None, &block);
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::{sync::OnceLock, thread};

    use ::windows::{
        Win32::{
            Foundation::{HWND, LPARAM, LRESULT, WPARAM},
            UI::WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW, WM_SETTINGCHANGE, WNDCLASSW,
                WS_OVERLAPPED,
            },
        },
        core::{BOOL, Result, w},
    };

    static ACTION: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    pub fn is_reduced() -> bool {
        let mut animated = BOOL(1);
        // SAFETY: this action writes one BOOL through the pointer.
        let read = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut animated).cast()), Default::default()) };
        read.is_ok() && !animated.as_bool()
    }

    unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == WM_SETTINGCHANGE
            && let Some(action) = ACTION.get()
        {
            action();
        }
        // SAFETY: these are the arguments Windows called with.
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    /// Windows tells this to windows at the top level only, so one is made that is never shown.
    fn listen() -> Result<()> {
        let class = WNDCLASSW { lpfnWndProc: Some(hear), lpszClassName: w!("kui setting"), ..Default::default() };
        let mut message = MSG::default();
        // SAFETY: the class name is static, and the window and its messages stay on this thread.
        unsafe {
            RegisterClassW(&class);
            CreateWindowExW(Default::default(), class.lpszClassName, None, WS_OVERLAPPED, 0, 0, 0, 0, None, None, None, None)?;
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }

    pub fn on_change(action: impl Fn() + Send + Sync + 'static) {
        if ACTION.set(Box::new(action)).is_ok() {
            thread::spawn(listen);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod portal {
    use std::{thread, time::Duration};

    use zbus::{
        blocking::{Connection, Proxy, connection::Builder},
        zvariant::{OwnedValue, Value},
    };

    const REDUCED_MOTION: (&str, &str) = ("org.freedesktop.appearance", "reduced-motion");
    const ENABLE_ANIMATIONS: (&str, &str) = ("org.gnome.desktop.interface", "enable-animations");
    const PATIENCE: Duration = Duration::from_secs(3);

    fn settings(bus: &Connection) -> zbus::Result<Proxy<'static>> {
        Proxy::new(bus, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings")
    }

    fn unwrapped<'a>(mut value: &'a Value<'a>) -> &'a Value<'a> {
        while let Value::Value(inner) = value {
            value = inner;
        }
        value
    }

    fn asks_for_less(settings: &Proxy) -> zbus::Result<bool> {
        for (key, less) in [(REDUCED_MOTION, Value::U32(1)), (ENABLE_ANIMATIONS, Value::Bool(false))] {
            match settings.call::<_, _, OwnedValue>("Read", &key) {
                Ok(value) if *unwrapped(&value) == less => return Ok(true),
                Ok(_) | Err(zbus::Error::MethodError(..)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(false)
    }

    pub fn is_reduced() -> bool {
        let bus = Builder::session().and_then(|bus| bus.method_timeout(PATIENCE).build());
        bus.and_then(|bus| asks_for_less(&settings(&bus)?)).unwrap_or(false)
    }

    fn watch(action: impl Fn()) -> zbus::Result<()> {
        let settings = settings(&Connection::session()?)?;
        let changes = settings.receive_signal("SettingChanged")?;
        if asks_for_less(&settings)? {
            action();
        }
        for change in changes {
            let body = change.body();
            let (namespace, key, _): (&str, &str, Value) = body.deserialize()?;
            if [REDUCED_MOTION, ENABLE_ANIMATIONS].contains(&(namespace, key)) {
                action();
            }
        }
        Ok(())
    }

    pub fn on_change(action: impl Fn() + Send + Sync + 'static) {
        thread::spawn(move || watch(action));
    }
}
