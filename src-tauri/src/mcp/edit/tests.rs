use super::*;
use crate::ipc::ErrorCode;
use crate::mcp::testutil::World;
use crate::mcp::{McpSignIn, McpSignInPhase};
use serde_json::json;

fn define(v: Value) -> McpServerDefinition {
    serde_json::from_value(v).unwrap()
}
fn patch(v: Value) -> McpServerPatch {
    serde_json::from_value(v).unwrap()
}
fn detail(error: AppError) -> Value {
    assert!(!format!("{error:?}").contains("canary"));
    error.detail.unwrap()
}
fn http(headers: Value) -> McpServerDefinition {
    define(json!({ "transport": "http", "url": "https://h.io/mcp", "headers": headers }))
}
fn text(w: &World, rel: &str) -> String {
    std::fs::read_to_string(w.path(rel)).unwrap()
}

#[test]
fn a_secret_goes_to_the_account_and_never_to_the_shared_file() {
    let w = World::new();
    w.fake(json!({}));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let typed =
        http(json!([{ "name": "X-Key", "value": { "kind": "secret", "value": "canary" } }]));

    let error = add(&hub, &context, "crm", McpScope::Project, &typed).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert_eq!(
        detail(error),
        json!({ "field": "headers", "problem": "secretInProject", "item": "X-Key" })
    );
    assert!(!w.path("repo/.mcp.json").exists());

    add(&hub, &context, "crm", McpScope::Local, &typed).unwrap();
    add(&hub, &context, "crm2", McpScope::User, &typed).unwrap();
    let entry =
        json!({ "type": "http", "url": "https://h.io/mcp", "headers": { "X-Key": "canary" } });
    let doc = w.read("config/.claude.json");
    let node = &doc["projects"][w.root_key()];
    assert_eq!(node["mcpServers"], json!({ "crm": entry }));
    assert_eq!(node["hasTrustDialogAccepted"], true);
    assert_eq!(doc["mcpServers"], json!({ "crm2": entry }));
    assert!(!w.path("repo/.mcp.json").exists());
    assert!(!text(&w, "fake.log").contains("canary"));
}

#[test]
fn a_shared_server_is_approved_for_whoever_added_it_and_starts() {
    let w = World::new();
    w.fake(json!({}));
    w.write(
        "repo/.mcp.json",
        &json!({ "note": 1, "mcpServers": { "old": { "command": "x" } } }),
    );
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    let typed = http(json!([
        { "name": "Authorization", "value": { "kind": "variable", "variable": "CRM" } }
    ]));
    add(&hub, &context, "crm", McpScope::Project, &typed).unwrap();
    assert_eq!(
        w.read("repo/.mcp.json"),
        json!({ "note": 1, "mcpServers": { "old": { "command": "x" }, "crm": {
            "type": "http", "url": "https://h.io/mcp", "headers": { "Authorization": "${CRM}" } } } })
    );
    let snapshot = context.snapshot().unwrap();
    let status = |id: &str| snapshot.server(id).unwrap().status;
    assert_eq!(status("crm"), McpManagerStatus::Connected);
    assert_eq!(status("old"), McpManagerStatus::NeedsApproval);
}

#[test]
fn a_name_is_taken_in_any_scope_and_any_case() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "plugin:p:srv", "status": "connected", "source": "plugin" } ]}));
    let mut doc = w.read("config/.claude.json");
    doc["mcpServers"] = json!({ "Mine": { "command": "x" } });
    w.set_claude_json(&doc);
    let hub = w.hub();
    let context = hub.context(w.spec());
    let typed = http(json!([]));
    for name in ["srv", "mine"] {
        for scope in [McpScope::Local, McpScope::Project, McpScope::User] {
            let error = add(&hub, &context, name, scope, &typed).unwrap_err();
            assert_eq!(
                detail(error),
                json!({ "field": "name", "problem": "taken" })
            );
        }
    }
    assert_eq!(w.read("config/.claude.json"), doc);
}

