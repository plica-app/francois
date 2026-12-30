use super::*;
use serde_json::json;
use std::sync::mpsc::channel;
use CohorteDecision as D;

/// A feature in `phase`, nobody driving it, nothing asked.
fn feature(phase: &str) -> Value {
    json!({
        "ticket": {"status": "building"},
        "feature": {"phase": phase, "driver": null},
        "waiting": [],
        "drive": null,
        "rest": null,
    })
}

fn bare(status: &str) -> Value {
    json!({"ticket": {"status": status}})
}

fn of(value: &Value) -> Vec<D> {
    decisions(&situation(value, false))
}

#[test]
fn a_lost_ticket_is_only_taken_over() {
    let mut value = feature("cp2");
    value["feature"]["driver"] = json!({"pid": 1});
    value["waiting"] = json!([{"kind": "question"}]);
    assert_eq!(decisions(&situation(&value, true)), [D::TakeOver]);
    value["waiting"] = json!([{"kind": "lost"}]);
    assert_eq!(of(&value), [D::TakeOver]);
    // A finished one is never lost.
    assert_eq!(decisions(&situation(&feature("done"), true)), []);
}

#[test]
fn a_ticket_another_terminal_drives_offers_nothing() {
    let mut value = feature("cp3");
    value["feature"]["driver"] = json!({"pid": 1});
    value["waiting"] = json!([{"kind": "question"}]);
    assert_eq!(of(&value), []);
    value["drive"] = json!({"running": false});
    assert_eq!(of(&value), []);
    // A detached run: it is followed, not owned.
    value["drive"] = json!({"running": true});
    assert_eq!(of(&value), [D::Answer, D::Ship, D::Correct, D::Abandon]);
}

#[test]
fn each_checkpoint_and_status_gives_its_decisions() {
    assert_eq!(of(&feature("cp1")), [D::Abandon]);
    assert_eq!(of(&feature("cp3")), [D::Ship, D::Correct, D::Abandon]);
    assert_eq!(of(&feature("pr")), [D::Merge]);
    assert_eq!(of(&bare("validate")), [D::Validate, D::Reject]);
    for value in [
        feature("autopilot"),
        feature("framing"),
        feature("failed"),
        feature("acceptance"),
        bare("backlog"),
        bare("done"),
    ] {
        assert_eq!(of(&value), [], "{value}");
    }
}

#[test]
fn defer_is_offered_only_when_the_review_cannot_converge_or_reach() {
    let at = |cause: Value| {
        let mut value = feature("cp2");
        value["feature"]["checkpoint"] = json!({"kind": "cp2", "cause": cause});
        of(&value)
    };
    for cause in ["not-converging", "out-of-reach"] {
        assert_eq!(at(json!(cause)), [D::Reframe, D::Defer, D::Abandon]);
    }
    for cause in [json!("security"), json!("something-new"), Value::Null] {
        assert_eq!(at(cause.clone()), [D::Reframe, D::Abandon], "{cause}");
    }
}

#[test]
fn answer_comes_first_when_something_is_asked_at_a_terminal() {
    for kind in ["question", "permission"] {
        let mut value = feature("autopilot");
        value["waiting"] = json!([{"kind": kind}]);
        assert_eq!(of(&value), [D::Answer], "{kind}");
    }
    let mut value = feature("cp2");
    value["rest"] = json!({"answerAt": "terminal"});
    assert_eq!(of(&value), [D::Answer, D::Reframe, D::Abandon]);
    let mut value = feature("cp2");
    value["feature"]["checkpoint"] = json!({"answerAt": "terminal"});
    assert_eq!(of(&value), [D::Answer, D::Reframe, D::Abandon]);
    // With no feature there is nothing to run.
    let mut value = bare("validate");
    value["waiting"] = json!([{"kind": "question"}]);
    assert_eq!(of(&value), [D::Validate, D::Reject]);
}

#[test]
fn every_decision_has_its_fixed_argv() {
    let line = |decision, running| {
        let (args, follows) = command_of(decision, "t-1", Some("f-1"), running).unwrap();
        (args.join(" "), follows)
    };
    for (decision, expected) in [
        (D::Validate, "ticket move t-1 backlog"),
        (D::Reject, "ticket move t-1 rejected"),
        (D::Ship, "checkpoint f-1 approve --detach"),
        (D::Correct, "checkpoint f-1 correct --detach"),
        (D::Merge, "merge f-1 --detach"),
        (D::Defer, "checkpoint f-1 defer --detach"),
        (D::Reframe, "checkpoint f-1 reframe --detach"),
        (D::Abandon, "checkpoint f-1 abandon"),
        (D::TakeOver, "take-over f-1"),
        (D::Answer, "autopilot f-1"),
    ] {
        assert_eq!(line(decision, false), (expected.into(), false));
    }
    assert_eq!(
        line(D::Answer, true),
        ("autopilot f-1 --follow".into(), true)
    );
    // A running drive changes nothing else.
    assert!(!line(D::Ship, true).1);
    assert_eq!(command_of(D::Ship, "t-1", None, false), None);
    assert!(command_of(D::Validate, "t-1", None, false).is_some());
}

