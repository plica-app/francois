//! The commands that read, reconnect, decide and trust. The others live with what they change.

use super::app::{hub_of, resolve};
use super::context::{Context, ContextSpec, Hub};
use super::{
    files, McpDecideServerInput, McpDecision, McpErrorDetail, McpManagedServer, McpManagerStatus,
    McpServerInput, McpServerPage, McpSnapshot, McpTarget, McpTargetInput, McpUnwatchInput,
    McpWatch, McpWatchInput,
};
use crate::ipc::{blocking, ok, AppError, IpcResult};
use crate::permissions::{local_settings_path, read_json_object, write_json_atomic};
use crate::session::{self, McpServerInfo};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

fn answer<T: serde::Serialize>(result: Result<T, AppError>) -> IpcResult<T> {
    match result {
        Ok(data) => ok(data),
        Err(e) => e.into(),
    }
}

/// francois:mcp:watch
#[tauri::command]
pub async fn mcp_watch(app: AppHandle, input: McpWatchInput) -> IpcResult<McpWatch> {
    blocking(move || answer(resolve(&app, &input.target).map(|(hub, context)| hub.watch(&context))))
        .await
}

/// francois:mcp:unwatch
#[tauri::command]
pub async fn mcp_unwatch(app: AppHandle, input: McpUnwatchInput) -> IpcResult<Option<()>> {
    blocking(move || {
        answer(hub_of(&app).map(|hub| {
            hub.unwatch(&input.watch_id);
            None
        }))
    })
    .await
}

/// francois:mcp:refresh
#[tauri::command]
pub async fn mcp_refresh(app: AppHandle, input: McpTargetInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        answer(resolve(&app, &input.target).map(|(hub, context)| hub.refresh(&context)))
    })
    .await
}

/// francois:mcp:serverPage
#[tauri::command]
pub async fn mcp_server_page(app: AppHandle, input: McpServerInput) -> IpcResult<McpServerPage> {
    blocking(move || {
        answer(
            resolve(&app, &input.target)
                .and_then(|(hub, context)| hub.page(&context, &input.server_id)),
        )
    })
    .await
}

/// francois:mcp:reconnectServer
#[tauri::command]
pub async fn mcp_reconnect_server(app: AppHandle, input: McpServerInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        answer(
            resolve(&app, &input.target)
                .and_then(|(hub, context)| hub.reconnect(&context, &input.server_id)),
        )
    })
    .await
}

/// francois:mcp:decideServer
#[tauri::command]
pub async fn mcp_decide_server(
    app: AppHandle,
    input: McpDecideServerInput,
) -> IpcResult<McpSnapshot> {
    blocking(move || {
        answer(
            resolve(&app, &input.target).and_then(|(hub, context)| {
                decide(&hub, &context, &input.server_id, input.decision)
            }),
        )
    })
    .await
}

/// francois:mcp:trustFolder
#[tauri::command]
pub async fn mcp_trust_folder(app: AppHandle, input: McpTargetInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(hub, context)| trust(&hub, &context)))
    })
    .await
}

pub fn unreadable(path: &Path) -> AppError {
    McpErrorDetail::UnreadableFile {
        file: path.to_string_lossy().into_owned(),
    }
    .into_error()
}

pub fn not_written(path: &Path) -> AppError {
    McpErrorDetail::WriteFailed {
        file: path.to_string_lossy().into_owned(),
    }
    .into_error()
}

fn load(path: &Path) -> Result<Value, AppError> {
    read_json_object(path).map_err(|_| unreadable(path))
}

fn save(path: &Path, doc: &Value) -> Result<(), AppError> {
    write_json_atomic(path, doc).map_err(|_| not_written(path))
}

/// FR-31. Written where `mcp_decide` writes it, then a new process: what must not start is fixed at
/// the spawn (FR-5).
pub fn decide(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
    decision: McpDecision,
) -> Result<McpSnapshot, AppError> {
    let _lease = hub.lease(context);
    let snapshot = hub.current(context);
    if !snapshot.server(server_id).is_some_and(|s| s.actions.decide) {
        return Err(McpErrorDetail::NotAllowed.into_error());
    }
    record_decision(&context.spec, server_id, decision)?;
    Ok(hub.reopen(context))
}

