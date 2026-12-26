//! FR-2, FR-3: the argv and environment of every `cohorte` run of a group, on this host or inside
//! a WSL distro.

use super::GroupKey;
use crate::process_util::{spawn, CommandBuilder};
use std::path::{Path, PathBuf};
use std::process::Stdio;

pub(super) const PROGRAM: &str = "cohorte";
const WATCH: [&str; 3] = ["watch", "--all", "--json"];
const CONFIG_DIR: &str = "CLAUDE_CONFIG_DIR";
const RUN_ID: &str = "COHORTE_RUN_ID";
/// The private name a Windows folder crosses into a distro under.
const PRIVATE_DIR: &str = "FRANCOIS_COHORTE_DIR";
/// Run inside the distro, after the login shell has read the profile, so that the profile's own
/// `CLAUDE_CONFIG_DIR` cannot win. A folder that did not cross ends it rather than let `cohorte`
/// read another one.
const WINDOWS_FOLDER: &str = r#"export CLAUDE_CONFIG_DIR="${FRANCOIS_COHORTE_DIR:?}"; unset FRANCOIS_COHORTE_DIR; exec "$@""#;

/// A read is ended when Francois stops wanting it; an action is the ticket's work and is not
/// (FR-4). Only a read removes an inherited `COHORTE_RUN_ID` (SEC-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Read,
    Action,
}

pub(super) fn watch_command(key: &GroupKey) -> CommandBuilder {
    command(Kind::Read, key, &WATCH.map(String::from))
}

/// [`watch_command`], given the command that starts the resolved `cohorte` on this host.
#[cfg(test)]
pub(super) fn watch_command_with(key: &GroupKey, native: CommandBuilder) -> CommandBuilder {
    command_with(Kind::Read, key, &WATCH.map(String::from), native)
}

/// Any `cohorte` run of a group. FR-3: argv only, `cohorte`'s stdin closed; FR-2 for
/// `CLAUDE_CONFIG_DIR`.
pub(super) fn command(kind: Kind, key: &GroupKey, args: &[String]) -> CommandBuilder {
    command_with(kind, key, args, spawn(program()))
}

/// [`command`], given the command that starts the resolved `cohorte` on this host. A WSL run does
/// not use it: the distro finds its own.
pub(super) fn command_with(
    kind: Kind,
    key: &GroupKey,
    args: &[String],
    native: CommandBuilder,
) -> CommandBuilder {
    let folder = key.folder.as_deref();
    let command = match key.distro.as_deref() {
        Some(distro) => wsl_command(kind, distro, folder, args),
        None => {
            let command = native.args(args);
            match folder {
                Some(dir) => command.env(CONFIG_DIR, dir),
                None => command.configure(|c| {
                    c.env_remove(CONFIG_DIR);
                }),
            }
        }
    };
    command.configure(|c| match kind {
        Kind::Read => {
            c.env_remove(RUN_ID);
        }
        // A group of its own, which nothing of Francois's ever signals.
        Kind::Action => {
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(c, 0);
        }
    })
}

/// An action that carries free text. `None`: this install cannot receive it unchanged.
pub(super) fn words_command(key: &GroupKey, args: &[String]) -> Option<CommandBuilder> {
    words_command_from(
        key,
        args,
        &program(),
        crate::process_util::resolve_program("node"),
    )
}

/// [`words_command`], given the resolved `cohorte` and `node` of this host. Inside WSL neither is
/// used: `--exec` and `"$@"` hand the argv over with no shell reading it.
pub(super) fn words_command_from(
    key: &GroupKey,
    args: &[String],
    program: &Path,
    node: Option<PathBuf>,
) -> Option<CommandBuilder> {
    let native = if key.distro.is_some() {
        spawn(program)
    } else {
        match direct(program, node, Path::is_file)? {
            (start, Some(entry)) => spawn(start).arg(entry),
            (start, None) => spawn(start),
        }
    };
    Some(command_with(Kind::Action, key, args, native))
}

/// FR-5: what to start, and the script to hand it, so that no `cmd.exe` reads the arguments. An
/// npm shim is replaced by `node` and the entry it would have run; `None` when either is missing.
fn direct(
    program: &Path,
    node: Option<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Option<(PathBuf, Option<PathBuf>)> {
    if !is_batch(program) {
        return Some((program.to_path_buf(), None));
    }
    // A relative path would be read from the current folder.
    let entry = ["node_modules", "@plica", "cohorte", "bin", "cli.js"]
        .iter()
        .fold(program.parent()?.to_path_buf(), |dir, part| dir.join(part));
    let node = node.filter(|node| node.is_absolute() && !is_batch(node))?;
    (program.is_absolute() && exists(&entry)).then_some((node, Some(entry)))
}

/// A file `cmd.exe` reads.
fn is_batch(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    })
}

