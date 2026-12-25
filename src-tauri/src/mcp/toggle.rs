//! Turning a server on or off for the project (FR-28). Built by MC-6 (FRAN-124), over `Hub::act`.

use super::{not_built, McpSetEnabledInput, McpSnapshot};
use crate::ipc::{blocking, IpcResult};
use tauri::AppHandle;

/// francois:mcp:setEnabled
#[tauri::command]
pub async fn mcp_set_enabled(_app: AppHandle, input: McpSetEnabledInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}
