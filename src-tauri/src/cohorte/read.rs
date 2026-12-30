//! FR-1 and FR-2: which command reads the chosen ticket, and one bounded run of it; then the
//! second read of a ticket whose stage asks a question.

use super::command::{self, Kind};
use super::decide::{situation, Found};
use super::detail::{parse_answer, read_detail, Answer, CohorteTicketDetail};
use super::stream::Running;
use super::{act, question, CohorteAsk, GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use std::io::Read as _;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Past either, the whole process tree is killed.
#[derive(Clone, Copy)]
struct Limits {
    timeout: Duration,
    max_bytes: usize,
}

const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(10),
    max_bytes: 8 * 1024 * 1024,
};

/// An id that reads neither as an option nor as a path.
pub(super) fn valid_id(id: &str) -> bool {
    id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Inside a distro the root is given in its own dialect.
pub(super) fn project_argument(root: &str, distro: Option<&str>) -> String {
    distro
        .and_then(|_| crate::wsl::wsl_unc_to_linux(root))
        .map_or_else(|| root.to_string(), |(_, linux)| linux)
}

/// FR-1: the feature's status when the ticket was taken, else the ticket.
fn args(feature: Option<&str>, ticket: &str, root: &str) -> Vec<String> {
    let head = match feature {
        Some(feature) => ["autopilot", feature, "--status"],
        None => ["ticket", "show", ticket],
    };
    head.into_iter()
        .chain(["--json", "--project", root])
        .map(String::from)
        .collect()
}

fn failed(why: &str) -> AppError {
    AppError::new(ErrorCode::CohorteReadFailed, why)
}

/// One run: its whole stdout, only when it exited 0 within the limits.
fn run(command: CommandBuilder, limits: Limits) -> Result<Vec<u8>, AppError> {
    match bounded(command, limits)? {
        (out, true) => Ok(out),
        (_, false) => Err(failed("Cohorte failed")),
    }
}

/// [`run`] under the read limits, for the chosen epic's two reads.
pub(super) fn succeeded(command: CommandBuilder) -> Result<Vec<u8>, AppError> {
    run(command, LIMITS)
}

/// [`succeeded`] with its own time limit.
pub(super) fn succeeded_within(
    command: CommandBuilder,
    timeout: Duration,
) -> Result<Vec<u8>, AppError> {
    run(command, Limits { timeout, ..LIMITS })
}

/// The same run, whatever it exited with: for an answer that is read by its content.
pub(super) fn answered(command: CommandBuilder) -> Result<Vec<u8>, AppError> {
    bounded(command, LIMITS).map(|(out, _)| out)
}

/// One run within the limits: its whole stdout, and whether it exited 0.
fn bounded(command: CommandBuilder, limits: Limits) -> Result<(Vec<u8>, bool), AppError> {
    let deadline = Instant::now() + limits.timeout;
    let child = command
        .stdout(Stdio::piped())
        .start_owned()
        .map_err(|_| failed("Cohorte did not start"))?;
    // Dropping it kills the tree, whichever way this returns.
    let running = Running::new(child);
    let stdout = running
        .child
        .take_stdout()
        .ok_or_else(|| failed("Cohorte did not start"))?;
    let (tx, rx) = std::sync::mpsc::channel();
    let cap = limits.max_bytes as u64 + 1;
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = stdout.take(cap).read_to_end(&mut out);
        let _ = tx.send(read.map(|_| out));
    });
    let timed_out = || failed("Cohorte did not answer in time");
    let out = rx
        .recv_timeout(limits.timeout)
        .map_err(|_| timed_out())?
        .map_err(|_| failed("Cohorte's answer could not be read"))?;
    if out.len() > limits.max_bytes {
        return Err(failed("Cohorte's answer is too large"));
    }
    loop {
        match running.child.try_wait() {
            Ok(Some(status)) => return Ok((out, status.success())),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => return Err(timed_out()),
            Err(_) => return Err(failed("Cohorte failed")),
        }
    }
}

/// One read within the usual limits, as [`run`] does them.
pub(super) fn read_once(command: CommandBuilder) -> Result<Vec<u8>, AppError> {
    run(command, LIMITS)
}

/// How one `cohorte` run of a group is built.
pub(super) type Commands<'a> = &'a dyn Fn(Kind, &GroupKey, &[String]) -> CommandBuilder;

/// The ticket in the last known state, with ids safe to put in an argv. The hub is only locked
/// for this.
pub(super) fn find(hub: &Hub, project_id: &str, id: &str) -> Result<Located, AppError> {
    let invalid = || AppError::new(ErrorCode::InvalidInput, "no such Cohorte ticket");
    if !valid_id(id) {
        return Err(invalid());
    }
    let found = hub.locate(project_id, id).ok_or_else(invalid)?;
    if found.feature_id.as_deref().is_some_and(|f| !valid_id(f)) {
        return Err(invalid());
    }
    Ok(found)
}

