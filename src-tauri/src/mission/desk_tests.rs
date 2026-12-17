use super::*;
use crate::mission::params;
use crate::mission::testutil::FakeEnv;
use std::sync::atomic::Ordering;

const ID: &str = "8f14e45f-ceea-467a-a866-051f0dd1c2a9";
const ID2: &str = "1b4e28ba-2fa1-41d2-883f-0016d3cca427";

fn cwd() -> String {
    if cfg!(windows) {
        "E:\\dev\\client-x".into()
    } else {
        "/dev/client-x".into()
    }
}

fn offer_params(id: &str, ttl: u64) -> OfferParams {
    params::offer(json!({
        "offerId": id, "ticket": "DEMO-137", "provider": "claude", "cwd": cwd(), "ttlMs": ttl
    }))
    .unwrap()
}

fn desk() -> (Arc<FakeEnv>, Desk) {
    let env = Arc::new(FakeEnv::default());
    let desk = Desk::new(env.clone());
    (env, desk)
}

fn state(desk: &Desk, id: &str) -> Value {
    desk.wait(id, Duration::ZERO).unwrap()["state"].clone()
}

#[test]
fn an_offer_waits_for_the_person_and_launches_nothing() {
    let (env, desk) = desk();
    let r = desk.offer(offer_params(ID, 600_000)).unwrap();
    assert_eq!(r, json!({ "offerId": ID, "state": "awaitingApproval" }));
    desk.prepare(ID);
    assert_eq!(desk.current().unwrap()["status"], "ready");
    assert_eq!(env.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn without_a_click_nothing_starts_for_the_whole_ttl_then_it_expires() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    desk.prepare(ID);
    // Walk the whole lifetime of the offer: every read and tick along the way launches nothing.
    for _ in 0..600 {
        env.advance(1_000);
        desk.tick();
        let _ = desk.current();
        let _ = desk.wait(ID, Duration::ZERO);
        desk.launch(ID); // even a stray launch call does nothing for an offer not accepted
    }
    assert_eq!(env.launches.load(Ordering::SeqCst), 0);
    assert_eq!(state(&desk, ID), "expired");
    assert!(desk.current().is_none(), "the card closes at expiry");
    // An expired offer cannot be accepted.
    assert!(desk.accept(ID, "fp").is_err());
    desk.launch(ID);
    assert_eq!(env.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn start_needs_the_shown_fingerprint_after_two_seconds() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    assert!(desk.accept(ID, "fp").is_err(), "not ready yet");
    desk.prepare(ID);
    assert!(desk.accept(ID, "fp").is_err(), "shown for less than 2 s");
    env.advance(START_DELAY_MS);
    assert!(desk.accept(ID, "other").is_err(), "not the card shown");
    assert_eq!(state(&desk, ID), "awaitingApproval");
    desk.accept(ID, "fp").unwrap();
    assert_eq!(state(&desk, ID), "accepted");
    assert_eq!(
        env.launches.load(Ordering::SeqCst),
        0,
        "accept alone launches nothing"
    );
    desk.launch(ID);
    assert_eq!(env.launches.load(Ordering::SeqCst), 1);
    let r = desk.wait(ID, Duration::ZERO).unwrap();
    assert_eq!(r["state"], "started");
    assert_eq!(r["sessionId"], "s1");
    // A second launch of the same offer does nothing.
    desk.launch(ID);
    assert_eq!(env.launches.load(Ordering::SeqCst), 1);
}

#[test]
fn a_launch_that_fails_carries_only_a_code() {
    let (env, desk) = desk();
    *env.launch_result.lock().unwrap() =
        Err((FailCode::Changed, "HEAD moved to /secret/path".into()));
    desk.offer(offer_params(ID, 600_000)).unwrap();
    desk.prepare(ID);
    env.advance(START_DELAY_MS);
    desk.accept(ID, "fp").unwrap();
    desk.launch(ID);
    let r = desk.wait(ID, Duration::ZERO).unwrap();
    assert_eq!(
        r,
        json!({ "offerId": ID, "state": "failed", "code": "changed", "timedOut": false })
    );
    // The person who clicked Start sees why, on the card; Hameau never does.
    let c = desk.current().unwrap();
    assert_eq!(c["status"], "failed");
    assert_eq!(c["reason"], "HEAD moved to /secret/path");
    assert!(!r.to_string().contains("secret"));
    desk.dismiss(ID).unwrap();
    assert!(desk.current().is_none());
}

#[test]
fn the_card_follows_a_started_offer_until_closed_and_a_waiting_one_cannot_be_dismissed() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    assert!(desk.dismiss(ID).is_err());
    desk.prepare(ID);
    env.advance(START_DELAY_MS);
    desk.accept(ID, "fp").unwrap();
    assert_eq!(desk.current().unwrap()["status"], "starting");
    desk.launch(ID);
    let c = desk.current().unwrap();
    assert_eq!(c["status"], "started");
    assert_eq!(c["sessionId"], "s1");
    desk.dismiss(ID).unwrap();
    assert!(desk.current().is_none());
}

#[test]
fn a_blocked_card_can_only_be_refused() {
    let (env, desk) = desk();
    env.prepare_ok.store(false, Ordering::SeqCst);
    desk.offer(offer_params(ID, 600_000)).unwrap();
    desk.prepare(ID);
    let c = desk.current().unwrap();
    assert_eq!(c["status"], "blocked");
    assert!(c.get("fingerprint").is_none());
    env.advance(START_DELAY_MS);
    assert!(desk.accept(ID, "fp").is_err());
    desk.decline(ID).unwrap();
    assert_eq!(state(&desk, ID), "declined");
    assert_eq!(env.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn one_offer_at_a_time_and_ids_are_single_use() {
    let (_env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    let e = desk.offer(offer_params(ID2, 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::MissionBusy);
    desk.decline(ID).unwrap();
    let e = desk.offer(offer_params(ID, 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidInput, "an offerId is used once");
    desk.offer(offer_params(ID2, 600_000)).unwrap();
}

#[test]
fn refusals_in_order_disabled_project_provider() {
    let (env, desk) = desk();
    env.enabled.store(false, Ordering::SeqCst);
    assert_eq!(
        desk.offer(offer_params(ID, 600_000)).unwrap_err().code,
        ErrorCode::MissionDisabled
    );
    env.enabled.store(true, Ordering::SeqCst);
    let mut p = offer_params(ID, 600_000);
    p.cwd = cwd().replace("client-x", "elsewhere");
    assert_eq!(
        desk.offer(p).unwrap_err().code,
        ErrorCode::MissionUnknownProject
    );
    env.provider_ok.store(false, Ordering::SeqCst);
    assert_eq!(
        desk.offer(offer_params(ID, 600_000)).unwrap_err().code,
        ErrorCode::MissionProviderUnavailable
    );
    assert!(desk.current().is_none(), "no card for a refused offer");
}

#[test]
fn cancel_closes_a_waiting_offer_only() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    assert_eq!(desk.cancel(ID).unwrap()["state"], "cancelled");
    assert!(desk.current().is_none());
    assert_eq!(
        desk.cancel(ID2).unwrap_err().code,
        ErrorCode::MissionNotFound
    );
    desk.offer(offer_params(ID2, 600_000)).unwrap();
    desk.prepare(ID2);
    env.advance(START_DELAY_MS);
    desk.accept(ID2, "fp").unwrap();
    desk.launch(ID2);
    assert_eq!(desk.cancel(ID2).unwrap()["state"], "started");
}

#[test]
fn a_started_offer_finishes_when_its_turn_settles_or_the_session_goes() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    desk.prepare(ID);
    env.advance(START_DELAY_MS);
    desk.accept(ID, "fp").unwrap();
    desk.launch(ID);
    *env.phase.lock().unwrap() = SessionPhase::Settled;
    assert_eq!(state(&desk, ID), "started", "settled before it ever ran");
    *env.phase.lock().unwrap() = SessionPhase::Busy;
    assert_eq!(state(&desk, ID), "started");
    *env.phase.lock().unwrap() = SessionPhase::Settled;
    assert_eq!(state(&desk, ID), "finished");
}

#[test]
fn wait_times_out_on_no_change_and_final_states_are_kept_24h() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    let r = desk.wait(ID, Duration::from_millis(30)).unwrap();
    assert_eq!(r["timedOut"], true);
    assert_eq!(r["state"], "awaitingApproval");
    desk.decline(ID).unwrap();
    env.advance(RETAIN_MS - 1);
    assert_eq!(state(&desk, ID), "declined");
    env.advance(1);
    assert_eq!(
        desk.wait(ID, Duration::ZERO).unwrap_err().code,
        ErrorCode::MissionNotFound
    );
}

#[test]
fn a_wait_returns_when_the_person_answers() {
    let (_env, desk) = desk();
    let desk = Arc::new(desk);
    desk.offer(offer_params(ID, 600_000)).unwrap();
    let d = desk.clone();
    let t = std::thread::spawn(move || d.wait(ID, Duration::from_secs(10)).unwrap());
    std::thread::sleep(Duration::from_millis(50));
    desk.decline(ID).unwrap();
    let r = t.join().unwrap();
    assert_eq!(r["state"], "declined");
    assert_eq!(r["timedOut"], false);
}
