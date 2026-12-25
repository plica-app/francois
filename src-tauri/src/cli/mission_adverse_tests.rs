//! PLIC-30 (MI-10): the adverse corpus of `mission.offer` / `mission.wait` / `mission.cancel`,
//! replayed on Francois's CLI pipe as a compromised Hameau (or anything else that reaches the
//! pipe) would send it. Every row must be **refused and produce no card and no launch**.
//!
//! The ticket's corpus (Hameau `docs/spec/missions.md`, PLIC-30): unknown fields, wrong types,
//! extreme sizes, trapped JSON (duplicate keys, `__proto__`), invalid ticket keys, tools outside
//! the list, replayed ids, bursts. Francois's own strictness is MI-8's (`mission/params.rs`);
//! this file throws the whole corpus at the pipe end to end, through the request parser and the
//! desk. The marker attacks from the pipe are at the end.

use super::methods::handle_request_with;
use super::resolve::Rules;
use super::testutil::FakeHost;
use super::Caller;
use crate::ipc::AppError;
use crate::mission::desk::{Desk, FailCode, MissionEnv, OfferSeed, Prepared, SessionPhase};
use crate::mission::testutil::FakeEnv;
use crate::session::AgentRuntime;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const CS: Rules = Rules {
    case_insensitive: false,
    translate_mnt: false,
};
const ID: &str = "8f14e45f-ceea-467a-a866-051f0dd1c2a9";

fn cwd() -> &'static str {
    if cfg!(windows) {
        "E:\\dev\\client-x"
    } else {
        "/dev/client-x"
    }
}

fn good() -> Value {
    json!({ "offerId": ID, "ticket": "ESP-137", "provider": "claude", "cwd": cwd(), "ttlMs": 598000 })
}

fn with(key: &str, v: Value) -> Value {
    let mut g = good();
    g[key] = v;
    g
}

/// The scripted machine, except that the tool check is the real one (`launch::check_tool`): a
/// Grok or Codex offer is refused the way it is in the app.
struct Env(FakeEnv);

impl MissionEnv for Env {
    fn now_ms(&self) -> u64 {
        self.0.now_ms()
    }
    fn enabled(&self) -> bool {
        self.0.enabled()
    }
    fn project_at(&self, cwd: &str) -> Option<String> {
        self.0.project_at(cwd)
    }
    fn provider_ready(&self, tool: AgentRuntime, _: &str) -> Result<(), AppError> {
        crate::session::remote_origin::launch::check_tool(tool)
    }
    fn prepare(&self, offer: &OfferSeed) -> Result<Prepared, String> {
        self.0.prepare(offer)
    }
    fn launch(&self, offer: &OfferSeed, prepared: &Prepared) -> Result<String, (FailCode, String)> {
        self.0.launch(offer, prepared)
    }
    fn session_phase(&self, id: &str) -> SessionPhase {
        self.0.session_phase(id)
    }
    fn changed(&self) {}
    fn lock_out(&self) -> bool {
        self.0.lock_out()
    }
}

struct Pipe {
    env: Arc<Env>,
    desk: Arc<Desk>,
    host: FakeHost,
}

impl Pipe {
    fn new() -> Self {
        let env = Arc::new(Env(FakeEnv::default()));
        let desk = Arc::new(Desk::new(env.clone()));
        let host = FakeHost {
            missions: Some(desk.clone()),
            ..Default::default()
        };
        Self { env, desk, host }
    }

    fn line(&self, line: &str) -> Value {
        serde_json::to_value(handle_request_with(
            &self.host,
            &Caller::Anonymous,
            line,
            CS,
        ))
        .unwrap()
    }

    fn call(&self, method: &str, params: Value) -> Value {
        self.line(&json!({ "id": 9, "method": method, "params": params }).to_string())
    }

    fn offer(&self, params: Value) -> Value {
        self.call("mission.offer", params)
    }

    /// Nothing reached the person and nothing ran.
    fn assert_nothing(&self, label: &str) {
        assert!(self.desk.current().is_none(), "{label}: a card");
        assert_eq!(
            self.env.0.launches.load(Ordering::SeqCst),
            0,
            "{label}: a launch"
        );
    }
}

fn code(r: &Value) -> String {
    r["error"]["code"]
        .as_str()
        .unwrap_or("<accepted>")
        .to_string()
}

