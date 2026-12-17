//! A scripted machine for the desk and the pipe tests: a settable clock, one project whose
//! root ends in `client-x`, and a launch that only counts.

use super::desk::{FailCode, MissionEnv, OfferSeed, Prepared, SessionPhase};
use crate::ipc::{AppError, ErrorCode};
use crate::session::AgentRuntime;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) struct FakeEnv {
    pub now: AtomicU64,
    pub enabled: AtomicBool,
    pub provider_ok: AtomicBool,
    pub prepare_ok: AtomicBool,
    pub launch_result: Mutex<Result<String, (FailCode, String)>>,
    pub launches: AtomicUsize,
    pub phase: Mutex<SessionPhase>,
}

impl Default for FakeEnv {
    fn default() -> Self {
        Self {
            now: AtomicU64::new(1_000_000),
            enabled: AtomicBool::new(true),
            provider_ok: AtomicBool::new(true),
            prepare_ok: AtomicBool::new(true),
            launch_result: Mutex::new(Ok("s1".into())),
            launches: AtomicUsize::new(0),
            phase: Mutex::new(SessionPhase::Busy),
        }
    }
}

impl FakeEnv {
    pub(crate) fn advance(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }
}

impl MissionEnv for FakeEnv {
    fn now_ms(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }
    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
    fn project_at(&self, cwd: &str) -> Option<String> {
        cwd.ends_with("client-x").then(|| "p1".to_string())
    }
    fn provider_ready(&self, _: AgentRuntime, _: &str) -> Result<(), AppError> {
        if self.provider_ok.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(AppError::new(ErrorCode::RemoteOriginRefused, "no"))
        }
    }
    fn prepare(&self, offer: &OfferSeed) -> Result<Prepared, String> {
        if !self.prepare_ok.load(Ordering::SeqCst) {
            return Err("the branch mission/DEMO-137 already exists".into());
        }
        Ok(Prepared {
            fingerprint: "fp".into(),
            card: json!({ "ticket": offer.ticket }),
            launch: Arc::new(()),
        })
    }
    fn launch(&self, _: &OfferSeed, _: &Prepared) -> Result<String, (FailCode, String)> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        self.launch_result.lock().unwrap().clone()
    }
    fn session_phase(&self, _: &str) -> SessionPhase {
        *self.phase.lock().unwrap()
    }
    fn changed(&self) {}
}
