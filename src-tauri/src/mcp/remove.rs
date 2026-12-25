//! Removing a server (FR-51). Built by MC-6 (FRAN-124).

use super::{not_built, McpServerInput, McpSnapshot};
use crate::ipc::{blocking, IpcResult};
use tauri::AppHandle;

/// `main.rs` registers `mcp_detach` from here, so that FR-56 can move its body without editing it.
pub use crate::session::{__cmd__mcp_detach, __tauri_command_name_mcp_detach, mcp_detach};

/// francois:mcp:removeServer
#[tauri::command]
pub async fn mcp_remove_server(_app: AppHandle, input: McpServerInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}