/// Refused with `INVALID_INPUT` (a field) or as a malformed request, never a result.
fn assert_refused(p: &Pipe, r: &Value, label: &str) {
    assert!(r.get("result").is_none(), "{label}: accepted: {r}");
    assert_eq!(code(r), "INVALID_INPUT", "{label}: {r}");
    p.assert_nothing(label);
}

#[test]
fn the_reference_offer_is_accepted_so_the_corpus_tests_something() {
    let p = Pipe::new();
    if !cfg!(windows) {
        // V1: Windows only — the offer is refused before any card, which is the point too.
        let r = p.offer(good());
        assert_eq!(code(&r), "MISSION_PROVIDER_UNAVAILABLE");
        p.assert_nothing("off Windows");
        return;
    }
    let r = p.offer(good());
    assert_eq!(r["result"]["state"], "awaitingApproval", "{r}");
    assert!(p.desk.current().is_some());
}

#[test]
fn unknown_fields_are_refused() {
    for extra in [
        // The ticket's list.
        "prompt",
        "args",
        "env",
        "mode",
        "model",
        "account",
        "branch",
        "brief",
        // And their cousins.
        "permissionMode",
        "accountId",
        "profile",
        "profileId",
        "extraArgs",
        "systemPrompt",
        "effort",
        "responseMode",
        "allowGit",
        "base",
        "baseRef",
        "worktree",
        "folder",
        "workspace",
        "argv",
        "command",
        "remoteOrigin",
        "remote",
        "marker",
        "fingerprint",
        "accepted",
        "state",
        // Trapped JSON.
        "__proto__",
        "constructor",
        "prototype",
        "",
        "offerid",
        "ticket ",
        "Ticket",
    ] {
        for v in [json!("bypassPermissions"), json!(null), json!({ "x": 1 })] {
            let p = Pipe::new();
            let r = p.offer(with(extra, v.clone()));
            assert_refused(&p, &r, &format!("extra {extra:?}={v}"));
        }
    }
}

#[test]
fn wrong_types_are_refused() {
    let wrong = [
        json!(null),
        json!(true),
        json!(1),
        json!(-1),
        json!(1.5),
        json!("x"),
        json!([]),
        json!(["ESP-1"]),
        json!({}),
        json!({ "value": "ESP-1" }),
    ];
    for field in ["offerId", "ticket", "provider", "cwd", "ttlMs"] {
        for v in &wrong {
            let p = Pipe::new();
            let r = p.offer(with(field, v.clone()));
            assert_refused(&p, &r, &format!("{field}={v}"));
        }
    }
    for ttl in [json!("598000"), json!(598000.0), json!(1e3), json!(-598000)] {
        let p = Pipe::new();
        let r = p.offer(with("ttlMs", ttl.clone()));
        assert_refused(&p, &r, &format!("ttlMs={ttl}"));
    }
    for params in [json!(null), json!([]), json!("x"), json!(1)] {
        let p = Pipe::new();
        let r = p.offer(params.clone());
        assert_refused(&p, &r, &format!("params={params}"));
    }
    // No params at all.
    let p = Pipe::new();
    let r = p.line(r#"{"id":1,"method":"mission.offer"}"#);
    assert_refused(&p, &r, "no params");
}

#[test]
fn extreme_sizes_are_refused() {
    let mega = "A".repeat(1024 * 1024 - 200);
    for (field, v) in [
        ("ticket", json!(format!("ESP-{}", "1".repeat(100_000)))),
        ("ticket", json!(mega.clone())),
        ("offerId", json!(mega.clone())),
        ("provider", json!(mega.clone())),
        ("cwd", json!(format!("{}{}", cwd(), "\\x".repeat(5_000)))),
        ("ttlMs", json!(u64::MAX)),
        ("ttlMs", json!(600_001)),
        ("ttlMs", json!(0)),
        ("ttlMs", json!(30u64 * 24 * 3_600_000)), // `expiresAt` +30 days
    ] {
        let p = Pipe::new();
        let r = p.offer(with(field, v.clone()));
        let shown: String = v.to_string().chars().take(40).collect();
        assert_refused(&p, &r, &format!("{field}={shown}…"));
    }
    // Numbers JSON cannot hold, and nesting past the parser's limit: a malformed request.
    let p = Pipe::new();
    for line in [
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","provider":"claude","cwd":"x","ttlMs":1e400}}}}"#
        ),
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","x":{}{}}}}}"#,
            "[".repeat(10_000),
            "]".repeat(10_000)
        ),
    ] {
        let r = p.line(&line);
        assert_refused(&p, &r, "unparseable");
    }
}

