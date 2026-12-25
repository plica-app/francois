//! The hub against the fake `claude` (specs/mcp-manager.md §9, the criteria of FRAN-122).

use super::testutil::{alive, eventually, World};
use super::{McpEvent, McpManagerScope, McpManagerStatus, McpNotice, McpSnapshot, McpSource};
use crate::ipc::{AppError, ErrorCode};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn status(snapshot: &McpSnapshot, id: &str) -> Option<McpManagerStatus> {
    snapshot.server(id).map(|s| s.status)
}

fn reason(error: &AppError) -> Value {
    assert_eq!(error.code, ErrorCode::McpError);
    error.detail.as_ref().unwrap()["reason"].clone()
}

fn all_ended(w: &World) -> bool {
    w.pids().iter().all(|p| !alive(*p))
}

#[test]
fn a_project_with_no_session_lists_its_servers_plugins_included_and_asks_no_model() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "mine", "status": "connected", "scope": "user", "source": "user", "transport": "stdio" },
        { "name": "plugin:tools:db", "status": "connected", "scope": "dynamic", "source": "plugin",
          "transport": "stdio", "tools": [{ "name": "query", "annotations": { "readOnly": true } }] },
        { "name": "claude.ai Figma", "status": "connected", "scope": "claudeai", "transport": "claudeai-proxy" },
    ]}));
    w.write(
        "repo/.mcp.json",
        &json!({ "mcpServers": { "team": { "command": "srv" } } }),
    );
    w.approve(&["team"]);
    let hub = w.hub();
    let context = hub.context(w.spec());
    let watch = hub.watch(&context);
    let s = &watch.snapshot;
    assert_eq!((s.source, &s.notice), (McpSource::Live, &None));
    for id in ["mine", "plugin:tools:db", "claude.ai Figma", "team"] {
        assert_eq!(status(s, id), Some(McpManagerStatus::Connected), "{id}");
    }
    let plugin = s.server("plugin:tools:db").unwrap();
    assert_eq!(
        (plugin.name.as_str(), plugin.plugin_name.as_deref()),
        ("db", Some("tools"))
    );
    assert_eq!(plugin.scope, McpManagerScope::Plugin);

    let page = hub.page(&context, "plugin:tools:db").unwrap();
    assert_eq!(
        (page.tools[0].name.as_str(), page.tools[0].read_only),
        ("query", Some(true))
    );
    assert_eq!(page.defined_in, None);
    let team = hub.page(&context, "team").unwrap();
    assert_eq!(
        team.defined_in,
        Some(w.path("repo/.mcp.json").to_string_lossy().into_owned())
    );
    assert_eq!(
        reason(&hub.page(&context, "nope").unwrap_err()),
        "serverNotFound"
    );

    hub.reconnect(&context, "mine").unwrap();
    hub.unwatch(&watch.watch_id);
    // Every line ever written to `claude`: requests, never a message, and one process for it all.
    let sent = w.recorded("stdin");
    assert!(sent.len() >= 3);
    assert!(
        sent.iter().all(|l| l["stdin"]["type"] == "control_request"),
        "{sent:?}"
    );
    let argv = w.recorded("argv");
    assert_eq!(argv.len(), 1);
    assert_eq!(
        argv[0]["argv"].as_array().unwrap().len(),
        8,
        "no prompt on the command line"
    );
    assert_eq!(
        argv[0]["configDir"],
        w.path("config").to_string_lossy().into_owned()
    );
}

