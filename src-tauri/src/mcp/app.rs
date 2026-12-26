//! The hub in the running app: its start, its end, and what a target of the contract resolves to (FR-1).

use super::context::{Context, ContextSpec, Hub, Timing};
use super::launch::claude_command;
use super::sign_in_record::SignInRecord;
use super::{McpTarget, EVENT_CHANNEL};
use crate::ipc::{AppError, ErrorCode};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct McpState(OnceLock<Arc<Hub>>);

/// Called once, from `.setup()`. Starts nothing: the first process opens with the page (FR-23).
pub fn start(app: &AppHandle) {
    let events = app.clone();
    let record = app
        .path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("mcp").join("sign-ins.json"));
    let hub = Hub::new(
        Box::new(claude_command),
        Box::new(move |event| {
            let _ = events.emit(EVENT_CHANNEL, event);
        }),
        Timing::default(),
        SignInRecord::load(record),
    );
    if let Some(state) = app.try_state::<McpState>() {
        let _ = state.0.set(hub);
    }
}

/// App exit: returns once every control process is gone (FR-4).
pub fn stop_all(app: &AppHandle) {
    if let Ok(hub) = hub_of(app) {
        hub.stop_all();
    }
}

pub fn hub_of(app: &AppHandle) -> Result<Arc<Hub>, AppError> {
    app.try_state::<McpState>()
        .and_then(|s| s.0.get().cloned())
        .ok_or_else(|| AppError::new(ErrorCode::Internal, "the MCP manager is not started"))
}

/// FR-1.
pub fn resolve(app: &AppHandle, target: &McpTarget) -> Result<(Arc<Hub>, Arc<Context>), AppError> {
    let hub = hub_of(app)?;
    let spec = match target {
        McpTarget::Project {
            project_id,
            account_id,
        } => {
            let project = crate::project::session_seed(app, project_id).ok_or_else(|| {
                AppError::new(ErrorCode::ProjectNotFound, crate::project::NOT_FOUND_MSG)
            })?;
            if !crate::account::known_ids(app).contains(account_id) {
                return Err(AppError::new(ErrorCode::AccountNotFound, "no such account"));
            }
            ContextSpec::new(
                &project.root,
                account_id,
                crate::account::claude_config_dir_of(app, account_id),
                project.runtime.as_deref().unwrap_or("native"),
                None,
                crate::account::kind_of(app, account_id)
                    == crate::account::AccountKind::ClaudeCodeOauth,
            )
        }
        McpTarget::Session { session_id } => {
            let engine = app.state::<crate::session::Engine>();
            let row = crate::session::mcp_session(&engine, session_id)
                .ok_or_else(|| AppError::new(ErrorCode::SessionNotFound, "no such session"))?;
            spec_of_session(app, &row)
        }
    };
    Ok((hub.clone(), hub.context(spec)))
}

pub fn spec_of_session(app: &AppHandle, row: &crate::session::McpSessionRow) -> ContextSpec {
    ContextSpec::new(
        &row.cwd,
        &row.account_id,
        crate::account::claude_config_dir_of(app, &row.account_id),
        &row.runtime,
        row.distro.clone(),
        row.claude,
    )
}
