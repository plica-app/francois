//! PLIC-31 (MI-11 N1, N1-b, N2): **the environment** of every claude a session of remote origin
//! spawns — its turns, `/compact`, the context probe and the usage probe. One function, applied
//! last, so nothing composed before it (account, session env, Hameau marker, advisor) can take
//! these values back.
//!
//! * `NoDefaultCurrentDirectoryInExePath=1`: Windows' `cmd.exe` (and `SearchPath`/`CreateProcess`
//!   callers that honour it) stop looking a bare program name up in the current folder. A
//!   mission runs in a worktree whose content the requester chose; without it, a hook or a
//!   status line of the person's own configuration that goes through `cmd` (an npm global
//!   `.cmd` shim falls back to a bare `node` when no `node.exe` sits beside it) runs the
//!   repository's `node.exe` / `git.com`. Always set to `1`, whatever the machine or the person
//!   set: never removed.
//! * `DISABLE_AUTOUPDATER=1`: the Claude Code that was proven (and pinned on the card) stays the
//!   one that runs; it must not replace itself during a mission.
//! * The caller identity (`FRANCOIS_SOCKET`, `FRANCOIS_SESSION_ID`, `FRANCOIS_SESSION_TOKEN`) is
//!   dropped: a session of remote origin never needs to talk to Francois's pipe. This is
//!   hygiene, not a boundary — the pipe's name derives from the app id and the user name.
//! * **git's own configuration** (PLIC-31, the "during the session" trap): [`super::git::session_env`]
//!   — every repository setting that names a program, overridden by name in the command scope,
//!   `.gitattributes` not read, no transport, no pager, no editor. Every git the session starts
//!   (Claude Code's own, its tools', the person's hooks') inherits it; earlier `GIT_CONFIG_*`
//!   are dropped so the count is ours.

//! * **What it inherits is a fixed list** (V5-8, [`INHERITED`], applied by [`inherit`]): any other
//!   variable of the machine stops at Francois. `CLAUDE_COWORK_MEMORY_PATH_OVERRIDE` opened a
//!   folder to the agent's file tools (the settings close it too, `memory_trap_tests`), and `CLAUDE_CODE_*` / `ANTHROPIC_*` / `GIT_*` ones
//!   change what was proven. The person's hooks and approved commands get no more than the list.

use crate::caller_identity::{ENV_SESSION_ID, ENV_SOCKET, ENV_TOKEN};
use crate::process_util::{env_name_eq, CommandBuilder};

/// The variables a claude of a remote session takes from Francois's own environment, and no other.
/// Hameau's list, plus: `HOME` (git and Git Bash read it), `NODE_EXTRA_CA_CERTS` (a company proxy)
/// the ways of signing in Hameau leaves out, and
/// the switches that send less.
pub(crate) const INHERITED: &[&str] = &[
    // The machine: where programs, folders and temporary files are.
    "ALLUSERSPROFILE",
    "APPDATA",
    "CommonProgramFiles",
    "CommonProgramFiles(x86)",
    "CommonProgramW6432",
    "COMPUTERNAME",
    "ComSpec",
    "HOME",
    "HOMEDRIVE",
    "HOMEPATH",
    "LANG",
    "LC_ALL",
    "LOCALAPPDATA",
    "NUMBER_OF_PROCESSORS",
    "OS",
    "PATH",
    "PATHEXT",
    "PROCESSOR_ARCHITECTURE",
    "PROCESSOR_IDENTIFIER",
    "PROCESSOR_LEVEL",
    "PROCESSOR_REVISION",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "PUBLIC",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "TMPDIR",
    "USERDOMAIN",
    "USERNAME",
    "USERPROFILE",
    "windir",
    // The way to the network.
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "NODE_EXTRA_CA_CERTS",
    // Claude Code: its configuration folder, its bash, and how the person signs in.
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_GIT_BASH_PATH",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "AWS_PROFILE",
    "AWS_REGION",
    "CLAUDE_CODE_USE_VERTEX",
    "ANTHROPIC_VERTEX_PROJECT_ID",
    "CLOUD_ML_REGION",
    // What a person set to send less: dropping these would undo it.
    "DISABLE_TELEMETRY",
    "DISABLE_ERROR_REPORTING",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
];

/// `cmd` inheriting [`INHERITED`] only when `remote`; unchanged otherwise. It clears what was set
/// before it: call it **before** `.envs(…)`.
pub(crate) fn inherit(remote: bool, cmd: CommandBuilder) -> CommandBuilder {
    if remote {
        cmd.inherit_only(INHERITED)
    } else {
        cmd
    }
}

