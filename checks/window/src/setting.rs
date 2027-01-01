pub use system::{Setting, USAGE};

#[cfg(target_os = "linux")]
mod system {
    use std::process::Command;

    pub const USAGE: &str = "usage: cargo check-window follows <schema> <key> <value for less motion> <value for motion>, on a GitHub runner only: it changes the setting with gsettings";

    #[derive(Clone)]
    pub struct Setting([String; 4]);

    impl Setting {
        pub fn named(names: &[&str]) -> Option<Self> {
            <[&str; 4]>::try_from(names).ok().map(|names| Self(names.map(String::from)))
        }

        pub fn reduce(&self, on: bool) {
            let Self([schema, key, less, more]) = self;
            let set = Command::new("gsettings").args(["set", schema, key, if on { less } else { more }]).status();
            assert!(set.expect("gsettings is installed").success(), "gsettings sets {schema} {key}");
        }
    }
}

#[cfg(windows)]
mod system {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_SETCLIENTAREAANIMATION, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};

    pub const USAGE: &str = "usage: cargo check-window follows, on a GitHub runner only: it changes Animation effects of Windows";

    #[derive(Clone)]
    pub struct Setting;

    impl Setting {
        pub fn named(names: &[&str]) -> Option<Self> {
            names.is_empty().then_some(Self)
        }

        pub fn reduce(&self, on: bool) {
            // SAFETY: this action takes the value itself in the place of the pointer and reads nothing through it.
            let set = unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(usize::from(!on) as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
            set.expect("Windows takes the setting");
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod system {
    pub const USAGE: &str = "follows runs on Windows and Linux only";

    #[derive(Clone)]
    pub struct Setting;

    impl Setting {
        pub fn named(_: &[&str]) -> Option<Self> {
            None
        }

        pub fn reduce(&self, _: bool) {}
    }
}
