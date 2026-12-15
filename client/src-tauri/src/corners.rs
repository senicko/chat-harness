use tauri::WebviewWindow;

/// Window corner radius in points.
pub const RADIUS: f64 = 6.0;

/// Rounds the native window corners to [RADIUS] on macOS.
///
/// Keeps the system radius when AppKit does not offer a way to change it.
pub fn apply(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let ns_window = window.ns_window()? as usize;

        window.run_on_main_thread(move || {
            use objc2::{msg_send, runtime::AnyObject, sel};

            let ns_window = unsafe { &*(ns_window as *const AnyObject) };

            if ns_window.class().responds_to(sel!(_setCornerRadius:)) {
                let _: () = unsafe { msg_send![ns_window, _setCornerRadius: RADIUS] };
            }
        })?;
    }

    #[cfg(not(target_os = "macos"))]
    let _ = window;

    Ok(())
}
