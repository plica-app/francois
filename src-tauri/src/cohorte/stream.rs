//! FR-3..FR-6: one worker thread per group. It owns the long `cohorte watch` stream and, on any
//! later line, a second short one whose `hello` replaces the state.

use super::document::{parse_hello, Document, Hello};
use super::GroupKey;
use crate::process_util::{spawn, CommandBuilder, FrameReader, OwnedChild};
use std::io::BufReader;
use std::process::{ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROGRAM: &str = "cohorte";
const WATCH: [&str; 3] = ["watch", "--all", "--json"];
const CONFIG_DIR: &str = "CLAUDE_CONFIG_DIR";
const RUN_ID: &str = "COHORTE_RUN_ID";
/// The private name a Windows folder crosses into a distro under.
const PRIVATE_DIR: &str = "FRANCOIS_COHORTE_DIR";
/// Run inside the distro, after the login shell has read the profile, so that the profile's own
/// `CLAUDE_CONFIG_DIR` cannot win. A folder that did not cross ends it rather than let `cohorte`
/// read another one.
const WINDOWS_FOLDER: &str = r#"export CLAUDE_CONFIG_DIR="${FRANCOIS_COHORTE_DIR:?}"; unset FRANCOIS_COHORTE_DIR; exec "$@""#;

/// The command of one `cohorte watch`, run for the stream and for each re-read.
pub(super) type Launch = Arc<dyn Fn() -> CommandBuilder + Send + Sync>;

#[derive(Clone, Copy)]
pub(super) struct Timing {
    pub(super) debounce: Duration,
    pub(super) read_timeout: Duration,
    pub(super) backoff_first: Duration,
    pub(super) backoff_max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            debounce: Duration::from_millis(300),
            read_timeout: Duration::from_secs(10),
            backoff_first: Duration::from_secs(5),
            backoff_max: Duration::from_secs(60),
        }
    }
}

pub(super) enum Report {
    Ready(Document),
    Unavailable,
    /// Unavailable, and not retried.
    Unsupported,
}

/// FR-5: 5 s, doubling to 60 s.
pub(super) struct Backoff {
    first: Duration,
    max: Duration,
    next: Duration,
}

impl Backoff {
    pub(super) fn new(first: Duration, max: Duration) -> Self {
        Backoff {
            first,
            max,
            next: first,
        }
    }

    pub(super) fn step(&mut self) -> Duration {
        let current = self.next;
        self.next = (current * 2).min(self.max);
        current
    }

    pub(super) fn reset(&mut self) {
        self.next = self.first;
    }
}

pub(super) fn watch_command(key: &GroupKey) -> CommandBuilder {
    cohorte_command(key, &WATCH.map(String::from))
}

/// [`watch_command`], given the command that starts the resolved `cohorte` on this host.
#[cfg(test)]
pub(super) fn watch_command_with(key: &GroupKey, native: CommandBuilder) -> CommandBuilder {
    cohorte_command_with(key, &WATCH.map(String::from), native)
}

/// Any `cohorte` run of a group. FR-3: argv only, `cohorte`'s stdin closed, `COHORTE_RUN_ID`
/// removed; FR-2 for `CLAUDE_CONFIG_DIR`.
pub(super) fn cohorte_command(key: &GroupKey, args: &[String]) -> CommandBuilder {
    cohorte_command_with(key, args, spawn(program()))
}