#[test]
fn a_file_that_cannot_be_read_is_never_overwritten() {
    let broken = "{ // mine\n  \"mcpServers\": {},\n}";
    let typed = http(json!([]));
    let secret = define(
        json!({ "transport": "http", "url": "https://h.io", "headers": [],
        "oauth": { "clientId": "id", "clientSecret": "canary" } }),
    );
    let address = patch(json!({ "url": "https://x.io" }));
    for (rel, scope) in [
        ("repo/.mcp.json", McpScope::Project),
        ("config/.claude.json", McpScope::User),
        ("config/.claude.json", McpScope::Local),
    ] {
        let w = World::new();
        w.fake(json!({}));
        w.write_text(rel, broken);
        let hub = w.hub();
        let context = hub.context(w.spec());
        for typed in [&typed, &secret] {
            let error = add(&hub, &context, "crm", scope, typed).unwrap_err();
            let detail = detail(error);
            assert_eq!(detail["reason"], "unreadableFile");
            assert_eq!(detail["file"], w.path(rel).to_string_lossy().as_ref());
        }
        for error in [
            form(&hub, &context, "crm").unwrap_err(),
            update(&hub, &context, "crm", &address, &|_| {}).unwrap_err(),
        ] {
            assert_eq!(detail(error)["reason"], "unreadableFile");
        }
        assert_eq!(text(&w, rel), broken);
        assert!(w.recorded("mcp").is_empty());
    }
}

#[test]
fn an_edit_keeps_unknown_keys_arguments_and_the_other_servers() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "srv", "status": "connected", "scope": "user", "transport": "stdio" } ]}));
    let other = json!({ "type": "ws", "url": "wss://x", "odd": [1, { "b": 1, "a": 2 }] });
    let mut doc = w.read("config/.claude.json");
    doc["mcpServers"] = json!({ "z": other, "srv": {
        "timeout": 9,
        "command": r"C:\Program Files\srv.exe",
        "args": ["--dir", r"D:\my data\", "say \"hi\"", "it's", ""],
        "env": { "KEY": "canary", "HOME": "${HOME}" }, "x-note": { "a": 1 },
    }, "a": other });
    w.set_claude_json(&doc);
    let hub = w.hub();
    let context = hub.context(w.spec());

    let shown = form(&hub, &context, "srv").unwrap();
    assert!(!format!("{shown:?}").contains("canary"));
    assert!(!shown.masked);
    assert_eq!(
        serde_json::to_value(&shown.env).unwrap(),
        json!([{ "name": "KEY", "value": { "kind": "stored" } },
               { "name": "HOME", "value": { "kind": "variable", "variable": "HOME" } }])
    );

    // The form as it was filled, saved: nothing changes, not even the layout.
    let before = text(&w, "config/.claude.json");
    let line = shown.command.unwrap();
    let keep = json!([{ "name": "KEY", "value": { "kind": "keep" } },
        { "name": "HOME", "value": { "kind": "variable", "variable": "HOME" } }]);
    let same = patch(json!({ "command": line, "env": keep }));
    let done = update(&hub, &context, "srv", &same, &|_| {}).unwrap();
    assert_eq!((done.changed, done.sign_in_lost), (None, false));
    assert_eq!(text(&w, "config/.claude.json"), before);

    let longer = patch(json!({ "command": format!("{line} --more"), "env": [
        { "name": "KEY", "value": { "kind": "keep" } },
        { "name": "B", "value": { "kind": "secret", "value": "b" } }] }));
    let done = update(&hub, &context, "srv", &longer, &|_| {}).unwrap();
    assert_eq!(
        (done.changed, done.sign_in_lost),
        (Some(McpScope::User), false)
    );
    let srv = &mut doc["mcpServers"]["srv"];
    srv["args"].as_array_mut().unwrap().push("--more".into());
    srv["env"] = json!({ "KEY": "canary", "B": "b" });
    let after = w.read("config/.claude.json");
    assert_eq!(after, doc);
    assert_eq!(after["mcpServers"]["z"].to_string(), other.to_string());
}

