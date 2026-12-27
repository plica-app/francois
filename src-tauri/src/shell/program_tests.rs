//! A program opened for an owner, and what `shell_*` refuse for a Cohorte ticket's terminal.

use super::*;

fn ticket() -> ShellOwner {
    ShellOwner::Cohorte {
        project_id: "p1".into(),
        ticket_id: "t-1".into(),
    }
}

fn answer<T: serde::Serialize>(result: IpcResult<T>) -> serde_json::Value {
    serde_json::to_value(result).unwrap()
}

#[test]
fn a_cohorte_owner_serializes_to_the_contract_shape() {
    let json = serde_json::json!({"kind": "cohorte", "projectId": "p1", "ticketId": "t-1"});
    assert_eq!(serde_json::to_value(ticket()).unwrap(), json);
    assert_eq!(
        serde_json::from_value::<ShellOwner>(json).unwrap(),
        ticket()
    );
    assert_eq!(ticket().as_session_id(), None);
}

#[test]
fn create_restart_and_rename_are_refused_and_ensure_starts_nothing() {
    let reg = Registry::default();
    let refused = refuse_cohorte(&ticket()).unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidInput);
    for shell_id in [None, Some("unknown")] {
        let data = answer(attach(&reg, &ticket(), shell_id).expect("an answer"));
        assert_eq!(data["error"]["code"], "SHELL_NOT_FOUND", "{shell_id:?}");
    }
    assert_eq!(reg.count_of_owner(&ticket()), 0);
    let unknown = changeable(&reg, "unknown").err().unwrap();
    assert_eq!(unknown.code, ErrorCode::ShellNotFound);
}

// Unix-only: a ConPTY waits for its terminal to answer before the program runs.
#[cfg(unix)]
mod processes {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    struct Stand {
        dir: std::path::PathBuf,
        reg: Registry,
        events: Receiver<ShellEvent>,
        id: String,
    }

