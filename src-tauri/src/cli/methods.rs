//! cli-companion FR-8/FR-9 request parsing and dispatch, and the methods this
//! build serves: `version` (FR-15), `sessions.list` (FR-16), `agents.status`
//! (FR-17) and `session.spawn` (FR-21, via `spawn.rs`). Every request runs as
//! a `Caller` (FR-13/FR-14). `session.status` / `session.wait` live in `wait.rs`.

use super::gate::CallerSession;
use super::resolve::{resolve_cwd, Resolution, Rules};
use super::{spawn, Caller, CliResponse, Host, CLI_PROTOCOL_VERSION};
use crate::ipc::{AppError, ErrorCode};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SessionsListParams {
    parent_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AgentsStatusParams {
    session_id: Option<String>,
    cwd: Option<String>,
}

fn malformed() -> CliResponse {
    CliResponse::rejection(AppError::new(ErrorCode::InvalidInput, "malformed request"))
}

/// Parse one request line and answer it. Always returns a response.
pub(crate) fn handle_request(host: &dyn Host, caller: &Caller, line: &str) -> CliResponse {
    handle_request_with(host, caller, line, Rules::host())
}

pub(crate) fn handle_request_with(
    host: &dyn Host,
    caller: &Caller,
    line: &str,
    rules: Rules,
) -> CliResponse {
    // PLIC-30: a key repeated anywhere makes the request malformed — serde_json would keep the
    // last value silently, so the sender and Francois could read two different requests.
    if has_duplicate_keys(line) {
        return malformed();
    }
    let Ok(Value::Object(req)) = serde_json::from_str::<Value>(line) else {
        return malformed();
    };
    let (Some(id), Some(method)) = (
        req.get("id").filter(|v| v.is_number()).cloned(),
        req.get("method").and_then(Value::as_str),
    ) else {
        return malformed();
    };
    // FR-13: a caller that presented a bad token gets nothing at all.
    if *caller == Caller::Invalid {
        return CliResponse::err(
            id,
            AppError::new(
                ErrorCode::CliCallerInvalid,
                "invalid caller token — this session's token is wrong or no longer live",
            ),
        );
    }
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let outcome = match method {
        "version" => Ok(version(host)),
        "sessions.list" => sessions_list(host, params),
        "agents.status" => agents_status(host, caller, params, rules),
        "session.status" => super::wait::session_status(host, caller.session_id(), params),
        "session.wait" => super::wait::session_wait(host, caller.session_id(), params),
        // FR-14 (anonymous -> CLI_CALLER_REQUIRED) is enforced inside session_spawn,
        // before shape validation and the gate.
        "session.spawn" => {
            let me = caller.session_id().map(|id| CallerSession {
                session_id: id.to_string(),
            });
            spawn::session_spawn(host.spawn_gate(), me.as_ref(), params)
        }
        // PLIC-28 (MI-8): offers from Hameau. None of them starts anything: Start is the card's,
        // a Tauri command, never a pipe verb. PLIC-31 (M2, MI-11 N2): only an anonymous caller
        // whose process the pipe placed outside every session's tree reaches the desk. Refused:
        // a caller presenting a session token, and a client without one that runs inside a
        // session's tree (an agent omitting its token, or what it started) or that could not be
        // placed at all. This is a check on the process, not a proof that the caller is Hameau:
        // a program of the person's account started outside Francois's jobs passes it.
        "mission.offer" | "mission.wait" | "mission.cancel" => match mission_requester(caller) {
            None => Err(AppError::new(
                ErrorCode::CliCapabilityDenied,
                if *caller == Caller::AnonymousUnplaced {
                    "this pipe client runs inside a Francois session, or could not be placed \
                     outside one: it cannot offer, wait for or cancel a mission"
                } else {
                    "a session cannot offer, wait for or cancel a mission"
                },
            )),
            Some(via) => with_desk(host, |d| match method {
                "mission.offer" => crate::mission::offer(&d, params, via),
                "mission.wait" => crate::mission::wait(&d, params),
                _ => crate::mission::cancel(&d, params),
            }),
        },
        other => Err(AppError::new(
            ErrorCode::InvalidInput,
            format!("unknown method: {other}"),
        )),
    };
    match outcome {
        Ok(result) => CliResponse::ok(id, result),
        Err(e) => CliResponse::err(id, e),
    }
}

/// `true` when an object anywhere in `line` names the same key twice (after unescaping, so
/// `"ticket"` and `"\u0074icket"` are one key). Invalid JSON answers `false`: the parse right
/// after refuses it.
fn has_duplicate_keys(line: &str) -> bool {
    use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
    use std::fmt;

    struct Check;
    impl<'de> DeserializeSeed<'de> for Check {
        type Value = ();
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            d.deserialize_any(Check)
        }
    }
    impl<'de> Visitor<'de> for Check {
        type Value = ();
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("any JSON value")
        }
        fn visit_bool<E>(self, _: bool) -> Result<(), E> {
            Ok(())
        }
        fn visit_i64<E>(self, _: i64) -> Result<(), E> {
            Ok(())
        }
        fn visit_u64<E>(self, _: u64) -> Result<(), E> {
            Ok(())
        }
        fn visit_f64<E>(self, _: f64) -> Result<(), E> {
            Ok(())
        }
        fn visit_str<E>(self, _: &str) -> Result<(), E> {
            Ok(())
        }
        fn visit_unit<E>(self) -> Result<(), E> {
            Ok(())
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            while a.next_element_seed(Check)?.is_some() {}
            Ok(())
        }
        fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<(), A::Error> {
            let mut seen = std::collections::HashSet::new();
            while let Some(k) = m.next_key::<String>()? {
                if !seen.insert(k) {
                    return Err(A::Error::custom("duplicate key"));
                }
                m.next_value_seed(Check)?;
            }
            Ok(())
        }
    }

    let mut de = serde_json::Deserializer::from_str(line);
    matches!(Check.deserialize(&mut de), Err(e) if e.to_string().starts_with("duplicate key"))
}