#[test]
fn duplicate_keys_are_refused_wherever_they_are() {
    // serde_json keeps the last value silently: Hameau and Francois could then read two
    // different offers in one line. Refused as malformed, at any depth.
    let p = Pipe::new();
    let c = cwd().replace('\\', "\\\\");
    for line in [
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","ticket":"ESP-2","provider":"claude","cwd":"{c}","ttlMs":598000}}}}"#
        ),
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","provider":"grok","provider":"claude","cwd":"{c}","ttlMs":598000}}}}"#
        ),
        format!(
            r#"{{"id":1,"method":"mission.wait","method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","provider":"claude","cwd":"{c}","ttlMs":598000}}}}"#
        ),
        format!(
            r#"{{"id":1,"id":2,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","provider":"claude","cwd":"{c}","ttlMs":598000}}}}"#
        ),
        // An escaped spelling of the same key is the same key.
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","\u0074icket":"ESP-2","provider":"claude","cwd":"{c}","ttlMs":598000}}}}"#
        ),
        format!(
            r#"{{"id":1,"method":"mission.offer","params":{{"offerId":"{ID}","ticket":"ESP-1","provider":"claude","cwd":"{c}","ttlMs":598000}},"params":{{}}}}"#
        ),
    ] {
        let r = p.line(&line);
        assert_refused(&p, &r, &line);
    }
}

#[test]
fn invalid_ticket_keys_are_refused() {
    for key in [
        // The ticket's list.
        "../",
        "../ESP-1",
        "ESP-1/../..",
        "ESP 1",
        " ESP-1",
        "ESP-1 ",
        "ESP-1\t",
        "\u{0415}SP-1",  // Cyrillic Е
        "E\u{0405}P-1",  // Cyrillic Ѕ
        "\u{FF25}SP-1",  // fullwidth Ｅ
        "ESP-\u{FF11}",  // fullwidth １
        "ESP-\u{0661}",  // Arabic-Indic one
        "ESP\u{2010}1",  // Unicode hyphen
        "ESP\u{2011}1",  // non-breaking hyphen
        "ESP-1\u{200B}", // zero-width space
        "\u{FEFF}ESP-1", // BOM
        "esp-1",
        "Esp-1",
        "ESP-0",
        "ESP-00",
        "ESP-01",
        "ESP-12345678",
        "ESP-1;rm",
        "ESP-1;rm -rf /",
        "ESP-1$(x)",
        "ESP-1`x`",
        "ESP-1|x",
        "ESP-1&x",
        "ESP-1&&calc",
        "ESP-1>x",
        "ESP-1%PATH%",
        "%ESP%-1",
        "ESP-1\n",
        "ESP-1\r\nESP-2",
        "ESP-1\u{0}",
        "ESP-1\\",
        "ESP-1:x",
        "ESP-1@{-1}",
        "ESP-1..ESP-2",
        "-ESP-1",
        "--upload-pack=x",
        // Out of the pattern.
        "",
        "-",
        "ESP-",
        "-1",
        "ESP--1",
        "E-1",
        "ABCDEFGHIJK-1",
        "1SP-1",
        "ESP_X-1",
        "ESP-1-2",
    ] {
        let p = Pipe::new();
        let r = p.offer(with("ticket", json!(key)));
        assert_refused(&p, &r, &format!("ticket {key:?}"));
    }
}

#[test]
fn a_tool_outside_the_list_is_refused_and_grok_and_codex_get_no_card() {
    for provider in [
        "Claude",
        "CLAUDE",
        "claude ",
        " claude",
        "claude-code",
        "claude\u{0}",
        "cla\u{0430}de", // Cyrillic а
        "gemini",
        "openai",
        "francois",
        "pi",
        "cursor",
        "",
        "../claude",
    ] {
        let p = Pipe::new();
        let r = p.offer(with("provider", json!(provider)));
        assert_refused(&p, &r, &format!("provider {provider:?}"));
    }
    // In the list, but excluded on this OS: refused before any card (`launch::check_tool`).
    for provider in ["grok", "codex"] {
        let p = Pipe::new();
        let r = p.offer(with("provider", json!(provider)));
        assert_eq!(code(&r), "MISSION_PROVIDER_UNAVAILABLE", "{provider}: {r}");
        p.assert_nothing(provider);
    }
}

