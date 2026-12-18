//! Git without execution (invariant 6, spec *Launching*): the mission's branch and worktree are
//! created from the commit shown on the card with no hook, filter, LFS smudge, fsmonitor,
//! submodule or fetch.
//!
//! The profile is MI-6's `git-v1` (Hameau `spike/PLIC-26-launch-matrix`,
//! `conformance/traps/git.ts`, proved on Windows against a trap repository): every call gets
//! * `-c core.hooksPath=<empty folder>` — no hook, whatever `.git/config` or husky set;
//! * `-c core.fsmonitor=false -c submodule.recurse=false -c protocol.allow=never` — no daemon, no
//!   submodule, no transport (so no fetch, lazy or not);
//! * `--attr-source=<empty tree>` — the repository's `.gitattributes` are not read, so no filter
//!   or LFS driver is selected (needs git ≥ 2.40; an older git fails the call, closed);
//! * the environment [`NEUTRAL_ENV`].
//!
//! Native repositories only: the environment does not cross `wsl.exe`, so a WSL repository is
//! refused upstream (`launch`) rather than run un-neutralised.
//!
//! PLIC-31 (M3): git itself is the one at its known install path ([`super::program::git`]),
//! never a PATH lookup; its identity and version are in the plan.

use super::program::{self, ProgramId};
use super::Refusal;
use crate::ipc::AppError;
use std::path::{Path, PathBuf};
use std::process::Stdio;

pub(crate) const GIT_PROFILE: &str = "git-v1";

/// `git-v1`'s environment: no LFS smudge, no lazy fetch in a partial clone, no prompt, no
/// optional lock taken behind the person's back.
pub(crate) const NEUTRAL_ENV: [(&str, &str); 4] = [
    ("GIT_LFS_SKIP_SMUDGE", "1"),
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
];

/// The `-c` pairs of `git-v1`, before the subcommand.
pub(crate) fn neutral_config(empty_hooks: &str) -> Vec<String> {
    [
        format!("core.hooksPath={empty_hooks}"),
        "core.fsmonitor=false".into(),
        "submodule.recurse=false".into(),
        "protocol.allow=never".into(),
    ]
    .into_iter()
    .flat_map(|kv| ["-c".to_string(), kv])
    .collect()
}

/// The session's git profile (PLIC-31, the "during the session" trap): every git the session
/// starts — Claude Code's own, its tools', the person's hooks' — inherits [`session_env`].
pub(crate) const SESSION_GIT_PROFILE: &str = "git-session-v1";

