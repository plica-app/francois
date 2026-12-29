//! FR-3..FR-6: one worker thread per group. It owns the long `cohorte watch` stream and, on any
//! later line, a second short one whose `hello` replaces the state.

use super::command::PROGRAM;
use super::document::{parse_hello, Document, Hello};
use super::problem::{self, CohorteProblem};
use crate::process_util::{CommandBuilder, FrameReader, OwnedChild};
use std::io::BufReader;
use std::process::{ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// The read failed; `Newer` is retried only on demand, the others on their own too.
    Failed(CohorteProblem),
}

/// How one group reads Cohorte: its command and what a failure to run it means.
pub(super) struct Source {
    pub(super) launch: Launch,
    pub(super) distro: Option<String>,
    /// Whether the program is on the PATH the spawn searches.
    pub(super) on_path: fn() -> bool,
}

impl From<Launch> for Source {
    fn from(launch: Launch) -> Self {
        Source {
            launch,
            distro: None,
            on_path: || crate::process_util::resolve_program(PROGRAM).is_some(),
        }
    }
}

/// How long a process whose output closed gets to exit and to say why.
const EXIT_GRACE: Duration = Duration::from_secs(1);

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

pub(super) struct Worker {
    tx: Sender<Msg>,
    thread: std::thread::JoinHandle<()>,
}

enum Msg {
    Stop,
    /// Read again now.
    Retry,
    /// Something changed that the stream may not announce.
    Reread,
    /// A child's first line.
    First(u64, String),
    /// Any later line: only that something changed.
    Changed(u64),
    Closed(u64),
}

impl Worker {
    pub(super) fn start(
        source: impl Into<Source>,
        timing: Timing,
        report: impl Fn(Report) + Send + 'static,
    ) -> Worker {
        let (tx, rx) = std::sync::mpsc::channel();
        let runner = Runner {
            source: source.into(),
            timing,
            report: Box::new(report),
            tx: tx.clone(),
            rx,
            generation: 0,
        };
        let thread = std::thread::spawn(move || runner.run());
        Worker { tx, thread }
    }

    /// Ends the wait before the next try; ignored by a stream that is running.
    pub(super) fn retry(&self) {
        let _ = self.tx.send(Msg::Retry);
    }