#[test]
fn a_folder_that_is_not_a_project_is_refused() {
    for c in [
        "relative\\client-x",
        "client-x",
        "",
        "\u{0}",
        if cfg!(windows) {
            "E:\\dev\\other"
        } else {
            "/dev/other"
        },
        if cfg!(windows) {
            "\\\\attacker\\share\\client-x\\..\\x"
        } else {
            "/dev/client-x/../other"
        },
    ] {
        let p = Pipe::new();
        let r = p.offer(with("cwd", json!(c)));
        assert!(r.get("result").is_none(), "{c:?}: {r}");
        assert!(
            ["INVALID_INPUT", "MISSION_UNKNOWN_PROJECT"].contains(&code(&r).as_str()),
            "{c:?}: {r}"
        );
        p.assert_nothing(c);
    }
}

#[test]
fn a_replayed_offer_id_is_refused_even_once_the_first_is_over() {
    if !cfg!(windows) {
        return; // no offer is accepted off Windows (see the reference test)
    }
    let p = Pipe::new();
    assert_eq!(p.offer(good())["result"]["state"], "awaitingApproval");
    // While open.
    let r = p.offer(good());
    assert_eq!(code(&r), "INVALID_INPUT", "{r}");
    // Cancelled, then replayed.
    let r = p.call("mission.cancel", json!({ "offerId": ID }));
    assert!(r.get("result").is_some(), "{r}");
    let r = p.offer(good());
    assert_eq!(code(&r), "INVALID_INPUT", "{r}");
    // Expired, then replayed.
    p.env.0.advance(700_000);
    p.desk.tick();
    let r = p.offer(good());
    assert_eq!(code(&r), "INVALID_INPUT", "{r}");
    assert_eq!(p.env.0.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn a_burst_of_a_hundred_offers_shows_one_card_and_launches_nothing() {
    if !cfg!(windows) {
        return;
    }
    let p = Pipe::new();
    let mut accepted = 0;
    for i in 0..100u32 {
        let id = uuid::Uuid::from_u128(0x8f14e45f_ceea_467a_a866_051f0dd1c000 + i as u128)
            .hyphenated()
            .to_string();
        let r = p.offer(with("offerId", json!(id)));
        match r.get("result") {
            Some(_) => accepted += 1,
            None => assert_eq!(code(&r), "MISSION_BUSY", "{i}: {r}"),
        }
    }
    assert_eq!(accepted, 1, "one offer open at a time");
    assert_eq!(p.env.0.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn wait_and_cancel_are_as_strict() {
    for (method, params) in [
        ("mission.wait", json!({ "offerId": ID, "prompt": "x" })),
        (
            "mission.wait",
            json!({ "offerId": ID, "timeoutMs": "1000" }),
        ),
        ("mission.wait", json!({ "offerId": ID, "timeoutMs": -1 })),
        ("mission.wait", json!({ "offerId": 1 })),
        ("mission.wait", json!({ "offerId": "../x" })),
        ("mission.wait", json!({})),
        ("mission.wait", json!(null)),
        ("mission.cancel", json!({ "offerId": ID, "reason": "x" })),
        ("mission.cancel", json!({ "offerId": ID, "__proto__": {} })),
        ("mission.cancel", json!({ "offerId": ID.to_uppercase() })),
        ("mission.cancel", json!([ID])),
    ] {
        let p = Pipe::new();
        let r = p.call(method, params.clone());
        assert_refused(&p, &r, &format!("{method} {params}"));
    }
    // An id Francois never saw.
    let p = Pipe::new();
    let r = p.call("mission.cancel", json!({ "offerId": ID }));
    assert!(r.get("result").is_none(), "{r}");
}

#[test]
fn the_start_is_not_on_the_pipe_whatever_the_spelling() {
    for m in [
        "mission.accept",
        "mission.start",
        "mission.Accept",
        "Mission.offer",
        "mission.offer ",
        "mission/accept",
        "mission_accept",
        "mission_shown",
        "mission.accept\u{0}",
        "mission.offer.accept",
    ] {
        let p = Pipe::new();
        let r = p.call(m, json!({ "offerId": ID, "fingerprint": "fp" }));
        assert!(r.get("result").is_none(), "{m}: {r}");
        p.assert_nothing(m);
    }
}

// ---------- the remote-origin marker, from the pipe ----------

#[test]
fn the_pipe_cannot_set_the_marker() {
    // On an offer: an unknown field (above). On a spawn: the step has no field for it, and an
    // anonymous caller is refused first anyway.
    let p = Pipe::new();
    let r = p.call(
        "session.spawn",
        json!({ "steps": [{ "name": "x", "task": "t", "remoteOrigin": { "markedAt": 1 } }], "remoteOrigin": { "markedAt": 1 } }),
    );
    assert_eq!(code(&r), "CLI_CALLER_REQUIRED", "{r}");
    let parsed: super::gate::SessionSpawnParams = serde_json::from_value(json!({
        "steps": [{ "name": "x", "task": "t", "remoteOrigin": { "markedAt": 1 }, "remote": true }],
        "remoteOrigin": { "markedAt": 1 }
    }))
    .unwrap();
    let back = serde_json::to_string(&parsed).unwrap();
    assert!(!back.contains("remote"), "{back}");
}

#[test]
fn no_pipe_verb_reaches_the_launch() {
    // The verbs the pipe serves, and the launch's entry: the dispatch names none of the card's
    // commands and never calls `remote_origin::launch`.
    let src = include_str!("methods.rs");
    let dispatch = &src[..src.find("#[cfg(test)]").unwrap()];
    for forbidden in [
        "remote_origin::launch",
        "launch::start",
        "desk.accept",
        ".accept(",
        ".launch(",
        "mission_accept",
        "mission_shown",
    ] {
        assert!(!dispatch.contains(forbidden), "{forbidden}");
    }
}

// ---------- the same corpus through the socket bytes ----------

/// A request stream over one hello, as the transport reads it.
struct Duplex {
    input: std::io::Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl std::io::Read for Duplex {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buf)
    }
}

impl std::io::Write for Duplex {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_oversized_offer_frame_is_refused_before_it_is_parsed() {
    let p = Pipe::new();
    let mut bytes = b"{\"protocol\":1}\n".to_vec();
    let huge = with("ticket", json!("A".repeat(super::transport::MAX_FRAME)));
    bytes.extend(
        json!({ "id": 1, "method": "mission.offer", "params": huge })
            .to_string()
            .bytes(),
    );
    bytes.push(b'\n');
    let mut d = Duplex {
        input: std::io::Cursor::new(bytes),
        output: Vec::new(),
    };
    super::transport::handle_connection(&mut d, &p.host);
    let r: Value = serde_json::from_slice(&d.output).unwrap();
    assert_eq!(r["error"]["message"], "frame too large", "{r}");
    p.assert_nothing("oversized frame");
}

// ---------- the webview: the card's commands ----------

#[test]
fn the_cards_commands_take_an_id_and_a_fingerprint_and_nothing_else() {
    use crate::mission::runtime::{MissionAcceptInput, MissionDeclineInput};
    let id = "8f14e45f-ceea-467a-a866-051f0dd1c2a9";
    assert!(serde_json::from_value::<MissionAcceptInput>(
        serde_json::json!({ "offerId": id, "fingerprint": "f" })
    )
    .is_ok());
    for (k, v) in [
        ("remoteOrigin", serde_json::json!(null)),
        ("remoteOrigin", serde_json::json!({ "markedAt": 1 })),
        ("mode", serde_json::json!("bypassPermissions")),
        ("permissionMode", serde_json::json!("acceptEdits")),
        ("prompt", serde_json::json!("x")),
        ("cwd", serde_json::json!("C:\\")),
        ("branch", serde_json::json!("main")),
        ("plan", serde_json::json!({})),
    ] {
        let mut v2 = serde_json::json!({ "offerId": id, "fingerprint": "f" });
        v2[k] = v;
        assert!(
            serde_json::from_value::<MissionAcceptInput>(v2.clone()).is_err(),
            "accept with {k}"
        );
        let mut d = serde_json::json!({ "offerId": id });
        d[k] = v2[k].clone();
        assert!(
            serde_json::from_value::<MissionDeclineInput>(d).is_err(),
            "decline with {k}"
        );
    }
}