fn invalid_params() -> AppError {
    AppError::new(ErrorCode::InvalidInput, "invalid params")
}

fn parse_params<T: for<'de> Deserialize<'de> + Default>(params: Value) -> Result<T, AppError> {
    if params.is_null() {
        return Ok(T::default());
    }
    serde_json::from_value(params).map_err(|_| invalid_params())
}

fn version(host: &dyn Host) -> Value {
    let mut v = json!({
        "app": host.app_version(),
        "protocol": CLI_PROTOCOL_VERSION,
    });
    // `missions`: Hameau's support probe (spec *Detecting support*) — PLIC-31 (F6): present
    // only while missions are on in this Francois (off by default, or locked out after
    // refusals), so Hameau never reports a Francois that would take one when it would not.
    if host.missions().is_some_and(|d| d.enabled()) {
        v["missions"] = json!(crate::mission::MISSIONS_PROTOCOL);
    }
    v
}

/// Who may bring a mission to the desk, from what the pipe established about the caller: the
/// anonymous caller only. Nothing on the pipe proves it is Hameau — the card says so.
fn mission_requester(caller: &Caller) -> Option<crate::mission::desk::Requester> {
    match caller {
        Caller::Anonymous => Some(crate::mission::desk::Requester::AnonymousPipe),
        Caller::AnonymousUnplaced | Caller::Session(_) | Caller::Invalid => None,
    }
}

fn with_desk(
    host: &dyn Host,
    f: impl FnOnce(std::sync::Arc<crate::mission::desk::Desk>) -> Result<Value, AppError>,
) -> Result<Value, AppError> {
    match host.missions() {
        Some(d) => f(d),
        None => Err(AppError::new(
            ErrorCode::MissionDisabled,
            "missions are off in this Francois",
        )),
    }
}

fn sessions_list(host: &dyn Host, params: Value) -> Result<Value, AppError> {
    let p: SessionsListParams = parse_params(params)?;
    let mut rows = host.sessions();
    // An exact id, and an unknown one is an error, as in `agents.status` and
    // `session.status` (FR-16).
    if let Some(parent) = &p.parent_id {
        if !rows.iter().any(|r| &r.id == parent) {
            return Err(AppError::new(
                ErrorCode::SessionNotFound,
                format!("no such session: {parent}"),
            ));
        }
        rows.retain(|r| r.meta["parentId"].as_str() == Some(parent));
    }
    let sessions: Vec<Value> = rows.into_iter().map(|r| r.meta).collect();
    Ok(json!({ "sessions": sessions }))
}