fn wsl_command(kind: Kind, distro: &str, folder: Option<&str>, args: &[String]) -> CommandBuilder {
    let command = spawn("wsl.exe")
        .args(wsl_args(kind, distro, folder, args))
        .configure(|c| {
            c.env_remove(CONFIG_DIR);
        });
    // What crosses into the distro is named in WSLENV (`/p` translates a path).
    let mut crossing = Vec::new();
    let command = match kind {
        // Piped and held open: its EOF is what ends the program inside the distro.
        Kind::Read => command.stdin(Stdio::piped()),
        Kind::Action => {
            crossing.push(format!("{RUN_ID}/u"));
            command
        }
    };
    let command = match windows_folder(folder) {
        Some(dir) => {
            crossing.push(format!("{PRIVATE_DIR}/up"));
            command.env(PRIVATE_DIR, dir)
        }
        None => command,
    };
    if crossing.is_empty() {
        return command;
    }
    let crossing: Vec<&str> = crossing.iter().map(String::as_str).collect();
    let inherited = std::env::var("WSLENV").ok();
    command.env(
        "WSLENV",
        crate::wsl::merge_wsl_env(inherited.as_deref(), &crossing),
    )
}

/// On Windows an npm CLI is a `.cmd` shim, which a bare name does not find. Resolved on every
/// spawn, so installing Cohorte later is picked up by the next retry.
fn program() -> std::path::PathBuf {
    if cfg!(windows) {
        if let Some(path) = crate::process_util::resolve_program(PROGRAM) {
            return path;
        }
    }
    PROGRAM.into()
}

/// The folder when it is a Windows one, not one inside a distro.
fn windows_folder(folder: Option<&str>) -> Option<&str> {
    folder.filter(|f| !crate::wsl::is_wsl_unc_path(f))
}

/// The `wsl.exe` argv running `cohorte <command>` inside `distro`.
pub(super) fn wsl_args(
    kind: Kind,
    distro: &str,
    folder: Option<&str>,
    command: &[String],
) -> Vec<String> {
    let script = match kind {
        Kind::Read => crate::wsl::WSL_EXEC_UNTIL_EOF,
        Kind::Action => crate::wsl::WSL_EXEC,
    };
    let mut args: Vec<String> = ["-d", distro, "--exec", "bash", "-lc", script, "_", "env"]
        .map(String::from)
        .to_vec();
    if kind == Kind::Read {
        args.extend(["-u", RUN_ID].map(String::from));
    }
    match folder {
        None => args.extend(["-u".into(), CONFIG_DIR.into()]),
        // A folder inside a distro, in that distro's own dialect.
        Some(dir) => {
            if let Some((_, linux)) = crate::wsl::wsl_unc_to_linux(dir) {
                args.push(format!("{CONFIG_DIR}={linux}"));
            }
        }
    }
    if windows_folder(folder).is_some() {
        args.extend(["sh", "-c", WINDOWS_FOLDER, "_"].map(String::from));
    }
    args.push(PROGRAM.into());
    args.extend_from_slice(command);
    args
}

#[cfg(test)]
mod tests {
    use super::super::testutil::*;
    use super::*;

    fn overrides(key: &GroupKey) -> Vec<(String, Option<String>)> {
        watch_command(key).env_overrides()
    }

