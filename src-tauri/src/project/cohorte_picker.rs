//! `francois:project:pickCohorteFolder`
//! (specs/say-which-folder-the-cohorte-folder-field-wants.md FR-7): one folder, from the home
//! folder. The folder to pick is hidden, so on macOS the panel is built here with hidden files
//! shown, which the dialog plugin cannot ask for. It writes nothing.

use crate::ipc::{AppError, ErrorCode, IpcResult};
use serde::Serialize;
use tauri::WebviewWindow;

const NO_PATH_MSG: &str = "that location has no filesystem path — pick a folder inside it, or type its path into the field";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PickedFolder {
    pub path: String,
}

/// What the dialog ended with. `Picked(None)`: a place with no path on disk.
enum Choice {
    Cancelled,
    Picked(Option<String>),
}

fn answer(choice: Choice) -> Result<Option<PickedFolder>, AppError> {
    match choice {
        Choice::Cancelled => Ok(None),
        Choice::Picked(Some(path)) => Ok(Some(PickedFolder { path })),
        Choice::Picked(None) => Err(AppError::new(ErrorCode::InvalidInput, NO_PATH_MSG)),
    }
}

#[tauri::command]
pub async fn project_pick_cohorte_folder(window: WebviewWindow) -> IpcResult<Option<PickedFolder>> {
    crate::ipc::blocking(move || choose(&window).and_then(answer).into()).await
}

/// The panel is shown from the main thread; this one waits for the user's answer.
#[cfg(target_os = "macos")]
fn choose(window: &WebviewWindow) -> Result<Choice, AppError> {
    let failed = || AppError::new(ErrorCode::Internal, "the folder dialog did not open");
    let (tx, rx) = std::sync::mpsc::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            // Dropping `tx` unanswered ends the wait with an error.
            let Some(main_thread) = objc2::MainThreadMarker::new() else {
                return;
            };
            if let Ok(parent) = parent.ns_window() {
                // SAFETY: the pointer is the live `NSWindow` of `parent`, used on the main
                // thread only and not kept past this call.
                let parent = unsafe { &*parent.cast::<objc2_app_kit::NSWindow>() };
                show_panel(main_thread, parent, tx);
            }
        })
        .map_err(|_| failed())?;
    rx.recv().map_err(|_| failed())
}

/// A sheet on `parent`: it returns at once, so the event loop keeps running while it is open.
#[cfg(target_os = "macos")]
fn show_panel(
    main_thread: objc2::MainThreadMarker,
    parent: &objc2_app_kit::NSWindow,
    tx: std::sync::mpsc::Sender<Choice>,
) {
    use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{NSString, NSURL};

    let panel = NSOpenPanel::openPanel(main_thread);
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setAllowsMultipleSelection(false);
    panel.setShowsHiddenFiles(true);
    if let Some(home) = dirs::home_dir() {
        let home = NSString::from_str(&home.to_string_lossy());
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath_isDirectory(&home, true)));
    }
    let chosen = panel.clone();
    let done = block2::RcBlock::new(move |response: NSModalResponse| {
        let choice = if response == NSModalResponseOK {
            Choice::Picked(
                chosen
                    .URL()
                    .and_then(|url| url.path())
                    .map(|path| path.to_string()),
            )
        } else {
            Choice::Cancelled
        };
        let _ = tx.send(choice);
    });
    panel.beginSheetModalForWindow_completionHandler(parent, &done);
}

#[cfg(not(target_os = "macos"))]
fn choose(window: &WebviewWindow) -> Result<Choice, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = window.dialog().file();
    if let Some(home) = dirs::home_dir() {
        dialog = dialog.set_directory(home);
    }
    Ok(match dialog.blocking_pick_folder() {
        Some(picked) => Choice::Picked(
            picked
                .as_path()
                .map(|path| path.to_string_lossy().into_owned()),
        ),
        None => Choice::Cancelled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancel_a_folder_and_a_place_with_no_path_answer_differently() {
        assert_eq!(answer(Choice::Cancelled).unwrap(), None);
        let picked = answer(Choice::Picked(Some("/h/.claude-perso".into()))).unwrap();
        assert_eq!(
            serde_json::to_value(picked).unwrap(),
            serde_json::json!({"path": "/h/.claude-perso"})
        );
        assert_eq!(
            answer(Choice::Picked(None)).unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }
}
