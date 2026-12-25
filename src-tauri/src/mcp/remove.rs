//! Removing a server (FR-51), and `mcp_detach` (FR-56).

use super::app::{resolve, spec_of_session};
use super::client_secret::{self, Ran};
use super::commands::not_written;
use super::context::{Context, ContextSpec, Hub};
use super::edit::{
    answer, canceller, end_sign_ins, locate, refresh_others, sign_out_first, Cancel,
};
use super::write::{lock_file, project_key, read, Place};
use super::{files, McpErrorDetail, McpManagerScope, McpServerInput, McpSnapshot, McpTarget};
use crate::ipc::{blocking, AppError, IpcResult};
use crate::permissions::{local_settings_path, write_json_atomic};
use crate::session;
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

/// francois:mcp:removeServer
#[tauri::command]
pub async fn mcp_remove_server(app: AppHandle, input: McpServerInput) -> IpcResult<McpSnapshot> {
    blocking(move || answer(remove_and_tell(&app, &input.target, &input.server_id))).await
}

/// francois:mcp:detach (mcp-panel), in the local, project and user scopes.
#[tauri::command]
pub async fn mcp_detach(app: AppHandle, session_id: String, name: String) -> IpcResult<Option<()>> {
    blocking(move || {
        let engine = app.state::<session::Engine>();
        let done =
            session::native_mcp_detach(&app, &engine, &session_id, &name).unwrap_or_else(|| {
                let target = McpTarget::Session {
                    session_id: session_id.clone(),
                };
                remove_and_tell(&app, &target, &name).map(|_| ())
            });
        answer(done.map(|()| None))
    })
    .await
}

fn remove_and_tell(
    app: &AppHandle,
    target: &McpTarget,
    server_id: &str,
) -> Result<McpSnapshot, AppError> {
    let (hub, context) = resolve(app, target)?;
    let (snapshot, scope) = remove(&hub, &context, server_id, &canceller(app))?;
    let engine = app.state::<session::Engine>();
    forget_in_sessions(
        &engine,
        &context.spec,
        |row| spec_of_session(app, row),
        server_id,
        scope,
    );
    refresh_others(&hub, &context, server_id, scope);
    Ok(snapshot)
}

/// No event says that a server is gone: the sessions stop knowing it, and list it no more.
fn forget_in_sessions(
    engine: &session::Engine,
    from: &ContextSpec,
    spec_of: impl Fn(&session::McpSessionRow) -> ContextSpec,
    server_id: &str,
    scope: McpManagerScope,
) {
    let (config, root) = (files::claude_json(from), files::main_root(from));
    for row in session::mcp_sessions(engine) {
        if !row.claude || row.account_id != from.account_id {
            continue;
        }
        let spec = spec_of(&row);
        let everywhere = scope == McpManagerScope::User;
        if files::claude_json(&spec) == config && (everywhere || files::main_root(&spec) == root) {
            session::forget_mcp_server(engine, &row.id, server_id);
        }
    }
}

pub fn remove(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
    cancel: Cancel,
) -> Result<(McpSnapshot, McpManagerScope), AppError> {
    let spec = &context.spec;
    let _lease = hub.lease(context);
    let snapshot = hub.current(context);
    let declared = files::read(spec);
    let (server, entry) = locate(&snapshot, &declared, server_id, |a| a.remove)?;
    let place = Place::of(spec, entry);
    read(&place.file)?;
    client_secret::account_file_reads(spec)?;

    end_sign_ins(context, server_id, cancel);
    sign_out_first(hub, context, &server);
    {
        let file = place.lock();
        let ran = client_secret::remove(hub, &place.folder_spec(spec), place.scope, server_id);
        let still_there = file.get(server_id)?.is_some();
        // Without a `claude` there is no token to erase either: the entry is all there is.
        if still_there && ran == Ran::Failed {
            return Err(McpErrorDetail::CliFailed.into_error());
        }
        file.set(server_id, None)?;
    }
    if let Err(e) = forget_choices(spec, server_id) {
        eprintln!("mcp: the choices of a removed server stay: {:?}", e.code);
    }
    hub.forget_sign_in(context, server_id); // before the list is read again: it knows the scope
    Ok((hub.reopen(context), server.scope))
}

/// So that the same name added later starts afresh. Left alone while another scope still declares the
/// name: dropping a refusal would let that one start in the next session.
fn forget_choices(spec: &ContextSpec, name: &str) -> Result<(), AppError> {
    let left = files::read(spec);
    if left.unreadable.is_some() || left.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let (Some(host), Some(claude)) = (spec.host_folder.as_deref(), files::claude_json(spec)) else {
        return Ok(());
    };
    let keys = [files::main_root(spec), session::cli_project_key(host)];
    edit(&claude, |doc| {
        let projects = doc.get_mut("projects").and_then(Value::as_object_mut);
        let Some(projects) = projects else {
            return false;
        };
        let mut changed = false;
        for key in &keys {
            let key = project_key(projects, key);
            let node = key.and_then(|k| projects.get_mut(&k)?.as_object_mut());
            changed |= node.is_some_and(|node| drop_name(node, name));
        }
        changed
    })?;
    edit(&local_settings_path(host), |doc| drop_name(doc, name))
}