    fn value<'a>(env: &'a [(String, Option<String>)], name: &str) -> Option<&'a Option<String>> {
        env.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    #[test]
    fn a_folder_sets_the_config_dir_and_the_built_in_account_removes_it() {
        let env = overrides(&GroupKey::new(Some("/cfg"), None));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&Some("/cfg".into())));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), Some(&None));
        let env = overrides(&GroupKey::new(None, None));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&None));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), Some(&None));
    }

    fn wsl_watch_args(distro: &str, folder: Option<&str>) -> Vec<String> {
        wsl_args(Kind::Read, distro, folder, &WATCH.map(String::from))
    }

    fn action(key: &GroupKey) -> CommandBuilder {
        command(Kind::Action, key, &["take".to_string()])
    }

    #[test]
    fn a_shim_is_replaced_by_node_and_its_entry_or_by_nothing() {
        let npm = std::env::temp_dir().join("npm");
        let node = std::env::temp_dir().join("node").join("node.exe");
        let entry = npm
            .join("node_modules")
            .join("@plica")
            .join("cohorte")
            .join("bin")
            .join("cli.js");
        let there = |path: &Path| path == entry;
        for shim in ["cohorte.cmd", "cohorte.CMD", "cohorte.bat"] {
            let shim = npm.join(shim);
            assert_eq!(
                direct(&shim, Some(node.clone()), there),
                Some((node.clone(), Some(entry.clone())))
            );
            assert_eq!(direct(&shim, Some(node.clone()), |_| false), None);
            // No node, one from the current folder, or one that is a shim itself.
            for unfit in [
                None,
                Some(PathBuf::from("node.exe")),
                Some(npm.join("node.cmd")),
                Some(npm.join("node.BAT")),
            ] {
                assert_eq!(direct(&shim, unfit, there), None);
            }
        }
        // Anything else is started as it is.
        for program in [npm.join("cohorte.exe"), PathBuf::from(PROGRAM)] {
            assert_eq!(
                direct(&program, None, |_| false),
                Some((program.clone(), None))
            );
        }
    }

    /// A distro finds its own `cohorte`: a shim on this host and a missing `node` change nothing.
    #[test]
    fn words_reach_a_distro_without_a_host_node_or_entry() {
        let key = GroupKey::new(None, Some("Ubuntu"));
        let words = "--note=%PATH% & \"quoted\" $(x)\nsecond line".to_string();
        let shim = std::env::temp_dir().join("npm").join("cohorte.cmd");
        let built = words_command_from(&key, std::slice::from_ref(&words), &shim, None)
            .expect("a WSL answer needs nothing from this host");
        let argv = built.argv();
        assert_eq!(argv[0], "wsl.exe");
        assert!(argv.ends_with(&[PROGRAM.to_string(), words]), "{argv:?}");
        assert!(!argv.iter().any(|a| a.contains("cli.js")), "{argv:?}");
    }

    #[test]
    fn an_action_keeps_an_inherited_run_id() {
        let env = action(&GroupKey::new(Some("/cfg"), None)).env_overrides();
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&Some("/cfg".into())));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), None);
        let env = action(&GroupKey::new(None, None)).env_overrides();
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&None));
        assert_eq!(value(&env, "COHORTE_RUN_ID"), None);
    }

    #[test]
    fn an_action_inside_wsl_is_not_tied_to_francois() {
        let args = |folder| wsl_args(Kind::Action, "Ubuntu", folder, &["take".to_string()]);
        assert_eq!(
            args(None)[..],
            [
                "-d",
                "Ubuntu",
                "--exec",
                "bash",
                "-lc",
                crate::wsl::WSL_EXEC,
                "_",
                "env",
                "-u",
                "CLAUDE_CONFIG_DIR",
                "cohorte",
                "take"
            ]
        );
        assert!(!args(Some("C:\\cfg")).contains(&"COHORTE_RUN_ID".to_string()));
        // An inherited run id has to be named to cross into the distro.
        for folder in [None, Some("C:\\cfg")] {
            let env = action(&GroupKey::new(folder, Some("Ubuntu"))).env_overrides();
            assert_eq!(value(&env, "COHORTE_RUN_ID"), None);
            let wslenv = value(&env, "WSLENV").cloned().flatten().unwrap();
            assert!(wslenv.split(':').any(|e| e == "COHORTE_RUN_ID/u"));
            assert_eq!(
                wslenv.split(':').any(|e| e == "FRANCOIS_COHORTE_DIR/up"),
                folder.is_some()
            );
        }
    }

    #[test]
    fn inside_wsl_the_distro_login_shell_runs_cohorte() {
        let args = wsl_watch_args("Ubuntu", None);
        assert_eq!(
            args[..6],
            [
                "-d",
                "Ubuntu",
                "--exec",
                "bash",
                "-lc",
                crate::wsl::WSL_EXEC_UNTIL_EOF
            ]
        );
        assert_eq!(
            args[6..],
            [
                "_",
                "env",
                "-u",
                "COHORTE_RUN_ID",
                "-u",
                "CLAUDE_CONFIG_DIR",
                "cohorte",
                "watch",
                "--all",
                "--json"
            ]
        );
        // A folder inside the distro is passed in its own dialect.
        let args = wsl_watch_args("Ubuntu", Some("\\\\wsl$\\Ubuntu\\home\\u\\.claude"));
        assert!(args.contains(&"CLAUDE_CONFIG_DIR=/home/u/.claude".to_string()));
        // A Windows folder crosses through WSLENV under a private name, and the script exports
        // it after the login shell has read the profile. The folder is never in the argv.
        let args = wsl_watch_args("Ubuntu", Some("C:\\cfg"));
        assert_eq!(
            args[6..],
            [
                "_",
                "env",
                "-u",
                "COHORTE_RUN_ID",
                "sh",
                "-c",
                WINDOWS_FOLDER,
                "_",
                "cohorte",
                "watch",
                "--all",
                "--json"
            ]
        );
        assert!(!args.iter().any(|a| a.contains("cfg")));
        let env = overrides(&GroupKey::new(Some("C:\\cfg"), Some("Ubuntu")));
        assert_eq!(value(&env, "CLAUDE_CONFIG_DIR"), Some(&None));
        assert_eq!(value(&env, PRIVATE_DIR), Some(&Some("C:\\cfg".into())));
        let wslenv = value(&env, "WSLENV").cloned().flatten().unwrap();
        assert!(wslenv.split(':').any(|e| e == "FRANCOIS_COHORTE_DIR/up"));
    }

    /// Runs what `wsl.exe` is asked to run, from `bash` onwards, under a login profile that
    /// names another folder. `private` is `FRANCOIS_COHORTE_DIR` as it arrives in the distro.
    /// Returns the exit success and what `cohorte` received, if it started.
    fn in_distro(folder: &str, private: Option<&str>) -> (bool, Option<String>) {
        let home = TempDir::new("home");
        home.write(
            ".bash_profile",
            "export CLAUDE_CONFIG_DIR=/from/profile\nexport PATH=\"$HOME/bin:$PATH\"\n",
        );
        // Written by a child: a write handle of ours, inherited by another test's fork, would
        // make the exec fail with ETXTBSY.
        let stand_in = r#"#!/bin/sh
printf %s "$CLAUDE_CONFIG_DIR|${FRANCOIS_COHORTE_DIR-unset}" > "$HOME/got"
"#;
        let written = crate::process_util::spawn(bash())
            .args([
                "-c",
                r#"mkdir -p bin && printf %s "$1" > bin/cohorte && chmod +x bin/cohorte"#,
                "_",
                stand_in,
            ])
            .current_dir(home.path(""))
            .status()
            .unwrap();
        assert!(written.success());

        let argv = wsl_watch_args("Ubuntu", Some(folder));
        assert_eq!(argv[3], "bash");
        let command = crate::process_util::spawn(bash())
            .args(&argv[4..])
            .env("HOME", home.path(""))
            .stdin(Stdio::piped())
            .configure(|c| {
                c.env_remove("NVM_DIR");
                c.env_remove("FRANCOIS_COHORTE_DIR");
            });
        let command = match private {
            Some(value) => command.env("FRANCOIS_COHORTE_DIR", value),
            None => command,
        };
        let child = command.start_owned().unwrap();
        // Held open: its end is what stops the watch.
        let _stdin = child.take_stdin();
        eventually(|| child.try_wait().unwrap().is_some());
        let success = child.wait().unwrap().success();
        (success, std::fs::read_to_string(home.path("got")).ok())
    }

    #[test]
    fn in_the_distro_a_windows_folder_wins_over_the_login_profile() {
        let (success, got) = in_distro("C:\\cfg", Some("/mnt/c/cfg"));
        assert!(success);
        assert_eq!(got.as_deref(), Some("/mnt/c/cfg|unset"));
    }

    #[test]
    fn a_folder_inside_the_distro_wins_over_the_login_profile() {
        let (success, got) = in_distro("\\\\wsl$\\Ubuntu\\home\\u\\.claude", None);
        assert!(success);
        assert_eq!(got.as_deref(), Some("/home/u/.claude|unset"));
    }

    #[test]
    fn a_windows_folder_that_did_not_cross_starts_no_cohorte() {
        for private in [Some(""), None] {
            assert_eq!(in_distro("C:\\cfg", private), (false, None), "{private:?}");
        }
    }
}
