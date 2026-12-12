pub(crate) fn apply(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
        };
        // Leave the title bar and resize edges outside WebView2's client area.
        for (attribute, value) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, 1u32),
            (DWMWA_CAPTION_COLOR, 0x000000),
            (DWMWA_TEXT_COLOR, 0xd9d9d9),
            (DWMWA_BORDER_COLOR, 0x242424),
        ] {
            unsafe {
                DwmSetWindowAttribute(
                    hwnd.0 as _,
                    attribute as u32,
                    (&value as *const u32).cast(),
                    std::mem::size_of_val(&value) as u32,
                );
            }
        }
    }
}
