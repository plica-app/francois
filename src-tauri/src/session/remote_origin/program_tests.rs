use super::*;
use crate::session::remote_origin::reason_of;

fn tmp() -> PathBuf {
    let d = std::env::temp_dir().join(format!("fr-plic31-program-{}", crate::session::uuid()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn exe(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

#[test]
fn the_same_file_twice_is_equal_and_a_rewrite_is_not() {
    let d = tmp();
    let p = exe(&d, if cfg!(windows) { "tool.exe" } else { "tool" }, b"v1");
    let a = identify(&p).unwrap();
    assert_eq!(a, identify(&p).unwrap());
    verify(&a).unwrap();
    // An update of the same size, a moment later: the time moves.
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(&p, b"v2").unwrap();
    let e = verify(&a).unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("changed"));
    // A replacement by another file (a new id), whatever its size and time.
    let b = identify(&p).unwrap();
    let other = exe(&d, if cfg!(windows) { "other.exe" } else { "other" }, b"v2");
    std::fs::rename(&other, &p).unwrap();
    assert_ne!(identify(&p).unwrap().file_id, b.file_id);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_relative_path_a_folder_or_a_shim_is_never_a_program() {
    let d = tmp();
    assert!(identify(Path::new("claude.exe")).is_err());
    assert!(identify(&d).is_err());
    if cfg!(windows) {
        for shim in ["claude.cmd", "claude.bat", "claude.ps1", "claude"] {
            let p = exe(&d, shim, b"@echo off");
            let e = identify(&p).unwrap_err();
            assert_eq!(reason_of(&e).as_deref(), Some("unsupported"), "{shim}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn candidates_come_from_known_folders_never_from_path() {
    let d = tmp();
    let home = d.join("home");
    let pf = d.join("pf");
    let on_path = d.join("on-path");
    let env = |v: &str| -> Option<String> {
        match v {
            "USERPROFILE" | "HOME" => Some(home.to_string_lossy().into_owned()),
            "ProgramFiles" | "ProgramW6432" => Some(pf.to_string_lossy().into_owned()),
            "LOCALAPPDATA" => Some("relative\\not-a-base".into()),
            "PATH" => Some(on_path.to_string_lossy().into_owned()),
            _ => None,
        }
    };
    let claude = claude_candidates(&env);
    let git = git_candidates(&env);
    for c in claude.iter().chain(git.iter()) {
        assert!(c.is_absolute(), "{c:?}");
        assert!(!c.starts_with(&on_path), "{c:?} comes from PATH");
    }
    if cfg!(windows) {
        assert_eq!(claude, [home.join(".local").join("bin").join("claude.exe")]);
        assert_eq!(git, [pf.join("Git").join("cmd").join("git.exe")]);
        // Only an install that is there is picked.
        assert_eq!(first_known(&claude), None);
        std::fs::create_dir_all(home.join(".local").join("bin")).unwrap();
        exe(&home.join(".local").join("bin"), "claude.exe", b"MZ");
        assert_eq!(
            first_known(&claude).unwrap().path,
            claude[0].to_string_lossy()
        );
    }
    // No HOME at all: no candidate, never a bare name.
    assert!(claude_candidates(&|_: &str| None).is_empty());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn git_older_than_the_proven_version_is_refused() {
    assert_eq!(
        check_git_version("git version 2.51.2.windows.1\n").unwrap(),
        "2.51.2"
    );
    assert_eq!(check_git_version("git version 2.52.0").unwrap(), "2.52.0");
    assert_eq!(check_git_version("git version 3.0.0").unwrap(), "3.0.0");
    for old in [
        "git version 2.51.1.windows.1",
        "git version 2.40.0",
        "git version 1.99.99",
        "not git",
        "",
    ] {
        let e = check_git_version(old).unwrap_err();
        assert_eq!(reason_of(&e).as_deref(), Some("unsupported"), "{old}");
    }
}

#[test]
fn a_remote_session_runs_claude_natively_or_not_at_all() {
    // PLIC-31 (MI-11 N8): the pin is only ever applied to a native spawn, so any other runtime
    // is refused before the pin is even read — whatever the record says.
    for runtime in ["wsl", "", "Native", "docker"] {
        let e = remote_claude(None, false, runtime).unwrap_err();
        assert_eq!(reason_of(&e).as_deref(), Some("unsupported"), "{runtime}");
    }
    assert!(require_native("native").is_ok());
}

/// PLIC-31 (MI-11 N9): Git for Windows' `cmd\git.exe` is a launcher that runs
/// `<arch>\bin\git.exe`; the plan pins that one too.
#[cfg(windows)]
#[test]
fn git_s_core_program_beside_its_launcher_is_pinned_too() {
    let d = tmp();
    let cmd = d.join("Git").join("cmd");
    let core = d.join("Git").join("mingw64").join("bin");
    std::fs::create_dir_all(&cmd).unwrap();
    let launcher = identify(&exe(&cmd, "git.exe", b"launcher")).unwrap();
    // No core beside it: not the layout the launch was proven with.
    let e = git_core(&launcher).unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("unsupported"));
    std::fs::create_dir_all(&core).unwrap();
    let inner = exe(&core, "git.exe", b"core");
    let pinned = git_core(&launcher).unwrap().unwrap();
    assert_eq!(pinned, identify(&inner).unwrap());
    // A launcher outside a `cmd` folder is not Git for Windows' layout either.
    let odd = identify(&exe(&d, "git.exe", b"x")).unwrap();
    assert!(git_core(&odd).is_err());
}

/// PLIC-31 (N-3): the closed list needs the Claude Code it was proven with, or a later one.
#[test]
fn a_claude_code_older_than_the_proven_one_is_refused() {
    assert_eq!(
        check_claude_version("2.1.357 (Claude Code)\n").unwrap(),
        "2.1.357"
    );
    assert_eq!(
        check_claude_version("2.2.0 (Claude Code)").unwrap(),
        "2.2.0"
    );
    for old in ["2.1.356 (Claude Code)", "2.0.999", "1.9.9", "", "claude"] {
        let e = check_claude_version(old).unwrap_err();
        assert_eq!(
            super::super::reason_of(&e).as_deref(),
            Some("unsupported"),
            "{old}"
        );
    }
}

/// The floor read off the real program, the way a launch reads it (opt-in, like the traps).
#[test]
fn the_installed_claude_code_answers_its_version_and_passes_the_floor() {
    if !super::super::trap_repo_tests::cli_opted_in() || !cfg!(windows) {
        eprintln!("skipped: FRANCOIS_TRAPS_CLI=1 on Windows runs this trap");
        return;
    }
    let v = claude_version(&claude().unwrap()).unwrap();
    assert!(parse_version(&v).unwrap() >= CLAUDE_MIN_VERSION, "{v}");
}
