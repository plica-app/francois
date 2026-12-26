//! Signing in to a server: start, follow, paste, cancel (FR-34 to FR-41). Built by MC-5 (FRAN-123).
//!
//! Laid out by MC-4: the commands are registered and answer an error until then. A sign-in gets a
//! process of its own from `Hub::open_sign_in_process`, and reports each phase with `Hub::note_sign_in`.

use super::context::Hub;
use super::{
    not_built, McpServerInput, McpSignIn, McpSignInCancelInput, McpSignInFinishInput, McpSignInRef,
};
use crate::ipc::{blocking, IpcResult};
use std::sync::Arc;
use tauri::AppHandle;

/// The sign-ins in progress, held by the `Hub` (`hub.sign_ins`).
#[derive(Default)]
pub struct SignIns {}

/// FR-40: this account was removed, is signing in as someone else, or signed out. Its sign-ins end
/// as `accountChanged`. Called by `notify::AccountObserver`; must not block.
pub fn account_changed(_hub: &Arc<Hub>, _account_id: &str) {}

/// francois:mcp:signIn
#[tauri::command]
pub async fn mcp_sign_in(_app: AppHandle, input: McpServerInput) -> IpcResult<McpSignIn> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}

/// francois:mcp:signInOpen ("Open again")
#[tauri::command]
pub async fn mcp_sign_in_open(_app: AppHandle, input: McpSignInRef) -> IpcResult<Option<()>> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}

/// francois:mcp:signInCopyLink: the core writes the clipboard.
#[tauri::command]
pub async fn mcp_sign_in_copy_link(_app: AppHandle, input: McpSignInRef) -> IpcResult<Option<()>> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}

/// francois:mcp:signInFinish
#[tauri::command]
pub async fn mcp_sign_in_finish(
    _app: AppHandle,
    input: McpSignInFinishInput,
) -> IpcResult<McpSignIn> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}

/// francois:mcp:signInCancel
#[tauri::command]
pub async fn mcp_sign_in_cancel(
    _app: AppHandle,
    input: McpSignInCancelInput,
) -> IpcResult<Option<()>> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}
