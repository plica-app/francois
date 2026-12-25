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
//!   been **visible** for [`START_DELAY_MS`] — the webview reports when it is shown and hidden
//!   ([`Desk::shown`], PLIC-31 F7); hidden again, the delay starts over;
//! * states only move forward; final ones are kept [`RETAIN_MS`], then forgotten;
//! * PLIC-31 (M2): at most [`Limits::cards_per_hour`] cards in a rolling hour (`MISSION_BUSY`),
//!   and [`Limits::refusals_before_lockout`] refusals in a row (Refuse, or a card left to expire)
//!   turn missions off, on disk when it can be written, in memory otherwise.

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
/// The window of [`Limits::cards_per_hour`].
const HOUR_MS: u64 = 60 * 60 * 1_000;

/// Local caps (spec *Local caps and lockout*). **The one place their values are named**: the
/// defaults are the spec's (N = 6, K = 3), and a local setting may only lower them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// Cards shown per rolling hour, whole machine (N).
    pub cards_per_hour: u32,
    /// The person's refusals in a row — Refuse clicked, the card left to expire, or a card the
    /// person had on screen cancelled — before missions are turned off (K). A started session
    /// resets the count; `busy`, a capped offer and the cancel of a card never shown do not.
    pub refusals_before_lockout: u32,
}

impl Limits {
    pub(crate) const DEFAULT: Limits = Limits {
        cards_per_hour: 6,
        refusals_before_lockout: 3,
    };

    /// The defaults, lowered by the local setting where it asks for less. Never raised; a
    /// lockout needs at least one refusal.
    pub(crate) fn lowered(cards: Option<u32>, refusals: Option<u32>) -> Limits {
        let d = Self::DEFAULT;
        Limits {
            cards_per_hour: cards.map_or(d.cards_per_hour, |c| c.min(d.cards_per_hour)),
            refusals_before_lockout: refusals.map_or(d.refusals_before_lockout, |r| {
                r.clamp(1, d.refusals_before_lockout)
            }),
        }
    }
}

/// Who brought an offer to the desk, as the pipe established it (PLIC-31 M2). Only the pipe's
/// **anonymous** caller may — never an authenticated session (an agent Francois runs). The pipe
/// is this user's alone, but nothing on it proves that the anonymous caller is Hameau (the
/// spec's open question 4, a mutual proof), so the card says what is known, not more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Requester {
    AnonymousPipe,
}

impl Requester {
    /// In the plan (so in the fingerprint).
    pub(crate) fn id(self) -> &'static str {
        match self {
            Requester::AnonymousPipe => "pipe-anonymous",
        }
    }
    /// On the card.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Requester::AnonymousPipe => {
                "Francois's local pipe, by a program of your account that did not identify \
                 itself (normally Hameau)"
            }
        }
    }
}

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
    /// Who brought it (PLIC-31 M2).
    pub via: Requester,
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
    /// The caps in force ([`Limits::lowered`] by the local setting).
    fn limits(&self) -> Limits {
        Limits::DEFAULT
    }
    /// Turn missions off on this machine after a lockout, as the person would. `false` when it
    /// could not be written: the desk then holds the lockout itself (in its saved counters).
    fn lock_out(&self) -> bool;
    /// PLIC-31 (MI-11 N2): the counters the last run saved. `Err`: present but unreadable —
    /// the desk starts locked out (fail closed).
    fn load_counters(&self) -> Result<super::counters::Counters, ()> {
        Ok(super::counters::Counters::default())
    }
    /// Save the counters (best effort: a failed write keeps them in memory).
    fn save_counters(&self, _: &super::counters::Counters) {}
}

#[derive(Clone)]
enum Card {
    Preparing,
    /// `shown_at`: since when the webview has reported the card visible, without a break.
    Ready {
        prepared: Prepared,
        shown_at: Option<u64>,
    },
    Blocked {
        reason: String,
    },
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
    /// PLIC-31 (MI-11 N2): the webview reported this card visible at least once.
    ever_shown: bool,
}

#[derive(Default)]
struct Inner {
    offers: Vec<Offer>,
    generation: u64,
    /// When each card of the last hour arrived ([`Limits::cards_per_hour`]).
    card_times: Vec<u64>,
    /// The person's refusals since the last started session.
    refusals_in_row: u32,
    /// A lockout that could not be written to the settings: no offer until it can be (saved, so
    /// a restart keeps it).
    locked: bool,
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
    /// The desk, with the counters the last run saved (PLIC-31 MI-11 N2). Unreadable counters
    /// are a lockout. A lockout the settings did not take is offered to them again now; once
    /// they hold it, the desk lets it go (the person turns missions back on there).
    pub(crate) fn new(env: Arc<dyn MissionEnv>) -> Self {
        let mut inner = Inner::default();
        match env.load_counters() {
            Ok(c) => {
                inner.card_times = c.card_times;
                inner.refusals_in_row = c.refusals_in_row;
                inner.locked = c.locked;
            }
            Err(()) => inner.locked = true,
        }
        if inner.locked && env.lock_out() {
            inner.locked = false;
        }
        let desk = Self {
            env,
            inner: Mutex::new(inner),
            signal: Condvar::new(),
        };
        desk.save(&desk.lock());
        desk
    }

