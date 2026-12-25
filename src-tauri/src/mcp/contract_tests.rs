//! The mirror of contract/mcp-manager.ts: what goes out round-trips, what comes in parses.

use super::*;
use serde::de::DeserializeOwned;
use serde_json::json;

fn round_trip<T: Serialize + DeserializeOwned>(wire: Value) {
    let typed: T = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(typed).unwrap(), wire);
}

fn parse<T: DeserializeOwned>(wire: Value) -> T {
    serde_json::from_value(wire).unwrap()
}

fn target() -> Value {
    json!({ "kind": "project", "projectId": "p", "accountId": "a" })
}

fn server() -> Value {
    json!({
        "id": "plugin:p:s", "name": "s", "pluginName": "p", "scope": "plugin", "transport": "http",
        "launch": "https://h.io/mcp", "host": "h.io", "status": "needsSignIn", "errorMessage": "x",
        "auth": "signedOut", "toolCount": 3,
        "actions": { "signIn": true, "signOut": false, "toggle": true, "reconnect": true,
            "edit": false, "remove": false, "decide": false },
    })
}

fn sign_in() -> Value {
    json!({
        "id": "i", "contextId": "c", "serverId": "s", "serverName": "s", "host": "h.io",
        "accountId": "a", "phase": "ended", "reason": "clientIdRequired",
        "startedAt": 1, "deadlineAt": 2,
    })
}

fn snapshot() -> Value {
    json!({
        "contextId": "c", "revision": 4, "source": "files",
        "notice": { "kind": "projectFileUnreadable", "file": "/r/.mcp.json" },
        "settling": false, "checkedAt": 5, "servers": [server()], "signIns": [sign_in()],
    })
}

#[test]
fn what_goes_out_round_trips() {
    round_trip::<McpTarget>(target());
    round_trip::<McpTarget>(json!({ "kind": "session", "sessionId": "s" }));
    round_trip::<McpManagedServer>(server());
    round_trip::<McpSignIn>(sign_in());
    round_trip::<McpSnapshot>(snapshot());
    round_trip::<McpWatch>(json!({ "watchId": "w", "snapshot": snapshot() }));
    round_trip::<McpServerPage>(json!({
        "server": server(), "definedIn": null,
        "tools": [{ "name": "t", "description": "d", "readOnly": true }, { "name": "u" }],
    }));
    round_trip::<McpEvent>(json!({ "type": "snapshot", "snapshot": snapshot() }));
    round_trip::<McpEvent>(json!({ "type": "signIn", "signIn": sign_in() }));
    round_trip::<McpAddServerResult>(json!({ "serverId": "s" }));
    round_trip::<McpUpdateServerResult>(json!({ "signInLost": true }));
    round_trip::<McpProbeAddressResult>(json!({ "signIn": "notRequired" }));
    round_trip::<McpEditForm>(json!({
        "serverId": "s", "scope": "local", "transport": "stdio", "command": "srv", "masked": true,
        "headers": [{ "name": "X", "value": { "kind": "stored" } }],
        "env": [{ "name": "K", "value": { "kind": "variable", "variable": "K" } }],
        "hasClientId": false, "callbackPort": 8123,
    }));
}

#[test]
fn an_absent_value_is_left_out_but_a_null_launch_stays() {
    let mut wire = server();
    let o = wire.as_object_mut().unwrap();
    for key in ["pluginName", "host", "errorMessage", "toolCount"] {
        o.remove(key);
    }
    o.insert("launch".into(), Value::Null);
    round_trip::<McpManagedServer>(wire);
}

#[test]
fn every_word_of_the_contract_is_known() {
    fn words<T: Serialize + DeserializeOwned>(list: &[&str]) {
        for word in list {
            round_trip::<T>(json!(word));
        }
    }
    words::<McpManagerScope>(&["project", "local", "user", "plugin", "claudeai", "other"]);
    words::<McpManagerStatus>(&[
        "checking",
        "connected",
        "needsSignIn",
        "needsClientId",
        "failed",
        "off",
        "needsApproval",
        "refused",
        "notChecked",
    ]);
    words::<McpAuth>(&["none", "signedOut", "signedIn", "expired", "unknown"]);
    words::<McpTransport>(&["http", "sse", "stdio", "claudeai", "unknown"]);
    words::<McpSource>(&["live", "files"]);
    words::<McpSignInPhase>(&["starting", "waiting", "finishing", "connected", "ended"]);
    words::<McpSignInEndReason>(&[
        "cancelled",
        "refused",
        "timedOut",
        "clientIdRequired",
        "accountChanged",
        "linkBlocked",
        "stopped",
    ]);
    words::<McpProbeSignIn>(&["required", "notRequired", "unknown"]);
    for notice in [
        json!({ "kind": "cliTooOld", "found": "2.1.50", "minimum": "2.1.63" }),
        json!({ "kind": "cliUnsupported" }),
        json!({ "kind": "cliMissing" }),
        json!({ "kind": "noAnswer" }),
        json!({ "kind": "folderNotTrusted" }),
        json!({ "kind": "runtimeLimited", "message": "m" }),
    ] {
        round_trip::<McpNotice>(notice);
    }
}