/// [`cohorte_command`], given the command that starts the resolved `cohorte` on this host. A WSL
/// run does not use it: the distro finds its own.
fn cohorte_command_with(key: &GroupKey, args: &[String], native: CommandBuilder) -> CommandBuilder {
    let folder = key.folder.as_deref();
    let command = match key.distro.as_deref() {
        Some(distro) => {
            // Piped and held open: its EOF is what ends the program inside the distro.
            let command = spawn("wsl.exe")
                .args(wsl_args(distro, folder, args))
                .stdin(Stdio::piped());
            let command = command.configure(|c| {
                c.env_remove(CONFIG_DIR);
            });
            // A Windows folder crosses the boundary through WSLENV (`/p` translates it).
            match windows_folder(folder) {
                Some(dir) => command.env(PRIVATE_DIR, dir).env(
                    "WSLENV",
                    crate::wsl::merge_wsl_env(
                        std::env::var("WSLENV").ok().as_deref(),
                        &[&format!("{PRIVATE_DIR}/up")],
                    ),
                ),
                None => command,
            }
        }
        None => {
            let command = native.args(args);
            match folder {
                Some(dir) => command.env(CONFIG_DIR, dir),
                None => command.configure(|c| {
                    c.env_remove(CONFIG_DIR);
                }),
            }
        }
    };
    command.configure(|c| {
        c.env_remove(RUN_ID);
    })
}

/// On Windows an npm CLI is a `.cmd` shim, which a bare name does not find. Resolved on every
/// spawn, so installing Cohorte later is picked up by the next retry.
fn program() -> std::path::PathBuf {
    if cfg!(windows) {
        if let Some(path) = crate::process_util::resolve_program(PROGRAM) {
            return path;
        }
    }
    PROGRAM.into()
}

/// The folder when it is a Windows one, not one inside a distro.
fn windows_folder(folder: Option<&str>) -> Option<&str> {
    folder.filter(|f| !crate::wsl::is_wsl_unc_path(f))
}

/// The `wsl.exe` argv running `cohorte <command>` inside `distro`.
pub(super) fn wsl_args(distro: &str, folder: Option<&str>, command: &[String]) -> Vec<String> {
    let mut args: Vec<String> = [
        "-d",
        distro,
        "--exec",
        "bash",
        "-lc",
        crate::wsl::WSL_EXEC_UNTIL_EOF,
        "_",
        "env",
        "-u",
        RUN_ID,
    ]
    .map(String::from)
    .to_vec();
    match folder {
        None => args.extend(["-u".into(), CONFIG_DIR.into()]),
        // A folder inside a distro, in that distro's own dialect.
        Some(dir) => {
            if let Some((_, linux)) = crate::wsl::wsl_unc_to_linux(dir) {
                args.push(format!("{CONFIG_DIR}={linux}"));
            }
        }
    }
    if windows_folder(folder).is_some() {
        args.extend(["sh", "-c", WINDOWS_FOLDER, "_"].map(String::from));
    }
    args.push(PROGRAM.into());
    args.extend_from_slice(command);
    args
}

pub(super) struct Worker {
    tx: Sender<Msg>,
    thread: std::thread::JoinHandle<()>,
}

enum Msg {
    Stop,
    /// A child's first line.
    First(u64, String),
    /// Any later line: only that something changed.
    Changed(u64),
    Closed(u64),
}

impl Worker {
    pub(super) fn start(
        launch: Launch,
        timing: Timing,
        report: impl Fn(Report) + Send + 'static,
    ) -> Worker {
        let (tx, rx) = std::sync::mpsc::channel();
        let runner = Runner {
            launch,
            timing,
            report: Box::new(report),
            tx: tx.clone(),
            rx,
            generation: 0,
        };
        let thread = std::thread::spawn(move || runner.run());
        Worker { tx, thread }
    }

    /// Kills the children and returns once they are gone.
    pub(super) fn stop(self) {
        let _ = self.tx.send(Msg::Stop);
        let _ = self.thread.join();
    }
}

/// A running `cohorte`. Dropping it kills its whole process tree.
pub(super) struct Running {
    pub(super) child: OwnedChild,
    /// Only piped for WSL.
    stdin: Option<ChildStdin>,
}

impl Running {
    pub(super) fn new(child: OwnedChild) -> Self {
        let stdin = child.take_stdin();
        Running { child, stdin }
    }
}

struct Watch {
    generation: u64,
    /// Held for its drop.
    _running: Running,
}

