//! Signing out of a server (FR-32). MC-6 calls `sign_out` before it edits or removes a signed-in
//! server, then says itself what changed.

use super::app::resolve;
use super::context::{Context, Hub};
use super::notify::{self, Change};
use super::{sign_in, McpServerInput, McpSnapshot};
use crate::ipc::{blocking, ok, AppError, IpcResult};
use std::sync::Arc;
use tauri::AppHandle;

/// `mcp_clear_auth`, the record of FR-15, then a fresh read.
pub fn sign_out(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
) -> Result<McpSnapshot, AppError> {
    hub.act(
        context,
        server_id,
        |actions| actions.sign_out,
        |process, _| {
            sign_in::cancel_for_server(hub, context, server_id);
            process.about("mcp_clear_auth", server_id, hub.timing.change)?;
            // Before the read that follows, which would otherwise say that the sign-in expired.
            hub.forget_sign_in(context, server_id);
            Ok(())
        },
    )
}

/// francois:mcp:signOut
#[tauri::command]
pub async fn mcp_sign_out(app: AppHandle, input: McpServerInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        let id = &input.server_id;
        let done = resolve(&app, &input.target).and_then(|(hub, context)| {
            let snapshot = sign_out(&hub, &context, id)?;
            if let Some(server) = snapshot.server(id) {
                notify::server_changed(&app, &hub, &context, id, server.scope, Change::SignedOut);
            }
            Ok(snapshot)
        });
        match done {
            Ok(snapshot) => ok(snapshot),
            Err(e) => e.into(),
        }
    })
    .await
}