/// The empty tree of a sha1 repository: `GIT_ATTR_SOURCE` for the whole session. A sha256
/// repository is refused at launch ([`NeutralGit::check_session_config`]) rather than given an
/// attribute source that would not resolve.
pub(crate) const EMPTY_TREE_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Every repository setting that names a program and can be overridden by name, with the value
/// that runs none — passed as `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`, the command scope, which
/// git reads after `.git/config`, `config.worktree` and whatever they include. Each value was
/// chosen by test (`session_git_trap_tests`), not by analogy: an empty `diff.external`, for one,
/// makes `git diff` fatal, so it is refused instead ([`refused_repo_key`]).
pub(crate) const SESSION_CONFIG: [(&str, &str); 24] = [
    // Hooks, husky's `core.hooksPath=.husky` included; a path that holds none.
    ("core.hooksPath", "/dev/null"),
    // No fsmonitor hook or daemon.
    ("core.fsmonitor", "false"),
    // The person's attributes file is not read either, nor a tree the configuration names: with
    // `GIT_ATTR_SOURCE` at the empty tree, `GIT_ATTR_NOSYSTEM` and `info/attributes` refused when
    // it says anything, no filter, textconv, diff or merge driver is selected by an attribute.
    ("core.attributesFile", ""),
    ("attr.tree", EMPTY_TREE_SHA1),
    // The merge driver of a path with no attribute: git's own (a user driver named like a
    // builtin is refused, [`refused_repo_key`]).
    ("merge.default", "text"),
    // `cat` is git's "no pager" (`GIT_PAGER` also says so and beats every `pager.<cmd>`).
    ("core.pager", "cat"),
    // `:` is git's "no editor": nothing is launched.
    ("core.editor", ":"),
    ("sequence.editor", ":"),
    // git's defaults: the person's own programs found on `PATH`, never one the repository names.
    // Transport is closed below anyway.
    ("core.sshCommand", "ssh"),
    ("gpg.program", "gpg"),
    ("gpg.openpgp.program", "gpg"),
    ("gpg.x509.program", "gpgsm"),
    ("gpg.ssh.program", "ssh-keygen"),
    // Empty: none (git skips an empty askpass; an empty key command is never run).
    ("gpg.ssh.defaultKeyCommand", ""),
    ("core.askPass", ""),
    // An empty value clears the list of helpers read so far, url-scoped ones included.
    ("credential.helper", ""),
    // `git log` does not ask gpg.
    ("log.showSignature", "false"),
    ("interactive.diffFilter", ""),
    ("core.alternateRefsCommand", ""),
    ("submodule.recurse", "false"),
    // A mistyped command is not run under a guessed name.
    ("help.autoCorrect", "never"),
    // No transport (`GIT_ALLOW_PROTOCOL` too): no `ext::`, helper, ssh, proxy or fetch.
    ("protocol.allow", "never"),
    ("protocol.ext.allow", "never"),
    // A bare repository committed inside the tree is not opened (its `config` would be
    // committed content).
    ("safe.bareRepository", "explicit"),
];

/// The variables, beside `GIT_CONFIG_*`, that hold git to [`SESSION_CONFIG`].
pub(crate) const SESSION_VARS: [(&str, &str); 7] = [
    // No `-c` inherited from whatever started Francois (they would come after ours).
    ("GIT_CONFIG_PARAMETERS", ""),
    // `.gitattributes` of the worktree and the index are not read.
    ("GIT_ATTR_SOURCE", EMPTY_TREE_SHA1),
    // Nor the system's attributes file.
    ("GIT_ATTR_NOSYSTEM", "1"),
    // An empty allow-list: no protocol, whatever `protocol.<name>.allow` says.
    ("GIT_ALLOW_PROTOCOL", ""),
    ("GIT_PAGER", "cat"),
    ("GIT_EDITOR", ":"),
    ("GIT_SEQUENCE_EDITOR", ":"),
];

/// The git part of a remote session's environment: [`NEUTRAL_ENV`], [`SESSION_VARS`] and
/// [`SESSION_CONFIG`] as `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`.
pub(crate) fn session_env() -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = NEUTRAL_ENV
        .iter()
        .chain(SESSION_VARS.iter())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    env.push(("GIT_CONFIG_COUNT".into(), SESSION_CONFIG.len().to_string()));
    for (i, (k, v)) in SESSION_CONFIG.iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{i}"), k.to_string()));
        env.push((format!("GIT_CONFIG_VALUE_{i}"), v.to_string()));
    }
    env
}

/// A variable [`session_env`] owns: an earlier spelling of it is dropped before it is set.
pub(crate) fn is_session_var(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    NEUTRAL_ENV
        .iter()
        .chain(SESSION_VARS.iter())
        .any(|(k, _)| *k == n)
        || n == "GIT_CONFIG_COUNT"
        || n.starts_with("GIT_CONFIG_KEY_")
        || n.starts_with("GIT_CONFIG_VALUE_")
}

