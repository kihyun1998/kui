#[cfg(not(target_os = "macos"))]
pub fn is_reduced() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn on_change(_: impl Fn() + Send + Sync + 'static) {}

#[cfg(target_os = "macos")]
pub use mac::{is_reduced, on_change};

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