impl Drop for Running {
    fn drop(&mut self) {
        match self.stdin.take() {
            // EOF first, while `wsl.exe` can still relay it; `close` waits briefly, then kills.
            Some(stdin) => {
                drop(stdin);
                let _ = self.child.close();
            }
            // Reaps a child that already exited before the tree is signalled.
            None => {
                let _ = self.child.try_wait();
            }
        }
    }
}

enum End {
    Stopped,
    Failed,
    Unsupported,
}

struct Runner {
    launch: Launch,
    timing: Timing,
    report: Box<dyn Fn(Report) + Send>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    generation: u64,
}

impl Runner {
    fn run(mut self) {
        let mut backoff = Backoff::new(self.timing.backoff_first, self.timing.backoff_max);
        loop {
            match self.follow(&mut backoff) {
                End::Stopped => return,
                End::Unsupported => {
                    (self.report)(Report::Unsupported);
                    while !matches!(self.rx.recv(), Ok(Msg::Stop) | Err(_)) {}
                    return;
                }
                End::Failed => {
                    (self.report)(Report::Unavailable);
                    if self.stopped_within(backoff.step()) {
                        return;
                    }
                }
            }
        }
    }

    fn stopped_within(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            match self
                .rx
                .recv_timeout(until.saturating_duration_since(Instant::now()))
            {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return true,
                Err(RecvTimeoutError::Timeout) => return false,
                // Late lines of the child that just ended.
                Ok(_) => {}
            }
        }
    }

    fn open(&mut self) -> Option<Watch> {
        let child = (self.launch)().stdout(Stdio::piped()).start_owned().ok()?;
        self.generation += 1;
        let (generation, tx) = (self.generation, self.tx.clone());
        let stdout = child.take_stdout()?;
        std::thread::spawn(move || {
            let mut frames = FrameReader::new(BufReader::new(stdout));
            let mut first = true;
            // A line past 8 MiB ends the read, like a closed pipe.
            while let Ok(Some(line)) = frames.read_frame() {
                if line.trim().is_empty() {
                    continue;
                }
                let message = if std::mem::take(&mut first) {
                    Msg::First(generation, line)
                } else {
                    Msg::Changed(generation)
                };
                if tx.send(message).is_err() {
                    return;
                }
            }
            let _ = tx.send(Msg::Closed(generation));
        });
        Some(Watch {
            generation,
            _running: Running::new(child),
        })
    }

    /// One life of the stream: its `hello`, then a re-read after every batch of changes.
    fn follow(&mut self, backoff: &mut Backoff) -> End {
        let Some(stream) = self.open() else {
            return End::Failed;
        };
        let timing = self.timing;
        let mut hello_by = Some(Instant::now() + timing.read_timeout);
        let mut read: Option<(Watch, Instant)> = None;
        let mut read_due: Option<Instant> = None;
        let mut changed_again = false;
        let mut retry = Backoff::new(timing.backoff_first, timing.backoff_max);

        loop {
            // A due read waits for the one in flight: never two at once.
            let due = read_due.filter(|_| read.is_none());
            let next = [hello_by, due, read.as_ref().map(|(_, by)| *by)]
                .into_iter()
                .flatten()
                .min();
            let message = match next {
                Some(at) => self
                    .rx
                    .recv_timeout(at.saturating_duration_since(Instant::now())),
                None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut read_failed = false;
            match message {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return End::Stopped,
                Ok(Msg::First(generation, line)) if generation == stream.generation => {
                    match parse_hello(&line) {
                        Hello::Read(document) => {
                            hello_by = None;
                            backoff.reset();
                            (self.report)(Report::Ready(document));
                        }
                        Hello::Unsupported => return End::Unsupported,
                        Hello::Invalid => return End::Failed,
                    }
                }
                Ok(Msg::Changed(generation)) if generation == stream.generation => {
                    if read.is_some() {
                        changed_again = true;
                    } else if read_due.is_none() {
                        read_due = Some(Instant::now() + timing.debounce);
                    }
                }
                Ok(Msg::Closed(generation)) if generation == stream.generation => {
                    return End::Failed
                }
                Ok(Msg::First(generation, line)) if is_read(&read, generation) => {
                    read = None;
                    match parse_hello(&line) {
                        Hello::Read(document) => {
                            retry.reset();
                            (self.report)(Report::Ready(document));
                            if std::mem::take(&mut changed_again) {
                                read_due = Some(Instant::now() + timing.debounce);
                            }
                        }
                        Hello::Unsupported => return End::Unsupported,
                        Hello::Invalid => read_failed = true,
                    }
                }
                Ok(Msg::Closed(generation)) if is_read(&read, generation) => read_failed = true,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
            }

            let now = Instant::now();
            if hello_by.is_some_and(|by| now >= by) {
                return End::Failed;
            }
            if read.as_ref().is_some_and(|(_, by)| now >= *by) {
                read_failed = true;
            }
            if !read_failed && read.is_none() && read_due.is_some_and(|due| now >= due) {
                read_due = None;
                changed_again = false;
                match self.open() {
                    Some(watch) => read = Some((watch, now + timing.read_timeout)),
                    None => read_failed = true,
                }
            }
            // The last state stands; the read is tried again.
            if read_failed {
                read = None;
                changed_again = false;
                read_due = Some(now + retry.step());
            }
        }
    }
}

