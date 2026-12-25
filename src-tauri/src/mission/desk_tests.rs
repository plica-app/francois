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
    let _ = desk.shown(ID, true);
    assert_eq!(desk.current().unwrap()["status"], "ready");
    assert_eq!(env.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn without_a_click_nothing_starts_for_the_whole_ttl_then_it_expires() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    desk.prepare(ID);
    let _ = desk.shown(ID, true);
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
    let _ = desk.shown(ID, true);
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
    let _ = desk.shown(ID, true);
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
    let _ = desk.shown(ID, true);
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
    let _ = desk.shown(ID, true);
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
    let _ = desk.shown(ID2, true);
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
    let _ = desk.shown(ID, true);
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

// ---------- PLIC-31 (MI-11 M2): local caps and lockout, Francois's side ----------

/// A distinct offer id per round (UUID v4, lowercase).
fn nth_id(n: u64) -> String {
    format!("8f14e45f-ceea-467a-a866-{n:012x}")
}

#[test]
fn the_caps_are_the_specs_and_a_local_setting_only_lowers_them() {
    assert_eq!(Limits::DEFAULT.cards_per_hour, 6);
    assert_eq!(Limits::DEFAULT.refusals_before_lockout, 3);
    assert_eq!(Limits::lowered(None, None), Limits::DEFAULT);
    let l = Limits::lowered(Some(60), Some(30));
    assert_eq!(l, Limits::DEFAULT, "raising is ignored");
    let l = Limits::lowered(Some(2), Some(1));
    assert_eq!((l.cards_per_hour, l.refusals_before_lockout), (2, 1));
    assert_eq!(Limits::lowered(None, Some(0)).refusals_before_lockout, 1);
}

#[test]
fn at_most_n_cards_per_rolling_hour_then_busy_and_uncounted() {
    let (env, desk) = desk();
    for n in 0..6 {
        let id = nth_id(n);
        desk.offer(offer_params(&id, 600_000)).unwrap();
        desk.cancel(&id).unwrap(); // Hameau's cancel: not a person's refusal
        env.advance(60_000);
    }
    let e = desk.offer(offer_params(&nth_id(6), 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::MissionBusy);
    assert!(desk.current().is_none(), "no card for a capped offer");
    assert!(desk.enabled(), "the cap is not a lockout");
    // The first card leaves the window an hour after it came.
    env.advance(3_600_000 - 6 * 60_000);
    desk.offer(offer_params(&nth_id(7), 600_000)).unwrap();
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 0);
}

#[test]
fn k_refusals_in_a_row_lock_missions_out() {
    let (env, desk) = desk();
    // Refuse clicked, the card expired unanswered, Refuse again: three in a row.
    desk.offer(offer_params(&nth_id(0), 600_000)).unwrap();
    desk.decline(&nth_id(0)).unwrap();
    desk.offer(offer_params(&nth_id(1), 1_000)).unwrap();
    env.advance(1_000);
    desk.tick();
    assert_eq!(state(&desk, &nth_id(1)), "expired");
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 0);
    desk.offer(offer_params(&nth_id(2), 600_000)).unwrap();
    desk.decline(&nth_id(2)).unwrap();
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 1, "turned off on disk");
    assert!(!desk.enabled());
    let e = desk.offer(offer_params(&nth_id(3), 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::MissionDisabled);
    // The person turns missions back on, on the machine: the count starts again.
    env.enabled.store(true, Ordering::SeqCst);
    assert!(desk.enabled());
    desk.offer(offer_params(&nth_id(4), 600_000)).unwrap();
    desk.decline(&nth_id(4)).unwrap();
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 1);
}

#[test]
fn a_lockout_that_cannot_be_written_holds_in_memory() {
    let (env, desk) = desk();
    env.lock_out_ok.store(false, Ordering::SeqCst);
    for n in 0..3 {
        desk.offer(offer_params(&nth_id(n), 600_000)).unwrap();
        desk.decline(&nth_id(n)).unwrap();
    }
    assert!(env.enabled.load(Ordering::SeqCst), "the file still says on");
    assert!(!desk.enabled(), "but this Francois takes no offer");
    let e = desk.offer(offer_params(&nth_id(3), 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::MissionDisabled);
}

#[test]
fn a_started_session_resets_the_refusals_and_cancel_or_busy_do_not_count() {
    let (env, desk) = desk();
    let refuse = |n: u64| {
        desk.offer(offer_params(&nth_id(n), 600_000)).unwrap();
        desk.decline(&nth_id(n)).unwrap();
    };
    refuse(0);
    refuse(1);
    // Busy (another open card) and Hameau's cancel are not refusals by the person.
    desk.offer(offer_params(&nth_id(2), 600_000)).unwrap();
    assert_eq!(
        desk.offer(offer_params(&nth_id(3), 600_000))
            .unwrap_err()
            .code,
        ErrorCode::MissionBusy
    );
    desk.cancel(&nth_id(2)).unwrap();
    // Started: the count goes back to zero.
    desk.offer(offer_params(&nth_id(4), 600_000)).unwrap();
    desk.prepare(&nth_id(4));
    let _ = desk.shown(&nth_id(4), true);
    env.advance(START_DELAY_MS);
    desk.accept(&nth_id(4), "fp").unwrap();
    desk.launch(&nth_id(4));
    assert_eq!(state(&desk, &nth_id(4)), "started");
    *env.phase.lock().unwrap() = SessionPhase::Gone;
    desk.tick();
    refuse(5);
    refuse(6);
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 0);
    assert!(desk.enabled());
}

