//! What the sign-in terminal receives, and what is left, when a login goes away.
//! A `/bin/sh` stands in for `claude`; no test here runs the real one.

use super::*;
use std::path::PathBuf;
use std::time::Instant;

struct Stand {
    dir: PathBuf,
    state: AccountState,
    child: Box<dyn Child + Send + Sync>,
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = self.child.kill();
        if let Some(pid) = std::fs::read_to_string(self.dir.join("pid"))
            .ok()
            .and_then(|pid| pid.trim().parse::<i32>().ok())
        {
            // SAFETY: the stand-in's own process.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Stand {
    /// `sh -c <script>` as the in-flight login of account `a1`, run from a folder of its own that
    /// holds the login's config folder. Returns once the script has said it is ready.
    fn open(script: &str, existing: bool) -> Stand {
        let dir = std::env::temp_dir().join(format!("francois-login-{}", uuid::Uuid::new_v4()));
        let config = dir.join("config");
        std::fs::create_dir_all(&config).unwrap();
        let mut cmd = CommandBuilder::new("/bin/sh");
        cmd.args(["-c", script]);
        cmd.cwd(&dir);
        let spawn = open_login(cmd, "a1", Some(&config.to_string_lossy()), None, existing)
            .expect("open the stand-in");
        let (_, handle, threads) = spawn.split();
        let state = AccountState::default();
        state.0.lock().unwrap().login = Some(handle);
        // Drained as the reader thread drains it, holding the master open: on macOS a process
        // cannot exit while its terminal output is unread.
        let mut reader = threads.reader;
        std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
        let stand = Stand {
            dir,
            state,
            child: threads.child,
        };
        eventually(|| stand.dir.join("ready").exists());
        stand
    }

    fn got(&self) -> String {
        std::fs::read_to_string(self.dir.join("got")).unwrap_or_default()
    }

    fn config_exists(&self) -> bool {
        self.dir.join("config").exists()
    }

    fn write(&self, data: &str) {
        let mut inner = self.state.0.lock().unwrap();
        let login = inner.login.as_mut().expect("a login in flight");
        login.writer.write_all(data.as_bytes()).unwrap();
        login.writer.flush().unwrap();
    }

    /// Make the login go away, its handle dropped as each caller drops it.
    fn take_away(&self, how: Gone) {
        let mut inner = self.state.0.lock().unwrap();
        match how {
            Gone::Discard => {
                let mut handle = inner.login.take().unwrap();
                discard(&mut handle);
            }
            Gone::HangUp => {
                let mut handle = inner.login.take().unwrap();
                handle.killer.kill().unwrap();
            }
            Gone::Removal => cancel_login_for_account(&mut inner, "a1"),
            Gone::Quit => abandon_login(&mut inner),
        }
        assert!(inner.login.is_none(), "{how:?}");
    }
}

/// The ways a sign-in terminal goes away.
#[derive(Clone, Copy, Debug)]
enum Gone {
    /// Cancelled, timed out, failed or refused.
    Discard,
    /// Succeeded.
    HangUp,
    Removal,
    Quit,
}

fn eventually(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Raw, so that every byte that arrives is in `got` at once; deaf to the hang-up, so that
/// whatever closing typed would still be recorded.
const RECORD: &str = "trap '' HUP; stty raw -echo; echo $$ > pid; : > got; : > ready; \
     exec cat >> got";

#[test]
fn a_login_going_away_types_nothing_into_it() {
    for how in [Gone::Discard, Gone::HangUp, Gone::Removal, Gone::Quit] {
        for existing in [false, true] {
            for typed in ["yes", ""] {
                let stand = Stand::open(RECORD, existing);
                if !typed.is_empty() {
                    stand.write(typed);
                    eventually(|| stand.got() == typed);
                }
                stand.take_away(how);
                std::thread::sleep(Duration::from_millis(300));
                assert_eq!(stand.got(), typed, "{how:?} existing={existing}");
            }
        }
    }
}

#[test]
fn the_hang_up_stops_a_waiting_login_and_only_a_new_sign_ins_folder_goes() {
    for how in [Gone::Discard, Gone::Quit] {
        for existing in [false, true] {
            let mut stand = Stand::open("echo $$ > pid; : > ready; read answer", existing);
            stand.take_away(how);
            eventually(|| stand.child.try_wait().unwrap().is_some());
            assert_eq!(stand.config_exists(), existing, "{how:?}");
        }
    }
}
