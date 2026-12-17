//! The params of the three pipe verbs (Hameau `docs/spec/missions.md`, *Hameau and Francois*).
//!
//! Strict: an unknown param, a missing one, a wrong type or a value out of bounds is
//! `INVALID_INPUT`. In particular no mode, model, account, profile, prompt, branch or base can
//! ride an offer — the struct has no field for them and refuses any it does not know.

use crate::ipc::{AppError, ErrorCode};
use crate::session::AgentRuntime;
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

pub(crate) const TTL_MIN_MS: u64 = 1_000;
pub(crate) const TTL_MAX_MS: u64 = 600_000;
pub(crate) const WAIT_DEFAULT_MS: u64 = 110_000;
pub(crate) const WAIT_MIN_MS: u64 = 1_000;
pub(crate) const WAIT_MAX_MS: u64 = 540_000;
/// A `cwd` longer than this is not a path Hameau resolved.
const CWD_MAX: usize = 4_096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OfferWire {
    offer_id: String,
    ticket: String,
    provider: String,
    cwd: String,
    ttl_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WaitWire {
    offer_id: String,
    #[serde(default)]
    timeout_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CancelWire {
    offer_id: String,
}

/// A validated `mission.offer`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OfferParams {
    pub offer_id: String,
    pub ticket: String,
    /// The wire name (`claude`, `codex`, `grok`).
    pub provider: String,
    pub tool: AgentRuntime,
    pub cwd: String,
    pub ttl_ms: u64,
}

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}

fn from<T: for<'de> Deserialize<'de>>(params: Value) -> Result<T, AppError> {
    if !params.is_object() {
        return Err(invalid("invalid params"));
    }
    serde_json::from_value(params).map_err(|_| invalid("invalid params"))
}

/// A UUID v4 in its canonical lowercase hyphenated form.
pub(crate) fn valid_offer_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id)
        .map(|u| u.get_version_num() == 4 && u.hyphenated().to_string() == id)
        .unwrap_or(false)
}

/// The three tools a mission may name, and the runtime each one is.
pub(crate) fn tool_of(provider: &str) -> Option<AgentRuntime> {
    crate::session::remote_origin::neutralize::runtime_for_mission_provider(provider)
}

pub(crate) fn offer(params: Value) -> Result<OfferParams, AppError> {
    let w: OfferWire = from(params)?;
    if !valid_offer_id(&w.offer_id) {
        return Err(invalid("offerId is not a UUID v4"));
    }
    if !crate::session::remote_origin::launch::valid_ticket_key(&w.ticket) {
        return Err(invalid("ticket is not a mission ticket key"));
    }
    let tool = tool_of(&w.provider).ok_or_else(|| invalid("unknown provider"))?;
    if w.cwd.is_empty()
        || w.cwd.len() > CWD_MAX
        || w.cwd.contains('\0')
        || !Path::new(&w.cwd).is_absolute()
    {
        return Err(invalid("cwd is not an absolute path"));
    }
    if !(TTL_MIN_MS..=TTL_MAX_MS).contains(&w.ttl_ms) {
        return Err(invalid("ttlMs out of bounds"));
    }
    Ok(OfferParams {
        offer_id: w.offer_id,
        ticket: w.ticket,
        provider: w.provider,
        tool,
        cwd: w.cwd,
        ttl_ms: w.ttl_ms,
    })
}

/// `(offerId, timeout)`; the timeout defaults to 110 s and is clamped to 1 s … 540 s.
pub(crate) fn wait(params: Value) -> Result<(String, u64), AppError> {
    let w: WaitWire = from(params)?;
    if !valid_offer_id(&w.offer_id) {
        return Err(invalid("offerId is not a UUID v4"));
    }
    let t = w
        .timeout_ms
        .unwrap_or(WAIT_DEFAULT_MS)
        .clamp(WAIT_MIN_MS, WAIT_MAX_MS);
    Ok((w.offer_id, t))
}