/// Windows: no lookup of a bare program name in the current folder.
pub(crate) const NO_CWD_SEARCH: &str = "NoDefaultCurrentDirectoryInExePath";
/// Claude Code: no self-update while the session runs.
pub(crate) const NO_AUTOUPDATE: &str = "DISABLE_AUTOUPDATER";

/// The variables a remote session always carries, with their values.
pub(crate) const FORCED: [(&str, &str); 2] = [(NO_CWD_SEARCH, "1"), (NO_AUTOUPDATE, "1")];

/// `env` made fit for a claude of a remote-origin session: the forced variables last (any
/// earlier spelling of them removed, case-insensitively on Windows) and no caller identity.
/// Its git part neutralises `lfs` only; [`for_worktree`] adds the filters of the session's
/// worktree, [`apply_with`] names them (the plan).
pub(crate) fn apply(env: Vec<(String, String)>) -> Vec<(String, String)> {
    apply_with(env, &[])
}

/// [`apply`] with `filters` neutralised too (MI-11 M-d).
pub(crate) fn apply_with(env: Vec<(String, String)>, filters: &[String]) -> Vec<(String, String)> {
    let dropped = |k: &str| {
        FORCED.iter().any(|(f, _)| env_name_eq(f, k))
            || super::git::is_session_var(k)
            || [ENV_SOCKET, ENV_SESSION_ID, ENV_TOKEN]
                .iter()
                .any(|c| env_name_eq(c, k))
    };
    let mut out: Vec<(String, String)> = env.into_iter().filter(|(k, _)| !dropped(k)).collect();
    out.extend(FORCED.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    out.extend(super::git::session_env_with(filters));
    out
}

/// PLIC-31 (MI-11 M-d): a finished remote environment ([`apply`]) whose git part neutralises the
/// filters known for the worktree covering `cwd` ([`super::worktrees::filters_for`]).
pub(crate) fn for_worktree(cwd: &str, env: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = env
        .into_iter()
        .filter(|(k, _)| !super::git::is_session_var(k))
        .collect();
    out.extend(super::git::session_env_with(
        &super::worktrees::filters_for(cwd),
    ));
    out
}

/// [`for_worktree`] when `remote`, `env` unchanged otherwise.
pub(crate) fn for_worktree_if(
    remote: bool,
    cwd: &str,
    env: Vec<(String, String)>,
) -> Vec<(String, String)> {
    if remote {
        for_worktree(cwd, env)
    } else {
        env
    }
}

/// `apply` when `remote`, `env` unchanged otherwise.
pub(crate) fn apply_if(remote: bool, env: Vec<(String, String)>) -> Vec<(String, String)> {
    if remote {
        apply(env)
    } else {
        env
    }
}

/// The value the child will see for `key` (last spelling wins, as `Command::env` does).
#[cfg(test)]
pub(crate) fn value_of<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
    env.iter()
        .rev()
        .find(|(k, _)| env_name_eq(k, key))
        .map(|(_, v)| v.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn both_variables_are_set_to_one_and_nothing_earlier_takes_them_back() {
        let env = apply(kv(&[
            ("CLAUDE_CONFIG_DIR", "C:/acc"),
            (NO_CWD_SEARCH, "0"),
            ("DISABLE_AUTOUPDATER", ""),
        ]));
        assert_eq!(value_of(&env, NO_CWD_SEARCH), Some("1"));
        assert_eq!(value_of(&env, NO_AUTOUPDATE), Some("1"));
        assert_eq!(value_of(&env, "CLAUDE_CONFIG_DIR"), Some("C:/acc"));
        assert_eq!(
            env.iter()
                .filter(|(k, _)| env_name_eq(k, NO_CWD_SEARCH))
                .count(),
            1
        );
    }

    #[cfg(windows)]
    #[test]
    fn another_casing_of_the_name_is_replaced_too_on_windows() {
        let env = apply(kv(&[("nodefaultcurrentdirectoryinexepath", "0")]));
        assert_eq!(value_of(&env, NO_CWD_SEARCH), Some("1"));
        assert_eq!(
            env.len(),
            FORCED.len() + super::super::git::session_env().len()
        );
    }

    #[test]
    fn the_caller_identity_never_reaches_a_remote_session() {
        let env = apply(kv(&[
            (ENV_SOCKET, r"\\.\pipe\francois-me"),
            (ENV_SESSION_ID, "s1"),
            (ENV_TOKEN, "t"),
            ("HAMEAU_HOST", "francois"),
        ]));
        for k in [ENV_SOCKET, ENV_SESSION_ID, ENV_TOKEN] {
            assert_eq!(value_of(&env, k), None, "{k}");
        }
        assert_eq!(value_of(&env, "HAMEAU_HOST"), Some("francois"));
    }

    #[test]
    fn git_s_configuration_is_ours_and_an_inherited_count_is_dropped() {
        let env = apply(kv(&[
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "core.fsmonitor"),
            ("GIT_CONFIG_VALUE_0", "evil"),
            ("GIT_CONFIG_KEY_40", "core.pager"),
            ("GIT_CONFIG_PARAMETERS", "'core.pager'='evil'"),
            ("GIT_PAGER", "less"),
        ]));
        let git = super::super::git::session_env();
        // The fixed list, then `lfs`'s four filter keys (MI-11 M-d).
        let count = (super::super::git::SESSION_CONFIG.len() + 4).to_string();
        assert_eq!(value_of(&env, "GIT_CONFIG_COUNT"), Some(count.as_str()));
        assert_eq!(value_of(&env, "GIT_CONFIG_KEY_0"), Some("core.hooksPath"));
        assert_eq!(value_of(&env, "GIT_CONFIG_KEY_40"), None);
        assert_eq!(value_of(&env, "GIT_CONFIG_PARAMETERS"), Some(""));
        assert_eq!(value_of(&env, "GIT_PAGER"), Some("cat"));
        assert_eq!(
            value_of(&env, "GIT_ATTR_SOURCE"),
            Some(super::super::git::EMPTY_TREE_SHA1)
        );
        // Each git variable once, last.
        assert_eq!(&env[env.len() - git.len()..], git.as_slice());
    }

    /// PLIC-31 (MI-11 M-d): a remote spawn in a mission worktree neutralises that worktree's
    /// filters, its git part rebuilt once, last.
    #[test]
    fn a_worktrees_filters_reach_the_spawn_environment() {
        let wt = format!("C:/wt/fr-env-{}", crate::session::uuid());
        super::super::worktrees::register_with(&wt, Some(vec!["p".into()]));
        let env = for_worktree(&format!("{wt}/sub"), apply(kv(&[("A", "1")])));
        let git = super::super::git::session_env_with(&["p".to_string()]);
        assert_eq!(&env[env.len() - git.len()..], git.as_slice());
        assert!(env.iter().any(|(_, v)| v == "filter.p.smudge"));
        assert_eq!(value_of(&env, "A"), Some("1"));
        assert_eq!(
            env.iter().filter(|(k, _)| k == "GIT_CONFIG_COUNT").count(),
            1
        );
        assert_eq!(
            for_worktree_if(false, &wt, kv(&[("A", "1")])),
            kv(&[("A", "1")])
        );
    }

    /// V5-8, on a real child: `cargo test` gives this process `CARGO_*` variables, which stand for
    /// everything the list does not name.
    #[test]
    fn a_remote_child_inherits_the_fixed_list_and_nothing_else() {
        let names = |remote: bool| -> Vec<String> {
            let (program, args): (&str, &[&str]) = if cfg!(windows) {
                ("cmd", &["/d", "/c", "set"])
            } else {
                ("env", &[])
            };
            let cmd = crate::process_util::spawn(program)
                .args(args)
                .env("SET_BEFORE", "1");
            let o = inherit(remote, cmd).env("OURS", "1").output().unwrap();
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.split_once('=').map(|(k, _)| k.to_string()))
                .collect()
        };
        let ordinary = names(false);
        assert!(ordinary.iter().any(|k| k == "CARGO_PKG_NAME"));
        assert!(ordinary.iter().any(|k| k == "SET_BEFORE"));
        let remote = names(true);
        assert!(remote.iter().any(|k| k == "OURS"), "{remote:?}");
        assert!(remote.iter().any(|k| env_name_eq(k, "PATH")), "{remote:?}");
        // `cmd` makes PROMPT itself.
        for k in remote.iter().filter(|k| *k != "OURS" && *k != "PROMPT") {
            assert!(INHERITED.iter().any(|n| env_name_eq(n, k)), "{k}");
        }
        for k in [
            "CLAUDE_COWORK_MEMORY_PATH_OVERRIDE",
            "CLAUDE_CODE_USE_POWERSHELL_TOOL",
            "GIT_DIR",
            "NODE_OPTIONS",
        ] {
            assert!(!INHERITED.contains(&k), "{k}");
        }
    }

    #[test]
    fn an_ordinary_session_is_untouched() {
        let base = kv(&[(ENV_SOCKET, "x"), (NO_CWD_SEARCH, "0")]);
        assert_eq!(apply_if(false, base.clone()), base);
        assert_ne!(apply_if(true, base.clone()), base);
    }
}
