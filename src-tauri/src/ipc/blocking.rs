//! Runs a command's body on the runtime's blocking pool (FRAN-177).
//!
//! `#[tauri::command(async)]` keeps a body off the MAIN thread, but it still runs it inline on one
//! of the async runtime's workers — one per logical CPU. A git, `gh` or probe call parks that worker
//! for as long as the child process lives, so a burst of them left no worker to start a command as
//! cheap as `conversation_get_transcript`. Any command that waits on a process goes through here.
//!
//! The job must own what it uses: take an `AppHandle` and resolve state inside it, because a
//! borrowed `State` cannot move to another thread.

use super::{err, ErrorCode, IpcResult};

pub async fn blocking<T, F>(job: F) -> IpcResult<T>
where
    T: serde::Serialize + Send + 'static,
    F: FnOnce() -> IpcResult<T> + Send + 'static,
{
    match tauri::async_runtime::spawn_blocking(job).await {
        Ok(result) => result,
        Err(e) => err(ErrorCode::Internal, format!("command task failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::ok;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    /// Holds every job that waits on it until it opens, or until `CAP` so a failing run ends.
    #[derive(Default)]
    struct Gate(Mutex<bool>, Condvar);
    const CAP: Duration = Duration::from_secs(20);

    impl Gate {
        fn wait(&self) {
            let open = self.0.lock().unwrap();
            drop(self.1.wait_timeout_while(open, CAP, |open| !*open).unwrap());
        }
        fn open(&self) {
            *self.0.lock().unwrap() = true;
            self.1.notify_all();
        }
    }

    fn workers() -> usize {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    }

    /// The bug's shape: more waiting commands than workers, then one cheap command. The cheap one
    /// must run while every other is still waiting.
    #[test]
    fn a_cheap_command_runs_while_blocking_ones_outnumber_the_workers() {
        let gate = Arc::new(Gate::default());
        let parked: Vec<_> = (0..workers() * 2)
            .map(|_| {
                let gate = gate.clone();
                tauri::async_runtime::spawn(blocking(move || {
                    gate.wait();
                    ok(())
                }))
            })
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        tauri::async_runtime::spawn(async move { tx.send(()) });
        let ran = rx.recv_timeout(CAP / 2);
        gate.open();
        for job in parked {
            assert!(tauri::async_runtime::block_on(job).is_ok());
        }
        assert!(ran.is_ok(), "the cheap command waited for a free worker");
    }

    #[test]
    fn a_panicking_job_resolves_as_an_internal_error() {
        let out: IpcResult<()> = tauri::async_runtime::block_on(blocking(|| panic!("boom")));
        let json = serde_json::to_value(out).unwrap();
        assert_eq!(json["ok"], false);
        assert_eq!(json["error"]["code"], "INTERNAL");
    }
}