pub(crate) fn cancel(params: Value) -> Result<String, AppError> {
    let w: CancelWire = from(params)?;
    if !valid_offer_id(&w.offer_id) {
        return Err(invalid("offerId is not a UUID v4"));
    }
    Ok(w.offer_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) const ID: &str = "8f14e45f-ceea-467a-a866-051f0dd1c2a9";

    fn cwd() -> &'static str {
        if cfg!(windows) {
            "E:\\dev\\client-x"
        } else {
            "/dev/client-x"
        }
    }

    fn good() -> Value {
        json!({ "offerId": ID, "ticket": "DEMO-137", "provider": "claude", "cwd": cwd(), "ttlMs": 598000 })
    }

    fn with(key: &str, v: Value) -> Value {
        let mut g = good();
        g[key] = v;
        g
    }

    fn code(r: Result<OfferParams, AppError>) -> ErrorCode {
        r.unwrap_err().code
    }

    #[test]
    fn the_contract_example_is_accepted() {
        let p = offer(good()).unwrap();
        assert_eq!(p.offer_id, ID);
        assert_eq!(p.tool, AgentRuntime::ClaudeCode);
        assert_eq!(p.ttl_ms, 598_000);
    }

    #[test]
    fn any_extra_field_is_refused_mode_and_prompt_included() {
        for extra in [
            "mode",
            "permissionMode",
            "prompt",
            "brief",
            "model",
            "account",
            "accountId",
            "profile",
            "branch",
            "base",
            "systemPrompt",
            "extraArgs",
            "env",
            "folder",
            "whatever",
        ] {
            let r = offer(with(extra, json!("bypassPermissions")));
            assert_eq!(code(r), ErrorCode::InvalidInput, "{extra}");
        }
    }

    #[test]
    fn every_field_is_required() {
        for k in ["offerId", "ticket", "provider", "cwd", "ttlMs"] {
            let mut g = good();
            g.as_object_mut().unwrap().remove(k);
            assert_eq!(code(offer(g)), ErrorCode::InvalidInput, "{k}");
        }
        assert_eq!(code(offer(Value::Null)), ErrorCode::InvalidInput);
        assert_eq!(code(offer(json!([]))), ErrorCode::InvalidInput);
    }

    #[test]
    fn values_out_of_shape_are_refused() {
        for (k, v) in [
            ("offerId", json!("not-a-uuid")),
            ("offerId", json!("8F14E45F-CEEA-467A-A866-051F0DD1C2A9")),
            ("offerId", json!("8f14e45f-ceea-167a-a866-051f0dd1c2a9")),
            ("ticket", json!("demo-137")),
            ("ticket", json!("DEMO_X-1")),
            ("ticket", json!("DEMO-0")),
            ("provider", json!("gemini")),
            ("provider", json!("Claude")),
            ("cwd", json!("relative\\path")),
            ("cwd", json!("")),
            ("ttlMs", json!(999)),
            ("ttlMs", json!(600_001)),
            ("ttlMs", json!(-5)),
            ("ttlMs", json!(1000.5)),
            ("ttlMs", json!("1000")),
            ("ticket", json!(137)),
        ] {
            assert_eq!(
                code(offer(with(k, v.clone()))),
                ErrorCode::InvalidInput,
                "{k}={v}"
            );
        }
    }

    #[test]
    fn the_three_tools_map_to_their_runtimes() {
        assert_eq!(tool_of("codex"), Some(AgentRuntime::Codex));
        assert_eq!(tool_of("grok"), Some(AgentRuntime::Grok));
        assert_eq!(tool_of("claude"), Some(AgentRuntime::ClaudeCode));
        for other in ["openai", "gemini", "francois", "pi", "claude-code", ""] {
            assert_eq!(tool_of(other), None, "{other}");
        }
    }

    #[test]
    fn wait_defaults_and_clamps_and_cancel_is_strict() {
        assert_eq!(wait(json!({ "offerId": ID })).unwrap().1, 110_000);
        assert_eq!(
            wait(json!({ "offerId": ID, "timeoutMs": 5 })).unwrap().1,
            1_000
        );
        assert_eq!(
            wait(json!({ "offerId": ID, "timeoutMs": 9_999_999 }))
                .unwrap()
                .1,
            540_000
        );
        assert!(wait(json!({ "offerId": ID, "x": 1 })).is_err());
        assert!(wait(json!({})).is_err());
        assert_eq!(cancel(json!({ "offerId": ID })).unwrap(), ID);
        assert!(cancel(json!({ "offerId": ID, "reason": "x" })).is_err());
    }
}