fn agents_status(
    host: &dyn Host,
    caller: &Caller,
    params: Value,
    rules: Rules,
) -> Result<Value, AppError> {
    let p: AgentsStatusParams = parse_params(params)?;
    // FR-17 order: sessionId (exact) -> the authenticated caller's own
    // session -> cwd (FR-18).
    let session_id = if let Some(id) = p.session_id {
        id
    } else if let Some(own) = caller.session_id() {
        own.to_string()
    } else if let Some(cwd) = p.cwd {
        match resolve_cwd(&host.sessions(), &cwd, rules) {
            Resolution::One(id) => id,
            Resolution::NotFound => {
                return Err(AppError::new(
                    ErrorCode::SessionNotFound,
                    format!("no session contains {cwd}"),
                ))
            }
            Resolution::Ambiguous(c) => {
                let candidates: Vec<Value> = c
                    .into_iter()
                    .map(|(id, name)| json!({ "id": id, "name": name }))
                    .collect();
                return Err(AppError::with_detail(
                    ErrorCode::SessionAmbiguous,
                    format!("{} sessions share that directory", candidates.len()),
                    json!({ "candidates": candidates }),
                ));
            }
        }
    } else {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "agents.status requires sessionId or cwd",
        ));
    };
    match host.agents(&session_id) {
        Some(agents) => Ok(json!({ "sessionId": session_id, "agents": agents })),
        None => Err(AppError::new(ErrorCode::SessionNotFound, "no such session")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::testutil::FakeHost;

    fn host() -> FakeHost {
        FakeHost {
            rows: vec![
                FakeHost::row("s1", "api", "/work/api"),
                FakeHost::row("s2", "web", "/work/web"),
                FakeHost::row("s3", "web2", "/work/web"),
            ],
            agents: vec![(
                "s1".into(),
                vec![json!({ "id": "a1" }), json!({ "id": "a2" })],
            )],
            ..Default::default()
        }
    }

    const CS: Rules = Rules {
        case_insensitive: false,
        translate_mnt: false,
    };

    fn call(line: &str) -> Value {
        call_as(&Caller::Anonymous, line)
    }

    fn call_as(caller: &Caller, line: &str) -> Value {
        serde_json::to_value(handle_request_with(&host(), caller, line, CS)).unwrap()
    }

    /// PLIC-31 (MI-11 N2): an anonymous caller the pipe could not place outside every session's
    /// tree reaches no mission verb — and still every other one.
    #[test]
    fn an_unplaced_anonymous_caller_reaches_no_mission_verb() {
        for m in ["mission.offer", "mission.wait", "mission.cancel"] {
            let r = call_as(
                &Caller::AnonymousUnplaced,
                &format!(r#"{{"id":3,"method":"{m}","params":{{}}}}"#),
            );
            assert_eq!(r["error"]["code"], "CLI_CAPABILITY_DENIED", "{m}: {r}");
        }
        let r = call_as(&Caller::AnonymousUnplaced, r#"{"id":1,"method":"version"}"#);
        assert_eq!(r["result"]["protocol"], 1);
        assert!(call_as(
            &Caller::AnonymousUnplaced,
            r#"{"id":1,"method":"sessions.list"}"#
        )
        .get("result")
        .is_some());
    }

    #[test]
    fn only_an_anonymous_caller_placed_outside_stays_anonymous() {
        use super::super::PeerOrigin::*;
        assert!(Caller::Anonymous.placed(Outside) == Caller::Anonymous);
        assert!(Caller::Anonymous.placed(SessionTree) == Caller::AnonymousUnplaced);
        assert!(Caller::Anonymous.placed(Unknown) == Caller::AnonymousUnplaced);
        assert!(Caller::Invalid.placed(Outside) == Caller::Invalid);
        assert!(Caller::Session("s1".into()).placed(SessionTree) == Caller::Session("s1".into()));
    }

    #[test]
    fn version_reports_the_app_and_protocol() {
        assert_eq!(
            call(r#"{"id":1,"method":"version"}"#),
            json!({ "id": 1, "result": { "app": "9.9.9", "protocol": 1 } })
        );
    }

    /// PLIC-31 (F6): `missions: 1` is announced only while missions are on here — off (the
    /// default), or locked out, Hameau must not report a Francois that takes missions.
    #[test]
    fn version_announces_missions_only_while_they_are_on() {
        let version = |host: &FakeHost| {
            serde_json::to_value(handle_request_with(
                host,
                &Caller::Anonymous,
                r#"{"id":1,"method":"version"}"#,
                CS,
            ))
            .unwrap()
        };
        let (env, host) = mission_host();
        assert_eq!(version(&host)["result"]["missions"], 1);
        env.enabled
            .store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(version(&host)["result"].get("missions").is_none());
        assert!(version(&FakeHost::default())["result"]
            .get("missions")
            .is_none());
    }

    #[test]
    fn sessions_list_returns_every_meta_in_host_order() {
        let r = call(r#"{"id":1,"method":"sessions.list"}"#);
        let ids: Vec<&str> = r["result"]["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["s1", "s2", "s3"]);
    }

    /// `sessions.list` for one parent, over an orchestrator `boss` with two
    /// children around an unrelated session, and a child of a removed one.
    fn children_of(parent: &str) -> Value {
        let child = |id: &str, parent: &str| {
            let mut row = FakeHost::row(id, id, "/work/api");
            row.meta["parentId"] = json!(parent);
            row
        };
        let host = FakeHost {
            rows: vec![
                FakeHost::row("boss", "release", "/work"),
                child("c2", "boss"),
                FakeHost::row("solo", "web", "/work/web"),
                child("c1", "boss"),
                child("orphan", "gone"),
            ],
            ..Default::default()
        };
        let line = json!({ "id": 1, "method": "sessions.list", "params": { "parentId": parent } });
        serde_json::to_value(handle_request_with(
            &host,
            &Caller::Anonymous,
            &line.to_string(),
            CS,
        ))
        .unwrap()
    }

    #[test]
    fn sessions_list_with_a_parent_id_returns_its_children_in_host_order() {
        assert_eq!(
            children_of("boss")["result"]["sessions"],
            json!([
                { "id": "c2", "name": "c2", "cwd": "/work/api", "parentId": "boss" },
                { "id": "c1", "name": "c1", "cwd": "/work/api", "parentId": "boss" },
            ])
        );
    }

    #[test]
    fn sessions_list_of_a_parent_without_children_is_empty() {
        assert_eq!(
            children_of("solo"),
            json!({ "id": 1, "result": { "sessions": [] } })
        );
    }

    #[test]
    fn sessions_list_of_an_unknown_parent_is_session_not_found() {
        // A name is not an id, and a removed orchestrator is no longer a
        // session even while its children still point at it.
        for parent in ["zz", "release", "gone", ""] {
            assert_eq!(
                children_of(parent)["error"],
                json!({ "code": "SESSION_NOT_FOUND", "message": format!("no such session: {parent}") }),
                "{parent}"
            );
        }
    }

    #[test]
    fn bad_params_are_invalid_input() {
        let r = call(r#"{"id":1,"method":"sessions.list","params":{"parentId":5}}"#);
        assert_eq!(r["error"]["code"], "INVALID_INPUT");
        let r = call(r#"{"id":1,"method":"agents.status","params":[]}"#);
        assert_eq!(r["error"]["code"], "INVALID_INPUT");
    }

    #[test]
    fn agents_status_by_session_id_keeps_dispatch_order() {
        let r = call(r#"{"id":1,"method":"agents.status","params":{"sessionId":"s1"}}"#);
        assert_eq!(r["result"]["sessionId"], "s1");
        assert_eq!(
            r["result"]["agents"],
            json!([{ "id": "a1" }, { "id": "a2" }])
        );
    }

    #[test]
    fn agents_status_of_a_session_without_agents_is_an_empty_list() {
        let r = call(r#"{"id":1,"method":"agents.status","params":{"sessionId":"s2"}}"#);
        assert_eq!(r["result"], json!({ "sessionId": "s2", "agents": [] }));
    }

    #[test]
    fn agents_status_unknown_session_id_is_session_not_found_even_with_a_cwd() {
        let r = call(
            r#"{"id":1,"method":"agents.status","params":{"sessionId":"zz","cwd":"/work/api"}}"#,
        );
        assert_eq!(r["error"]["code"], "SESSION_NOT_FOUND");
    }

    #[test]
    fn agents_status_resolves_a_cwd_inside_a_session() {
        let r = call(r#"{"id":7,"method":"agents.status","params":{"cwd":"/work/api/src"}}"#);
        assert_eq!(r["id"], 7);
        assert_eq!(r["result"]["sessionId"], "s1");
    }

    #[test]
    fn agents_status_ambiguous_cwd_lists_the_candidates() {
        let r = call(r#"{"id":1,"method":"agents.status","params":{"cwd":"/work/web"}}"#);
        assert_eq!(r["error"]["code"], "SESSION_AMBIGUOUS");
        assert_eq!(
            r["error"]["detail"]["candidates"],
            json!([{ "id": "s2", "name": "web" }, { "id": "s3", "name": "web2" }])
        );
    }

    #[test]
    fn agents_status_unmatched_cwd_is_session_not_found() {
        let r = call(r#"{"id":1,"method":"agents.status","params":{"cwd":"/elsewhere"}}"#);
        assert_eq!(r["error"]["code"], "SESSION_NOT_FOUND");
    }

    #[test]
    fn agents_status_without_selector_is_invalid_input() {
        let r = call(r#"{"id":1,"method":"agents.status"}"#);
        assert_eq!(r["error"]["code"], "INVALID_INPUT");
        assert_eq!(
            r["error"]["message"],
            "agents.status requires sessionId or cwd"
        );
    }

    #[test]
    fn an_unknown_method_echoes_the_id() {
        assert_eq!(
            call(r#"{"id":4,"method":"nope"}"#),
            json!({ "id": 4, "error": { "code": "INVALID_INPUT", "message": "unknown method: nope" } })
        );
    }

    #[test]
    fn session_status_and_wait_are_dispatched_as_the_caller() {
        let r = call(r#"{"id":3,"method":"session.status","params":{"sessionId":"zz"}}"#);
        assert_eq!(r["id"], 3);
        assert_eq!(r["error"]["code"], "SESSION_NOT_FOUND");
        let r = call(r#"{"id":4,"method":"session.wait","params":{"requestId":"r"}}"#);
        assert_eq!(r["id"], 4);
        assert_eq!(r["error"]["code"], "CLI_CALLER_REQUIRED");
        // The caller's own session reaches session.status, and a request it
        // does not own is CLI_CALLER_INVALID (FR-20).
        let me = Caller::Session("s1".into());
        let r = call_as(&me, r#"{"id":5,"method":"session.status"}"#);
        assert_eq!(
            r["error"]["code"], "SESSION_NOT_FOUND",
            "s1 has no live state in this fake"
        );
        assert_eq!(r["error"]["message"], "no such session: s1");
        let r = call_as(
            &me,
            r#"{"id":6,"method":"session.wait","params":{"requestId":"r"}}"#,
        );
        assert_eq!(r["error"]["code"], "CLI_CALLER_INVALID");
    }

    #[test]
    fn an_authenticated_spawn_is_validated_then_denied_by_the_v1_gate() {
        let me = Caller::Session("s1".into());
        let ok =
            r#"{"id":3,"method":"session.spawn","params":{"steps":[{"name":"a","task":"t"}]}}"#;
        let r = call_as(&me, ok);
        assert_eq!(r["id"], 3);
        assert_eq!(r["error"]["code"], "CLI_CAPABILITY_DENIED");
        assert_eq!(
            r["error"]["message"],
            "session spawn is not enabled for this session"
        );
        // Shape is checked before the gate: a bad step never reaches it.
        let bad =
            r#"{"id":3,"method":"session.spawn","params":{"steps":[{"name":"A","task":"t"}]}}"#;
        assert_eq!(call_as(&me, bad)["error"]["code"], "INVALID_INPUT");
    }

    #[test]
    fn an_anonymous_spawn_is_caller_required() {
        let r = call(r#"{"id":3,"method":"session.spawn","params":{}}"#);
        assert_eq!(r["id"], 3);
        assert_eq!(r["error"]["code"], "CLI_CALLER_REQUIRED");
    }

    #[test]
    fn an_invalid_caller_is_refused_on_every_method_with_its_id() {
        for m in ["version", "sessions.list", "agents.status", "session.spawn"] {
            let r = call_as(&Caller::Invalid, &format!(r#"{{"id":5,"method":"{m}"}}"#));
            assert_eq!(r["id"], 5, "{m}");
            assert_eq!(r["error"]["code"], "CLI_CALLER_INVALID", "{m}");
        }
    }

    #[test]
    fn an_invalid_caller_with_a_malformed_request_is_still_malformed() {
        let r = call_as(&Caller::Invalid, "not json");
        assert_eq!(r["id"], -1);
        assert_eq!(r["error"]["code"], "INVALID_INPUT");
    }

    #[test]
    fn agents_status_without_selector_reads_the_callers_own_session() {
        let r = call_as(
            &Caller::Session("s1".into()),
            r#"{"id":1,"method":"agents.status","params":{"cwd":"/work/web"}}"#,
        );
        assert_eq!(r["result"]["sessionId"], "s1", "caller wins over cwd");
        let r = call_as(
            &Caller::Session("s1".into()),
            r#"{"id":1,"method":"agents.status","params":{"sessionId":"s2"}}"#,
        );
        assert_eq!(r["result"]["sessionId"], "s2", "an explicit id wins");
    }

    #[test]
    fn anonymous_spawn_needs_a_caller() {
        let r = call(r#"{"id":2,"method":"session.spawn","params":{"steps":[]}}"#);
        assert_eq!(r["error"]["code"], "CLI_CALLER_REQUIRED");
    }

    #[test]
    fn the_dispatch_table_answers_only_its_methods() {
        for m in [
            "version",
            "sessions.list",
            "agents.status",
            "session.spawn",
            "mission.offer",
            "mission.wait",
            "mission.cancel",
        ] {
            let r = call(&format!(r#"{{"id":1,"method":"{m}"}}"#));
            assert_ne!(r["error"]["message"], format!("unknown method: {m}"), "{m}");
        }
        for m in [
            "approval.answer",
            "question.answer",
            "permissions.decide",
            "permission.decide",
            "session.approve",
            "session.answer",
            "session.send",
            "session.stop",
            // PLIC-28: the card's Start and Refuse are never reachable from the pipe.
            "mission.accept",
            "mission.start",
            "mission.approve",
            "mission.decline",
            "mission.launch",
            "",
        ] {
            let r = call(&format!(r#"{{"id":1,"method":"{m}"}}"#));
            assert_eq!(r["error"]["message"], format!("unknown method: {m}"), "{m}");
        }
    }

    fn mission_call(host: &FakeHost, params: Value) -> Value {
        let line = json!({ "id": 9, "method": "mission.offer", "params": params }).to_string();
        serde_json::to_value(handle_request_with(host, &Caller::Anonymous, &line, CS)).unwrap()
    }

    fn mission_host() -> (std::sync::Arc<crate::mission::testutil::FakeEnv>, FakeHost) {
        let env = std::sync::Arc::new(crate::mission::testutil::FakeEnv::default());
        let desk = std::sync::Arc::new(crate::mission::desk::Desk::new(env.clone()));
        (
            env,
            FakeHost {
                missions: Some(desk),
                ..Default::default()
            },
        )
    }

    fn offer_params(cwd: &str) -> Value {
        json!({
            "offerId": "8f14e45f-ceea-467a-a866-051f0dd1c2a9",
            "ticket": "DEMO-137",
            "provider": "claude",
            "cwd": cwd,
            "ttlMs": 598000
        })
    }

    fn project_cwd() -> &'static str {
        if cfg!(windows) {
            "E:\\dev\\client-x"
        } else {
            "/dev/client-x"
        }
    }

    #[test]
    fn mission_offer_refuses_an_extra_field_a_mode_or_a_prompt() {
        let (env, host) = mission_host();
        for (k, v) in [
            ("mode", json!("bypassPermissions")),
            ("permissionMode", json!("acceptEdits")),
            ("prompt", json!("rm -rf /")),
            ("model", json!("opus")),
            ("accountId", json!("work")),
            ("extra", json!(1)),
        ] {
            let mut p = offer_params(project_cwd());
            p[k] = v;
            let r = mission_call(&host, p);
            assert_eq!(r["id"], 9);
            assert_eq!(r["error"]["code"], "INVALID_INPUT", "{k}");
        }
        assert!(
            host.missions.as_ref().unwrap().current().is_none(),
            "no card"
        );
        assert_eq!(env.launches.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[test]
    fn mission_offer_on_a_folder_that_is_no_project_is_refused() {
        let (_env, host) = mission_host();
        let elsewhere = project_cwd().replace("client-x", "not-a-project");
        let r = mission_call(&host, offer_params(&elsewhere));
        assert_eq!(r["error"]["code"], "MISSION_UNKNOWN_PROJECT");
        assert!(host.missions.as_ref().unwrap().current().is_none());
    }

    #[test]
    fn mission_offer_answers_awaiting_approval_and_launches_nothing() {
        let (env, host) = mission_host();
        let r = mission_call(&host, offer_params(project_cwd()));
        assert_eq!(
            r["result"],
            json!({ "offerId": "8f14e45f-ceea-467a-a866-051f0dd1c2a9", "state": "awaitingApproval" })
        );
        assert_eq!(env.launches.load(std::sync::atomic::Ordering::SeqCst), 0);
        let wait = json!({ "id": 2, "method": "mission.wait", "params": { "offerId": "8f14e45f-ceea-467a-a866-051f0dd1c2a9", "timeoutMs": 1000 } }).to_string();
        let r = serde_json::to_value(handle_request_with(&host, &Caller::Anonymous, &wait, CS))
            .unwrap();
        assert_eq!(r["result"]["state"], "awaitingApproval");
        assert_eq!(r["result"]["timedOut"], true);
    }

    /// PLIC-31 (M2): an authenticated session — an agent Francois runs — never offers, waits
    /// for or cancels a mission. Only the pipe's anonymous caller (Hameau's role) does.
    #[test]
    fn a_session_caller_cannot_offer_wait_or_cancel_a_mission() {
        let (env, host) = mission_host();
        let me = Caller::Session("s1".into());
        let id = "8f14e45f-ceea-467a-a866-051f0dd1c2a9";
        for (method, params) in [
            ("mission.offer", offer_params(project_cwd())),
            ("mission.wait", json!({ "offerId": id, "timeoutMs": 1000 })),
            ("mission.cancel", json!({ "offerId": id })),
        ] {
            let line = json!({ "id": 9, "method": method, "params": params }).to_string();
            let r = serde_json::to_value(handle_request_with(&host, &me, &line, CS)).unwrap();
            assert_eq!(r["error"]["code"], "CLI_CAPABILITY_DENIED", "{method}");
        }
        assert!(
            host.missions.as_ref().unwrap().current().is_none(),
            "no card"
        );
        assert_eq!(env.launches.load(std::sync::atomic::Ordering::SeqCst), 0);
        // The same offer from the anonymous caller is taken, and the card says through what.
        let r = mission_call(&host, offer_params(project_cwd()));
        assert_eq!(r["result"]["state"], "awaitingApproval");
        let seed = host.missions.as_ref().unwrap().seed_of(id).unwrap();
        assert_eq!(seed.via, crate::mission::desk::Requester::AnonymousPipe);
    }

    #[test]
    fn missions_without_a_desk_are_disabled() {
        let r = mission_call(&host(), offer_params(project_cwd()));
        assert_eq!(r["error"]["code"], "MISSION_DISABLED");
    }

    #[test]
    fn malformed_requests_get_id_minus_one() {
        for line in [
            "not json",
            "[]",
            "null",
            r#"{"method":"version"}"#,
            r#"{"id":"1","method":"version"}"#,
            r#"{"id":1}"#,
            r#"{"id":1,"method":5}"#,
        ] {
            assert_eq!(
                call(line),
                json!({ "id": -1, "error": { "code": "INVALID_INPUT", "message": "malformed request" } }),
                "{line}"
            );
        }
    }
}