    /// Hand the counters to the environment to keep.
    fn save(&self, inner: &Inner) {
        self.env.save_counters(&super::counters::Counters {
            card_times: inner.card_times.clone(),
            refusals_in_row: inner.refusals_in_row,
            locked: inner.locked,
        });
    }

    /// Missions are on here and would take an offer (what `version` announces).
    pub(crate) fn enabled(&self) -> bool {
        !self.lock().locked && self.env.enabled()
    }

    /// One more refusal by the person; at K in a row, missions are turned off.
    fn refused(&self) {
        let n = {
            let mut inner = self.lock();
            inner.refusals_in_row += 1;
            self.save(&inner);
            inner.refusals_in_row
        };
        if n < self.env.limits().refusals_before_lockout {
            return;
        }
        let written = self.env.lock_out();
        let mut inner = self.lock();
        inner.refusals_in_row = 0;
        inner.locked |= !written;
        self.save(&inner);
        self.bump(&mut inner);
        drop(inner);
        self.env.changed();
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
        let mut expired = 0;
        for o in inner.offers.iter_mut() {
            if o.state == OfferState::AwaitingApproval && now >= o.expires_at {
                Self::set(o, OfferState::Expired, now);
                changed = true;
                expired += 1;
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
        // A card left to expire is the person's refusal too (spec *Local caps and lockout*).
        for _ in 0..expired {
            self.refused();
        }
        changed
    }

    /// [`Desk::offer_from`] by the pipe's anonymous caller — the tests' shorthand.
    #[cfg(test)]
    pub(crate) fn offer(&self, p: OfferParams) -> Result<Value, AppError> {
        self.offer_from(p, Requester::AnonymousPipe)
    }

    /// What an offer named, for tests.
    #[cfg(test)]
    pub(crate) fn seed_of(&self, offer_id: &str) -> Option<OfferSeed> {
        self.lock()
            .offers
            .iter()
            .find(|o| o.seed.offer_id == offer_id)
            .map(|o| o.seed.clone())
    }

    /// `mission.offer`: checks, then one offer waiting for the person. Launches nothing.
    pub(crate) fn offer_from(&self, p: OfferParams, via: Requester) -> Result<Value, AppError> {
        self.tick();
        if !self.enabled() {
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
        let limits = self.env.limits();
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
        // Answered `MISSION_BUSY`, which Hameau reports as `busy`: it never reached a person,
        // so it is not a refusal.
        inner
            .card_times
            .retain(|t| now.saturating_sub(*t) < HOUR_MS);
        if inner.card_times.len() >= limits.cards_per_hour as usize {
            return Err(AppError::new(
                ErrorCode::MissionBusy,
                "too many mission cards in the last hour",
            ));
        }
        inner.card_times.push(now);
        self.save(&inner);
        let offer = Offer {
            seed: OfferSeed {
                offer_id: p.offer_id,
                ticket: p.ticket,
                provider: p.provider,
                tool: p.tool,
                project_id,
                via,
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
            ever_shown: false,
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
                shown_at: None,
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
        // PLIC-31 (M2): the person had this card on screen — a cancel then stands for the card
        // left unanswered, so it counts like an expiry (else a caller could cancel each card
        // just before it expires and never reach the lockout). MI-11 N2: on screen at least
        // once, not necessarily at the moment of the cancel.
        let seen = o.ever_shown;
        if changed {
            Self::set(o, OfferState::Cancelled, now);
        }
        let r = result(o);
        if changed {
            self.bump(&mut inner);
            drop(inner);
            self.env.changed();
            if seen {
                self.refused();
            }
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
            Card::Ready { prepared, shown_at } => {
                v["status"] = json!("ready");
                v["startableAt"] = json!(shown_at.map(|t| t + START_DELAY_MS));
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
        let Card::Ready { prepared, shown_at } = &o.card else {
            return Err(invalid("this mission offer cannot be started"));
        };
        if shown_at.is_none_or(|t| now < t + START_DELAY_MS) {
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

    /// The webview reports the ready card of a waiting offer visible (`true`) or hidden. The
    /// delay of Start counts from the first "visible" after the last "hidden".
    pub(crate) fn shown(&self, offer_id: &str, visible: bool) -> Result<(), AppError> {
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
        let Card::Ready { shown_at, .. } = &mut o.card else {
            return Err(invalid("this mission offer has no card to show"));
        };
        let before = *shown_at;
        *shown_at = if visible { before.or(Some(now)) } else { None };
        o.ever_shown |= visible;
        if *shown_at != before {
            self.bump(&mut inner);
            drop(inner);
            self.env.changed();
        }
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
        self.refused();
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
                    inner.refusals_in_row = 0;
                    self.save(&inner);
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
