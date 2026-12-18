//! The offer desk: every offer Francois holds, its state, and the only transitions it allows.
//!
//! Pure over [`MissionEnv`] (clock, settings, projects, plan resolution, launch), so the rules
//! are tested without a window, a repository or Jira. The rules:
//! * an offer **launches nothing**: only [`Desk::accept`] (the card's Start, a Tauri command —
//!   never a pipe verb) moves it to `accepted`, and only an accepted offer is launched;
//! * at most one offer is open (`awaitingApproval` or `accepted`) at a time (`MISSION_BUSY`);
//! * an offer still waiting at its expiry becomes `expired`, and an expired offer cannot be
//!   accepted;
//! * Start is taken only with the fingerprint of the card the person saw, after the card has
//!   been ready for [`START_DELAY_MS`];
//! * states only move forward; final ones are kept [`RETAIN_MS`], then forgotten.

use super::params::OfferParams;
use crate::ipc::{AppError, ErrorCode};
use crate::session::AgentRuntime;
use serde::Serialize;
use serde_json::{json, Value};
use std::any::Any;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Start works only once the card has been visible this long (spec *The card*).
pub(crate) const START_DELAY_MS: u64 = 2_000;
/// Francois keeps a final offer's state at least 24 hours (spec `mission.wait`).
pub(crate) const RETAIN_MS: u64 = 24 * 60 * 60 * 1_000;
/// A waiting `mission.wait` re-checks the clock this often, so an expiry is seen without a signal.
const BACKSTOP: Duration = Duration::from_millis(500);

/// `MissionOfferState` (spec `mission.wait`).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OfferState {
    AwaitingApproval,
    Declined,
    Expired,
    Cancelled,
    Accepted,
    Started,
    Finished,
    Failed,
}

impl OfferState {
    pub(crate) fn is_final(self) -> bool {
        matches!(
            self,
            Self::Declined | Self::Expired | Self::Cancelled | Self::Finished | Self::Failed
        )
    }
    fn is_open(self) -> bool {
        matches!(self, Self::AwaitingApproval | Self::Accepted)
    }
}

/// The `code` of a `failed` offer — only the spec's.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FailCode {
    Changed,
    Worktree,
    Launch,
    Unsupported,
    Francois,
}

/// What the offer names, validated, with the project its `cwd` selected.
#[derive(Clone, Debug)]
pub(crate) struct OfferSeed {
    pub offer_id: String,
    pub ticket: String,
    pub provider: String,
    pub tool: AgentRuntime,
    pub project_id: String,
}

/// The card, ready: what the person sees, the fingerprint of the plan it was built from, and
/// what the launch needs (opaque here).
#[derive(Clone)]
pub(crate) struct Prepared {
    pub fingerprint: String,
    pub card: Value,
    pub launch: Arc<dyn Any + Send + Sync>,
}

/// How far a started session got — `finished` is decided from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionPhase {
    Gone,
    Busy,
    Settled,
}

/// The machine around the desk.
pub(crate) trait MissionEnv: Send + Sync {
    fn now_ms(&self) -> u64;
    /// Missions are on in this Francois (local setting, off by default).
    fn enabled(&self) -> bool;
    /// The id of the project whose root is exactly `cwd`.
    fn project_at(&self, cwd: &str) -> Option<String>;
    /// The tool can run a mission here (proven on this OS, an account of it exists).
    fn provider_ready(&self, tool: AgentRuntime, project_id: &str) -> Result<(), AppError>;
    /// Resolve the plan and read the ticket. `Err` is a reason shown on the card only.
    fn prepare(&self, offer: &OfferSeed) -> Result<Prepared, String>;
    /// Resolve the plan again, refuse any difference, launch. The session id, or the wire code
    /// and a message for the person at the machine (never sent to Hameau).
    fn launch(&self, offer: &OfferSeed, prepared: &Prepared) -> Result<String, (FailCode, String)>;
    fn session_phase(&self, session_id: &str) -> SessionPhase;
    /// Something on the desk changed (the card follows).
    fn changed(&self);
}

#[derive(Clone)]
enum Card {
    Preparing,
    Ready { prepared: Prepared, ready_at: u64 },
    Blocked { reason: String },
}

