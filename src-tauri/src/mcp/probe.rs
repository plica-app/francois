//! Asking an address whether it wants a sign-in (FR-53). Built by MC-6 (FRAN-124).

use super::{not_built, McpProbeAddressInput, McpProbeAddressResult};
use crate::ipc::{blocking, IpcResult};
use tauri::AppHandle;

/// francois:mcp:probeAddress
#[tauri::command]
pub async fn mcp_probe_address(
    _app: AppHandle,
    input: McpProbeAddressInput,
) -> IpcResult<McpProbeAddressResult> {
    blocking(move || {
        let _ = input;
        not_built("FRAN-124").into()
    })
    .await
}
