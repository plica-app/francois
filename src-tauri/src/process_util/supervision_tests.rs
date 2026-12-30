use super::*;
use std::io::{BufReader, Cursor};

#[test]
#[ignore = "subprocess fixture, launched only with a test-specific environment"]
fn native_child_fixture() {
    let Ok(mode) = std::env::var("FRANCOIS_NATIVE_TEST_MODE") else {
        return;
    };
    match mode.as_str() {
        "grandchild" => {
            let mut child = crate::process_util::spawn(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "process_util::supervision::tests::native_child_fixture",
                ])
                .env("FRANCOIS_NATIVE_TEST_MODE", "sleep")
                .stderr(Stdio::inherit())
                .start()
                .unwrap();
            // Deliberately leave a live descendant holding inherited stderr.
            assert!(child.try_wait().unwrap().is_none());
        }
        "sleep" => std::thread::sleep(Duration::from_secs(5)),
        "long-sleep" => std::thread::sleep(Duration::from_secs(60)),
        // Says it ran, naming a child of its own, then stays.
        "tree" => {
            let mut child = crate::process_util::spawn(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "process_util::supervision::tests::native_child_fixture",
                ])
                .env("FRANCOIS_NATIVE_TEST_MODE", "long-sleep")
                .start()
                .unwrap();
            // Deliberately left running: the test's job is what must end it.
            assert!(child.try_wait().unwrap().is_none());
            let marker = std::path::PathBuf::from(std::env::var("FRANCOIS_NATIVE_MARKER").unwrap());
            let draft = marker.with_extension("draft");
            std::fs::write(&draft, child.id().to_string()).unwrap();
            std::fs::rename(draft, marker).unwrap();
            std::thread::sleep(Duration::from_secs(60));
        }
        "eof" => {
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawHandle;
                unsafe {
                    windows_sys::Win32::Foundation::CloseHandle(std::io::stdout().as_raw_handle());
                }
            }
            #[cfg(unix)]
            unsafe {
                libc::close(libc::STDOUT_FILENO);
            }
            std::thread::sleep(Duration::from_secs(5));
            std::process::exit(0);
        }
        "flood" => {
            use std::io::Write;
            std::io::stderr()
                .write_all(&vec![b'x'; 256 * 1024])
                .unwrap();
        }
        "crash" => std::process::exit(7),
        "complain" => {
            use std::io::Write;
            // Straight to the handle: the test harness captures `eprintln!`.
            std::io::stderr()
                .write_all(b"noise one\nnoise two\n\nWARNING: proceeding\nError: Unknown feature flag: nope\n")
                .unwrap();
            std::process::exit(1);
        }
        _ => panic!("unknown fixture"),
    }
}
fn fixture(mode: &str) -> OwnedChild {
    crate::process_util::spawn(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "process_util::supervision::tests::native_child_fixture",
        ])
        .env("FRANCOIS_NATIVE_TEST_MODE", mode)
        .start_owned()
        .unwrap()
}
#[cfg(windows)]
#[test]
fn a_child_runs_nothing_before_it_is_resumed_in_its_job() {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    let marker = std::env::temp_dir().join(format!("francois-job-{}", uuid::Uuid::new_v4()));
    let mut builder = crate::process_util::spawn(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "process_util::supervision::tests::native_child_fixture",
        ])
        .env("FRANCOIS_NATIVE_TEST_MODE", "tree")
        .env("FRANCOIS_NATIVE_MARKER", &marker);
    let (mut child, job) = windows::spawn_suspended(&mut builder.cmd).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert!(!marker.exists(), "it ran while suspended");

    windows::resume(&child).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "it never ran once resumed");
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = std::fs::read_to_string(&marker).unwrap().parse().unwrap();
    std::fs::remove_file(&marker).unwrap();
    // SAFETY: a plain call; the handle, checked non-null, is owned by nothing else.
    let grandchild = unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        assert!(!handle.is_null(), "{}", io::Error::last_os_error());
        OwnedHandle::from_raw_handle(handle)
    };
    // SAFETY: the handle is open.
    let wait = |ms| unsafe { WaitForSingleObject(grandchild.as_raw_handle(), ms) };
    assert_eq!(wait(0), WAIT_TIMEOUT);

    job.terminate().unwrap();
    child.wait().unwrap();
    assert_eq!(
        wait(10_000),
        WAIT_OBJECT_0,
        "the child's own child survived"
    );
}
#[test]
fn leader_exit_does_not_leave_stderr_descendant_blocking_cleanup() {
    let child = fixture("grandchild");
    let started = Instant::now();
    child.wait().unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "cleanup waited for unowned descendant lifetime"
    );
}
#[test]
fn stderr_flood_and_crash_are_drained_and_reaped() {
    let child = fixture("flood");
    assert!(child.wait().unwrap().success());
    let tail = child.diagnostic.lock().unwrap();
    assert_eq!(tail.bytes.len(), DIAGNOSTIC_LIMIT);
    assert!(tail.truncated);
    drop(tail);
    assert!(!fixture("crash").wait().unwrap().success());
}
#[test]
fn stdout_eof_before_process_exit_closes_transport_within_grace() {
    let owner = Arc::new(
        crate::process_util::spawn(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "process_util::supervision::tests::native_child_fixture",
            ])
            .env("FRANCOIS_NATIVE_TEST_MODE", "eof")
            .stdout(Stdio::piped())
            .start_owned()
            .unwrap(),
    );
    let mut frames = owner.take_frames().unwrap();
    let start = Instant::now();
    while frames.read_frame().unwrap().is_some() {}
    drop(frames);
    assert!(owner.try_wait().unwrap().is_some());
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn frames_buffer_split_utf8_and_reject_partial_eof() {
    let bytes = "{\"text\":\"é😀\"}\n{}\n".as_bytes();
    let mut reader = FrameReader::new(BufReader::with_capacity(1, Cursor::new(bytes)));
    assert_eq!(
        reader.read_frame().unwrap().as_deref(),
        Some("{\"text\":\"é😀\"}")
    );
    assert_eq!(reader.read_frame().unwrap().as_deref(), Some("{}"));
    assert!(reader.read_frame().unwrap().is_none());
    let mut reader = FrameReader::new(Cursor::new(b"{\"partial\":"));
    assert_eq!(
        reader.read_frame().unwrap_err().code,
        crate::ipc::ErrorCode::RuntimeProtocolError
    );
}
#[test]
fn oversized_frame_is_rejected_before_unbounded_allocation() {
    let mut reader = FrameReader::new(Cursor::new(vec![b'x'; FRAME_LIMIT + 1]));
    assert_eq!(
        reader.read_frame().unwrap_err().code,
        crate::ipc::ErrorCode::RuntimeProtocolError
    );
}
#[test]
fn diagnostics_keep_only_a_bounded_tail_and_mark_truncation() {
    let mut tail = DiagnosticTail::default();
    tail.push(&vec![b'x'; DIAGNOSTIC_LIMIT + 123]);
    tail.push(b"end");
    assert_eq!(tail.bytes.len(), DIAGNOSTIC_LIMIT);
    assert!(tail.truncated);
    assert!(tail.bytes.ends_with(b"end"));
}
#[test]
fn missing_executable_is_an_honest_spawn_failure() {
    assert!(
        crate::process_util::spawn("francois-no-such-native-cli-394729")
            .start_owned()
            .is_err()
    );
}
#[test]
fn owned_children_are_isolated_and_termination_is_idempotent() {
    fn sleeping() -> OwnedChild {
        #[cfg(windows)]
        let builder = crate::process_util::spawn("powershell.exe").args([
            "-NoProfile",
            "-Command",
            "Start-Sleep -Seconds 30",
        ]);
        #[cfg(unix)]
        let builder = crate::process_util::spawn("sh").args(["-c", "sleep 30"]);
        builder.start_owned().unwrap()
    }
    let one = sleeping();
    let two = sleeping();
    one.terminate().unwrap();
    one.terminate().unwrap();
    assert!(one.try_wait().unwrap().is_some());
    assert!(two.try_wait().unwrap().is_none());
    two.terminate().unwrap();
}

