//! Adding and editing a server (FR-45 to FR-50). Built by MC-6 (FRAN-124).

use super::{
    not_built, McpAddServerInput, McpAddServerResult, McpEditForm, McpServerInput,
    McpUpdateServerInput, McpUpdateServerResult,
};
use crate::ipc::{blocking, IpcResult};
use tauri::AppHandle;

/// `main.rs` registers `mcp_attach` from here, so that FR-56 can move its body without editing it.
pub use crate::session::{__cmd__mcp_attach, __tauri_command_name_mcp_attach, mcp_attach};

/// francois:mcp:addServer
#[tauri::command]
pub async fn mcp_add_server(
    _app: AppHandle,
    input: McpAddServerInput,
) -> IpcResult<McpAddServerResult> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}

/// francois:mcp:editForm
#[tauri::command]
pub async fn mcp_edit_form(_app: AppHandle, input: McpServerInput) -> IpcResult<McpEditForm> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}

/// francois:mcp:updateServer
#[tauri::command]
pub async fn mcp_update_server(
    _app: AppHandle,
    input: McpUpdateServerInput,
) -> IpcResult<McpUpdateServerResult> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}