/// The project's root as `--project` takes it.
pub(super) fn root_argument(found: &Located) -> String {
    project_argument(&found.root, found.key.distro.as_deref())
}

/// `francois:cohorte:ticket`.
pub(super) fn ticket(
    hub: &Hub,
    project_id: &str,
    id: &str,
) -> Result<CohorteTicketDetail, AppError> {
    ticket_with(hub, project_id, id, &command::command, TIMEOUT)
}

/// The page's read: the ticket, and what its stage asks when it asks something.
pub(super) fn ticket_with(
    hub: &Hub,
    project_id: &str,
    id: &str,
    commands: Commands,
    second: Duration,
) -> Result<CohorteTicketDetail, AppError> {
    let found = find(hub, project_id, id)?;
    let mut detail = read_found(&found, project_id, id, commands)?;
    // FR-5: without it the page still shows the question, and the terminal.
    let _ = read_request(&found, id, &mut detail, None, commands, second);
    Ok(detail)
}

/// FR-1: the second read, made only for a `question` ask. An error: it failed, so nothing is
/// known of the request. `wanted` is the request being answered; `None` reads the page's (FR-2).
pub(super) fn read_request(
    found: &Located,
    id: &str,
    detail: &mut CohorteTicketDetail,
    wanted: Option<&str>,
    commands: Commands,
    timeout: Duration,
) -> Result<(), AppError> {
    let Some(ask) = detail
        .ask
        .as_mut()
        .filter(|ask| ask.kind == CohorteAsk::Question)
    else {
        return Ok(());
    };
    let args = super::changes::more_args(id, &root_argument(found));
    let out = succeeded_within(commands(Kind::Read, &found.key, &args), timeout)?;
    let value = serde_json::from_slice(&out)
        .ok()
        .filter(|value| act::is_schema(value, "cohorte.ticket-detail/"))
        .ok_or_else(|| failed("Cohorte's answer is unreadable"))?;
    ask.request = question::stage_request(&value, wanted);
    Ok(())
}

/// The time each of the two reads of a ticket is given.
pub(super) const TIMEOUT: Duration = LIMITS.timeout;

/// One read of a ticket, with where its commands run. The hub is only locked to find the ticket.
pub(super) fn reading(
    hub: &Hub,
    project_id: &str,
    id: &str,
) -> Result<(Found, CohorteTicketDetail), AppError> {
    let found = find(hub, project_id, id)?;
    let (value, detail) = answer_of(&found, project_id, id, &command::command)?;
    Ok((found_of(found, &value), detail))
}

/// Where the ticket's commands run, with what its answer says of a detached run.
fn found_of(located: Located, value: &serde_json::Value) -> Found {
    Found {
        drive_running: situation(value, located.lost).drive_running,
        key: located.key,
        root: located.root,
        feature: located.feature_id,
    }
}

/// One run that reads a ticket [`find`] returned.
pub(super) fn read_found(
    found: &Located,
    project_id: &str,
    id: &str,
    commands: Commands,
) -> Result<CohorteTicketDetail, AppError> {
    answer_of(found, project_id, id, commands).map(|(_, detail)| detail)
}

/// The same read, with the ticket's title as Cohorte wrote it: what it prints when it asks.
pub(super) fn read_titled(
    found: &Located,
    project_id: &str,
    id: &str,
    commands: Commands,
) -> Result<(CohorteTicketDetail, Option<String>), AppError> {
    let (value, detail) = answer_of(found, project_id, id, commands)?;
    let title = value["ticket"]["title"].as_str().map(String::from);
    Ok((detail, title))
}