    impl Drop for Stand {
        fn drop(&mut self) {
            if let Some(pid) = self.pid() {
                // SAFETY: the stand-in's own process.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Stand {
        /// `sh -c <script>` opened as another domain opens its program.
        fn open(script: &str) -> Stand {
            let stand = Stand::start(ticket(), &["-c", script]);
            stand.wait_ready();
            stand
        }

        /// `/bin/sh <args>` in a folder of its own, as `owner`'s terminal.
        fn start(owner: ShellOwner, args: &[&str]) -> Stand {
            let dir = std::env::temp_dir().join(format!("francois-shell-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            let program = stand_in(&dir, args);
            let reg = Registry::default();
            let (tx, events) = channel();
            let emit = move |event| {
                let _ = tx.send(event);
            };
            let id = open_in(&reg, emit, owner, program).unwrap();
            Stand {
                dir,
                reg,
                events,
                id,
            }
        }

        fn wait_ready(&self) {
            eventually(|| self.dir.join("ready").exists());
        }

        fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
        }

        fn pid(&self) -> Option<i32> {
            self.read("pid").trim().parse().ok()
        }

        fn alive(&self) -> bool {
            // SAFETY: signal 0 only tests for existence.
            self.pid()
                .is_some_and(|pid| unsafe { libc::kill(pid, 0) == 0 })
        }
    }

    fn stand_in(dir: &std::path::Path, args: &[&str]) -> Program {
        let cwd = dir.to_string_lossy().into_owned();
        Program {
            exe: "/bin/sh".into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            name: "stand-in".into(),
            spawn_cwd: Some(cwd.clone()),
            cwd,
            env: vec![
                ("STAND".into(), Some("set".into())),
                ("HOME".into(), None),
                // What an interactive shell would read or write of the developer's.
                ("ENV".into(), None),
                ("HISTFILE".into(), Some("/dev/null".into())),
            ],
        }
    }

    fn session_owner() -> ShellOwner {
        ShellOwner::Session {
            session_id: "s1".into(),
        }
    }

    fn project_owner() -> ShellOwner {
        ShellOwner::Project {
            project_id: "p1".into(),
        }
    }

    /// The ways a terminal goes away.
    #[derive(Clone, Copy, Debug)]
    enum Gone {
        Dispose,
        DisposeSession,
        Restart,
        Quit,
    }

    fn take_away(stand: &Stand, how: Gone) {
        match how {
            Gone::Dispose => assert!(stand.reg.dispose(&stand.id)),
            Gone::DisposeSession => assert_eq!(stand.reg.dispose_session("s1"), 1),
            Gone::Restart => {
                let next = stand_in(&stand.dir, &["-c", ":"]);
                let (pty, _reader, mut child) = open_and_spawn(next, 80, 24).unwrap();
                assert!(stand.reg.restart(&stand.id, pty, fresh_shared()).is_some());
                let _ = child.wait();
            }
            Gone::Quit => stand.reg.kill_all(),
        }
    }

    fn eventually(done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < deadline, "condition never held");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Raw, so that every byte that arrives is in `got` at once.
    const RECORD: &str = "stty raw -echo; echo $$ > pid; : > got; : > ready; exec cat >> got";

    #[test]
    fn it_receives_nothing_until_written_and_then_exactly_those_bytes() {
        // Deaf to the hang-up, so that whatever closing typed would still be recorded.
        let stand = Stand::open(&format!("trap '' HUP; {RECORD}"));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(stand.read("got"), "");
        assert!(matches!(
            stand.reg.write(&stand.id, "yes"),
            WriteOutcome::Ok
        ));
        eventually(|| stand.read("got") == "yes");
        assert!(stand.reg.dispose(&stand.id));
        std::thread::sleep(Duration::from_millis(300));
        // No Enter, no ⌃D: the typed line was never sent.
        assert_eq!(stand.read("got"), "yes");
    }

    #[test]
    fn a_session_or_project_terminal_going_away_types_nothing_into_its_program() {
        let cases = [
            (session_owner(), Gone::Dispose),
            (session_owner(), Gone::DisposeSession),
            (session_owner(), Gone::Restart),
            (session_owner(), Gone::Quit),
            (project_owner(), Gone::Dispose),
            (project_owner(), Gone::Restart),
            (project_owner(), Gone::Quit),
        ];
        // Deaf to the hang-up, so that whatever closing typed would still be recorded.
        let script = format!("trap '' HUP; {RECORD}");
        for (owner, how) in cases {
            for typed in ["yes", ""] {
                let stand = Stand::start(owner.clone(), &["-c", &script]);
                stand.wait_ready();
                if !typed.is_empty() {
                    assert!(matches!(
                        stand.reg.write(&stand.id, typed),
                        WriteOutcome::Ok
                    ));
                    eventually(|| stand.read("got") == typed);
                }
                take_away(&stand, how);
                std::thread::sleep(Duration::from_millis(300));
                assert_eq!(stand.read("got"), typed, "{owner:?} {how:?}");
            }
        }
    }

    #[test]
    fn the_hang_up_alone_ends_an_interactive_shell_and_its_foreground_program() {
        for owner in [session_owner(), project_owner()] {
            for how in [Gone::Dispose, Gone::Quit] {
                let stand = Stand::start(owner.clone(), &["-i"]);
                let line = "echo $$ > pid; \
                    /bin/sh -c 'echo $$ > program; : > ready; exec cat >/dev/null'\n";
                assert!(matches!(stand.reg.write(&stand.id, line), WriteOutcome::Ok));
                stand.wait_ready();
                let shell = stand.pid().unwrap();
                let program = Stray(stand.read("program").trim().parse().unwrap());
                assert_ne!(shell, program.0);
                assert!(process_exists(shell) && process_exists(program.0));
                take_away(&stand, how);
                eventually(|| !process_exists(shell) && !process_exists(program.0));
            }
        }
    }

    #[test]
    fn closing_ends_the_program_and_its_shell() {
        let stand = Stand::open(RECORD);
        assert!(stand.alive());
        assert!(stand.reg.dispose(&stand.id));
        eventually(|| !stand.alive());
        assert!(stand.reg.get_info(&stand.id).is_none());
    }

    fn process_exists(pid: i32) -> bool {
        // SAFETY: signal 0 only tests for existence.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    /// A process the stand-in started, killed with the test.
    struct Stray(i32);

    impl Drop for Stray {
        fn drop(&mut self) {
            // SAFETY: the stand-in's own child.
            unsafe { libc::kill(self.0, libc::SIGKILL) };
        }
    }

    /// Deaf to the hang-up, with a child in its group (`member`) and one in a group of its own
    /// (`detached`), as a `--detach` drive is.
    const DEAF: &str = "trap '' HUP; sleep 60 & echo $! > member; \
         set -m; sleep 60 </dev/null >/dev/null 2>&1 & echo $! > detached; set +m; \
         echo $$ > pid; : > ready; wait";

    fn strays(stand: &Stand) -> (Stray, Stray) {
        let pid = |name| Stray(stand.read(name).trim().parse().unwrap());
        (pid("member"), pid("detached"))
    }

    #[test]
    fn closing_kills_the_group_after_a_grace_period_and_spares_a_detached_child() {
        let stand = Stand::open(DEAF);
        let (member, detached) = strays(&stand);
        let leader = stand.pid().unwrap();
        let started = Instant::now();
        assert!(stand.reg.dispose(&stand.id));
        // Off the caller's thread.
        assert!(started.elapsed() < Duration::from_secs(1));
        // Time to record where the ticket stands.
        std::thread::sleep(Duration::from_secs(1));
        assert!(process_exists(leader) && process_exists(member.0));
        eventually(|| !process_exists(leader) && !process_exists(member.0));
        assert!(process_exists(detached.0));
    }

    #[test]
    fn a_closing_terminal_is_drained_so_that_the_program_can_still_record() {
        // Far more than a PTY buffers: unread, the write blocks until the group is killed.
        let stand = Stand::open(
            "trap 'head -c 1048576 /dev/zero && : > recorded; sleep 30' HUP; \
             echo $$ > pid; : > ready; while :; do sleep 0.1; done",
        );
        let leader = stand.pid().unwrap();
        assert!(stand.reg.dispose(&stand.id));
        eventually(|| stand.dir.join("recorded").exists());
        assert!(process_exists(leader));
        eventually(|| !process_exists(leader));
    }

    #[test]
    fn quitting_only_hangs_up_and_waits_for_nothing() {
        let deaf = Stand::open(DEAF);
        let hearing = Stand::open(RECORD);
        let (member, _detached) = strays(&deaf);
        let leader = deaf.pid().unwrap();
        let started = Instant::now();
        deaf.reg.kill_all();
        hearing.reg.kill_all();
        assert!(started.elapsed() < Duration::from_secs(1));
        eventually(|| !hearing.alive());
        // Past the grace period of a close: no group kill was ever scheduled.
        std::thread::sleep(Duration::from_secs(3));
        assert!(process_exists(leader) && process_exists(member.0));
    }

    #[test]
    fn a_program_that_has_ended_is_no_longer_held_as_a_group_to_kill() {
        let stand = Stand::open("echo $$ > pid; : > ready");
        eventually(|| {
            stand
                .reg
                .get_info(&stand.id)
                .is_some_and(|info| !info.alive)
        });
        // Its pid may now be anyone's: closing kills no group.
        assert!(stand.reg.group_of(&stand.id).is_none());
    }

    #[test]
    fn every_event_and_the_replay_give_their_position_in_utf16_units() {
        // Enough lines for the ring to evict, each with 2- and 4-byte characters (1 and 2 units).
        // A read may cut any one of them, so no single occurrence is relied on.
        let stand = Stand::open(
            "echo $$ > pid; : > ready; i=0; while [ $i -lt 3000 ]; do echo \"é😀$i\"; \
             i=$((i+1)); done",
        );
        let mut output = String::new();
        let mut position = 0u64;
        let next = || stand.events.recv_timeout(Duration::from_secs(10)).unwrap();
        while let ShellEvent::Data { data, end, .. } = next() {
            position += data.encode_utf16().count() as u64;
            assert_eq!(end, position);
            output.push_str(&data);
        }
        let data = answer(attach(&stand.reg, &ticket(), Some(&stand.id)).unwrap());
        assert_eq!(data["data"]["replayEnd"], position);
        let replay = data["data"]["scrollbackReplay"].as_str().unwrap();
        assert!(output.contains("é😀") && output.ends_with("2999\r\n"));
        assert!(output.ends_with(replay));
        assert!((replay.encode_utf16().count() as u64) < position);
    }

    #[test]
    fn its_output_and_its_end_are_reported_and_it_is_attached_by_id() {
        let stand = Stand::open(
            "echo $$ > pid; : > ready; printf '%s|%s' \"$STAND\" \"${HOME-none}\"; exit 3",
        );
        let mut output = String::new();
        let code = loop {
            match stand.events.recv_timeout(Duration::from_secs(10)).unwrap() {
                ShellEvent::Data { data, .. } => output.push_str(&data),
                ShellEvent::Exit {
                    exit_code, owner, ..
                } => {
                    assert_eq!(owner, ticket());
                    break exit_code;
                }
            }
        };
        assert_eq!((output.as_str(), code), ("set|none", 3));
        // Ended, not closed: still attachable, with its output.
        let data = answer(attach(&stand.reg, &ticket(), Some(&stand.id)).unwrap());
        assert_eq!(data["data"]["scrollbackReplay"], "set|none");
        assert_eq!(data["data"]["exitCode"], 3);
        let renamed = changeable(&stand.reg, &stand.id).err().unwrap();
        assert_eq!(renamed.code, ErrorCode::InvalidInput);
    }
}