#[test]
fn a_dead_child_explains_itself_with_its_last_stderr_lines() {
    let child = fixture("complain");
    let said = child.exit_diagnostic(Duration::from_secs(8)).unwrap();
    // The cargo test harness prints its own lines around the fixture; the
    // fixture's last words are what must survive, in order.
    assert!(
        said.ends_with("WARNING: proceeding\nError: Unknown feature flag: nope"),
        "{said:?}"
    );
    assert!(said.lines().count() <= 3);
    assert!(!child.wait().unwrap().success());
}
#[test]
fn a_running_child_has_no_exit_diagnostic_yet() {
    let child = fixture("sleep");
    assert_eq!(child.exit_diagnostic(Duration::from_millis(50)), None);
    child.terminate().unwrap();
}
#[test]
fn last_lines_skips_blanks_and_keeps_order() {
    let mut tail = DiagnosticTail::default();
    tail.push(b"a\r\n\n  b  \nc\n\n");
    assert_eq!(tail.last_lines(2).as_deref(), Some("b\nc"));
    assert_eq!(DiagnosticTail::default().last_lines(3), None);
}

/// PLIC-31 (MI-11 N2): a supervised child — and its own children — is found in a live job; this
/// test process is not; once the child's job is gone, nothing is.
#[cfg(windows)]
#[test]
fn a_supervised_tree_is_recognised_by_its_job_and_nothing_else_is() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let me = unsafe { GetCurrentProcess() };
    assert!(
        !in_supervised_job(me).unwrap(),
        "the test process is in no job of ours"
    );
    let owned = fixture("sleep");
    let raw = owned.child.lock().unwrap().as_raw_handle();
    assert!(in_supervised_job(raw as _).unwrap(), "start_owned's child");
    let in_job = crate::process_util::spawn(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "process_util::supervision::tests::native_child_fixture",
        ])
        .env("FRANCOIS_NATIVE_TEST_MODE", "sleep")
        .start_in_job()
        .unwrap();
    let raw2 = in_job.child.as_raw_handle();
    assert!(
        in_supervised_job(raw2 as _).unwrap(),
        "start_in_job's child"
    );
    let _ = owned.terminate();
    drop(owned);
    let plain = crate::process_util::spawn(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "process_util::supervision::tests::native_child_fixture",
        ])
        .env("FRANCOIS_NATIVE_TEST_MODE", "sleep")
        .start()
        .unwrap();
    assert!(
        !in_supervised_job(plain.as_raw_handle() as _).unwrap(),
        "a plain start is in no job"
    );
    let mut plain = plain;
    let _ = plain.kill();
    let _ = plain.wait();
    drop(in_job);
}

/// PLIC-31 (MI-11 N2): a process started elsewhere (a PTY child) is contained by its pid — then
/// found in a supervised job — and dropping the job ends its tree.
#[cfg(windows)]
#[test]
fn a_process_contained_by_pid_is_supervised_and_dies_with_its_job() {
    use std::os::windows::io::AsRawHandle;
    let mut plain = crate::process_util::spawn(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "process_util::supervision::tests::native_child_fixture",
        ])
        .env("FRANCOIS_NATIVE_TEST_MODE", "sleep")
        .start()
        .unwrap();
    assert!(!in_supervised_job(plain.as_raw_handle() as _).unwrap());
    let job = contain_pid(plain.id()).unwrap();
    assert!(in_supervised_job(plain.as_raw_handle() as _).unwrap());
    drop(job);
    let deadline = Instant::now() + Duration::from_secs(5);
    while plain.try_wait().unwrap().is_none() {
        assert!(
            Instant::now() < deadline,
            "the contained process outlived its job"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