fn is_read(read: &Option<(Watch, Instant)>, generation: u64) -> bool {
    read.as_ref()
        .is_some_and(|(watch, _)| watch.generation == generation)
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::*;

    fn overrides(key: &GroupKey) -> Vec<(String, Option<String>)> {
        watch_command(key).env_overrides()
    }

    fn value<'a>(env: &'a [(String, Option<String>)], name: &str) -> Option<&'a Option<String>> {
        env.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    #[test]
    fn a_folder_sets_the_config_dir_and_the_built_in_account_removes_it() {
        let env = overrides(&GroupKey::new(Some("/cfg"), None));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&Some("/cfg".into())));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), Some(&None));
        let env = overrides(&GroupKey::new(None, None));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&None));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), Some(&None));
    }

    fn wsl_watch_args(distro: &str, folder: Option<&str>) -> Vec<String> {
        wsl_args(distro, folder, &WATCH.map(String::from))
    }

    #[test]
    fn inside_wsl_the_distro_login_shell_runs_cohorte() {
        let args = wsl_watch_args("Ubuntu", None);
        assert_eq!(
            args[..6],
            [
                "-d",
                "Ubuntu",
                "--exec",
                "bash",
                "-lc",
                crate::wsl::WSL_EXEC_UNTIL_EOF
            ]
        );
        assert_eq!(
            args[6..],
            [
                "_",
                "env",
                "-u",
                "COHORTE_RUN_ID",
                "-u",
                "CLAUDE_CONFIG_DIR",
                "cohorte",
                "watch",
                "--all",
                "--json"
            ]
        );
        // A folder inside the distro is passed in its own dialect.
        let args = wsl_watch_args("Ubuntu", Some("\\\\wsl$\\Ubuntu\\home\\u\\.claude"));
        assert!(args.contains(&"CLAUDE_CONFIG_DIR=/home/u/.claude".to_string()));
        // A Windows folder crosses through WSLENV under a private name, and the script exports
        // it after the login shell has read the profile. The folder is never in the argv.
        let args = wsl_watch_args("Ubuntu", Some("C:\\cfg"));
        assert_eq!(
            args[6..],
            [
                "_",
                "env",
                "-u",
                "COHORTE_RUN_ID",
                "sh",
                "-c",
                WINDOWS_FOLDER,
                "_",
                "cohorte",
                "watch",
                "--all",
                "--json"
            ]
        );
        assert!(!args.iter().any(|a| a.contains("cfg")));
        let env = overrides(&GroupKey::new(Some("C:\\cfg"), Some("Ubuntu")));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&None));
        assert_eq!(value(&env, PRIVATE_DIR), Some(&Some("C:\\cfg".into())));
        let wslenv = value(&env, "WSLENV").cloned().flatten().unwrap();
        assert!(wslenv.split(':').any(|e| e == "FRANCOIS_COHORTE_DIR/up"));
    }

    /// Runs what `wsl.exe` is asked to run, from `bash` onwards, under a login profile that
    /// names another folder. `private` is `FRANCOIS_COHORTE_DIR` as it arrives in the distro.
    /// Returns the exit success and what `cohorte` received, if it started.
    fn in_distro(folder: &str, private: Option<&str>) -> (bool, Option<String>) {
        let home = TempDir::new("home");
        home.write(
            ".bash_profile",
            "export CLAUDE_CONFIG_DIR=/from/profile\nexport PATH=\"$HOME/bin:$PATH\"\n",
        );
        // Written by a child: a write handle of ours, inherited by another test's fork, would
        // make the exec fail with ETXTBSY.
        let stand_in = r#"#!/bin/sh
printf %s "$CLAUDE_CONFIG_DIR|${FRANCOIS_COHORTE_DIR-unset}" > "$HOME/got"
"#;
        let written = crate::process_util::spawn(bash())
            .args([
                "-c",
                r#"mkdir -p bin && printf %s "$1" > bin/cohorte && chmod +x bin/cohorte"#,
                "_",
                stand_in,
            ])
            .current_dir(home.path(""))
            .status()
            .unwrap();
        assert!(written.success());

        let argv = wsl_watch_args("Ubuntu", Some(folder));
        assert_eq!(argv[3], "bash");
        let command = crate::process_util::spawn(bash())
            .args(&argv[4..])
            .env("HOME", home.path(""))
            .stdin(Stdio::piped())
            .configure(|c| {
                c.env_remove("NVM_DIR");
                c.env_remove("FRANCOIS_COHORTE_DIR");
            });
        let command = match private {
            Some(value) => command.env("FRANCOIS_COHORTE_DIR", value),
            None => command,
        };
        let child = command.start_owned().unwrap();
        // Held open: its end is what stops the watch.
        let _stdin = child.take_stdin();
        eventually(|| child.try_wait().unwrap().is_some());
        let success = child.wait().unwrap().success();
        (success, std::fs::read_to_string(home.path("got")).ok())
    }

    #[test]
    fn in_the_distro_a_windows_folder_wins_over_the_login_profile() {
        let (success, got) = in_distro("C:\\cfg", Some("/mnt/c/cfg"));
        assert!(success);
        assert_eq!(got.as_deref(), Some("/mnt/c/cfg|unset"));
    }

    #[test]
    fn a_folder_inside_the_distro_wins_over_the_login_profile() {
        let (success, got) = in_distro("\\\\wsl$\\Ubuntu\\home\\u\\.claude", None);
        assert!(success);
        assert_eq!(got.as_deref(), Some("/home/u/.claude|unset"));
    }

    #[test]
    fn a_windows_folder_that_did_not_cross_starts_no_cohorte() {
        for private in [Some(""), None] {
            assert_eq!(in_distro("C:\\cfg", private), (false, None), "{private:?}");
        }
    }

    #[test]
    fn the_backoff_doubles_to_its_ceiling_and_resets() {
        let timing = Timing::default();
        let mut backoff = Backoff::new(timing.backoff_first, timing.backoff_max);
        let steps: Vec<u64> = (0..6).map(|_| backoff.step().as_secs()).collect();
        assert_eq!(steps, [5, 10, 20, 40, 60, 60]);
        backoff.reset();
        assert_eq!(backoff.step().as_secs(), 5);
    }

    mod processes {
        use super::*;

        fn start(fake: &FakeCohorte) -> (Worker, Receiver<Report>) {
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(fake.launch(), fast_timing(), move |r| {
                let _ = tx.send(r);
            });
            (worker, rx)
        }

        fn next(rx: &Receiver<Report>) -> Report {
            rx.recv_timeout(WAIT).expect("a report")
        }

        fn ready_ids(report: Report) -> Vec<String> {
            match report {
                Report::Ready(document) => document.tickets.into_iter().map(|t| t.id).collect(),
                _ => panic!("expected Ready"),
            }
        }

        #[test]
        fn many_changes_cause_one_read_that_replaces_the_state() {
            let fake = FakeCohorte::new("coalesce", CHANGING);
            fake.set_hello(&hello("/w", &["a"]));
            let (worker, rx) = start(&fake);
            assert_eq!(ready_ids(next(&rx)), ["a"]);
            fake.set_hello(&hello("/w", &["b"]));
            fake.touch("trigger");
            assert_eq!(ready_ids(next(&rx)), ["b"]);
            assert!(rx.recv_timeout(QUIET).is_err());
            assert_eq!(fake.runs(), 2);
            worker.stop();
        }

        #[test]
        fn changes_during_a_read_cause_exactly_one_more() {
            let fake = FakeCohorte::new("during", CHANGING);
            fake.set_hello(&hello("/w", &["a"]));
            fake.touch("slow");
            let (worker, rx) = start(&fake);
            next(&rx);
            fake.touch("trigger");
            fake.wait_for_runs(2);
            fake.touch("again");
            next(&rx);
            next(&rx);
            assert!(rx.recv_timeout(2 * QUIET).is_err());
            assert_eq!(fake.runs(), 3);
            worker.stop();
        }

        #[test]
        fn a_failed_read_keeps_the_last_state_and_is_tried_again() {
            let fake = FakeCohorte::new("reread", CHANGING);
            fake.set_hello(&hello("/w", &["a"]));
            let (worker, rx) = start(&fake);
            next(&rx);
            fake.set_hello("boom");
            fake.touch("trigger");
            fake.wait_for_runs(3);
            fake.set_hello(&hello("/w", &["b"]));
            // No `Unavailable` in between: the next report is the good read.
            assert_eq!(ready_ids(next(&rx)), ["b"]);
            worker.stop();
        }

        #[test]
        fn a_stream_that_ends_is_unavailable_and_retried() {
            let fake = FakeCohorte::new("ends", "exit 1");
            let (worker, rx) = start(&fake);
            assert!(matches!(next(&rx), Report::Unavailable));
            assert!(matches!(next(&rx), Report::Unavailable));
            assert!(fake.runs() >= 2);
            worker.stop();
        }

        #[test]
        fn a_missing_program_is_unavailable() {
            let launch: Launch =
                Arc::new(|| crate::process_util::spawn("francois-no-such-cohorte-1a2b"));
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(launch, fast_timing(), move |r| {
                let _ = tx.send(r);
            });
            assert!(matches!(next(&rx), Report::Unavailable));
            worker.stop();
        }

        #[test]
        fn a_silent_stream_is_bounded() {
            let fake = FakeCohorte::new("silent", "exec sleep 30");
            let (worker, rx) = start(&fake);
            assert!(matches!(next(&rx), Report::Unavailable));
            worker.stop();
        }

        #[test]
        fn an_unsupported_schema_is_not_retried() {
            let fake = FakeCohorte::new("schema", SERVE);
            fake.set_hello(r#"{"schema":"cohorte.watch-event/2","type":"hello"}"#);
            let (worker, rx) = start(&fake);
            assert!(matches!(next(&rx), Report::Unsupported));
            assert!(rx.recv_timeout(QUIET).is_err());
            assert_eq!(fake.runs(), 1);
            worker.stop();
        }

        // The `in_the_distro_*` tests are Unix-only: they are the Linux half of a WSL stop
        // (process groups and signals), which Git Bash does not reproduce. Their helpers are
        // therefore unused on Windows.

        /// The in-distro half of a WSL watch, run by the host's `bash`: `body` stands in for
        /// `cohorte`, and the host's piped stdin for what `wsl.exe` relays.
        #[cfg_attr(windows, allow(dead_code))]
        fn wsl_watch(body: &str) -> CommandBuilder {
            crate::process_util::spawn(bash())
                .args(["-c", crate::wsl::WSL_EXEC_UNTIL_EOF, "_", "sh", "-c", body])
                .stdin(Stdio::piped())
        }

        #[cfg_attr(windows, allow(dead_code))]
        fn piped(command: CommandBuilder) -> (crate::process_util::OwnedChild, Receiver<String>) {
            let child = command.stdout(Stdio::piped()).start_owned().unwrap();
            let mut frames = FrameReader::new(BufReader::new(child.take_stdout().unwrap()));
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                while let Ok(Some(line)) = frames.read_frame() {
                    let _ = tx.send(line);
                }
            });
            (child, rx)
        }

        #[cfg_attr(windows, allow(dead_code))]
        fn line(rx: &Receiver<String>) -> Result<String, RecvTimeoutError> {
            rx.recv_timeout(Duration::from_secs(5))
        }

        // Unix-only: relies on `kill` of a process group inside the distro.
        #[cfg(unix)]
        #[test]
        fn in_the_distro_a_closed_host_stdin_ends_the_watch_and_its_children() {
            let (child, rx) = piped(wsl_watch("sleep 30 & echo $!; echo $$; wait"));
            let processes: Vec<Proc> = (0..2)
                .map(|_| Proc::open(line(&rx).unwrap().parse().unwrap()))
                .collect();
            assert!(processes.iter().all(Proc::alive), "{processes:?}");
            drop(child.take_stdin());
            for process in processes {
                process.wait_until_dead();
            }
        }

        // Unix-only: the Linux side of a killed `wsl.exe`.
        #[cfg(unix)]
        #[test]
        fn in_the_distro_the_watch_survives_the_host_tree_only_until_stdin_closes() {
            // What a killed `wsl.exe` leaves behind: the wrapper dies, the watch does not.
            // Behind `wsl.exe` the distro holds no host pipe; here stderr must be let go.
            let (child, rx) = piped(wsl_watch("echo $$; exec sleep 30 2>/dev/null"));
            let process = Proc::open(line(&rx).unwrap().parse().unwrap());
            let stdin = child.take_stdin();
            child.terminate().unwrap();
            drop(stdin);
            process.wait_until_dead();
        }

        // Unix-only: the in-distro script's handling of a closed stdin.
        #[cfg(unix)]
        #[test]
        fn in_the_distro_cohorte_reads_a_closed_stdin_and_ends_the_stream_by_itself() {
            let (child, rx) = piped(wsl_watch("read x || echo closed; exit 3"));
            // Held open for the whole run.
            let _stdin = child.take_stdin();
            assert_eq!(line(&rx).unwrap(), "closed");
            assert_eq!(line(&rx), Err(RecvTimeoutError::Disconnected));
            assert_eq!(child.wait().unwrap().code(), Some(3));
        }

        #[test]
        fn a_worker_closes_the_piped_stdin_before_killing() {
            let dir = TempDir::new("eof");
            let (marker, script) = (dir.path("eof"), dir.path("script"));
            // Answers once, then leaves a trace only if it sees its stdin close.
            dir.write(
                "script",
                &format!(
                    "echo '{}'; while read -r _; do :; done; : > '{}'\n",
                    hello("/w", &["a"]),
                    marker.replace('\\', "/")
                ),
            );
            let launch: Launch = Arc::new(move || {
                crate::process_util::spawn(sh())
                    .arg(&script)
                    .stdin(Stdio::piped())
            });
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(launch, fast_timing(), move |r| {
                let _ = tx.send(r);
            });
            assert_eq!(ready_ids(next(&rx)), ["a"]);
            worker.stop();
            assert!(std::path::Path::new(&marker).is_file());
        }

        #[test]
        fn stopping_kills_the_stream_and_its_children() {
            let fake = FakeCohorte::new("stop", SERVE_WITH_CHILD);
            fake.set_hello(&hello("/w", &["a"]));
            let (worker, rx) = start(&fake);
            next(&rx);
            let processes = fake.processes();
            assert!(processes.iter().all(Proc::alive), "{processes:?}");
            worker.stop();
            for process in processes {
                process.wait_until_dead();
            }
        }
    }
}