/// The files' half of a decision.
pub fn record_decision(
    spec: &ContextSpec,
    server_id: &str,
    decision: McpDecision,
) -> Result<(), AppError> {
    let host = spec.host_folder.as_deref();
    let (Some(host), Some(claude_path)) = (host, files::claude_json(spec)) else {
        return Err(McpErrorDetail::NotAllowed.into_error());
    };
    let settings_path = local_settings_path(host);
    let _claude = super::write::lock_file(&claude_path);
    let _settings = super::write::lock_file(&settings_path);
    // Both are read before either is written: half a decision would be worse than none.
    let mut claude = load(&claude_path)?;
    let mut settings = load(&settings_path)?;
    let name = [server_id.to_string()];
    let (approve, refuse): (&[String], &[String]) = match decision {
        McpDecision::Approve => (&name, &[]),
        McpDecision::Refuse => (&[], &name),
    };
    let own = session::cli_project_key(host);
    let main = session::trust_key(host, &spec.runtime);
    let mut changed = session::apply_decision(&mut claude, &own, approve, refuse, false);
    // A linked worktree reads its main folder's decisions too, and a refusal there would win.
    if session::project_node(&claude, &main).is_some() {
        changed |= session::apply_decision(&mut claude, &main, approve, refuse, false);
    }
    let Some(settings_changed) = session::apply_settings_decision(&mut settings, approve, refuse)
    else {
        return Err(unreadable(&settings_path));
    };
    if changed {
        save(&claude_path, &claude)?;
    }
    if settings_changed {
        save(&settings_path, &settings)?;
    }
    Ok(())
}

/// FR-6: the key `session_trust_folder` writes, then the list goes live.
pub fn trust(hub: &Arc<Hub>, context: &Arc<Context>) -> Result<McpSnapshot, AppError> {
    let host = context.spec.host_folder.as_deref();
    let (true, Some(host), Some(path)) =
        (context.spec.claude, host, files::claude_json(&context.spec))
    else {
        return Err(McpErrorDetail::NotAllowed.into_error());
    };
    let _lock = super::write::lock_file(&path);
    load(&path)?;
    session::write_trust(&path, &session::trust_key(host, &context.spec.runtime))
        .map_err(|_| not_written(&path))?;
    Ok(hub.reopen(context))
}

// ---------- the session command ----------

/// A server of the list, in the words of a session's MCP tab.
fn info_of(server: &McpManagedServer) -> McpServerInfo {
    use McpManagerStatus as S;
    let status = match server.status {
        S::Connected => "connected",
        S::Checking => "connecting",
        S::NeedsSignIn => "needsAuth",
        S::NeedsClientId | S::Failed => "error",
        S::Off => "disabled",
        S::NeedsApproval => "pending",
        S::Refused => "rejected",
        S::NotChecked => "approved",
    };
    let error = match server.status {
        S::NeedsClientId => Some("Needs a client ID.".to_string()),
        _ => server.error_message.clone(),
    };
    session::mcp_server_info(&server.id, status, server.tool_count, error)
}

/// francois:mcp:reconnect (mcp-panel). It used to repaint `connecting` and do nothing (FR-11).
#[tauri::command]
pub async fn mcp_reconnect(
    app: AppHandle,
    session_id: String,
    name: String,
) -> IpcResult<Option<()>> {
    blocking(move || answer(reconnect_in_session(&app, &session_id, &name).map(|()| None))).await
}