/// A repository-scope setting (`local` or `worktree`, includes followed) that names a program
/// the environment cannot override: a pattern key (`alias.*`, `difftool.<tool>.cmd`, …), one
/// whose only neutral value breaks reading (`diff.external`, `diff.default.textconv`), or one an
/// attribute does not gate (`diff.default.*`). `key` as `git config --list`
/// prints it (section and name lowercased). The launch is refused `unsupported` on any.
pub(crate) fn refused_repo_key(key: &str, value: &str) -> bool {
    let k = key.to_ascii_lowercase();
    let (section, rest) = k.split_once('.').unwrap_or((&k, ""));
    let name = rest.rsplit('.').next().unwrap_or("");
    let sub = rest.contains('.');
    let subsection = rest.rsplit_once('.').map(|(s, _)| s).unwrap_or("");
    match section {
        // `diff.default.*` is the driver of every path without a `diff` attribute — all of them
        // under `GIT_ATTR_SOURCE` — and an empty textconv makes every diff fatal.
        "diff" => k == "diff.external" || (subsection == "default" && name != "xfuncname"),
        // A merge (a write) picks `merge.default`; a user driver named like a builtin shadows it.
        // A user driver named like a builtin shadows git's own (`merge.default=text`).
        "merge" => name == "driver" && matches!(subsection, "text" | "binary" | "union"),
        "imap" => name == "tunnel",
        // `git archive`'s compressors.
        "tar" => sub && name == "command",
        // A transport started locally: the first value wins, a later one is ignored (closed
        // anyway: no protocol is allowed).
        "remote" => sub && matches!(name, "uploadpack" | "receivepack"),
        "alias" => true,
        "difftool" | "mergetool" | "man" | "browser" => sub && matches!(name, "cmd" | "path"),
        "guitool" => sub && name == "cmd",
        "trailer" => sub && matches!(name, "cmd" | "command"),
        "instaweb" => matches!(name, "httpd" | "browser"),
        "sendemail" => name.ends_with("cmd") || name == "smtpserver",
        "submodule" => sub && name == "update" && value.trim_start().starts_with('!'),
        "gc" => k == "gc.recentobjectshook",
        _ => false,
    }
}

/// The first refused setting of `git config --list --show-scope --includes -z`.
pub(crate) fn first_refused(listing: &str) -> Option<String> {
    let mut it = listing.split('\0');
    while let (Some(scope), Some(entry)) = (it.next(), it.next()) {
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        if matches!(scope, "local" | "worktree") && refused_repo_key(key, value) {
            return Some(key.to_string());
        }
    }
    None
}

/// `info/attributes` says something (a line that is neither blank nor a comment): it is read
/// whatever `GIT_ATTR_SOURCE` says, so it could select a filter or diff driver.
pub(crate) fn attributes_say_something(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim();
        !l.is_empty() && !l.starts_with('#')
    })
}

/// STUB (red): the first directory of the tree shaped like a git directory.
pub(crate) fn repo_shaped_dir(
    _paths: &[String],
    _says_bare: impl FnMut(&str) -> bool,
) -> Option<String> {
    None
}