#[test]
fn nothing_undecided_or_refused_ever_starts_nor_a_hook() {
    let w = World::new();
    w.fake(json!({}));
    w.write(
        "repo/.mcp.json",
        &json!({ "mcpServers": {
            "yes": { "command": "a" }, "new": { "command": "b" }, "no": { "command": "c" }
        }}),
    );
    w.write(
        ".mcp.json",
        &json!({ "mcpServers": { "above": { "command": "d" } } }),
    );
    w.write(
        "repo/.claude/settings.json",
        &json!({ "hooks": { "SessionStart": [] } }),
    );
    w.write(
        "repo/.claude/settings.local.json",
        &json!({
            "enabledMcpjsonServers": ["yes"], "disabledMcpjsonServers": ["no"]
        }),
    );
    let hub = w.hub();
    let context = hub.context(w.spec());
    let watch = hub.watch(&context);
    hub.refresh(&context);
    hub.reopen(&context);
    let sign_in = hub.open_sign_in_process(&context, "other").unwrap();
    sign_in
        .request("mcp_status", Default::default(), hub.timing.status)
        .unwrap();
    sign_in.close();

    let s = &watch.snapshot;
    assert_eq!(status(s, "yes"), Some(McpManagerStatus::Connected));
    assert_eq!(status(s, "new"), Some(McpManagerStatus::NeedsApproval));
    assert_eq!(status(s, "above"), Some(McpManagerStatus::NeedsApproval));
    assert_eq!(status(s, "no"), Some(McpManagerStatus::Refused));
    let started = w.recorded("started");
    // `yes` in both list processes, but not in the sign-in's, which starts as little as it can.
    assert_eq!(started, vec![json!({ "started": "yes" }); 2]);
    assert!(w.recorded("hook").is_empty());

    // The fake would have started them all: the test can fail.
    let mut bare = w.control_args(&[]);
    *bare.last_mut().unwrap() = "{}".into();
    let process = hub.processes.start(w.command(&bare)).unwrap();
    process
        .request("mcp_status", Default::default(), hub.timing.status)
        .unwrap();
    process.close();
    assert!(w.recorded("started").len() >= 6 && !w.recorded("hook").is_empty());
}