#[test]
fn a_masked_field_has_to_be_typed_again() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "a", "status": "connected", "scope": "local", "transport": "http" },
        { "name": "b", "status": "connected", "scope": "local", "transport": "stdio" } ]}));
    let mut doc = w.read("config/.claude.json");
    doc["projects"][w.root_key()]["mcpServers"] = json!({
        "a": { "url": "https://h.io/?key=canary", "oauth": { "clientId": "canary", "callbackPort": 8123 } },
        "b": { "command": "srv", "args": ["--token", "canary"] },
    });
    w.set_claude_json(&doc);
    let hub = w.hub();
    let context = hub.context(w.spec());
    for (id, key, port) in [("a", "url", Some(8123)), ("b", "command", None)] {
        let shown = form(&hub, &context, id).unwrap();
        assert!(shown.masked && !format!("{shown:?}").contains("canary"));
        assert_eq!(
            (shown.has_client_id, shown.callback_port),
            (port.is_some(), port)
        );
        let line = shown.url.or(shown.command).unwrap();
        let masked = patch(json!({ key: line }));
        let error = update(&hub, &context, id, &masked, &|_| {}).unwrap_err();
        assert_eq!(detail(error), json!({ "field": key, "problem": "masked" }));
    }
    // Another field alone leaves the hidden one as it is, and the sign-in with it.
    let port = patch(json!({ "oauth": { "callbackPort": 9000 } }));
    let done = update(&hub, &context, "a", &port, &|_| {}).unwrap();
    assert!(!done.sign_in_lost);
    doc["projects"][w.root_key()]["mcpServers"]["a"]["oauth"]["callbackPort"] = 9000.into();
    assert_eq!(w.read("config/.claude.json"), doc);
}

#[test]
fn a_new_address_loses_the_sign_in_and_ends_the_one_in_progress() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "a", "status": "needs-auth", "scope": "user", "transport": "http" } ]}));
    let mut doc = w.read("config/.claude.json");
    doc["mcpServers"] = json!({ "a": { "type": "http", "url": "https://h.io" } });
    w.set_claude_json(&doc);
    let hub = w.hub();
    let context = hub.context(w.spec());
    hub.watch(&context);
    hub.record.add("acc", "a", None);
    let waiting = McpSignIn {
        id: "s".into(),
        context_id: context.id.clone(),
        server_id: "a".into(),
        server_name: "a".into(),
        host: None,
        account_id: "acc".into(),
        phase: McpSignInPhase::Waiting,
        reason: None,
        started_at: 0,
        deadline_at: 0,
    };
    hub.note_sign_in(&context, waiting);
    let ended = std::cell::RefCell::new(Vec::new());
    let cancel = |id: &str| ended.borrow_mut().push(id.to_string());
    // A mistake ends nothing.
    let wrong = patch(json!({ "url": "nope" }));
    update(&hub, &context, "a", &wrong, &cancel).unwrap_err();
    assert!(ended.borrow().is_empty());
    let right = patch(json!({ "url": "https://new.io" }));
    let done = update(&hub, &context, "a", &right, &cancel).unwrap();
    assert!(done.sign_in_lost && done.starts);
    assert_eq!(*ended.borrow(), ["s"]);
    assert!(!hub.record.has("acc", "a", None));
    let opened = w.recorded("argv").len();
    assert_eq!(opened, 2, "the watched list has a new process");
}