#[test]
fn errors_carry_their_reason_as_detail() {
    for wire in [
        json!({ "reason": "unavailable", "notice": { "kind": "noAnswer" } }),
        json!({ "reason": "notAllowed" }),
        json!({ "reason": "serverNotFound" }),
        json!({ "reason": "alreadyConnected" }),
        json!({ "reason": "signInEnded" }),
        json!({ "reason": "unreadableFile", "file": "f" }),
        json!({ "reason": "writeFailed", "file": "f" }),
        json!({ "reason": "cliFailed" }),
    ] {
        let error = parse::<McpErrorDetail>(wire.clone()).into_error();
        assert_eq!(
            (error.code, error.detail),
            (ErrorCode::McpError, Some(wire))
        );
        assert!(!error.message.is_empty());
    }
    let wire = json!({ "field": "headers", "problem": "secretInProject", "item": "X-Key" });
    let error = parse::<McpInputErrorDetail>(wire.clone()).into_error("Not here.");
    assert_eq!(
        (error.code, error.detail),
        (ErrorCode::InvalidInput, Some(wire))
    );
    for field in [
        "name",
        "url",
        "command",
        "headers",
        "env",
        "clientId",
        "clientSecret",
        "callbackPort",
        "callbackUrl",
    ] {
        round_trip::<McpInputField>(json!(field));
    }
    for problem in [
        "required",
        "invalid",
        "taken",
        "masked",
        "secretInProject",
        "noCode",
        "otherSignIn",
    ] {
        round_trip::<McpInputProblem>(json!(problem));
    }
}

#[test]
fn what_comes_in_parses_and_prints_no_secret() {
    parse::<McpWatchInput>(json!({ "target": target() }));
    parse::<McpTargetInput>(json!({ "target": target() }));
    parse::<McpUnwatchInput>(json!({ "watchId": "w" }));
    parse::<McpServerInput>(json!({ "target": target(), "serverId": "s" }));
    parse::<McpSetEnabledInput>(json!({ "target": target(), "serverId": "s", "enabled": false }));
    for decision in ["approve", "refuse"] {
        parse::<McpDecideServerInput>(
            json!({ "target": target(), "serverId": "s", "decision": decision }),
        );
    }
    parse::<McpSignInRef>(json!({ "signInId": "i" }));
    for reason in ["user", "accountChanged"] {
        parse::<McpSignInCancelInput>(json!({ "signInId": "i", "reason": reason }));
    }

    let finish: McpSignInFinishInput =
        parse(json!({ "signInId": "i", "callbackUrl": "http://localhost/callback?code=canary" }));
    assert!(finish.callback_url.expose().ends_with("code=canary"));
    let probe: McpProbeAddressInput = parse(json!({ "target": target(), "url": "https://canary" }));
    let fields = json!([
        { "name": "A", "value": { "kind": "secret", "value": "canary" } },
        { "name": "B", "value": { "kind": "plain", "value": "canary" } },
        { "name": "C", "value": { "kind": "variable", "variable": "V" } },
        { "name": "D", "value": { "kind": "keep" } },
    ]);
    let oauth = json!({ "clientId": "canary", "clientSecret": "canary", "callbackPort": 1 });
    let mut shown = format!("{finish:?}{probe:?}");
    for definition in [
        json!({ "transport": "http", "url": "https://canary", "headers": fields, "oauth": oauth }),
        json!({ "transport": "sse", "url": "https://canary", "headers": [] }),
        json!({ "transport": "stdio", "command": "srv canary", "env": fields }),
    ] {
        let add: McpAddServerInput = parse(
            json!({ "target": target(), "name": "n", "scope": "user", "definition": definition }),
        );
        shown += &format!("{add:?}");
    }
    let update: McpUpdateServerInput = parse(json!({ "target": target(), "serverId": "s", "patch":
        { "url": "https://canary", "command": "canary", "headers": fields, "env": fields, "oauth": oauth } }));
    shown += &format!("{update:?}");
    let empty: McpUpdateServerInput =
        parse(json!({ "target": target(), "serverId": "s", "patch": {} }));
    assert_eq!(empty.patch, McpServerPatch::default());
    assert!(shown.contains("<redacted>") && !shown.contains("canary"));
}