/// `mission/<KEY>`. **OPEN QUESTION 6** (spec): the branch name, refused when it exists.
pub(crate) fn mission_branch(key: &str) -> String {
    format!("mission/{key}")
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// One repository, every call under `git-v1`. Owns its empty hooks folder and removes it on drop.
pub(crate) struct NeutralGit {
    program: ProgramId,
    root: PathBuf,
    hooks: PathBuf,
    empty_tree: String,
    extra_env: Vec<(String, String)>,
}

impl NeutralGit {
    pub(crate) fn open(root: &str) -> Result<Self, AppError> {
        Self::open_with_env(root, Vec::new())
    }

    /// `extra_env` is for tests (an isolated `GIT_CONFIG_GLOBAL`); production passes none.
    pub(crate) fn open_with_env(
        root: &str,
        extra_env: Vec<(String, String)>,
    ) -> Result<Self, AppError> {
        let program = program::git()?;
        let hooks =
            std::env::temp_dir().join(format!("francois-empty-hooks-{}", crate::session::uuid()));
        std::fs::create_dir_all(&hooks).map_err(|e| {
            Refusal::Git.error(format!("could not create an empty hooks folder: {e}"))
        })?;
        let mut git = NeutralGit {
            program,
            root: PathBuf::from(root),
            hooks,
            empty_tree: String::new(),
            extra_env,
        };
        // The session reads attributes from sha1's empty tree ([`SESSION_VARS`]): a repository of
        // another hash is refused before anything else runs in it.
        let o = git.raw(&["rev-parse", "--show-object-format"], false)?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git rev-parse failed: {}", o.stderr)));
        }
        if o.stdout.trim() != "sha1" {
            return Err(Refusal::Unsupported.error(format!(
                "a {} repository cannot be read without its attributes yet",
                o.stdout.trim()
            )));
        }
        // The empty tree of this repository, never written.
        let o = git.raw(&["hash-object", "-t", "tree", "--stdin"], false)?;
        if o.code != 0 || o.stdout.trim().is_empty() {
            return Err(Refusal::Git.error(format!("git hash-object failed: {}", o.stderr)));
        }
        git.empty_tree = o.stdout.trim().to_string();
        Ok(git)
    }

    /// The full argv after `git`.
    fn argv(&self, args: &[&str], attr_source: bool) -> Vec<String> {
        let mut argv = neutral_config(&slash(&self.hooks));
        if attr_source {
            argv.push(format!("--attr-source={}", self.empty_tree));
        }
        argv.extend(args.iter().map(|a| a.to_string()));
        argv
    }

    fn raw(&self, args: &[&str], attr_source: bool) -> Result<Out, AppError> {
        let out = crate::process_util::spawn(&self.program.path)
            .args(self.argv(args, attr_source))
            .current_dir(&self.root)
            // `git-v1`'s environment and, under it, the session's: the launcher's git is held
            // to the same list as every git of the session (one list, no drift).
            .envs(session_env())
            .envs(self.extra_env.clone())
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Refusal::Git.error(format!("could not run git: {e}")))?;
        Ok(Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        })
    }

    fn run(&self, args: &[&str]) -> Result<Out, AppError> {
        self.raw(args, true)
    }

    /// The git this repository is read with (PLIC-31 M3): its path, size, time and id.
    pub(crate) fn program(&self) -> &ProgramId {
        &self.program
    }

    /// `git --version`, checked against the version `git-v1` was proven with.
    pub(crate) fn checked_version(&self) -> Result<String, AppError> {
        let o = self.raw(&["--version"], false)?;
        program::check_git_version(&o.stdout)
    }

    /// What [`session_env`] cannot neutralise, refused `unsupported` (PLIC-31; a sha256
    /// repository is refused by [`Self::open`] already): an `info/attributes`
    /// that says something, a repository-scope setting [`refused_repo_key`] names. Run on the
    /// repository for the card and again in the mission worktree, where `includeIf onbranch:` /
    /// `gitdir:` may bring in more.
    pub(crate) fn check_session_config(&self) -> Result<(), AppError> {
        let o = self.run(&["config", "--list", "--show-scope", "--includes", "-z"])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git config failed: {}", o.stderr)));
        }
        if let Some(key) = first_refused(&o.stdout) {
            return Err(Refusal::Unsupported.error(format!(
                "the repository's configuration sets {key}, which would run a program"
            )));
        }
        let o = self.run(&[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/attributes",
        ])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git rev-parse failed: {}", o.stderr)));
        }
        let path = PathBuf::from(o.stdout.trim());
        match std::fs::read_to_string(&path) {
            Ok(text) if attributes_say_something(&text) => Err(Refusal::Unsupported
                .error("the repository's info/attributes could select a filter or diff driver")),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(Refusal::Git.error(format!("could not read {}: {e}", path.display())))
            }
            _ => Ok(()),
        }
    }

    /// STUB (red).
    pub(crate) fn check_tree(&self, _commit: &str) -> Result<(), AppError> {
        let _ = repo_shaped_dir(&[], |_| false);
        Ok(())
    }

    /// The commit HEAD points at — what the card shows.
    pub(crate) fn head(&self) -> Result<String, AppError> {
        let o = self.run(&["rev-parse", "--verify", "HEAD^{commit}"])?;
        if o.code != 0 {
            return Err(Refusal::Head.error(format!("no commit at HEAD: {}", o.stderr)));
        }
        Ok(o.stdout.trim().to_string())
    }

    /// `commit`'s author, author date (ISO 8601) and subject — the card's "from the repository"
    /// line. Text the repository wrote: the card shows it as plain text.
    pub(crate) fn commit_summary(
        &self,
        commit: &str,
    ) -> Result<(String, String, String), AppError> {
        if commit.starts_with('-') {
            return Err(Refusal::Git.error("refusing an argument that reads as an option"));
        }
        let o = self.run(&[
            "log",
            "-1",
            "--no-show-signature",
            "--format=%an%x00%aI%x00%s",
            commit,
        ])?;
        if o.code != 0 {
            return Err(Refusal::Head.error(format!("cannot read {commit}: {}", o.stderr)));
        }
        let mut it = o.stdout.trim_end_matches(['\r', '\n']).splitn(3, '\0');
        let mut next = || it.next().unwrap_or_default().to_string();
        Ok((next(), next(), next()))
    }

    /// `refs/heads/<branch>` exists. An error other than "absent" is a refusal, never `false`.
    pub(crate) fn branch_exists(&self, branch: &str) -> Result<bool, AppError> {
        let r = format!("refs/heads/{branch}");
        let o = self.run(&["show-ref", "--verify", "--quiet", &r])?;
        match o.code {
            0 => Ok(true),
            1 => Ok(false),
            _ => Err(Refusal::Git.error(format!("git show-ref failed: {}", o.stderr))),
        }
    }

    /// `worktree add --no-track -b <branch> <dest> <commit>`. The branch must not exist (refused
    /// `branchExists`); on failure the branch and the folder are removed again.
    pub(crate) fn add_worktree(
        &self,
        branch: &str,
        dest: &str,
        commit: &str,
    ) -> Result<(), AppError> {
        if branch.starts_with('-') || commit.starts_with('-') || dest.starts_with('-') {
            return Err(Refusal::Git.error("refusing an argument that reads as an option"));
        }
        if self.branch_exists(branch)? {
            return Err(Refusal::BranchExists.error(format!("the branch {branch} already exists")));
        }
        let o = self.run(&["worktree", "add", "--no-track", "-b", branch, dest, commit])?;
        if o.code == 0 {
            return Ok(());
        }
        self.remove_worktree(branch, dest);
        Err(Refusal::Git.error(if o.stderr.is_empty() {
            "git worktree add failed".to_string()
        } else {
            o.stderr
        }))
    }

    /// Best effort, neutralised: the folder, then the branch this launch created.
    pub(crate) fn remove_worktree(&self, branch: &str, dest: &str) {
        let _ = self.run(&["worktree", "remove", "--force", dest]);
        let _ = self.run(&["worktree", "prune"]);
        if self.branch_exists(branch).unwrap_or(false) {
            let _ = self.run(&["branch", "-D", branch]);
        }
    }
}

impl Drop for NeutralGit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.hooks);
    }
}

#[cfg(test)]
#[path = "git_trap_tests.rs"]
mod trap_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_mi6s_git_v1() {
        assert_eq!(GIT_PROFILE, "git-v1");
        let c = neutral_config("C:/empty");
        assert_eq!(
            c,
            [
                "-c",
                "core.hooksPath=C:/empty",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "submodule.recurse=false",
                "-c",
                "protocol.allow=never"
            ]
        );
        assert!(NEUTRAL_ENV.contains(&("GIT_LFS_SKIP_SMUDGE", "1")));
        assert!(NEUTRAL_ENV.contains(&("GIT_NO_LAZY_FETCH", "1")));
    }

    #[test]
    fn the_mission_branch_is_derived_from_the_key() {
        assert_eq!(mission_branch("DEMO-137"), "mission/DEMO-137");
    }
}