#[test]
fn a_client_secret_is_handed_over_and_never_written() {
    let w = World::new();
    w.fake(json!({ "servers": [] }));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let typed = define(
        json!({ "transport": "http", "url": "https://h.io", "headers": [],
        "oauth": { "clientId": "id", "clientSecret": "canary", "callbackPort": 8080 } }),
    );
    add(&hub, &context, "crm", McpScope::User, &typed).unwrap();
    let entry = json!({ "type": "http", "url": "https://h.io",
        "oauth": { "clientId": "id", "callbackPort": 8080 } });
    assert_eq!(w.read("config/.claude.json")["mcpServers"]["crm"], entry);
    assert_eq!(w.recorded("clientSecret").len(), 1);

    w.fake(
        json!({ "servers": [{ "name": "crm", "status": "failed", "scope": "user",
        "transport": "http", "error_code": "CLIENT_REGISTRATION_UNAVAILABLE" }] }),
    );
    let again = patch(json!({ "oauth": { "clientSecret": "canary" } }));
    let done = update(&hub, &context, "crm", &again, &|_| {}).unwrap();
    assert_eq!(
        (done.changed, done.sign_in_lost),
        (Some(McpScope::User), true),
        "`claude mcp remove` erased the token"
    );
    assert_eq!(w.read("config/.claude.json")["mcpServers"]["crm"], entry);
    assert_eq!(w.recorded("clientSecret").len(), 2);
    for rel in ["config/.claude.json", "fake.log"] {
        assert!(!text(&w, rel).contains("canary"), "{rel}");
    }
}

#[test]
fn a_plugin_server_has_no_form_and_takes_no_edit() {
    let w = World::new();
    w.fake(json!({ "servers": [
        { "name": "plugin:p:s", "status": "connected", "source": "plugin" },
        { "name": "claude.ai X", "status": "connected", "source": "claudeai" } ]}));
    let hub = w.hub();
    let context = hub.context(w.spec());
    let before = text(&w, "config/.claude.json");
    let address = patch(json!({ "url": "https://x.io" }));
    for id in ["plugin:p:s", "claude.ai X"] {
        for error in [
            form(&hub, &context, id).unwrap_err(),
            update(&hub, &context, id, &address, &|_| {}).unwrap_err(),
        ] {
            assert_eq!(detail(error), json!({ "reason": "notAllowed" }));
        }
    }
    let error = form(&hub, &context, "nope").unwrap_err();
    assert_eq!(detail(error)["reason"], "serverNotFound");
    assert_eq!(text(&w, "config/.claude.json"), before);
}

#[test]
fn another_vendors_account_has_nothing_to_edit() {
    let w = World::new();
    let hub = w.hub();
    let mut spec = w.spec();
    spec.claude = false;
    let context = hub.context(spec);
    let error = add(&hub, &context, "a", McpScope::User, &http(json!([]))).unwrap_err();
    assert_eq!(detail(error)["reason"], "notAllowed");
}

#[test]
fn an_old_attach_with_a_secret_is_local() {
    let of = |v: Value| {
        let (name, scope, typed) = attachment(&v);
        (name, scope, definition::build(&typed, scope).unwrap())
    };
    let (name, scope, entry) = of(json!({ "name": " github ", "transport": "stdio",
        "command": r#"npx -y "C:\my dir\srv""#, "secretParams": { "TOKEN": "t" } }));
    assert_eq!((name.as_str(), scope), ("github", McpScope::Local));
    assert_eq!(
        entry,
        json!({ "type": "stdio", "command": "npx", "args": ["-y", r"C:\my dir\srv"], "env": { "TOKEN": "t" } })
    );

    let (_, scope, entry) = of(
        json!({ "name": "a", "transport": "http", "url": "https://h.io",
        "secretParams": { "X": "t" } }),
    );
    assert_eq!(scope, McpScope::Local);
    assert_eq!(entry["headers"], json!({ "X": "t" }));

    // The catalog's connection string is an ordinary field, with a password in it.
    let (_, scope, _) = of(json!({ "name": "pg", "transport": "stdio",
        "command": "npx pg postgresql://u:p@h/db" }));
    assert_eq!(scope, McpScope::Local);
    let (_, scope, _) = of(json!({ "name": "fetch", "transport": "stdio",
        "command": "uvx mcp-server-fetch", "secretParams": {} }));
    assert_eq!(scope, McpScope::Project);
}