fn reconnect_in_session(app: &AppHandle, session_id: &str, name: &str) -> Result<(), AppError> {
    let engine = app.state::<session::Engine>();
    if let Some(native) = session::native_mcp_reconnect(app, &engine, session_id, name) {
        return native;
    }
    let target = McpTarget::Session {
        session_id: session_id.into(),
    };
    let (hub, context) = resolve(app, &target)?;
    let before = session::mcp_server(&engine, session_id, name);
    let show = |info: McpServerInfo| {
        if let Some(event) = session::set_mcp_server(&engine, session_id, info) {
            session::emit(app, event);
        }
    };
    show(session::mcp_server_info(name, "connecting", None, None));
    let outcome = hub.reconnect(&context, name);
    let (snapshot, before) = match &outcome {
        Ok(snapshot) => (Some(snapshot.clone()), None),
        // Nothing changed: what the session last knew is still the best answer.
        Err(_) => (context.snapshot(), before),
    };
    show(
        before
            .or_else(|| snapshot.as_ref()?.server(name).map(info_of))
            .unwrap_or_else(|| session::mcp_server_info(name, "approved", None, None)),
    );
    outcome.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::ErrorCode;
    use crate::mcp::testutil::World;
    use serde_json::json;

    fn detail(error: AppError) -> Value {
        assert_eq!(error.code, ErrorCode::McpError);
        error.detail.unwrap()
    }

    #[test]
    fn approving_writes_both_stores_and_starts_the_server_in_a_new_process() {
        let w = World::new();
        w.fake(json!({}));
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "new": { "command": "x" } } }),
        );
        w.write(
            "repo/.claude/settings.local.json",
            &json!({ "model": "opus" }),
        );
        let hub = w.hub();
        let context = hub.context(w.spec());
        let watch = hub.watch(&context);
        let status = |s: &McpSnapshot| s.server("new").unwrap().status;
        assert_eq!(status(&watch.snapshot), McpManagerStatus::NeedsApproval);
        assert!(w.recorded("started").iter().all(|r| r["started"] != "new"));

        let after = decide(&hub, &context, "new", McpDecision::Approve).unwrap();
        assert_eq!(status(&after), McpManagerStatus::Connected);
        assert_eq!(
            w.read("repo/.claude/settings.local.json"),
            json!({ "model": "opus", "enabledMcpjsonServers": ["new"] })
        );
        let node = &w.read("config/.claude.json")["projects"][w.root_key()];
        assert_eq!(node["enabledMcpjsonServers"], json!(["new"]));
        assert_eq!(node["hasTrustDialogAccepted"], true);

        // Decided: nothing left to decide, and an unknown server has no right at all.
        for id in ["new", "nope"] {
            let error = decide(&hub, &context, id, McpDecision::Refuse).unwrap_err();
            assert_eq!(detail(error), json!({ "reason": "notAllowed" }));
        }
    }

    #[test]
    fn refusing_without_a_watch_leaves_no_process() {
        let w = World::new();
        w.fake(json!({}));
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "new": { "command": "x" } } }),
        );
        let hub = w.hub();
        let context = hub.context(w.spec());
        let after = decide(&hub, &context, "new", McpDecision::Refuse).unwrap();
        assert_eq!(
            after.server("new").unwrap().status,
            McpManagerStatus::Refused
        );
        assert!(after.server("new").unwrap().actions.decide);
        assert!(w.pids().iter().all(|p| !crate::mcp::testutil::alive(*p)));
    }

    #[test]
    fn a_worktree_can_approve_what_its_main_folder_refused() {
        let w = World::new();
        w.fake(json!({}));
        w.make_worktree("wt");
        w.write(
            "wt/.mcp.json",
            &json!({ "mcpServers": { "new": { "command": "x" } } }),
        );
        w.set_claude_json(&json!({ "projects": { w.root_key(): {
            "hasTrustDialogAccepted": true, "disabledMcpjsonServers": ["new"],
        }}}));
        let hub = w.hub();
        let context = hub.context(w.spec_in("wt", "acc"));
        let after = decide(&hub, &context, "new", McpDecision::Approve).unwrap();
        assert_eq!(
            after.server("new").unwrap().status,
            McpManagerStatus::Connected
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_alone() {
        let w = World::new();
        w.fake(json!({}));
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "new": { "command": "x" } } }),
        );
        w.write_text("repo/.claude/settings.local.json", "{ // mine\n}");
        let hub = w.hub();
        let context = hub.context(w.spec());
        let error = decide(&hub, &context, "new", McpDecision::Approve).unwrap_err();
        assert_eq!(detail(error)["reason"], "unreadableFile");
        let text = std::fs::read_to_string(w.path("repo/.claude/settings.local.json")).unwrap();
        assert_eq!(text, "{ // mine\n}");
        let node = &w.read("config/.claude.json")["projects"][w.root_key()];
        assert!(node.get("enabledMcpjsonServers").is_none());

        w.write_text("config/.claude.json", "{ nope");
        assert_eq!(
            detail(trust(&hub, &context).unwrap_err())["reason"],
            "unreadableFile"
        );
    }

    #[test]
    fn trusting_the_folder_makes_the_list_live_in_a_worktree_too() {
        for folder in ["repo", "wt"] {
            let w = World::new();
            w.make_worktree("wt");
            w.set_claude_json(&json!({ "theme": "dark" }));
            w.fake(json!({ "servers": [{ "name": "plugin:p:s", "status": "connected", "source": "plugin" }] }));
            let hub = w.hub();
            let context = hub.context(w.spec_in(folder, "acc"));
            let watch = hub.watch(&context);
            assert_eq!(
                watch.snapshot.notice,
                Some(crate::mcp::McpNotice::FolderNotTrusted)
            );
            assert!(w.recorded("argv").is_empty() && w.recorded("version").is_empty());

            let after = trust(&hub, &context).unwrap();
            assert_eq!(after.notice, None, "{folder}");
            assert!(after.server("plugin:p:s").is_some());
            let doc = w.read("config/.claude.json");
            assert_eq!(doc["theme"], "dark");
            assert_eq!(
                doc["projects"][w.root_key()]["hasTrustDialogAccepted"],
                true
            );
        }
    }

    #[test]
    fn every_status_has_a_word_the_session_tab_knows() {
        let w = World::new();
        w.fake(json!({ "servers": [
            { "name": "a", "status": "connected", "scope": "user", "tools": [{ "name": "t" }] },
            { "name": "b", "status": "needs-auth", "scope": "user" },
            { "name": "c", "status": "disabled", "scope": "user" },
            { "name": "d", "status": "failed", "scope": "user", "error": "boom" },
        ]}));
        let hub = w.hub();
        let context = hub.context(w.spec());
        let snapshot = hub.watch(&context).snapshot;
        let of = |id: &str| serde_json::to_value(info_of(snapshot.server(id).unwrap())).unwrap();
        assert_eq!(
            of("a"),
            json!({ "name": "a", "status": "connected", "toolCount": 1 })
        );
        assert_eq!(of("b"), json!({ "name": "b", "status": "needsAuth" }));
        assert_eq!(of("c"), json!({ "name": "c", "status": "disabled" }));
        assert_eq!(
            of("d"),
            json!({ "name": "d", "status": "error", "errorMessage": "boom" })
        );
    }
}
