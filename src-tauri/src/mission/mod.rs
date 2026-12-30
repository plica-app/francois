//! PLIC-28 (MI-8, epic PLIC-19 « Missions »): Francois takes a **mission offer** from Hameau
//! (`mission.offer` on the CLI pipe) and asks the person in front of the machine.
//!
//! Reference: Hameau `docs/spec/missions.md` (MI-0), sections *The confirmation card and the
//! fingerprint*, *Launching* and *Hameau and Francois: `mission.offer`*. The two projects share
//! no code; `contract/mission-offer.ts` is Francois's mirror of the shapes.
//!
//! * [`params`] — the three pipe verbs' params, strict (no mode, prompt, model, account…).
//! * [`desk`] — every offer and its state; launches only what the person accepted.
//! * [`card`] — the plan the fingerprint covers and the card built from the same resolution.
//! * [`fingerprint`] — `hex(SHA-256(JCS(plan)))`.
//! * [`runtime`] — the desk on the real machine (projects, accounts, git, Jira, the launch
//!   through MI-9's `remote_origin::launch`), the event and the card's Tauri commands.
//!
//! The pipe answers Hameau with states and codes only — never a path, a branch, a message from
//! the launch or the ticket's text.

pub(crate) mod card;
pub(crate) mod counters;
pub(crate) mod desk;
pub(crate) mod fingerprint;
pub(crate) mod params;
pub mod runtime;
#[cfg(test)]
pub(crate) mod testutil;

use desk::Desk;
use serde_json::Value;
use std::sync::Arc;

/// `VersionResult.missions`: the version of the mission protocol this Francois speaks.
pub(crate) const MISSIONS_PROTOCOL: u64 = 1;

/// `mission.offer` from `via`, then — off the pipe — the card's preparation and the expiry timer.
pub(crate) fn offer(
    desk: &Arc<Desk>,
    params: Value,
    via: desk::Requester,
) -> Result<Value, crate::ipc::AppError> {
    let p = params::offer(params)?;
    let id = p.offer_id.clone();
    let ttl = p.ttl_ms;
    let r = desk.offer_from(p, via)?;
    let d = desk.clone();
    let _ = std::thread::Builder::new()
        .name("mission-prepare".into())
        .spawn(move || d.prepare(&id));
    let d = desk.clone();
    let _ = std::thread::Builder::new()
        .name("mission-expiry".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ttl + 50));
            d.tick();
        });
    Ok(r)
}

pub(crate) fn wait(desk: &Desk, params: Value) -> Result<Value, crate::ipc::AppError> {
    let (id, timeout) = params::wait(params)?;
    desk.wait(&id, std::time::Duration::from_millis(timeout))
}

pub(crate) fn cancel(desk: &Desk, params: Value) -> Result<Value, crate::ipc::AppError> {
    desk.cancel(&params::cancel(params)?)
}
