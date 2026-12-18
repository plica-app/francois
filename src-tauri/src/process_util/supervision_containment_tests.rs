//! PLIC-31 (MI-11 M-c): every agent launch is in a job before it runs anything — the CLI pipe's
//! caller check (`cli::transport_windows::peer_origin`) is only as good as that.

#[cfg(windows)]
use super::*;
use std::path::Path;

/// Nothing of a child started in a job runs before it is in the job: a child that writes a file
/// as its first act has not written it yet when the job is attached, however late that is.
#[cfg(windows)]
#[test]
fn nothing_of_the_child_runs_before_it_is_in_its_job() {
    use std::cell::Cell;
    use std::rc::Rc;
    let dir = std::env::temp_dir().join(format!("fr-plic31-window-{}", crate::ids::uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    for (i, owned) in [false, true].into_iter().enumerate() {
        let marker = dir.join(format!("ran-{i}"));
        let seen = Rc::new(Cell::new(None));
        let (m, s) = (marker.clone(), seen.clone());
        BEFORE_ATTACH.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                std::thread::sleep(Duration::from_millis(1500));
                s.set(Some(m.exists()));
            }))
        });
        // Writes the file first, then stays alive past the late attach.
        let b = crate::process_util::spawn("cmd").args([
            "/c",
            "echo",
            "x>",
            marker.to_str().unwrap(),
            "&",
            "ping",
            "-n",
            "4",
            "127.0.0.1",
        ]);
        if owned {
            let c = b.start_owned().unwrap();
            let _ = c.wait();
        } else {
            let mut c = b.start_in_job().unwrap();
            let _ = c.child.wait();
        }
        assert_eq!(
            seen.get(),
            Some(false),
            "start_{}: the child ran before its job was attached",
            if owned { "owned" } else { "in_job" }
        );
        assert!(marker.exists(), "the child ran once resumed");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A PTY child wrapped by [`contain_pty_child`] is in a supervised job, and still answers as
/// the child it wraps.
#[cfg(windows)]
#[test]
fn a_pty_child_is_contained_and_still_answers() {
    use portable_pty::{native_pty_system, CommandBuilder, PtySize};
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut cmd = CommandBuilder::new("cmd");
    cmd.args(["/c", "ping", "-n", "2", "127.0.0.1"]);
    let child = pair.slave.spawn_command(cmd).unwrap();
    let mut child = contain_pty_child(child).unwrap();
    let raw = child.as_raw_handle().unwrap();
    assert!(in_supervised_job(raw as _).unwrap());
    assert!(child.process_id().is_some());
    let _ = child.wait();
}

/// Every PTY launch outside the person's own terminal goes through [`contain_pty_child`] (or
/// holds a [`contain_pid`] job): a ratchet over the sources, test modules excluded.
#[test]
fn every_pty_launch_of_an_agent_is_contained() {
    // The person's own terminal (SHELL tab): what runs there is theirs, and a Hameau started
    // there must be able to offer missions (SECURITY.md, accepted risk).
    // Cohorte's confirm run: a confirmed decision hands what follows to a `--detach` background
    // drive that must outlive it, which a kill-on-close job would end (spec §6, accepted risk).
    const OUTSIDE: [&str; 2] = ["shell/commands.rs", "cohorte/confirm.rs"];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut offenders = Vec::new();
    let mut stack = vec![src.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs")
                || p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .ends_with("_tests.rs")
            {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
            let body = text.split("#[cfg(test)]\nmod ").next().unwrap();
            let rel = p
                .strip_prefix(&src)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if body.contains(".spawn_command(")
                && !body.contains("contain_pty_child(")
                && !body.contains("contain_pid")
                && !OUTSIDE.contains(&rel.as_str())
            {
                offenders.push(rel);
            }
        }
    }
    offenders.sort();
    assert_eq!(offenders, Vec::<String>::new(), "PTY launches with no job");
}