struct Offer {
    seed: OfferSeed,
    state: OfferState,
    code: Option<FailCode>,
    session_id: Option<String>,
    /// The started session was seen running, so a settled one has finished its turn.
    seen_busy: bool,
    received_at: u64,
    expires_at: u64,
    final_at: Option<u64>,
    card: Card,
    /// Why the launch failed, for the card only — never on the pipe.
    local_error: Option<String>,
    /// The person closed the card after Start (its outcome was seen).
    dismissed: bool,
}

#[derive(Default)]
struct Inner {
    offers: Vec<Offer>,
    generation: u64,
}

pub(crate) struct Desk {
    env: Arc<dyn MissionEnv>,
    inner: Mutex<Inner>,
    signal: Condvar,
}

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}

fn not_found() -> AppError {
    AppError::new(ErrorCode::MissionNotFound, "no such mission offer")
}

fn result(o: &Offer) -> Value {
    let mut v = json!({ "offerId": o.seed.offer_id, "state": o.state });
    if let Some(code) = o.code {
        v["code"] = json!(code);
    }
    if let Some(id) = &o.session_id {
        v["sessionId"] = json!(id);
    }
    v
}

impl Desk {
    pub(crate) fn new(env: Arc<dyn MissionEnv>) -> Self {
        Self {
            env,
            inner: Mutex::new(Inner::default()),
            signal: Condvar::new(),
        }
    }

    /// Missions are on here and would take an offer (what `version` announces).
    pub(crate) fn enabled(&self) -> bool {
        self.env.enabled()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn bump(&self, inner: &mut Inner) {
        inner.generation += 1;
        self.signal.notify_all();
    }

    fn set(o: &mut Offer, state: OfferState, now: u64) {
        o.state = state;
        if state.is_final() {
            o.final_at = Some(now);
        }
    }

    /// Expiry, `finished`, and forgetting old final offers. Returns whether anything changed.
    pub(crate) fn tick(&self) -> bool {
        let now = self.env.now_ms();
        let started: Vec<String> = self
            .lock()
            .offers
            .iter()
            .filter(|o| o.state == OfferState::Started)
            .filter_map(|o| o.session_id.clone())
            .collect();
        // Asked outside the lock: the engine has locks of its own.
        let phases: Vec<(String, SessionPhase)> = started
            .into_iter()
            .map(|id| {
                let p = self.env.session_phase(&id);
                (id, p)
            })
            .collect();
        let mut inner = self.lock();
        let mut changed = false;
        for o in inner.offers.iter_mut() {
            if o.state == OfferState::AwaitingApproval && now >= o.expires_at {
                Self::set(o, OfferState::Expired, now);
                changed = true;
            }
            if o.state == OfferState::Started {
                let phase = o
                    .session_id
                    .as_ref()
                    .and_then(|id| phases.iter().find(|(i, _)| i == id))
                    .map(|(_, p)| *p);
                match phase {
                    Some(SessionPhase::Busy) => o.seen_busy = true,
                    Some(SessionPhase::Gone) => {
                        Self::set(o, OfferState::Finished, now);
                        changed = true;
                    }
                    Some(SessionPhase::Settled) if o.seen_busy => {
                        Self::set(o, OfferState::Finished, now);
                        changed = true;
                    }
                    _ => {}
                }
            }
        }
        let before = inner.offers.len();
        inner
            .offers
            .retain(|o| o.final_at.is_none_or(|t| now.saturating_sub(t) < RETAIN_MS));
        changed |= inner.offers.len() != before;
        if changed {
            self.bump(&mut inner);
        }
        drop(inner);
        if changed {
            self.env.changed();
        }
        changed
    }

    /// `mission.offer`: checks, then one offer waiting for the person. Launches nothing.
    pub(crate) fn offer(&self, p: OfferParams) -> Result<Value, AppError> {
        self.tick();
        if !self.env.enabled() {
            return Err(AppError::new(
                ErrorCode::MissionDisabled,
                "missions are off in this Francois",
            ));
        }
        let project_id = self.env.project_at(&p.cwd).ok_or_else(|| {
            AppError::new(
                ErrorCode::MissionUnknownProject,
                "this folder is not a Francois project",
            )
        })?;
        self.env
            .provider_ready(p.tool, &project_id)
            .map_err(|e| AppError::new(ErrorCode::MissionProviderUnavailable, e.message))?;
        let now = self.env.now_ms();
        let mut inner = self.lock();
        if inner.offers.iter().any(|o| o.seed.offer_id == p.offer_id) {
            return Err(invalid("offerId already used"));
        }
        if inner.offers.iter().any(|o| o.state.is_open()) {
            return Err(AppError::new(
                ErrorCode::MissionBusy,
                "another mission offer is open",
            ));
        }
        let offer = Offer {
            seed: OfferSeed {
                offer_id: p.offer_id,
                ticket: p.ticket,
                provider: p.provider,
                tool: p.tool,
                project_id,
            },
            state: OfferState::AwaitingApproval,
            code: None,
            session_id: None,
            seen_busy: false,
            received_at: now,
            expires_at: now + p.ttl_ms,
            final_at: None,
            card: Card::Preparing,
            local_error: None,
            dismissed: false,
        };
        let r = result(&offer);
        inner.offers.push(offer);
        self.bump(&mut inner);
        drop(inner);
        self.env.changed();
        Ok(r)
    }

    /// Build the card of a waiting offer (slow: git, Jira). The caller runs it off the pipe.
    pub(crate) fn prepare(&self, offer_id: &str) {
        let Some(seed) = self
            .lock()
            .offers
            .iter()
            .find(|o| o.seed.offer_id == offer_id && o.state == OfferState::AwaitingApproval)
            .map(|o| o.seed.clone())
        else {
            return;
        };
        let card = match self.env.prepare(&seed) {
            Ok(prepared) => Card::Ready {
                prepared,
                ready_at: self.env.now_ms(),
            },
            Err(reason) => Card::Blocked { reason },
        };
        let mut inner = self.lock();
        if let Some(o) = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id && o.state == OfferState::AwaitingApproval)
        {
            o.card = card;
            self.bump(&mut inner);
            drop(inner);
            self.env.changed();
        }
    }

