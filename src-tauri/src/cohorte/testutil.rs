//! Fixtures shared by this domain's tests: temp trees and a `sh` stand-in for `cohorte`, run by
//! `/bin/sh` on Unix and, through a real `cohorte.cmd`, by Git Bash on Windows.

use super::command::{command_with, watch_command_with, Kind};
use super::stream::{Launch, Timing};
use super::GroupKey;
use crate::process_util::CommandBuilder;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) struct TempDir(PathBuf);

impl TempDir {
    pub(super) fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("francois-cohorte-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub(super) fn path(&self, relative: &str) -> String {
        self.0.join(relative).to_string_lossy().into_owned()
    }

    pub(super) fn write(&self, relative: &str, contents: &str) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A `hello` line with one backlog ticket per id, under `root`.
pub(super) fn hello(root: &str, ids: &[&str]) -> String {
    let tickets: Vec<_> = ids
        .iter()
        .map(|id| serde_json::json!({"project": {"root": root}, "id": id, "status": "backlog"}))
        .collect();
    serde_json::json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": tickets})
        .to_string()
}

// ---------- the shells ----------

/// Git Bash: `bin\bash.exe` under the nearest ancestor of the `git` on PATH. Never `bash` from
/// PATH, which on Windows can be the WSL launcher.
#[cfg(windows)]
pub(super) fn bash() -> PathBuf {
    let git = crate::process_util::resolve_program("git")
        .expect("these tests need Git for Windows: no `git` on PATH");
    git.ancestors()
        .skip(1)
        .map(|dir| dir.join("bin").join("bash.exe"))
        .find(|bash| bash.is_file())
        .unwrap_or_else(|| {
            panic!(
                "these tests need Git Bash: no bin\\bash.exe above {}",
                git.display()
            )
        })
}

#[cfg(not(windows))]
pub(super) fn bash() -> PathBuf {
    "bash".into()
}

/// The shell that runs a script file.
pub(super) fn sh() -> PathBuf {
    if cfg!(windows) {
        bash()
    } else {
        "/bin/sh".into()
    }
}

// ---------- the stand-in ----------

/// A `.cmd` plus Git Bash is slow to start on Windows: nothing here counts on less than 5 s.
pub(super) const WAIT: Duration = Duration::from_secs(if cfg!(windows) { 30 } else { 5 });

/// How long "nothing more happens" is watched for.
pub(super) const QUIET: Duration = Duration::from_millis(if cfg!(windows) { 3000 } else { 300 });

/// Shorter than the stand-in's own sleeps, so that a process left behind cannot pass by ending.
const DEATH: Duration = Duration::from_secs(10);

/// `record_child <pid>` / `record <pid>` append the process id the host knows.
#[cfg(not(windows))]
const RECORD: &str = r#"record() { echo "$1" >> pids; }
record_child() { record "$1"; }"#;

/// Git Bash has ids of its own. A child has its final Windows id only once it has exec'd.
#[cfg(windows)]
const RECORD: &str = r#"record() { echo "$(cat "/proc/$1/winpid")" >> pids; }
record_child() { until grep -q sleep "/proc/$1/exename" 2>/dev/null; do sleep 0.05; done; record "$1"; }"#;

/// Every run: the hello, then silence.
pub(super) const SERVE: &str = "cat hello; exec sleep 120";

pub(super) const SERVE_WITH_CHILD: &str = "sleep 120 & record_child $!; record $$; cat hello; wait";

/// Run 1 is the stream: change lines once `trigger` (then `again`) exists. Later runs are
/// reads, slowed down when `slow` exists.
pub(super) const CHANGING: &str = r#"
if [ "$run" -eq 1 ]; then
  cat hello
  while [ ! -f trigger ]; do sleep 0.02; done
  echo '{}'; echo '{}'; echo '{}'
  while [ ! -f again ]; do sleep 0.02; done
  echo '{}'; echo '{}'
  exec sleep 120
fi
if [ -f slow ]; then sleep 0.3; fi
cat hello
exec sleep 120
"#;

/// The program the real launcher is given, for the stand-in in `dir`: on Windows the
/// `cohorte.cmd` found as an install of Cohorte would be; on Unix `/bin/sh <script>`, since
/// exec'ing a just-written file can hit ETXTBSY.
fn program(dir: &str) -> CommandBuilder {
    if cfg!(windows) {
        let cmd = crate::process_util::resolve_program_in(std::ffi::OsStr::new(dir), "cohorte")
            .expect("the stand-in's cohorte.cmd");
        crate::process_util::spawn(cmd)
    } else {
        crate::process_util::spawn(sh()).arg(PathBuf::from(dir).join("script"))
    }
}

pub(super) struct FakeCohorte(TempDir);

impl FakeCohorte {
    pub(super) fn new(tag: &str, body: &str) -> Self {
        let dir = TempDir::new(tag);
        dir.write(
            "script",
            &format!(
                "cd \"$(dirname \"$0\")\"\n\
                 echo \"$@\" > args\n\
                 printf %s \"${{CLAUDE_CONFIG_DIR-unset}}\" > config_dir\n\
                 printf %s \"${{COHORTE_RUN_ID-unset}}\" > run_id\n\
                 {RECORD}\n\
                 echo x >> runs\nrun=$(($(wc -l < runs)))\n{body}\n"
            ),
        );
        #[cfg(windows)]
        dir.write(
            "cohorte.cmd",
            &format!(
                "@echo off\r\ncd /d \"%~dp0\"\r\n\"{}\" script %*\r\n",
                bash().display()
            ),
        );
        FakeCohorte(dir)
    }