#[test]
fn the_offer_remembers_who_brought_it() {
    let (_env, desk) = desk();
    desk.offer_from(offer_params(ID, 600_000), Requester::AnonymousPipe)
        .unwrap();
    assert_eq!(desk.seed_of(ID).unwrap().via, Requester::AnonymousPipe);
}

// ---------- PLIC-31 (MI-11 F7): the delay counts from visibility ----------

#[test]
fn the_two_seconds_count_from_when_the_card_is_visible() {
    let (env, desk) = desk();
    desk.offer(offer_params(ID, 600_000)).unwrap();
    assert!(desk.shown(ID, true).is_err(), "no card to see yet");
    desk.prepare(ID);
    env.advance(10_000); // ready, but the window was hidden all along
    assert!(desk.accept(ID, "fp").is_err(), "never seen");
    assert!(desk.current().unwrap()["startableAt"].is_null());
    desk.shown(ID, true).unwrap();
    let at = env.now_ms() + START_DELAY_MS;
    assert_eq!(desk.current().unwrap()["startableAt"], at);
    env.advance(START_DELAY_MS - 1);
    assert!(desk.accept(ID, "fp").is_err(), "seen for less than 2 s");
    // Hidden, then visible again: the delay starts again.
    desk.shown(ID, false).unwrap();
    env.advance(1);
    desk.shown(ID, true).unwrap();
    assert!(desk.accept(ID, "fp").is_err(), "hidden in between");
    // A repeated "visible" does not push it back.
    env.advance(1_000);
    desk.shown(ID, true).unwrap();
    env.advance(START_DELAY_MS - 1_000);
    desk.accept(ID, "fp").unwrap();
}

/// A cancel of a card the person had on screen counts as a refusal: otherwise a caller could
/// cancel just before each expiry and never reach the lockout.
#[test]
fn cancelling_a_card_already_shown_counts_toward_the_lockout() {
    let (env, desk) = desk();
    for n in 0..3 {
        let id = nth_id(n);
        desk.offer(offer_params(&id, 600_000)).unwrap();
        desk.prepare(&id);
        desk.shown(&id, true).unwrap();
        env.advance(599_000);
        desk.cancel(&id).unwrap();
    }
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 1);
    assert!(!desk.enabled());
}

// ---------- PLIC-31 (MI-11 N2): the counters survive a restart ----------

/// The same machine, Francois restarted: a new desk on the same environment.
fn restart(env: &Arc<FakeEnv>) -> Desk {
    Desk::new(env.clone())
}

#[test]
fn the_hourly_cap_survives_a_restart() {
    let (env, desk) = desk();
    for n in 0..6 {
        desk.offer(offer_params(&nth_id(n), 600_000)).unwrap();
        desk.cancel(&nth_id(n)).unwrap();
        env.advance(60_000);
    }
    drop(desk);
    let desk = restart(&env);
    let e = desk.offer(offer_params(&nth_id(6), 600_000)).unwrap_err();
    assert_eq!(e.code, ErrorCode::MissionBusy, "the six cards still count");
    env.advance(3_600_000 - 6 * 60_000);
    desk.offer(offer_params(&nth_id(7), 600_000)).unwrap();
}

#[test]
fn the_refusals_in_a_row_survive_a_restart() {
    let (env, desk) = desk();
    for n in 0..2 {
        desk.offer(offer_params(&nth_id(n), 600_000)).unwrap();
        desk.decline(&nth_id(n)).unwrap();
    }
    drop(desk);
    let desk = restart(&env);
    desk.offer(offer_params(&nth_id(2), 600_000)).unwrap();
    desk.decline(&nth_id(2)).unwrap();
    assert_eq!(
        env.lockouts.load(Ordering::SeqCst),
        1,
        "the third refusal locks out"
    );
    assert!(!desk.enabled());
}

#[test]
fn an_unwritten_lockout_survives_a_restart_and_is_written_when_it_can_be() {
    let (env, desk) = desk();
    env.lock_out_ok.store(false, Ordering::SeqCst);
    for n in 0..3 {
        desk.offer(offer_params(&nth_id(n), 600_000)).unwrap();
        desk.decline(&nth_id(n)).unwrap();
    }
    drop(desk);
    let desk = restart(&env);
    assert!(!desk.enabled(), "still locked after a restart");
    drop(desk);
    env.lock_out_ok.store(true, Ordering::SeqCst);
    let desk = restart(&env);
    assert!(
        !env.enabled.load(Ordering::SeqCst),
        "written to the settings now"
    );
    // The person turns missions back on: the lockout was handed to the settings, not kept.
    env.enabled.store(true, Ordering::SeqCst);
    assert!(desk.enabled());
}

#[test]
fn unreadable_counters_start_locked_out() {
    let env = Arc::new(FakeEnv::default());
    env.load_fails.store(true, Ordering::SeqCst);
    let desk = Desk::new(env.clone());
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 1);
    assert!(!desk.enabled());
}

/// A cancel counts once the person has seen the card — even if it was hidden again since
/// (window minimised just before the cancel).
#[test]
fn cancelling_a_card_seen_once_then_hidden_counts_toward_the_lockout() {
    let (env, desk) = desk();
    for n in 0..3 {
        let id = nth_id(n);
        desk.offer(offer_params(&id, 600_000)).unwrap();
        desk.prepare(&id);
        desk.shown(&id, true).unwrap();
        env.advance(1_000);
        desk.shown(&id, false).unwrap();
        desk.cancel(&id).unwrap();
    }
    assert_eq!(env.lockouts.load(Ordering::SeqCst), 1);
}
