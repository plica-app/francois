//! Telling the rest of the app that a server changed (FR-19), and hearing that an account did.
//!
//! MC-5 and MC-6 call `server_changed` once their change is made.

use super::app::{hub_of, spec_of_session};
use super::context::{Context, ContextSpec, Hub};
use super::{files, sign_in, McpManagerScope};
use crate::account::AccountRemovalObserver;
use crate::session::{self, McpSessionRow, SessionEvent};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    SignedIn,
    SignedOut,
    TurnedOn,
    TurnedOff,
}

impl Change {
    /// In the words of a session's MCP tab. `approved` reads *Starts next turn*.
    fn session_status(self) -> &'static str {
        match self {
            Change::SignedIn | Change::TurnedOn => "approved",
            Change::SignedOut => "needsAuth",
            Change::TurnedOff => "disabled",
        }
    }
}

/// Does what changed in `from` show in `other`? Same config, and the same repository unless the
/// change holds everywhere. A switch never does: Claude Code keeps it per project (FR-28).
fn reaches(
    from: &ContextSpec,
    other: &ContextSpec,
    scope: McpManagerScope,
    change: Change,
) -> bool {
    if !other.claude || from.account_id != other.account_id {
        return false;
    }
    // The built-in account has one config on Windows and another in each distro.
    let config = files::claude_json(from);
    if config.is_none() || config != files::claude_json(other) {
        return false;
    }
    let everywhere = matches!(scope, McpManagerScope::User | McpManagerScope::Plugin)
        && matches!(change, Change::SignedIn | Change::SignedOut);
    everywhere || files::main_root(from) == files::main_root(other)
}

/// The sessions' half: their new state, and the events to send. A turn in
/// progress is not interrupted: its row changes, its process does not.
pub fn update_sessions(
    engine: &session::Engine,
    from: &ContextSpec,
    spec_of: impl Fn(&McpSessionRow) -> ContextSpec,
    server_id: &str,
    scope: McpManagerScope,
    change: Change,
) -> Vec<SessionEvent> {
    session::mcp_sessions(engine)
        .into_iter()
        // A plugin may be on in one project only: a session that never listed it must not start to.
        .filter(|row| {
            scope != McpManagerScope::Plugin || row.servers.iter().any(|name| name == server_id)
        })
        .filter(|row| row.claude && reaches(from, &spec_of(row), scope, change))
        .filter_map(|row| {
            let info = session::mcp_server_info(server_id, change.session_status(), None, None);
            session::set_mcp_server(engine, &row.id, info)
        })
        .collect()
}

/// The other open lists: their process does not see the change by itself. Blocks while they read.
pub fn update_contexts(
    hub: &Hub,
    from: &Arc<Context>,
    server_id: &str,
    scope: McpManagerScope,
    change: Change,
) {
    for context in hub.watched_contexts() {
        if context.id == from.id || !reaches(&from.spec, &context.spec, scope, change) {
            continue;
        }
        // A reconnect is enough to pick up a sign-in; anything else needs a new process.
        let done = change == Change::SignedIn && hub.reconnect(&context, server_id).is_ok();
        if !done {
            hub.reopen(&context);
        }
    }
}

/// FR-19, whole. Returns at once: the other lists follow on their own thread.
pub fn server_changed(
    app: &AppHandle,
    hub: &Arc<Hub>,
    from: &Arc<Context>,
    server_id: &str,
    scope: McpManagerScope,
    change: Change,
) {
    let engine = app.state::<session::Engine>();
    let spec_of = |row: &McpSessionRow| spec_of_session(app, row);
    for event in update_sessions(&engine, &from.spec, spec_of, server_id, scope, change) {
        session::emit(app, event);
    }
    let (hub, from, server_id) = (hub.clone(), from.clone(), server_id.to_string());
    std::thread::spawn(move || update_contexts(&hub, &from, &server_id, scope, change));
}

/// What an account's removal or new sign-in means here. Registered once, by the crate root.
#[derive(Default)]
pub struct AccountObserver(OnceLock<AppHandle>);

impl AccountObserver {
    /// `credentials_changing` gets no handle, so it is given here.
    pub fn new(app: &AppHandle) -> Self {
        AccountObserver(OnceLock::from(app.clone()))
    }
}

impl AccountRemovalObserver for AccountObserver {
    fn credentials_changing(&self, account_id: &str) {
        if let Some(hub) = self.0.get().and_then(|app| hub_of(app).ok()) {
            sign_in::account_changed(&hub, account_id);
        }
    }

    /// A Claude row signs in again without `credentials_changing`, maybe as someone else.
    fn signed_in(&self, app: &AppHandle, account_id: &str) {
        if let Ok(hub) = hub_of(app) {
            sign_in::account_changed(&hub, account_id);
        }
    }