    /// `mission.wait`: until the state moves from what it is now, or `timeout`. A final state
    /// answers at once.
    pub(crate) fn wait(&self, offer_id: &str, timeout: Duration) -> Result<Value, AppError> {
        let deadline = std::time::Instant::now() + timeout;
        let mut first: Option<OfferState> = None;
        loop {
            self.tick();
            let inner = self.lock();
            let o = inner
                .offers
                .iter()
                .find(|o| o.seed.offer_id == offer_id)
                .ok_or_else(not_found)?;
            let seen = *first.get_or_insert(o.state);
            if o.state != seen || o.state.is_final() {
                let mut r = result(o);
                r["timedOut"] = json!(false);
                return Ok(r);
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                let mut r = result(o);
                r["timedOut"] = json!(true);
                return Ok(r);
            }
            let _ = self
                .signal
                .wait_timeout(inner, left.min(BACKSTOP))
                .unwrap_or_else(|p| p.into_inner());
        }
    }

    /// `mission.cancel`: a waiting offer becomes `cancelled`; any other answers its state.
    pub(crate) fn cancel(&self, offer_id: &str) -> Result<Value, AppError> {
        self.tick();
        let now = self.env.now_ms();
        let mut inner = self.lock();
        let o = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id)
            .ok_or_else(not_found)?;
        let changed = o.state == OfferState::AwaitingApproval;
        if changed {
            Self::set(o, OfferState::Cancelled, now);
        }
        let r = result(o);
        if changed {
            self.bump(&mut inner);
            drop(inner);
            self.env.changed();
        }
        Ok(r)
    }

    /// The card: the offer waiting for the person, else the last one they started until they
    /// close it (so a launch that fails is seen where Start was clicked). The frontend's only read.
    pub(crate) fn current(&self) -> Option<Value> {
        self.tick();
        let inner = self.lock();
        let started = |o: &&Offer| {
            !o.dismissed
                && matches!(
                    o.state,
                    OfferState::Accepted
                        | OfferState::Started
                        | OfferState::Finished
                        | OfferState::Failed
                )
        };
        let o = inner
            .offers
            .iter()
            .find(|o| o.state == OfferState::AwaitingApproval)
            .or_else(|| inner.offers.iter().rev().find(started))?;
        let mut v = json!({
            "offerId": o.seed.offer_id,
            "ticket": o.seed.ticket,
            "receivedAt": o.received_at,
            "expiresAt": o.expires_at,
        });
        match o.state {
            OfferState::AwaitingApproval => {}
            OfferState::Accepted => {
                v["status"] = json!("starting");
                return Some(v);
            }
            OfferState::Started | OfferState::Finished => {
                v["status"] = json!("started");
                v["sessionId"] = json!(o.session_id);
                return Some(v);
            }
            _ => {
                v["status"] = json!("failed");
                v["code"] = json!(o.code);
                v["reason"] = json!(o.local_error.clone().unwrap_or_default());
                return Some(v);
            }
        }
        match &o.card {
            Card::Preparing => v["status"] = json!("preparing"),
            Card::Blocked { reason } => {
                v["status"] = json!("blocked");
                v["reason"] = json!(reason);
            }
            Card::Ready { prepared, ready_at } => {
                v["status"] = json!("ready");
                v["startableAt"] = json!(ready_at + START_DELAY_MS);
                v["fingerprint"] = json!(prepared.fingerprint);
                v["card"] = prepared.card.clone();
            }
        }
        Some(v)
    }

    /// Close the card of an offer the person started (its outcome seen). A waiting offer is
    /// answered with Refuse, never dismissed.
    pub(crate) fn dismiss(&self, offer_id: &str) -> Result<(), AppError> {
        let mut inner = self.lock();
        let o = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id)
            .ok_or_else(not_found)?;
        if o.state == OfferState::AwaitingApproval {
            return Err(invalid("this mission offer is waiting for an answer"));
        }
        o.dismissed = true;
        self.bump(&mut inner);
        drop(inner);
        self.env.changed();
        Ok(())
    }

    /// The card's Start. Takes the fingerprint of the card the person saw; anything but a ready,
    /// unexpired card shown long enough, with that fingerprint, is refused. Launches nothing:
    /// the caller runs [`Desk::launch`] next.
    pub(crate) fn accept(&self, offer_id: &str, fingerprint: &str) -> Result<(), AppError> {
        self.tick();
        let now = self.env.now_ms();
        let mut inner = self.lock();
        let o = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id)
            .ok_or_else(not_found)?;
        if o.state != OfferState::AwaitingApproval || now >= o.expires_at {
            return Err(invalid("this mission offer is no longer waiting"));
        }
        let Card::Ready { prepared, ready_at } = &o.card else {
            return Err(invalid("this mission offer cannot be started"));
        };
        if now < ready_at + START_DELAY_MS {
            return Err(invalid("the card has not been shown long enough"));
        }
        if prepared.fingerprint != fingerprint {
            return Err(invalid("this is not the card that was shown"));
        }
        Self::set(o, OfferState::Accepted, now);
        self.bump(&mut inner);
        drop(inner);
        self.env.changed();
        Ok(())
    }

    /// The card's Refuse.
    pub(crate) fn decline(&self, offer_id: &str) -> Result<(), AppError> {
        self.tick();
        let now = self.env.now_ms();
        let mut inner = self.lock();
        let o = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id)
            .ok_or_else(not_found)?;
        if o.state != OfferState::AwaitingApproval {
            return Err(invalid("this mission offer is no longer waiting"));
        }
        Self::set(o, OfferState::Declined, now);
        self.bump(&mut inner);
        drop(inner);
        self.env.changed();
        Ok(())
    }

    /// Launch an **accepted** offer: `started` with its session, or `failed` with a code.
    pub(crate) fn launch(&self, offer_id: &str) {
        let Some((seed, prepared)) = self.lock().offers.iter().find_map(|o| {
            match (
                &o.card,
                o.state == OfferState::Accepted && o.seed.offer_id == offer_id,
            ) {
                (Card::Ready { prepared, .. }, true) => Some((o.seed.clone(), prepared.clone())),
                _ => None,
            }
        }) else {
            return;
        };
        let outcome = self.env.launch(&seed, &prepared);
        let now = self.env.now_ms();
        let mut inner = self.lock();
        if let Some(o) = inner
            .offers
            .iter_mut()
            .find(|o| o.seed.offer_id == offer_id && o.state == OfferState::Accepted)
        {
            match outcome {
                Ok(session_id) => {
                    o.session_id = Some(session_id);
                    Self::set(o, OfferState::Started, now);
                }
                Err((code, message)) => {
                    o.code = Some(code);
                    o.local_error = Some(message);
                    Self::set(o, OfferState::Failed, now);
                }
            }
            self.bump(&mut inner);
            drop(inner);
            self.env.changed();
        }
    }
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
