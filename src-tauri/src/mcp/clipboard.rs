//! Writing the sign-in link to the clipboard from the core (FR-57). The webview is not given the
//! plugin's permission, so it can neither read nor write the clipboard through it.

use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

/// False when the clipboard refused. The plugin's own error is not passed on: it is not ours to
/// vouch for.
pub fn copy(app: &AppHandle, text: &str) -> bool {
    app.clipboard().write_text(text).is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_webview_has_no_clipboard_permission() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        for file in std::fs::read_dir(dir).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains("clipboard"));
        }
    }
}