    pub(super) fn path(&self, name: &str) -> String {
        self.0.path(name)
    }

    /// The real launcher's arguments and environment for `key`, on top of an inherited run id
    /// that it must remove.
    pub(super) fn launch_for(&self, key: &GroupKey) -> Launch {
        let (dir, key) = (self.0.path(""), key.clone());
        Arc::new(move || watch_command_with(&key, program(&dir).env("COHORTE_RUN_ID", "inherited")))
    }

    /// [`Self::launch_for`] for one run of any kind and argv.
    pub(super) fn commands(&self) -> impl Fn(Kind, &GroupKey, &[String]) -> CommandBuilder {
        let dir = self.0.path("");
        move |kind, key, args| {
            let native = program(&dir).env("COHORTE_RUN_ID", "inherited");
            command_with(kind, key, args, native)
        }
    }

    pub(super) fn write(&self, name: &str, contents: &str) {
        self.0.write(name, contents);
    }

    /// The built-in account's watch.
    pub(super) fn launch(&self) -> Launch {
        self.launch_for(&GroupKey::new(None, None))
    }

    pub(super) fn set_hello(&self, line: &str) {
        self.0.write("hello.next", &format!("{line}\n"));
        // Windows refuses to replace a file for as long as some process has it open.
        eventually(|| std::fs::rename(self.0.path("hello.next"), self.0.path("hello")).is_ok());
    }

    pub(super) fn touch(&self, name: &str) {
        self.0.write(name, "");
    }

    /// What the last run wrote to `name`.
    pub(super) fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.path(name)).unwrap_or_default()
    }

    pub(super) fn runs(&self) -> usize {
        self.read("runs").lines().count()
    }

    pub(super) fn wait_for_runs(&self, n: usize) {
        eventually(|| self.runs() >= n);
    }

    /// The processes the last [`SERVE_WITH_CHILD`] run recorded. Take them while they run.
    pub(super) fn processes(&self) -> Vec<Proc> {
        eventually(|| self.read("pids").lines().count() >= 2);
        self.recorded()
    }

    /// Every process recorded so far. Take them while they run.
    pub(super) fn recorded(&self) -> Vec<Proc> {
        self.read("pids")
            .lines()
            .map(|l| Proc::open(l.trim().parse().unwrap()))
            .collect()
    }
}

pub(super) fn fast_timing() -> Timing {
    Timing {
        debounce: Duration::from_millis(60),
        read_timeout: Duration::from_millis(if cfg!(windows) { 10_000 } else { 1500 }),
        backoff_first: Duration::from_millis(60),
        backoff_max: Duration::from_millis(240),
    }
}

/// [`fast_timing`] for a test that needs its stand-in's answer: a loaded machine must not turn a
/// slow start into "no answer". Longer than the stand-ins' 30 s sleeps.
pub(super) fn patient_timing() -> Timing {
    Timing {
        read_timeout: Duration::from_secs(60),
        ..fast_timing()
    }
}