fn edit(path: &Path, change: impl FnOnce(&mut Map<String, Value>) -> bool) -> Result<(), AppError> {
    let _lock = lock_file(path);
    let mut doc = read(path)?;
    if doc.as_object_mut().is_some_and(change) {
        write_json_atomic(path, &doc).map_err(|_| not_written(path))?;
    }
    Ok(())
}

fn drop_name(node: &mut Map<String, Value>, name: &str) -> bool {
    let mut changed = false;
    for key in [
        "disabledMcpServers",
        "enabledMcpjsonServers",
        "disabledMcpjsonServers",
    ] {
        if let Some(names) = node.get_mut(key).and_then(Value::as_array_mut) {
            let before = names.len();
            names.retain(|n| n.as_str() != Some(name));
            changed |= names.len() != before;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::World;
    use crate::mcp::McpManagerStatus;
    use serde_json::json;

    fn reason(error: AppError) -> Value {
        error.detail.unwrap()["reason"].clone()
    }

    #[test]
    fn each_scope_leaves_its_file_and_its_choices() {
        for (scope, file) in [
            ("local", "config/.claude.json"),
            ("user", "config/.claude.json"),
            ("project", "repo/.mcp.json"),
        ] {
            let w = World::new();
            w.make_worktree("wt");
            let folder = if scope == "project" { "repo" } else { "wt" };
            let entry = json!({ "command": "x", "mine": 1 });
            let servers = json!({ "gone": entry, "kept": entry });
            let choices = json!(["gone", "kept"]);
            let mut doc = json!({ "projects": { w.root_key(): {
                "hasTrustDialogAccepted": true, "disabledMcpServers": choices,
                "enabledMcpjsonServers": choices, "disabledMcpjsonServers": [],
            }}});
            match scope {
                "local" => doc["projects"][w.root_key()]["mcpServers"] = servers.clone(),
                "user" => doc["mcpServers"] = servers.clone(),
                _ => w.write(file, &json!({ "mcpServers": servers })),
            }
            w.set_claude_json(&doc);
            let settings = format!("{folder}/.claude/settings.local.json");
            w.write(
                &settings,
                &json!({ "model": "opus", "enabledMcpjsonServers": choices }),
            );
            w.fake(json!({ "servers": [
                { "name": "gone", "status": "connected", "scope": scope, "transport": "stdio" } ]}));

            let hub = w.hub();
            let context = hub.context(w.spec_in(folder, "acc"));
            let root = Some(w.root_key()).filter(|_| scope != "user");
            hub.record.add("acc", "gone", root.as_deref());
            let (_, removed) = remove(&hub, &context, "gone", &|_| {}).unwrap();
            assert_eq!(serde_json::to_value(removed).unwrap(), scope);

            let doc = w.read("config/.claude.json");
            let node = &doc["projects"][w.root_key()];
            let left = match scope {
                "local" => node["mcpServers"].clone(),
                "user" => doc["mcpServers"].clone(),
                _ => w.read(file)["mcpServers"].clone(),
            };
            assert_eq!(left, json!({ "kept": entry }), "{scope}");
            assert_eq!(node["disabledMcpServers"], json!(["kept"]));
            assert_eq!(node["enabledMcpjsonServers"], json!(["kept"]));
            assert_eq!(node["hasTrustDialogAccepted"], true);
            assert_eq!(
                w.read(&settings),
                json!({ "model": "opus", "enabledMcpjsonServers": ["kept"] })
            );
            assert!(!hub.record.has("acc", "gone", root.as_deref()));
            assert_eq!(
                w.recorded("mcp"),
                [json!({ "mcp": ["remove", "-s", scope, "gone"] })]
            );
        }
    }

    #[test]
    fn a_server_of_a_parent_folder_leaves_that_folders_file() {
        let w = World::new();
        w.write(
            ".mcp.json",
            &json!({ "mcpServers": { "--help": { "command": "x" } } }),
        );
        w.fake(json!({}));
        let hub = w.hub();
        remove(&hub, &hub.context(w.spec()), "--help", &|_| {}).unwrap();
        assert_eq!(w.read(".mcp.json"), json!({ "mcpServers": {} }));
        assert!(!w.path("repo/.mcp.json").exists());
        // Never read as an option.
        assert_eq!(
            w.recorded("mcp"),
            [json!({ "mcp": ["remove", "-s", "project", "--", "--help"] })]
        );
    }

    #[test]
    fn a_plugin_server_and_an_unknown_one_stay_out_of_reach() {
        let w = World::new();
        w.fake(json!({ "servers": [
            { "name": "plugin:p:s", "status": "connected", "source": "plugin" },
            { "name": "claude.ai X", "status": "connected", "source": "claudeai" } ]}));
        let hub = w.hub();
        let context = hub.context(w.spec());
        let before = w.read("config/.claude.json");
        for (id, why) in [
            ("plugin:p:s", "notAllowed"),
            ("claude.ai X", "notAllowed"),
            ("s", "serverNotFound"),
        ] {
            let error = remove(&hub, &context, id, &|_| {}).unwrap_err();
            assert_eq!(reason(error), why);
        }
        assert!(w.recorded("mcp").is_empty());
        assert_eq!(w.read("config/.claude.json"), before);
    }

    #[test]
    fn a_refusal_stays_while_the_repository_declares_the_name() {
        let w = World::new();
        let one = json!({ "mcpServers": { "x": { "command": "x" } } });
        w.write("repo/.mcp.json", &one);
        let mut doc = w.read("config/.claude.json");
        doc["mcpServers"] = one["mcpServers"].clone();
        w.set_claude_json(&doc);
        w.write(
            "repo/.claude/settings.local.json",
            &json!({ "disabledMcpjsonServers": ["x"] }),
        );
        w.fake(json!({ "servers": [{ "name": "x", "status": "connected", "scope": "user" }] }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        hub.watch(&context);
        w.fake(json!({}));
        let (after, _) = remove(&hub, &context, "x", &|_| {}).unwrap();
        // It takes the place of the user server, still refused.
        assert_eq!(after.server("x").unwrap().status, McpManagerStatus::Refused);
        assert_eq!(w.read("repo/.mcp.json"), one);
    }

    #[test]
    fn a_failure_or_an_unreadable_file_changes_nothing() {
        let w = World::new();
        let user = json!({ "mcpServers": { "x": { "command": "x" } },
            "projects": { w.root_key(): { "hasTrustDialogAccepted": true, "disabledMcpServers": ["x"] } } });
        w.set_claude_json(&user);
        w.fake(json!({ "mcp": { "remove": "fail" } }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        w.fake(json!({ "mcp": { "remove": "fail" }, "servers": [{ "name": "x", "status": "disabled", "scope": "user" }] }));
        hub.watch(&context);
        assert_eq!(
            reason(remove(&hub, &context, "x", &|_| {}).unwrap_err()),
            "cliFailed"
        );
        assert_eq!(w.read("config/.claude.json"), user);

        w.write_text("config/.claude.json", "{ nope");
        assert_eq!(
            reason(remove(&hub, &context, "x", &|_| {}).unwrap_err()),
            "unreadableFile"
        );
        assert_eq!(
            std::fs::read_to_string(w.path("config/.claude.json")).unwrap(),
            "{ nope"
        );
        assert_eq!(w.recorded("mcp").len(), 1);
    }

    #[test]
    fn a_shared_server_waits_for_the_accounts_file_to_be_readable() {
        let w = World::new();
        let shared = json!({ "mcpServers": { "x": { "command": "x" } } });
        w.write("repo/.mcp.json", &shared);
        w.fake(json!({ "servers": [{ "name": "x", "status": "connected", "scope": "project" }] }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        hub.watch(&context);
        w.write_text("config/.claude.json", "{ nope");
        assert_eq!(
            reason(remove(&hub, &context, "x", &|_| {}).unwrap_err()),
            "unreadableFile"
        );
        let account = std::fs::read_to_string(w.path("config/.claude.json")).unwrap();
        assert_eq!(account, "{ nope");
        assert_eq!(w.read("repo/.mcp.json"), shared);
        assert!(w.recorded("mcp").is_empty());
    }

    #[test]
    fn the_sessions_that_show_it_forget_it() {
        let w = World::new();
        w.make_worktree("wt");
        std::fs::create_dir_all(w.path("other/.git")).unwrap();
        let known = |scope| {
            let engine = session::mcp_engine_with(&[
                ("elsewhere", "other", "acc", &["x"]),
                ("same", "repo", "acc", &["x"]),
                ("stranger", "repo", "someone", &["x"]),
                ("worktree", "wt", "acc", &["x"]),
            ]);
            let spec_of = |row: &session::McpSessionRow| w.spec_in(&row.cwd, &row.account_id);
            forget_in_sessions(&engine, &w.spec(), spec_of, "x", scope);
            let mut left: Vec<String> = session::mcp_sessions(&engine)
                .into_iter()
                .filter(|row| !row.servers.is_empty())
                .map(|row| row.id)
                .collect();
            left.sort();
            left
        };
        assert_eq!(known(McpManagerScope::User), ["stranger"]);
        assert_eq!(known(McpManagerScope::Local), ["elsewhere", "stranger"]);
    }
}