#[test]
fn an_untrusted_folder_or_an_unreadable_file_opens_no_process() {
    let project = json!({ "mcpServers": { "p": { "command": "x" } } });
    for unreadable in [false, true] {
        let w = World::new();
        w.fake(json!({}));
        w.write("repo/.mcp.json", &project);
        w.set_claude_json(&json!({
            "mcpServers": { "u": { "command": "y" } },
            "projects": { w.root_key(): { "hasTrustDialogAccepted": unreadable } },
        }));
        if unreadable {
            w.write_text(".mcp.json", "{ // no");
        }
        let hub = w.hub();
        let context = hub.context(w.spec());
        let s = hub.watch(&context).snapshot;
        assert_eq!(s.source, McpSource::Files);
        match s.notice.clone().unwrap() {
            McpNotice::FolderNotTrusted => assert!(!unreadable),
            McpNotice::ProjectFileUnreadable { file } => {
                assert!(unreadable && file == w.path(".mcp.json").to_string_lossy());
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(status(&s, "u"), Some(McpManagerStatus::NotChecked));
        assert_eq!(status(&s, "p"), Some(McpManagerStatus::NeedsApproval));
        assert_eq!(
            reason(&hub.reconnect(&context, "u").unwrap_err()),
            "unavailable"
        );
        assert!(hub.open_sign_in_process(&context, "u").is_err());
        hub.refresh(&context);
        // Not even `--version`.
        assert!(!w.path("fake.log").exists());
    }
}

#[test]
fn an_old_a_silent_a_dying_or_a_refusing_cli_falls_back_to_the_files() {
    let cases = [
        (json!({ "version": "2.1.62 (Claude Code)" }), "cliTooOld"),
        (
            json!({ "replies": { "mcp_status": { "error": "x", "error_code": "unsupported_request" } } }),
            "cliUnsupported",
        ),
        (
            json!({ "replies": { "mcp_status": { "response": { "other": 1 } } } }),
            "cliUnsupported",
        ),
        (
            json!({ "replies": { "mcp_status": { "error": "canary boom" } } }),
            "noAnswer",
        ),
        (json!({ "replies": { "mcp_status": "silent" } }), "noAnswer"),
        (json!({ "replies": { "mcp_status": "exit" } }), "noAnswer"),
    ];
    for (scenario, expected) in cases {
        let w = World::new();
        w.fake(scenario);
        w.set_claude_json(&json!({
            "mcpServers": { "u": { "command": "y" } },
            "projects": { w.root_key(): { "hasTrustDialogAccepted": true } },
        }));
        let hub = w.hub_with(|t| t.status = Duration::from_secs(4));
        let context = hub.context(w.spec());
        let watch = hub.watch(&context);
        let notice = serde_json::to_value(&watch.snapshot.notice).unwrap();
        assert_eq!(notice["kind"], expected);
        assert_eq!(watch.snapshot.source, McpSource::Files);
        assert_eq!(
            status(&watch.snapshot, "u"),
            Some(McpManagerStatus::NotChecked)
        );
        eventually(|| all_ended(&w));
        // Not started again by itself.
        std::thread::sleep(Duration::from_millis(300));
        assert!(w.recorded("argv").len() <= 1, "{expected}");
        if expected == "cliTooOld" {
            assert_eq!(
                (&notice["found"], &notice["minimum"]),
                (&json!("2.1.62"), &json!("2.1.63"))
            );
            assert!(w.recorded("argv").is_empty());
        }

        // Updated, then *Try again*.
        w.fake(json!({ "servers": [{ "name": "u", "status": "connected", "scope": "user" }] }));
        let after = hub.refresh(&context);
        assert_eq!(
            (after.source, after.notice),
            (McpSource::Live, None),
            "{expected}"
        );
        assert!(!format!("{:?}", hub.events()).contains("canary"));
    }
}

#[test]
fn a_cli_that_is_not_there_and_another_vendors_account_have_their_notice() {
    let w = World::new();
    let hub = super::context::Hub::new(
        Box::new(|_, _| crate::process_util::spawn("francois-no-such-binary-9f3a2b")),
        Box::new(|_| {}),
        Default::default(),
        super::sign_in_record::SignInRecord::load(None),
    );
    let context = hub.context(w.spec());
    assert_eq!(
        hub.watch(&context).snapshot.notice,
        Some(McpNotice::CliMissing)
    );

    let mut spec = w.spec_in("repo", "vendor");
    spec.claude = false;
    let snapshot = hub.watch(&hub.context(spec)).snapshot;
    assert!(matches!(
        snapshot.notice,
        Some(McpNotice::RuntimeLimited { .. })
    ));
    assert!(snapshot.servers.is_empty());
}

#[test]
fn two_watches_share_one_process_which_ends_with_the_last() {
    let w = World::new();
    w.fake(json!({ "servers": [], "stubborn": true, "spawns": true }));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let (first, second) = (hub.watch(&context), hub.watch(&hub.context(w.spec())));
    assert_eq!(first.snapshot.context_id, second.snapshot.context_id);
    assert_eq!(w.recorded("argv").len(), 1);
    hub.unwatch(&first.watch_id);
    hub.unwatch("unknown");
    hub.unwatch(&first.watch_id);
    assert!(w.pids().iter().all(|p| alive(*p)));
    hub.unwatch(&second.watch_id);
    eventually(|| all_ended(&w));

    // The page again: same context, a later revision, a new process.
    let third = hub.watch(&context);
    assert_eq!(third.snapshot.context_id, first.snapshot.context_id);
    assert!(third.snapshot.revision > second.snapshot.revision);
    assert_eq!(w.recorded("argv").len(), 2);
    // Then the app quits.
    hub.stop_all();
    eventually(|| all_ended(&w));
    assert_eq!(hub.refresh(&context).source, McpSource::Files);
    assert_eq!(w.recorded("argv").len(), 2, "nothing starts while quitting");
}

#[test]
fn a_page_closed_while_it_opens_leaves_no_process() {
    let w = World::new();
    w.fake(json!({ "servers": [], "replies": { "mcp_status": { "after": 1500 } } }));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let opening = {
        let (hub, context) = (hub.hub.clone(), context.clone());
        std::thread::spawn(move || {
            let lease = hub.lease(&context);
            hub.current(&context);
            drop(lease);
        })
    };
    eventually(|| w.requests("mcp_status") > 0);
    hub.stop_all();
    opening.join().unwrap();
    eventually(|| all_ended(&w));
}

#[test]
fn it_reads_until_settled_and_publishes_only_changes() {
    let w = World::new();
    let server =
        |status: &str| json!({ "servers": [{ "name": "a", "status": status, "scope": "user" }] });
    w.fake(server("pending"));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let watch = hub.watch(&context);
    assert!(watch.snapshot.settling);
    assert_eq!(
        status(&watch.snapshot, "a"),
        Some(McpManagerStatus::Checking)
    );
    eventually(|| w.requests("mcp_status") >= 4);
    assert_eq!(
        hub.snapshots().len(),
        1,
        "a read that changes nothing is not sent"
    );

    w.fake(server("connected"));
    eventually(|| hub.snapshots().len() == 2);
    let last = hub.snapshots().pop().unwrap();
    assert!(!last.settling && last.revision > watch.snapshot.revision);
    std::thread::sleep(Duration::from_millis(200));
    let reads = w.requests("mcp_status");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(w.requests("mcp_status"), reads, "settled: the slow pace");
}

#[test]
fn a_server_that_never_starts_is_failed_after_the_wait_and_can_be_checked_again() {
    let w = World::new();
    w.fake(json!({ "servers": [{ "name": "a", "status": "pending", "scope": "user" }] }));
    let hub = w.hub_with(|t| t.settle_for = Duration::from_millis(600));
    let context = hub.context(w.spec());
    hub.watch(&context);
    eventually(|| status(&context.snapshot().unwrap(), "a") == Some(McpManagerStatus::Failed));
    let row = context.snapshot().unwrap().server("a").unwrap().clone();
    assert_eq!(
        row.error_message.as_deref(),
        Some(super::snapshot::STILL_STARTING)
    );
    assert!(row.actions.reconnect);
    assert_eq!(
        status(&hub.refresh(&context), "a"),
        Some(McpManagerStatus::Checking)
    );
}

#[test]
fn watched_it_reads_again_from_time_to_time() {
    let w = World::new();
    w.fake(json!({ "servers": [{ "name": "a", "status": "connected", "scope": "user" }] }));
    let hub = w.hub_with(|t| t.watch_every = Duration::from_millis(300));
    let context = hub.context(w.spec());
    let watch = hub.watch(&context);
    w.fake(json!({ "servers": [{ "name": "a", "status": "needs-auth", "scope": "user" }] }));
    eventually(|| status(&context.snapshot().unwrap(), "a") == Some(McpManagerStatus::NeedsSignIn));
    hub.unwatch(&watch.watch_id);
    let reads = w.requests("mcp_status");
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(w.requests("mcp_status"), reads, "nobody watches any more");
}

#[test]
fn refresh_opens_a_new_process_only_when_the_old_one_is_gone_or_out_of_date() {
    let w = World::new();
    w.fake(json!({}));
    w.write(
        "repo/.mcp.json",
        &json!({ "mcpServers": { "p": { "command": "x" } } }),
    );
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    let first = hub.refresh(&context);
    assert_eq!(
        (w.recorded("argv").len(), w.recorded("version").len()),
        (1, 1)
    );
    assert_eq!(status(&first, "p"), Some(McpManagerStatus::NeedsApproval));

    w.approve(&["p"]);
    assert_eq!(
        status(&hub.refresh(&context), "p"),
        Some(McpManagerStatus::Connected)
    );
    assert_eq!(w.recorded("argv").len(), 2);
    // The version is asked again: the CLI may have just been updated.
    assert_eq!(w.recorded("version").len(), 2);
}

#[test]
fn reconnecting_tells_a_state_from_a_failure() {
    let w = World::new();
    let servers = json!([
        { "name": "a", "status": "failed", "scope": "user", "error": "down" },
        { "name": "off", "status": "disabled", "scope": "user" },
        { "name": "c", "status": "connected", "scope": "claudeai" },
    ]);
    let hub = w.hub();
    let context = hub.context(w.spec());
    // Nobody watches: each command opens a process and closes it.
    w.fake(json!({ "servers": servers, "afterReconnect": { "a": { "status": "connected" } } }));
    let after = hub.reconnect(&context, "a").unwrap();
    assert_eq!(status(&after, "a"), Some(McpManagerStatus::Connected));
    assert!(all_ended(&w));
    assert!(
        hub.events().is_empty(),
        "no event for a context nobody watches"
    );

    for id in ["off", "c"] {
        assert_eq!(
            reason(&hub.reconnect(&context, id).unwrap_err()),
            "notAllowed"
        );
    }
    assert_eq!(
        reason(&hub.reconnect(&context, "nope").unwrap_err()),
        "serverNotFound"
    );
    assert_eq!(w.requests("mcp_reconnect"), 1);

    // It failed again: the row says so, that is not an error of the command.
    w.fake(
        json!({ "servers": servers, "replies": { "mcp_reconnect": { "error": "canary down" } } }),
    );
    let after = hub.reconnect(&context, "a").unwrap();
    assert_eq!(
        after.server("a").unwrap().error_message.as_deref(),
        Some("down")
    );

    let connected = json!([{ "name": "a", "status": "connected", "scope": "user" }]);
    w.fake(json!({ "servers": connected, "replies": { "mcp_reconnect": { "error": "canary" } } }));
    let error = hub.reconnect(&context, "a").unwrap_err();
    assert_eq!(reason(&error), "cliFailed");
    assert!(!format!("{error:?}").contains("canary"));

    w.fake(json!({ "servers": connected, "replies": {
        "mcp_reconnect": { "error": "x", "error_code": "mcp_server_needs_auth" } } }));
    assert!(hub.reconnect(&context, "a").is_ok());

    w.fake(json!({ "servers": connected, "replies": { "mcp_reconnect": "exit" } }));
    let error = hub.reconnect(&context, "a").unwrap_err();
    assert_eq!(
        error.detail.unwrap(),
        json!({ "reason": "unavailable", "notice": { "kind": "noAnswer" } })
    );
    eventually(|| all_ended(&w));
}

#[test]
fn a_command_waits_for_the_server_to_settle() {
    let w = World::new();
    let server = |s: &str| json!({ "servers": [{ "name": "a", "status": s, "scope": "user" }] });
    w.fake(server("pending"));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let waiting = {
        let (hub, context) = (hub.hub.clone(), context.clone());
        std::thread::spawn(move || hub.reconnect(&context, "a"))
    };
    eventually(|| w.requests("mcp_status") >= 2);
    assert_eq!(w.requests("mcp_reconnect"), 0);
    w.fake(server("connected"));
    assert!(waiting.join().unwrap().is_ok());
    assert_eq!(w.requests("mcp_reconnect"), 1);
}

#[test]
fn a_slow_reconnect_does_not_hold_up_the_list() {
    let w = World::new();
    w.fake(
        json!({ "servers": [{ "name": "a", "status": "connected", "scope": "user" }],
        "replies": { "mcp_reconnect": { "after": 3000 } } }),
    );
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    let slow = {
        let (hub, context) = (hub.hub.clone(), context.clone());
        std::thread::spawn(move || hub.reconnect(&context, "a"))
    };
    eventually(|| w.requests("mcp_reconnect") == 1);
    let started = Instant::now();
    hub.refresh(&context);
    assert!(!slow.is_finished() && started.elapsed() < Duration::from_millis(2500));
    slow.join().unwrap().unwrap();
}

#[test]
fn a_sign_in_seen_once_is_remembered_and_only_then_can_expire() {
    use super::McpAuth;
    let w = World::new();
    let server = |s: &str| {
        json!({ "servers": [
        { "name": "a", "status": s, "scope": "user", "transport": "http" }] })
    };
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    let auth_when = |s: &str| {
        w.fake(server(s));
        hub.refresh(&context).server("a").unwrap().auth
    };
    assert_eq!(auth_when("connected"), McpAuth::Unknown);
    assert_eq!(auth_when("needs-auth"), McpAuth::SignedOut);
    auth_when("pending");
    assert_eq!(auth_when("connected"), McpAuth::SignedIn);
    assert_eq!(auth_when("needs-auth"), McpAuth::Expired);
    let record = std::fs::read_to_string(w.path("app/mcp/sign-ins.json")).unwrap();
    assert!(record.contains("\"root\": null"), "{record}");

    hub.forget_sign_in(&context, "a");
    assert_eq!(auth_when("needs-auth"), McpAuth::SignedOut);
}

#[test]
fn a_sign_in_is_reported_and_listed_until_it_ends() {
    use super::{McpSignIn, McpSignInPhase};
    let w = World::new();
    w.fake(json!({ "servers": [{ "name": "a", "status": "needs-auth", "scope": "user", "transport": "http" }] }));
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    let phase = |phase| McpSignIn {
        id: "s".into(),
        context_id: context.id.clone(),
        server_id: "a".into(),
        server_name: "a".into(),
        host: None,
        account_id: "acc".into(),
        phase,
        reason: None,
        started_at: 1,
        deadline_at: 2,
    };
    hub.note_sign_in(&context, phase(McpSignInPhase::Waiting));
    assert_eq!(context.snapshot().unwrap().sign_ins.len(), 1);
    hub.note_sign_in(&context, phase(McpSignInPhase::Connected));
    assert!(context.snapshot().unwrap().sign_ins.is_empty());
    assert!(hub.record.has("acc", "a", None));
    let phases = hub
        .events()
        .iter()
        .filter(|e| matches!(e, McpEvent::SignIn { .. }))
        .count();
    assert_eq!(phases, 2);
}

#[test]
fn removing_an_account_ends_its_process_and_whoever_waits_for_it() {
    let w = World::new();
    w.fake(json!({ "servers": [{ "name": "a", "status": "pending", "scope": "user" }] }));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let waiting = {
        let (hub, context) = (hub.hub.clone(), context.clone());
        std::thread::spawn(move || hub.reconnect(&context, "a"))
    };
    eventually(|| w.requests("mcp_status") >= 2);
    hub.close_account("acc");
    let started = Instant::now();
    assert_eq!(reason(&waiting.join().unwrap().unwrap_err()), "unavailable");
    assert!(started.elapsed() < Duration::from_secs(5));
    eventually(|| all_ended(&w));
    assert_eq!(context.snapshot().unwrap().source, McpSource::Files);
}

/// FR-17: secrets everywhere the CLI puts them, and in every file.
#[test]
fn no_secret_leaves_the_core() {
    let w = World::new();
    let http = json!({ "type": "http", "url": "https://me:canary-pass@h.io/mcp?key=canary-query#canary-frag",
        "headers": { "Authorization": "Bearer canary-header", "X-Key": "canary-key" },
        "oauth": { "clientId": "canary-client", "callbackPort": 8123 } });
    let stdio = json!({ "command": "srv", "args": ["--token", "canary-arg", "--api-key=canary-eq"],
        "env": { "SECRET": "canary-env" } });
    w.set_claude_json(&json!({
        "mcpServers": { "h": http, "s": stdio },
        "projects": { w.root_key(): { "hasTrustDialogAccepted": true, "mcpServers": { "l": http } } },
    }));
    w.write(
        "repo/.mcp.json",
        &json!({ "mcpServers": { "p": http, "q": stdio } }),
    );
    // One sentence that quotes everybody's values, whichever server it is about.
    let echo = "canary-header canary-key canary-client canary-arg canary-eq canary-env at \
                https://h.io/?key=canary-query";
    let row = |name: &str, scope: &str, config: &Value| json!({ "name": name, "status": "failed", "scope": scope, "error": echo, "config": config });
    w.fake(json!({ "servers": [
        row("h", "user", &http), row("l", "local", &http),
        row("plugin:x:y", "dynamic", &http), row("s", "user", &stdio),
    ], "replies": { "mcp_reconnect": { "error": echo } } }));

    let hub = w.hub();
    let context = hub.context(w.spec());
    let watch = hub.watch(&context);
    let mut seen = format!("{watch:?}{}", serde_json::to_string(&watch).unwrap());
    for id in ["h", "l", "s", "p", "q", "plugin:x:y"] {
        let page = hub.page(&context, id).unwrap();
        seen += &serde_json::to_string(&page).unwrap();
        seen += &format!("{:?}", hub.reconnect(&context, id));
    }
    // And with the files alone.
    w.fake(json!({ "replies": { "mcp_status": { "error": echo } } }));
    let fallback = hub.reopen(&context);
    assert_eq!(fallback.servers.len(), 5);
    seen += &serde_json::to_string(&fallback).unwrap();
    seen += &format!("{:?}", hub.events());
    for event in hub.events() {
        seen += &serde_json::to_string(&event).unwrap();
    }
    assert!(seen.contains("h.io") && seen.contains("srv"));
    let at = seen.find("canary");
    assert!(
        at.is_none(),
        "{}",
        &seen[at.unwrap().saturating_sub(80)..][..160]
    );
}
