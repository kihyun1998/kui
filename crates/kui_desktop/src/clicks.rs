//! How close together two presses are a double click, as the system has it set.

use kui_core::DoubleClick;

#[cfg(target_os = "macos")]
pub fn rule(_: f32) -> DoubleClick {
    DoubleClick { seconds: objc2_app_kit::NSEvent::doubleClickInterval(), ..DoubleClick::default() }
}

/// `scale` is how many physical pixels a logical one has, since Windows counts in physical ones.
#[cfg(windows)]
pub fn rule(scale: f32) -> DoubleClick {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetDoubleClickTime,
        WindowsAndMessaging::{GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK},
    };

    // SAFETY: both only read a setting.
    let (milliseconds, size) = unsafe { (GetDoubleClickTime(), [SM_CXDOUBLECLK, SM_CYDOUBLECLK].map(|side| GetSystemMetrics(side))) };
    DoubleClick { seconds: f64::from(milliseconds) / 1000.0, reach: size.map(|side| side as f32 / 2.0 / scale) }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn rule(_: f32) -> DoubleClick {
    DoubleClick::default()
}