    /// One more read now, without the debounce; after the one in flight, if any. A stream that
    /// is down is tried again at once.
    pub(super) fn reread(&self) {
        let _ = self.tx.send(Msg::Reread);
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
    /// Killed on drop.
    running: Running,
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
    Failed(CohorteProblem),
}

struct Runner {
    source: Source,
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
                End::Failed(problem) => {
                    // A later schema does not fix itself: it waits to be asked again.
                    let on_demand = matches!(problem, CohorteProblem::Newer { .. });
                    (self.report)(Report::Failed(problem));
                    let wait = (!on_demand).then(|| backoff.step());
                    if self.stopped_within(wait) {
                        return;
                    }
                }
            }
        }
    }

    /// Waits for the next try (`None`: until asked); `true` when stopped instead.
    fn stopped_within(&self, wait: Option<Duration>) -> bool {
        let until = wait.map(|wait| Instant::now() + wait);
        loop {
            let message = match until {
                Some(at) => self
                    .rx
                    .recv_timeout(at.saturating_duration_since(Instant::now())),
                None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match message {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return true,
                Ok(Msg::Retry | Msg::Reread) | Err(RecvTimeoutError::Timeout) => return false,
                // Late lines of the child that just ended.
                Ok(_) => {}
            }
        }
    }

    /// Why the stream's output closed.
    fn why_closed(&self, stream: &Watch) -> CohorteProblem {
        let child = &stream.running.child;
        let deadline = Instant::now() + EXIT_GRACE;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return problem::ended(
                        self.source.distro.as_deref(),
                        status.code(),
                        child.exit_diagnostic(EXIT_GRACE),
                    )
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => return CohorteProblem::Unreadable,
            }
        }
    }

    fn open(&mut self) -> Result<Watch, CohorteProblem> {
        let child = (self.source.launch)()
            .stdout(Stdio::piped())
            .start_owned()
            .map_err(|error| {
                problem::not_started(
                    error.kind(),
                    self.source.distro.as_deref(),
                    self.source.on_path,
                )
            })?;
        self.generation += 1;
        let (generation, tx) = (self.generation, self.tx.clone());
        let stdout = child.take_stdout().ok_or(CohorteProblem::Unreadable)?;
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
        Ok(Watch {
            generation,
            running: Running::new(child),
        })
    }

    /// One life of the stream: its `hello`, then a re-read after every batch of changes.
    fn follow(&mut self, backoff: &mut Backoff) -> End {
        let stream = match self.open() {
            Ok(stream) => stream,
            Err(problem) => return End::Failed(problem),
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
                        Hello::Newer(schema) => return End::Failed(problem::newer(&schema)),
                        Hello::Invalid => return End::Failed(CohorteProblem::Unreadable),
                    }
                }
                Ok(Msg::Changed(generation)) if generation == stream.generation => {
                    if read.is_some() {
                        changed_again = true;
                    } else if read_due.is_none() {
                        read_due = Some(Instant::now() + timing.debounce);
                    }
                }
                Ok(Msg::Reread) => {
                    if read.is_some() {
                        changed_again = true;
                    } else {
                        read_due = Some(Instant::now());
                    }
                }
                Ok(Msg::Closed(generation)) if generation == stream.generation => {
                    return End::Failed(self.why_closed(&stream))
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
                        Hello::Newer(schema) => return End::Failed(problem::newer(&schema)),
                        Hello::Invalid => read_failed = true,
                    }
                }
                Ok(Msg::Closed(generation)) if is_read(&read, generation) => read_failed = true,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
            }

            let now = Instant::now();
            if hello_by.is_some_and(|by| now >= by) {
                return End::Failed(CohorteProblem::NoAnswer);
            }
            if read.as_ref().is_some_and(|(_, by)| now >= *by) {
                read_failed = true;
            }
            if !read_failed && read.is_none() && read_due.is_some_and(|due| now >= due) {
                read_due = None;
                changed_again = false;
                match self.open() {
                    Ok(watch) => read = Some((watch, now + timing.read_timeout)),
                    Err(_) => read_failed = true,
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
            start_with(fake, fast_timing())
        }

        fn start_with(fake: &FakeCohorte, timing: Timing) -> (Worker, Receiver<Report>) {
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(fake.launch(), timing, move |r| {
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
        fn a_reread_needs_no_line_and_one_in_flight_is_followed_by_another() {
            let fake = FakeCohorte::new("asked-again", CHANGING);
            fake.set_hello(&hello("/w", &["a"]));
            fake.touch("slow");
            let (worker, rx) = start(&fake);
            next(&rx);
            worker.reread();
            fake.wait_for_runs(2);
            worker.reread();
            next(&rx);
            next(&rx);
            assert!(rx.recv_timeout(2 * QUIET).is_err());
            assert_eq!(fake.runs(), 3);
            worker.stop();
        }

        #[test]
        fn a_reread_does_not_wait_for_the_backoff() {
            let fake = FakeCohorte::new("reread-now", "exit 1");
            let timing = Timing {
                backoff_first: Duration::from_secs(60),
                backoff_max: Duration::from_secs(60),
                ..fast_timing()
            };
            let (worker, rx) = start_with(&fake, timing);
            next(&rx);
            worker.reread();
            next(&rx);
            assert_eq!(fake.runs(), 2);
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

        fn problem_of(report: Report) -> CohorteProblem {
            match report {
                Report::Failed(problem) => problem,
                Report::Ready(_) => panic!("expected a failure"),
            }
        }

        fn missing(on_path: fn() -> bool, distro: Option<&str>) -> Source {
            Source {
                launch: Arc::new(|| crate::process_util::spawn("francois-no-such-cohorte-1a2b")),
                distro: distro.map(String::from),
                on_path,
            }
        }

        /// The first failure of a read that ends by itself, not on the read timeout.
        fn first_problem(source: Source) -> CohorteProblem {
            first_problem_within(source, patient_timing())
        }

        fn first_problem_within(source: Source, timing: Timing) -> CohorteProblem {
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(source, timing, move |r| {
                let _ = tx.send(r);
            });
            let problem = problem_of(next(&rx));
            worker.stop();
            problem
        }

        #[test]
        fn a_stream_that_ends_is_stopped_with_its_last_lines_and_retried() {
            let fake = FakeCohorte::new("ends", "echo one >&2; echo two >&2; exit 1");
            let (worker, rx) = start_with(&fake, patient_timing());
            for _ in 0..2 {
                assert_eq!(
                    problem_of(next(&rx)),
                    CohorteProblem::Stopped {
                        detail: Some("one\ntwo".into())
                    }
                );
            }
            assert!(fake.runs() >= 2);
            worker.stop();
        }

        #[test]
        fn a_native_127_is_stopped_and_inside_wsl_it_is_not_installed() {
            let fake = FakeCohorte::new("code127", "exit 127");
            assert_eq!(
                first_problem(fake.launch().into()),
                CohorteProblem::Stopped { detail: None }
            );
            let source = Source {
                distro: Some("Ubuntu".into()),
                ..Source::from(fake.launch())
            };
            assert_eq!(
                first_problem(source),
                CohorteProblem::NotInstalled {
                    distro: Some("Ubuntu".into())
                }
            );
        }

        #[test]
        fn a_missing_program_is_not_installed() {
            assert_eq!(
                first_problem(missing(|| false, None)),
                CohorteProblem::NotInstalled { distro: None }
            );
            // Present on the PATH, or `wsl.exe` itself missing: not a claim about Cohorte.
            assert_eq!(
                first_problem(missing(|| true, None)),
                CohorteProblem::Unreadable
            );
            assert_eq!(
                first_problem(missing(|| false, Some("Ubuntu"))),
                CohorteProblem::Unreadable
            );
        }

        #[test]
        fn a_silent_stream_does_not_answer() {
            let fake = FakeCohorte::new("silent", "exec sleep 30");
            assert_eq!(
                first_problem_within(fake.launch().into(), fast_timing()),
                CohorteProblem::NoAnswer
            );
        }

        #[test]
        fn noise_another_schema_and_a_closed_output_are_unreadable() {
            // The closed output is Unix-only: on Windows the `.cmd` shim's `cmd.exe` (and Git's
            // bash launcher) still holds the pipe, so the stream never sees it close.
            let closed = (!cfg!(windows)).then_some("exec sleep 30 >&-");
            for body in [
                "echo 'unknown command: watch'; exec sleep 30",
                r#"echo '{"schema":"other/2","type":"hello"}'; exec sleep 30"#,
            ]
            .into_iter()
            .chain(closed)
            {
                let fake = FakeCohorte::new("noise", body);
                assert_eq!(
                    first_problem(fake.launch().into()),
                    CohorteProblem::Unreadable,
                    "{body}"
                );
            }
        }

        #[test]
        fn a_later_schema_waits_to_be_asked_again() {
            let fake = FakeCohorte::new("schema", SERVE);
            fake.set_hello(r#"{"schema":"cohorte.watch-event/2","type":"hello"}"#);
            let (worker, rx) = start_with(&fake, patient_timing());
            let newer = CohorteProblem::Newer {
                schema: "cohorte.watch-event/2".into(),
            };
            assert_eq!(problem_of(next(&rx)), newer);
            assert!(rx.recv_timeout(QUIET).is_err());
            assert_eq!(fake.runs(), 1);
            worker.retry();
            assert_eq!(problem_of(next(&rx)), newer);
            fake.set_hello(&hello("/w", &["a"]));
            worker.retry();
            assert_eq!(ready_ids(next(&rx)), ["a"]);
            worker.stop();
        }

        #[test]
        fn a_retry_does_not_wait_for_the_backoff() {
            let fake = FakeCohorte::new("retry-now", "exit 1");
            let timing = Timing {
                backoff_first: Duration::from_secs(60),
                backoff_max: Duration::from_secs(60),
                ..fast_timing()
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = Worker::start(fake.launch(), timing, move |r| {
                let _ = tx.send(r);
            });
            next(&rx);
            worker.retry();
            next(&rx);
            assert_eq!(fake.runs(), 2);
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
