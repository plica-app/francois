//! Fixtures shared by this domain's tests: temp trees and a `/bin/sh` stand-in for `cohorte`.

use std::path::PathBuf;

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
#[cfg(unix)]
pub(super) fn hello(root: &str, ids: &[&str]) -> String {
    let tickets: Vec<_> = ids
        .iter()
        .map(|id| serde_json::json!({"project": {"root": root}, "id": id, "status": "backlog"}))
        .collect();
    serde_json::json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": tickets})
        .to_string()
}

#[cfg(unix)]
pub(super) use unix::*;

#[cfg(unix)]
mod unix {
    use super::TempDir;
    use crate::cohorte::stream::{Launch, Timing};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// Every run: the hello, then silence.
    pub(in crate::cohorte) const SERVE: &str = "cat hello; exec sleep 30";

    pub(in crate::cohorte) const SERVE_WITH_CHILD: &str =
        "sleep 30 & echo $! >> pids; echo $$ >> pids; cat hello; wait";

    /// Run 1 is the stream: change lines once `trigger` (then `again`) exists. Later runs are
    /// reads, slowed down when `slow` exists.
    pub(in crate::cohorte) const CHANGING: &str = r#"
if [ "$run" -eq 1 ]; then
  cat hello
  while [ ! -f trigger ]; do sleep 0.02; done
  echo '{}'; echo '{}'; echo '{}'
  while [ ! -f again ]; do sleep 0.02; done
  echo '{}'; echo '{}'
  exec sleep 30
fi
if [ -f slow ]; then sleep 0.3; fi
cat hello
exec sleep 30
"#;

    pub(in crate::cohorte) struct FakeCohorte(TempDir);

    impl FakeCohorte {
        pub(in crate::cohorte) fn new(tag: &str, body: &str) -> Self {
            let dir = TempDir::new(tag);
            dir.write(
                "script",
                &format!(
                    "cd \"$(dirname \"$0\")\"\necho x >> runs\nrun=$(($(wc -l < runs)))\n{body}\n"
                ),
            );
            FakeCohorte(dir)
        }

        /// Through `/bin/sh <script>`: exec'ing a just-written file can hit ETXTBSY.
        pub(in crate::cohorte) fn launch(&self) -> Launch {
            let script = self.0.path("script");
            Arc::new(move || crate::process_util::spawn("/bin/sh").arg(&script))
        }

        pub(in crate::cohorte) fn set_hello(&self, line: &str) {
            self.0.write("hello.next", &format!("{line}\n"));
            std::fs::rename(self.0.path("hello.next"), self.0.path("hello")).unwrap();
        }

        pub(in crate::cohorte) fn touch(&self, name: &str) {
            self.0.write(name, "");
        }

        pub(in crate::cohorte) fn runs(&self) -> usize {
            std::fs::read_to_string(self.0.path("runs"))
                .map(|s| s.lines().count())
                .unwrap_or(0)
        }

        pub(in crate::cohorte) fn wait_for_runs(&self, n: usize) {
            eventually(|| self.runs() >= n);
        }

        pub(in crate::cohorte) fn pids(&self) -> Vec<i32> {
            std::fs::read_to_string(self.0.path("pids"))
                .unwrap()
                .lines()
                .map(|l| l.trim().parse().unwrap())
                .collect()
        }
    }

    pub(in crate::cohorte) fn fast_timing() -> Timing {
        Timing {
            debounce: Duration::from_millis(60),
            read_timeout: Duration::from_millis(1500),
            backoff_first: Duration::from_millis(60),
            backoff_max: Duration::from_millis(240),
        }
    }

    pub(in crate::cohorte) fn eventually(done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "condition never held");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub(in crate::cohorte) fn alive(pid: i32) -> bool {
        // SAFETY: signal 0 only tests for existence.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    pub(in crate::cohorte) fn wait_until_dead(pid: i32) {
        eventually(|| !alive(pid));
    }
}