#[test]
fn a_pull_request_with_no_feature_takes_no_decision() {
    // Cohorte would take the yes, then fail on an unknown feature.
    assert_eq!(of(&bare("pr")), []);
    assert_eq!(command_of(D::Merge, "t-1", None, false), None);
}

#[test]
fn the_contract_shapes() {
    let terminal = CohorteTerminal {
        shell_id: "s".into(),
        decision: D::TakeOver,
        command: "cohorte take-over f".into(),
        follows: false,
    };
    assert_eq!(
        serde_json::to_value(terminal).unwrap(),
        json!({"shellId": "s", "decision": "takeOver", "command": "cohorte take-over f", "follows": false})
    );
    for name in [
        "validate", "reject", "ship", "correct", "merge", "defer", "reframe", "abandon",
        "takeOver", "answer",
    ] {
        let decision: D = serde_json::from_value(json!(name)).unwrap();
        assert_eq!(serde_json::to_value(decision).unwrap(), name);
    }
}

// ---------- the terminals ----------

/// Records what was opened; a shell is alive until ended or closed.
#[derive(Default)]
struct Fake {
    shells: Mutex<HashMap<String, bool>>,
    opened: Mutex<Vec<Vec<String>>>,
    slow: bool,
}

impl Fake {
    fn end(&self, id: &str) {
        lock(&self.shells).insert(id.into(), false);
    }

    fn opened(&self) -> usize {
        lock(&self.opened).len()
    }
}

impl Shells for Fake {
    fn alive(&self, shell_id: &str) -> Option<bool> {
        lock(&self.shells).get(shell_id).copied()
    }

    fn open(&self, _: &str, _: &str, _: &Found, args: &[String]) -> Result<String, AppError> {
        if self.slow {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut opened = lock(&self.opened);
        opened.push(args.to_vec());
        let id = format!("s{}", opened.len());
        lock(&self.shells).insert(id.clone(), true);
        Ok(id)
    }

    fn close(&self, shell_id: &str) {
        lock(&self.shells).remove(shell_id);
    }
}

fn offer(decisions: &[D]) -> Result<Offer, AppError> {
    Ok(Offer {
        found: Found {
            key: GroupKey::new(None, None),
            root: "/w/app".into(),
            feature: Some("f-1".into()),
            drive_running: false,
        },
        decisions: decisions.to_vec(),
    })
}

#[test]
fn a_decision_the_ticket_no_longer_takes_opens_nothing() {
    let (terminals, shells) = (Terminals::default(), Fake::default());
    let error = terminals
        .decide(&shells, "p", "t", D::Ship, || offer(&[D::Abandon]))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    let error = terminals
        .decide(&shells, "p", "t", D::Ship, || {
            Err(AppError::new(ErrorCode::CohorteReadFailed, "no"))
        })
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::CohorteReadFailed);
    assert_eq!(shells.opened(), 0);
    assert_eq!(terminals.current(&shells, "p", "t"), None);
}

#[test]
fn a_live_terminal_is_returned_and_an_ended_one_is_replaced() {
    let (terminals, shells) = (Terminals::default(), Fake::default());
    let both = [D::Ship, D::Abandon];
    let first = terminals
        .decide(&shells, "p", "t", D::Ship, || offer(&both))
        .unwrap();
    assert_eq!(first.command, "cohorte checkpoint f-1 approve --detach");
    // Whatever is asked, and without reading again.
    let again = terminals
        .decide(&shells, "p", "t", D::Abandon, || panic!("read"))
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(shells.opened(), 1);

    shells.end(&first.shell_id);
    assert_eq!(terminals.current(&shells, "p", "t"), Some(first.clone()));
    let second = terminals
        .decide(&shells, "p", "t", D::Abandon, || offer(&both))
        .unwrap();
    assert_ne!(second.shell_id, first.shell_id);
    assert_eq!(shells.alive(&first.shell_id), None);

    shells.close(&second.shell_id);
    assert_eq!(terminals.current(&shells, "p", "t"), None);
}

#[test]
fn two_calls_at_once_open_one_terminal() {
    let terminals = Terminals::default();
    let shells = Fake {
        slow: true,
        ..Fake::default()
    };
    let (tx, rx) = channel();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let tx = tx.clone();
            let (terminals, shells) = (&terminals, &shells);
            scope.spawn(move || {
                let opened = terminals.decide(shells, "p", "t", D::Ship, || offer(&[D::Ship]));
                tx.send(opened.unwrap().shell_id).unwrap();
            });
        }
    });
    drop(tx);
    let ids: Vec<String> = rx.iter().collect();
    assert_eq!(ids, ["s1", "s1", "s1", "s1"]);
    assert_eq!(shells.opened(), 1);
}
