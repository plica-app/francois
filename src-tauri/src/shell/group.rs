// ---------- ending a Cohorte terminal's process group ----------
//
// The hang-up only reaches the program that was started. A Cohorte terminal's whole process
// group is therefore killed once the program has had time to react. A `--detach` drive leaves
// for a group of its own and is not touched. Unix only: `Shared::group` stays `None` on Windows.
//
// `Shared::group` is `Some(pid)` exactly while that process is not reaped, so the pid, and the
// group it leads, are still the ones this shell started. Reaping and killing both happen under
// the `Shared` lock, and a closing shell is not reaped before its group is killed.

use super::{Shared, ShellEntry};
use portable_pty::Child;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// On a hang-up, Cohorte 1.10.0 stops its agents itself (up to 4 s) and records where the ticket
/// stands. Its agents are in process groups of their own, so killing Cohorte early would leave
/// them working unseen, which is worse than waiting.
///
/// Quitting Francois only hangs up: no group is killed, including one still waiting here, and
/// quitting is never delayed.
const HANG_UP_GRACE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 10 });
const REAP_POLL: Duration = Duration::from_millis(20);

/// Mark `entry` disposed and hang its program up. `Some`: its group is still to be killed.
pub(super) fn hang_up(entry: &mut ShellEntry) -> Option<Arc<Mutex<Shared>>> {
    let mut shared = entry.shared.lock().unwrap();
    shared.disposed = true;
    shared.closing = shared.group.is_some();
    // Once reaped, the pid may be another process's.
    if shared.alive {
        let _ = entry.killer.kill();
    }
    shared.closing.then(|| entry.shared.clone())
}

fn kill_group(shared: &Mutex<Shared>) {
    let mut shared = shared.lock().unwrap();
    #[cfg(unix)]
    if let Some(pid) = shared.group.and_then(|pid| i32::try_from(pid).ok()) {
        // SAFETY: `pid` is our own unreaped child, a session leader since its spawn. Never 0
        // or 1, which would name other processes.
        if pid > 1 {
            unsafe { libc::killpg(pid, libc::SIGKILL) };
        }
    }
    shared.closing = false;
}

/// Kill the group after the grace period, off the caller's thread.
pub(super) fn kill_later(shared: Arc<Mutex<Shared>>) {
    std::thread::spawn(move || {
        std::thread::sleep(HANG_UP_GRACE);
        kill_group(&shared);
    });
}

/// Record that the program is reaped, under the same lock as the reaping where there is a group.
fn reaped(shared: &mut Shared, code: i32) -> i32 {
    shared.alive = false;
    shared.exit_code = Some(code);
    shared.group = None;
    code
}

/// The exit code of a shell's program, once it has ended.
pub(super) fn wait_exit(child: &mut (dyn Child + Send + Sync), shared: &Mutex<Shared>) -> i32 {
    let code = |status: portable_pty::ExitStatus| status.exit_code() as i32;
    if shared.lock().unwrap().group.is_none() {
        let ended = child.wait().map(code).unwrap_or(-1);
        return reaped(&mut shared.lock().unwrap(), ended);
    }
    loop {
        {
            let mut shared = shared.lock().unwrap();
            if !shared.closing {
                let ended = match child.try_wait() {
                    Ok(None) => None,
                    Ok(Some(status)) => Some(code(status)),
                    Err(_) => Some(-1),
                };
                if let Some(code) = ended {
                    return reaped(&mut shared, code);
                }
            }
        }
        std::thread::sleep(REAP_POLL);
    }
}
