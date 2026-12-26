//! Turning a server on or off for the project (FR-28). Claude Code keeps the choice itself.

use super::app::resolve;
use super::context::{Context, Hub};
use super::control::ControlError;
use super::edit::{answer, canceller, end_sign_ins, Cancel};
use super::notify::{server_changed, Change};
use super::{McpSetEnabledInput, McpSnapshot};
use crate::ipc::{blocking, AppError, IpcResult};
use serde_json::Map;
use std::sync::Arc;
use tauri::AppHandle;

/// francois:mcp:setEnabled
#[tauri::command]
pub async fn mcp_set_enabled(app: AppHandle, input: McpSetEnabledInput) -> IpcResult<McpSnapshot> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(hub, context)| {
            let (id, enabled) = (&input.server_id, input.enabled);
            let snapshot = set_enabled(&hub, &context, id, enabled, &canceller(&app))?;
            if let Some(server) = snapshot.server(id) {
                let change = if enabled {
                    Change::TurnedOn
                } else {
                    Change::TurnedOff
                };
                server_changed(&app, &hub, &context, id, server.scope, change);
            }
            Ok(snapshot)
        }))
    })
    .await
}

pub fn set_enabled(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
    enabled: bool,
    cancel: Cancel,
) -> Result<McpSnapshot, AppError> {
    hub.act(
        context,
        server_id,
        |actions| actions.toggle,
        |process, _| {
            if !enabled {
                end_sign_ins(context, server_id, cancel);
            }
            let mut fields = Map::new();
            fields.insert("serverName".into(), server_id.into());
            fields.insert("enabled".into(), enabled.into());
            match process.request("mcp_toggle", fields, hub.timing.change) {
                // It did turn on; the row then says that it needs a sign-in.
                Err(ControlError::Refused(r)) if enabled && r.is("mcp_server_needs_auth") => Ok(()),
                other => other.map(|_| ()),
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::{alive, World};
    use crate::mcp::{McpManagerStatus, McpSignIn, McpSignInPhase};
    use serde_json::{json, Value};
    use std::cell::RefCell;

    fn reason(error: AppError) -> Value {
        error.detail.unwrap()["reason"].clone()
    }

    #[test]
    fn the_choice_survives_the_end_of_its_process() {
        let w = World::new();
        // As the real one: the answer first, the write a moment later.
        w.fake(json!({ "writeDelay": 300, "servers": [
            { "name": "plugin:p:s", "status": "connected", "source": "plugin" } ]}));
        let hub = w.hub();
        let context = hub.context(w.spec()); // nobody watches: the command's process ends with it
        let id = "plugin:p:s";
        let after = set_enabled(&hub, &context, id, false, &|_| {}).unwrap();
        assert_eq!(after.server(id).unwrap().status, McpManagerStatus::Off);
        assert!(w.pids().iter().all(|p| !alive(*p)));
        assert_eq!(
            w.recorded("toggled"),
            [json!({ "toggled": id, "enabled": false })]
        );
    }

    #[test]
    fn needing_a_sign_in_is_not_a_failure_to_turn_on() {
        let w = World::new();
        w.fake(json!({ "servers": [{ "name": "u", "status": "disabled", "scope": "user" }],
            "replies": { "mcp_toggle": { "error": "canary", "error_code": "mcp_server_needs_auth" } } }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        set_enabled(&hub, &context, "u", true, &|_| {}).unwrap();
        // Any other refusal is one, and so is that code when turning off.
        let error = set_enabled(&hub, &context, "u", false, &|_| {}).unwrap_err();
        assert!(!format!("{error:?}").contains("canary"));
        assert_eq!(reason(error), "cliFailed");
    }

    #[test]
    fn rights_are_checked_before_anything_is_sent() {
        let w = World::new();
        w.write(
            "repo/.mcp.json",
            &json!({ "mcpServers": { "new": { "command": "x" } } }),
        );
        w.fake(json!({ "servers": [{ "name": "claude.ai X", "status": "connected", "source": "claudeai" }] }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        for (id, why) in [
            ("new", "notAllowed"),
            ("claude.ai X", "notAllowed"),
            ("nope", "serverNotFound"),
        ] {
            let error = set_enabled(&hub, &context, id, true, &|_| {}).unwrap_err();
            assert_eq!(reason(error), why, "{id}");
        }
        assert_eq!(w.requests("mcp_toggle"), 0);
    }

    #[test]
    fn turning_off_ends_the_sign_in_of_that_server_only() {
        let w = World::new();
        let server = |name: &str| json!({ "name": name, "status": "needs-auth", "scope": "user", "transport": "http" });
        w.fake(json!({ "servers": [server("a"), server("b")] }));
        let hub = w.hub();
        let context = hub.context(w.spec());
        hub.watch(&context);
        for id in ["a", "b"] {
            hub.note_sign_in(
                &context,
                McpSignIn {
                    id: format!("sign-in-{id}"),
                    context_id: context.id.clone(),
                    server_id: id.into(),
                    server_name: id.into(),
                    host: None,
                    account_id: "acc".into(),
                    phase: McpSignInPhase::Waiting,
                    reason: None,
                    started_at: 0,
                    deadline_at: 0,
                },
            );
        }
        let ended = RefCell::new(Vec::new());
        let cancel = |id: &str| ended.borrow_mut().push(id.to_string());
        set_enabled(&hub, &context, "a", true, &cancel).unwrap();
        assert!(ended.borrow().is_empty());
        set_enabled(&hub, &context, "a", false, &cancel).unwrap();
        assert_eq!(*ended.borrow(), ["sign-in-a"]);
    }
}