/// That run's answer, as Cohorte gave it and as the detail read from it.
fn answer_of(
    found: &Located,
    project_id: &str,
    id: &str,
    commands: Commands,
) -> Result<(serde_json::Value, CohorteTicketDetail), AppError> {
    let answer = match found.feature_id {
        Some(_) => Answer::Autopilot,
        None => Answer::Ticket,
    };
    let args = args(found.feature_id.as_deref(), id, &root_argument(found));
    let out = run(commands(Kind::Read, &found.key, &args), LIMITS)?;
    let value =
        parse_answer(&out, answer).ok_or_else(|| failed("Cohorte's answer is unreadable"))?;
    let detail = read_detail(&value, project_id, id, found.lost);
    Ok((value, detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_ticket_reads_its_autopilot_status() {
        assert_eq!(
            args(Some("feat-1"), "t-1", "/w/app"),
            [
                "autopilot",
                "feat-1",
                "--status",
                "--json",
                "--project",
                "/w/app"
            ]
        );
        assert_eq!(
            args(None, "t-1", "/w/app"),
            ["ticket", "show", "t-1", "--json", "--project", "/w/app"]
        );
    }

    #[test]
    fn an_answer_says_whether_a_detached_run_is_driving_the_ticket() {
        let found = |value: serde_json::Value| {
            let located = Located {
                key: GroupKey::new(None, None),
                root: "/w/app".into(),
                feature_id: Some("f-1".into()),
                lost: false,
            };
            found_of(located, &value)
        };
        let running = found(serde_json::json!({ "drive": { "running": true } }));
        assert!(running.drive_running);
        assert_eq!(
            (running.root.as_str(), running.feature.as_deref()),
            ("/w/app", Some("f-1"))
        );
        for value in [
            serde_json::json!({ "drive": { "running": false } }),
            serde_json::json!({ "drive": null }),
        ] {
            assert!(!found(value.clone()).drive_running, "{value}");
        }
    }

    #[test]
    fn inside_wsl_the_root_is_given_in_its_linux_form() {
        let root = "\\\\wsl$\\Ubuntu\\home\\u\\app";
        assert_eq!(project_argument(root, Some("Ubuntu")), "/home/u/app");
        assert_eq!(project_argument("/w/app", None), "/w/app");
        let args = crate::cohorte::command::wsl_args(
            Kind::Read,
            "Ubuntu",
            None,
            &args(None, "t-1", &project_argument(root, Some("Ubuntu"))),
        );
        assert_eq!(
            args[args.len() - 7..],
            [
                "cohorte",
                "ticket",
                "show",
                "t-1",
                "--json",
                "--project",
                "/home/u/app"
            ]
        );
        assert!(args.contains(&crate::wsl::WSL_EXEC_UNTIL_EOF.to_string()));
    }

    #[test]
    fn an_id_that_could_read_as_an_option_or_a_path_is_refused() {
        for id in ["a", "A-1", "0.x_y-z"] {
            assert!(valid_id(id), "{id}");
        }
        for id in [
            "",
            "-x",
            "--project",
            ".a",
            "_a",
            "a b",
            "a/b",
            "a;b",
            "é",
            "a\n",
        ] {
            assert!(!valid_id(id), "{id:?}");
        }
    }

    mod processes {
        use super::*;
        use crate::cohorte::testutil::*;

        fn limits(timeout: Duration, max_bytes: usize) -> Limits {
            Limits { timeout, max_bytes }
        }

        #[test]
        fn the_output_of_a_clean_exit_is_returned() {
            let fake = FakeCohorte::new("read-ok", "echo '{}'");
            let out = run(fake.launch()(), limits(WAIT, 1024)).unwrap();
            assert_eq!(out, b"{}\n");
        }

        #[test]
        fn a_non_zero_exit_a_missing_program_and_too_much_output_fail() {
            let fake = FakeCohorte::new("read-code", "echo '{}'; exit 3");
            let missing = crate::process_util::spawn("francois-no-such-cohorte-1a2b");
            let large = FakeCohorte::new("read-large", "head -c 4096 /dev/zero; exec sleep 30");
            for command in [fake.launch()(), missing, large.launch()()] {
                let error = run(command, limits(WAIT, 1024)).unwrap_err();
                assert_eq!(error.code, ErrorCode::CohorteReadFailed);
            }
        }

        #[test]
        fn a_read_that_hangs_is_cut_with_its_whole_tree() {
            let fake = FakeCohorte::new("read-hang", SERVE_WITH_CHILD);
            fake.set_hello("{}");
            let launch = fake.launch();
            // Long enough for the stand-in to start and record its processes.
            let timeout = Duration::from_secs(if cfg!(windows) { 15 } else { 3 });
            let started = Instant::now();
            let reader = std::thread::spawn(move || run(launch(), limits(timeout, 1024)));
            // Taken while the read is still waiting.
            let processes = fake.processes();
            assert!(processes.iter().all(Proc::alive), "{processes:?}");
            let error = reader.join().unwrap().unwrap_err();
            assert_eq!(error.code, ErrorCode::CohorteReadFailed);
            assert!(started.elapsed() < timeout + Duration::from_secs(10));
            for process in processes {
                process.wait_until_dead();
            }
        }

        #[test]
        fn a_child_that_closes_stdout_and_stays_is_cut_too() {
            let fake = FakeCohorte::new("read-linger", "exec sleep 30 >&-");
            let error = run(fake.launch()(), limits(Duration::from_millis(500), 1024)).unwrap_err();
            assert_eq!(error.code, ErrorCode::CohorteReadFailed);
        }
    }
}
