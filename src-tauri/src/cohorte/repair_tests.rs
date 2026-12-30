use super::*;
use crate::cohorte::command::wsl_args;

const RED: &str = include_str!("fixtures/v1.16.0/ticket-detail-red.synthetic.json");

#[test]
fn a_repair_has_one_argv_and_never_a_note() {
    let argv = args("feat-1", "/home/u/app");
    assert_eq!(
        argv,
        [
            "autopilot",
            "feat-1",
            "--detach",
            "--json",
            "--no-interactive",
            "--project",
            "/home/u/app"
        ]
    );
    let wsl = wsl_args(Kind::Action, "Ubuntu", None, &argv);
    assert!(wsl.ends_with(&argv));
    assert_eq!(wsl[wsl.len() - argv.len() - 1], "cohorte");
    assert!(!wsl.iter().any(|a| a.starts_with("--note")));
}

mod processes {
    use super::*;
    use crate::cohorte::testutil::*;
    use crate::cohorte::Member;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const DETACHED: &str = include_str!("fixtures/v1.0.1/take-detached.json");
    const PERSON_ONLY: &str = include_str!("fixtures/v1.0.1/error-person-only.json");
    const MOVED_ON: &str = "The ticket has moved on. Nothing was done.";
    const UNREAD: &str = "Could not read this ticket. Nothing was done.";

