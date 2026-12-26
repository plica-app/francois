//! Signing out of a server (FR-32). Built by MC-5 (FRAN-123); MC-6 calls `sign_out` before it edits
//! or removes a signed-in server.

use super::context::{Context, Hub};
use super::{not_built, McpServerInput, McpSnapshot};
use crate::ipc::{blocking, AppError, IpcResult};
use std::sync::Arc;
use tauri::AppHandle;

/// `mcp_clear_auth`, the record of FR-15, then a fresh read.
pub fn sign_out(
    _hub: &Arc<Hub>,
    _context: &Arc<Context>,
    _server_id: &str,
) -> Result<McpSnapshot, AppError> {
    Err(not_built("FRAN-123"))
}

/// francois:mcp:signOut
#[tauri::command]
pub async fn mcp_sign_out(_app: AppHandle, input: McpServerInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-123").into()
    })
    .await
}