    /// No session changes account here, hence no id.
    fn account_removed(&self, app: &AppHandle, account_id: &str) -> Vec<String> {
        if let Ok(hub) = hub_of(app) {
            account_removed(&hub, account_id);
        }
        Vec::new()
    }
}

fn account_removed(hub: &Arc<Hub>, account_id: &str) {
    hub.record.remove_account(account_id);
    sign_in::account_changed(hub, account_id);
    hub.close_account(account_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::{alive, World};
    use crate::mcp::McpManagerStatus;
    use serde_json::{json, Value};

    fn updates(
        w: &World,
        scope: McpManagerScope,
        change: Change,
        id: &str,
    ) -> Vec<(String, Value)> {
        let engine = session::mcp_engine_with(&[
            ("same", "repo", "acc", &["plugin:p:s"]),
            ("worktree", "wt", "acc", &[]),
            ("elsewhere", "other", "acc", &["plugin:p:s"]),
            ("stranger", "repo", "someone", &["plugin:p:s"]),
        ]);
        let events = update_sessions(
            &engine,
            &w.spec(),
            |row| w.spec_in(&row.cwd, &row.account_id),
            id,
            scope,
            change,
        );
        let mut out: Vec<_> = events
            .iter()
            .map(|e| {
                let v = serde_json::to_value(e).unwrap();
                assert_eq!(v["type"], "mcp.update");
                assert_eq!(v["server"]["name"], id);
                (
                    v["sessionId"].as_str().unwrap().to_string(),
                    v["server"]["status"].clone(),
                )
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    #[test]
    fn the_sessions_of_the_account_hear_of_it_where_it_holds() {
        let w = World::new();
        w.make_worktree("wt");
        std::fs::create_dir_all(w.path("other/.git")).unwrap();
        let on = |list: &[&str], status: &str| -> Vec<(String, Value)> {
            list.iter()
                .map(|s| (s.to_string(), json!(status)))
                .collect()
        };
        use McpManagerScope::*;
        assert_eq!(
            updates(&w, User, Change::SignedIn, "u"),
            on(&["elsewhere", "same", "worktree"], "approved")
        );
        assert_eq!(
            updates(&w, Plugin, Change::SignedOut, "plugin:p:s"),
            on(&["elsewhere", "same"], "needsAuth")
        );
        assert_eq!(
            updates(&w, Project, Change::SignedIn, "p"),
            on(&["same", "worktree"], "approved")
        );
        // A switch holds for the project only, whatever the scope.
        assert_eq!(
            updates(&w, User, Change::TurnedOff, "u"),
            on(&["same", "worktree"], "disabled")
        );
        assert_eq!(
            updates(&w, Local, Change::TurnedOn, "l"),
            on(&["same", "worktree"], "approved")
        );
    }

    #[test]
    fn the_other_open_lists_reconnect_or_reopen() {
        let w = World::new();
        std::fs::create_dir_all(w.path("other/.git")).unwrap();
        w.set_claude_json(&json!({ "projects": {
            w.root_key(): { "hasTrustDialogAccepted": true },
            session::trust_key(&w.path("other").to_string_lossy(), "native"): { "hasTrustDialogAccepted": true },
        }}));
        w.fake(json!({
            "servers": [{ "name": "u", "status": "needs-auth", "scope": "user", "transport": "http" }],
            "afterReconnect": { "u": { "status": "connected" } },
        }));
        let hub = w.hub();
        let (from, other) = (
            hub.context(w.spec()),
            hub.context(w.spec_in("other", "acc")),
        );
        hub.watch(&from);
        hub.watch(&other);
        let status = |c: &Arc<Context>| c.snapshot().unwrap().server("u").unwrap().status;

        update_contexts(&hub, &from, "u", McpManagerScope::User, Change::SignedIn);
        assert_eq!(status(&other), McpManagerStatus::Connected);
        assert_eq!(status(&from), McpManagerStatus::NeedsSignIn);
        assert_eq!(
            (w.requests("mcp_reconnect"), w.recorded("argv").len()),
            (1, 2)
        );

        update_contexts(&hub, &from, "u", McpManagerScope::User, Change::SignedOut);
        assert_eq!(status(&other), McpManagerStatus::NeedsSignIn);
        assert_eq!(w.recorded("argv").len(), 3);
    }

    #[test]
    fn a_removed_account_leaves_no_record_and_no_process() {
        let w = World::new();
        w.fake(json!({ "servers": [] }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        hub.watch(&context);
        hub.record.add("acc", "u", None);
        hub.record.add("someone", "u", None);
        account_removed(&hub, "acc");
        assert!(!hub.record.has("acc", "u", None) && hub.record.has("someone", "u", None));
        assert!(w.pids().iter().all(|p| !alive(*p)));
    }
}