    struct Rig {
        _feed: FakeCohorte,
        cli: FakeCohorte,
        hub: Arc<Hub>,
        acting: Acting,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            self.hub.stop_all();
        }
    }

    /// A hub that knows ticket `t-1`, taken as `feat-1` or not.
    fn rig_of(taken: bool, read: &str, answer: &str) -> Rig {
        let feed = FakeCohorte::new("repair-feed", SERVE);
        let project = json!({"root": "/w/a"});
        let features = if taken {
            json!([{"project": project, "id": "feat-1", "ticketId": "t-1"}])
        } else {
            json!([])
        };
        let hello = json!({
            "schema": "cohorte.watch-event/1",
            "type": "hello",
            "tickets": [{"project": project, "id": "t-1", "status": "pr"}],
            "features": features,
        });
        feed.set_hello(&hello.to_string());
        let cli = FakeCohorte::new(
            "repair-cli",
            "case \"$*\" in\n\
             \"ticket show\"*) echo \"$*\" > read_args; cat read.json ;;\n\
             *) echo \"$*\" >> acted; cat answer.json ;;\n\
             esac",
        );
        cli.write("read.json", read);
        cli.write("answer.json", answer);
        let launch = feed.launch();
        let hub = Hub::new(
            Box::new(move |_| launch.clone()),
            Box::new(|_| {}),
            patient_timing(),
        );
        let member = Member::new("a", "a", "/w/a");
        hub.apply(
            BTreeMap::from([(GroupKey::new(None, None), vec![member])]),
            Vec::new(),
        );
        eventually(|| hub.locate("a", "t-1").is_some());
        Rig {
            _feed: feed,
            cli,
            hub,
            acting: Acting::default(),
        }
    }

    fn rig(read: &str, answer: &str) -> Rig {
        rig_of(true, read, answer)
    }

    impl Rig {
        fn repair(&self, pr: u64) -> Result<(), (ErrorCode, String)> {
            let commands = self.cli.commands();
            repair_with(
                &self.hub,
                &self.acting,
                ("a", "t-1"),
                pr,
                &commands,
                act::LIMITS,
            )
            .map_err(|e| (e.code, e.message))
        }

        fn acted(&self) -> Vec<String> {
            self.cli.read("acted").lines().map(String::from).collect()
        }
    }

    fn not_done(message: &str) -> Result<(), (ErrorCode, String)> {
        Err((ErrorCode::CohorteActionFailed, message.into()))
    }

    fn red_with(next: &str) -> String {
        let mut answer: Value = serde_json::from_str(RED).unwrap();
        answer["detail"]["red"]["next"] = json!(next);
        answer.to_string()
    }

    #[test]
    fn a_repair_runs_the_autopilot_after_a_detailed_read() {
        let rig = rig(RED, DETACHED);
        assert_eq!(rig.repair(352), Ok(()));
        assert_eq!(
            rig.cli.read("read_args").trim(),
            "ticket show t-1 --detail --json --project /w/a"
        );
        assert_eq!(
            rig.acted(),
            ["autopilot feat-1 --detach --json --no-interactive --project /w/a"]
        );
    }

    #[test]
    fn the_red_checks_cohorte_wrote_are_repaired_for_their_pull_request_only() {
        let real = include_str!("fixtures/v1.16.0/ticket-detail-red.json");
        let rig = rig(real, DETACHED);
        assert_eq!(rig.repair(352), not_done(MOVED_ON));
        assert!(rig.acted().is_empty());
        assert_eq!(rig.repair(7), Ok(()));
        assert_eq!(
            rig.acted(),
            ["autopilot feat-1 --detach --json --no-interactive --project /w/a"]
        );
    }

    #[test]
    fn a_ticket_that_moved_on_is_not_repaired() {
        for next in [
            "ask",
            "off",
            "other",
            "gone",
            "unpushed",
            "late",
            "elsewhere",
            "new",
        ] {
            let rig = rig(&red_with(next), DETACHED);
            assert_eq!(rig.repair(352), not_done(MOVED_ON), "{next}");
            assert!(rig.acted().is_empty());
        }
        let green = json!({"schema": "cohorte.ticket-detail/1", "detail": {"red": null}});
        for (read, pr) in [(RED.to_string(), 353), (green.to_string(), 352)] {
            let rig = rig(&read, DETACHED);
            assert_eq!(rig.repair(pr), not_done(MOVED_ON));
            assert!(rig.acted().is_empty());
        }
        let untaken = rig_of(false, RED, DETACHED);
        assert_eq!(untaken.repair(352), not_done(MOVED_ON));
        assert!(untaken.acted().is_empty());
    }

    /// `start` outside the phase `pr` is no repair: at checkpoint 2 it is *Continue*'s.
    #[test]
    fn only_a_pull_request_is_repaired() {
        for phase in ["cp2", "cp3", "autopilot"] {
            let mut read: Value = serde_json::from_str(RED).unwrap();
            read["feature"]["phase"] = json!(phase);
            let rig = rig(&read.to_string(), DETACHED);
            assert_eq!(rig.repair(352), not_done(MOVED_ON), "{phase}");
            assert!(rig.acted().is_empty());
        }
    }

    #[test]
    fn a_read_that_fails_repairs_nothing() {
        for read in [
            "not json",
            r#"{"schema":"cohorte.ticket-show/1","ticket":{}}"#,
            r#"{"schema":"cohorte.ticket-detail/2","detail":{"red":{"pr":352,"next":"start"}}}"#,
        ] {
            let rig = rig(read, DETACHED);
            assert_eq!(
                rig.repair(352),
                Err((ErrorCode::CohorteReadFailed, UNREAD.into())),
                "{read}"
            );
            assert!(rig.acted().is_empty());
        }
    }

    #[test]
    fn a_busy_ticket_is_not_repaired() {
        let rig = rig(RED, DETACHED);
        let turn = rig.acting.claim("a", "t-1").unwrap();
        assert_eq!(
            rig.repair(352),
            not_done("Another action is running on this ticket.")
        );
        assert_eq!(rig.cli.runs(), 0);
        drop(turn);
        assert_eq!(rig.repair(352), Ok(()));
    }

    #[test]
    fn cohortes_refusal_is_carried() {
        let rig = rig(RED, PERSON_ONLY);
        let (code, words) = rig.repair(352).unwrap_err();
        assert_eq!(code, ErrorCode::CohorteRefused);
        assert!(words.contains("cohorte ticket move"));
    }
}