fn within(limit: Duration, done: impl Fn() -> bool) {
    let deadline = Instant::now() + limit;
    while !done() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn eventually(done: impl Fn() -> bool) {
    within(WAIT, done);
}

// ---------- an install of Cohorte ----------

/// Writes what it received and prints `answer.json`.
const CLI_JS: &str = r#"
const fs = require('fs'), path = require('path')
const here = (name) => path.join(__dirname, name)
fs.writeFileSync(here('argv.json'), JSON.stringify(process.argv.slice(2)))
fs.appendFileSync(here('runs'), 'x\n')
process.stdout.write(fs.readFileSync(here('answer.json')))
"#;

const ENTRY: &str = "node_modules/@plica/cohorte/bin";

/// An install laid out as npm does on Windows, whose `.cmd` records that it ran.
pub(super) struct Install {
    dir: TempDir,
    node: PathBuf,
}

impl Install {
    pub(super) fn new(answer: &str) -> Self {
        let dir = TempDir::new("install");
        dir.write(
            "cohorte.cmd",
            "@echo off\r\necho ran> \"%~dp0shim-ran\"\r\n",
        );
        dir.write(&format!("{ENTRY}/cli.js"), CLI_JS);
        dir.write(&format!("{ENTRY}/answer.json"), answer);
        Install {
            dir,
            // Missing, it fails these tests: they are never skipped.
            node: crate::process_util::resolve_program("node")
                .expect("these tests need `node` on PATH"),
        }
    }

    pub(super) fn shim(&self) -> PathBuf {
        self.dir.path("cohorte.cmd").into()
    }

    pub(super) fn node(&self) -> PathBuf {
        self.node.clone()
    }

    pub(super) fn answers(&self, out: &str) {
        self.dir.write(&format!("{ENTRY}/answer.json"), out);
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path(&format!("{ENTRY}/{name}"))).unwrap_or_default()
    }

    /// The argv of the last run.
    pub(super) fn argv(&self) -> Vec<String> {
        serde_json::from_str(&self.file("argv.json")).expect("something was sent")
    }

    pub(super) fn sent(&self) -> usize {
        self.file("runs").lines().count()
    }

    pub(super) fn went_through_cmd(&self) -> bool {
        std::path::Path::new(&self.dir.path("shim-ran")).exists()
    }
}

// ---------- processes ----------

#[cfg(not(windows))]
#[derive(Debug)]
pub(super) struct Proc(i32);

#[cfg(not(windows))]
impl Proc {
    pub(super) fn open(pid: u32) -> Self {
        Proc(pid as i32)
    }

    pub(super) fn alive(&self) -> bool {
        // SAFETY: signal 0 only tests for existence.
        unsafe { libc::kill(self.0, 0) == 0 }
    }

    fn terminate(&self) {
        // SAFETY: a plain call on a process this test started.
        unsafe { libc::kill(self.0, libc::SIGKILL) };
    }
}

/// Holds a handle opened while the process runs, so a reused id cannot answer for it.
#[cfg(windows)]
#[derive(Debug)]
pub(super) struct Proc(Option<std::os::windows::io::OwnedHandle>);

#[cfg(windows)]
impl Proc {
    pub(super) fn open(pid: u32) -> Self {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        };
        // SAFETY: a plain call; a non-null handle is owned by nothing else.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
            Proc((!handle.is_null()).then(|| OwnedHandle::from_raw_handle(handle)))
        }
    }

    pub(super) fn alive(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the handle is open for as long as `self`.
        self.0.as_ref().is_some_and(|handle| unsafe {
            WaitForSingleObject(handle.as_raw_handle(), 0) == WAIT_TIMEOUT
        })
    }

    fn terminate(&self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Threading::TerminateProcess;
        if let Some(handle) = &self.0 {
            // SAFETY: the handle is open for as long as `self`.
            unsafe { TerminateProcess(handle.as_raw_handle(), 1) };
        }
    }
}

impl Proc {
    pub(super) fn wait_until_dead(&self) {
        within(DEATH, || !self.alive());
    }

    /// Ends a process that Francois is meant to leave alone.
    pub(super) fn kill(&self) {
        self.terminate();
        self.wait_until_dead();
    }
}
