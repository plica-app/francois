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
pub(crate) const SESSION_GIT_PROFILE: &str = "git-session-v2";

/// The empty tree of a sha1 repository: `GIT_ATTR_SOURCE` for the whole session. A sha256
/// repository is refused at launch ([`NeutralGit::check_session_config`]) rather than given an
/// attribute source that would not resolve.
pub(crate) const EMPTY_TREE_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Every repository setting that names a program and can be overridden by name, with the value
/// that runs none — passed as `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`, the command scope, which
/// git reads after `.git/config`, `config.worktree` and whatever they include. Each value was
/// chosen by test (`session_git_trap_tests`), not by analogy: an empty `diff.external`, for one,
/// makes `git diff` fatal, so it is refused instead ([`refused_repo_key`]).
pub(crate) const SESSION_CONFIG: [(&str, &str); 23] = [
    // Hooks, husky's `core.hooksPath=.husky` included; a path that holds none.
    ("core.hooksPath", "/dev/null"),
    // No fsmonitor hook or daemon.
    ("core.fsmonitor", "false"),
    // The person's attributes file is not read either, nor a tree the configuration names: with
    // `GIT_ATTR_SOURCE` at the empty tree, `GIT_ATTR_NOSYSTEM` and `info/attributes` refused when
    // it says anything, no filter, textconv, diff or merge driver is selected by an attribute.
    ("core.attributesFile", ""),
    ("attr.tree", EMPTY_TREE_SHA1),
    // No `merge.default` (PLIC-31 MI-11 M-a): unset, a path with no attribute gets git's own
    // text merge directly; set to `text`, git would look up a repository driver named `text`
    // first. The repository's own `merge.default` and drivers are refused ([`refused_repo_key`]).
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
    // A bare repository committed inside the tree is not *discovered* (`git -C inner.git`). An
    // explicit `--git-dir` / `GIT_DIR` / `GIT_COMMON_DIR` still opens it and reads its committed
    // `config`: such a tree is refused at the plan instead ([`NeutralGit::check_tree`], MI-11 H2).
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

/// The filter Git for Windows' own system configuration defines, neutralised whether it is
/// found or not.
pub(crate) const ALWAYS_FILTERS: [&str; 1] = ["lfs"];

/// PLIC-31 (MI-11 M-d): `git archive` reads the `.gitattributes` **of the tree it archives**,
/// whatever `GIT_ATTR_SOURCE` / `attr.tree` say, so the repository can still pick which of the
/// person's filters runs on which path. For each filter defined in any scope, its programs are
/// emptied and it stops being required, on the command scope (proved: `git archive HEAD` then
/// runs none, `--format=zip` included).
pub(crate) fn filter_overrides(filters: &[String]) -> Vec<(String, String)> {
    let mut names: Vec<&str> = ALWAYS_FILTERS.to_vec();
    for f in filters {
        if !names.iter().any(|n| n == f) {
            names.push(f);
        }
    }
    names
        .into_iter()
        .flat_map(|n| {
            [
                (format!("filter.{n}.smudge"), String::new()),
                (format!("filter.{n}.clean"), String::new()),
                (format!("filter.{n}.process"), String::new()),
                (format!("filter.{n}.required"), "false".to_string()),
            ]
        })
        .collect()
}

/// The filter names of `git config --list --show-scope --includes -z` (every scope): the
/// subsection of each `filter.<name>.<var>`, `<name>` as git prints it (case kept, dots allowed).
pub(crate) fn filter_names(listing: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut it = listing.split('\0');
    while let (Some(_scope), Some(entry)) = (it.next(), it.next()) {
        let key = entry.split_once('\n').map(|(k, _)| k).unwrap_or(entry);
        let Some(rest) = key
            .get(..7)
            .filter(|p| p.eq_ignore_ascii_case("filter."))
            .map(|_| &key[7..])
        else {
            continue;
        };
        if let Some((name, _var)) = rest.rsplit_once('.') {
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The filters git sees in `cwd` (every scope, includes followed), read under the session's own
/// environment; `None` when git cannot say.
pub(crate) fn filters_in(cwd: &str) -> Option<Vec<String>> {
    filters_in_with(cwd, &[])
}

/// [`filters_in`] with `extra` added to git's environment (tests: an isolated global file).
pub(crate) fn filters_in_with(cwd: &str, extra: &[(String, String)]) -> Option<Vec<String>> {
    let git = program::git().ok()?;
    let o = crate::process_util::spawn(git.path())
        .args(["config", "--list", "--show-scope", "--includes", "-z"])
        .current_dir(cwd)
        .envs(session_env())
        .envs(extra.to_vec())
        .stdin(Stdio::null())
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| filter_names(&String::from_utf8_lossy(&o.stdout)))
}

/// The git part of a remote session's environment: [`NEUTRAL_ENV`], [`SESSION_VARS`] and
/// [`SESSION_CONFIG`] as `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`, plus
/// [`filter_overrides`] for `lfs` alone. [`session_env_with`] names the filters a repository has.
pub(crate) fn session_env() -> Vec<(String, String)> {
    session_env_with(&[])
}

/// [`session_env`] neutralising `filters` too (MI-11 M-d).
pub(crate) fn session_env_with(filters: &[String]) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = NEUTRAL_ENV
        .iter()
        .chain(SESSION_VARS.iter())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let config: Vec<(String, String)> = SESSION_CONFIG
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .chain(filter_overrides(filters))
        .collect();
    env.push(("GIT_CONFIG_COUNT".into(), config.len().to_string()));
    for (i, (k, v)) in config.into_iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{i}"), k));
        env.push((format!("GIT_CONFIG_VALUE_{i}"), v));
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
        // Every driver of the repository's, whatever its name (`merge.text.recursive` names
        // another one), and the default that would pick one (PLIC-31 MI-11 M-a).
        "merge" => sub || k == "merge.default",
        // Hooks defined in configuration: not honoured by git 2.51.2, honoured by a newer git,
        // which `core.hooksPath` would not stop (PLIC-31 MI-11 F-2).
        "hook" => true,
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
        // Git for Windows removes the variables it names from every git it starts: naming
        // `GIT_CONFIG_COUNT` drops the session's whole command scope from child gits (a `pull`'s
        // hooks run again). PLIC-31 MI-11 F-n1.
        "core" => name == "unsetenvvars",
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

/// PLIC-31 (MI-11 H2): the first directory of a tree (`git ls-tree -r --name-only` paths, `/`
/// separated; `""` is the root) that git could open as a git directory when named explicitly —
/// `--git-dir`, `GIT_DIR`, `GIT_COMMON_DIR` or a `commondir` file — and whose own configuration
/// would then be read, out of reach of every refusal (they read the main repository's). Names
/// compared case-insensitively, Unicode case included (NTFS). A directory is refused when it holds
/// * R1: `HEAD` beside any of `config`, `config.worktree`, `commondir`, `objects`, `refs` (a
///   folder, or a leaf: a gitlink or a symlink is checked out as one);
/// * R2: `config` beside `objects/…` or `refs/…` (a common dir needs no `HEAD`, proven);
/// * R3: a `config` that `says_bare` (given its path as listed).
pub(crate) fn repo_shaped_dir(
    paths: &[String],
    mut says_bare: impl FnMut(&str) -> bool,
) -> Option<String> {
    #[derive(Default)]
    struct Seen {
        head: bool,
        config: Option<String>,
        other_file: bool,
        tree: bool,
    }
    let mut dirs: std::collections::BTreeMap<String, (String, Seen)> = Default::default();
    for p in paths {
        let parts: Vec<&str> = p.split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            // Unicode case, as NTFS folds it (`ÉÉ` and `éé` are one folder): MI-11 H2-a. What a
            // case fold cannot see (8.3 aliases) is checked on disk after extraction
            // ([`super::disk_shape`]).
            let name = part.to_lowercase();
            let hit = matches!(
                (name.as_str(), last),
                ("head" | "config" | "config.worktree" | "commondir", true)
                    // A leaf too: a gitlink or a symlink is checked out as a folder.
                    | ("objects" | "refs", _)
            );
            if !hit {
                continue;
            }
            let dir = parts[..i].join("/");
            let (_, seen) = dirs
                .entry(dir.to_lowercase())
                .or_insert_with(|| (dir, Seen::default()));
            match name.as_str() {
                "head" => seen.head = true,
                "config" => seen.config = Some(p.clone()),
                "objects" | "refs" => seen.tree = true,
                _ => seen.other_file = true,
            }
        }
    }
    let shaped = |s: &Seen| {
        (s.head && (s.config.is_some() || s.other_file || s.tree)) || (s.config.is_some() && s.tree)
    };
    if let Some((dir, _)) = dirs.values().find(|(_, s)| shaped(s)) {
        return Some(dir.clone());
    }
    dirs.values()
        .find(|(_, s)| s.config.as_deref().is_some_and(&mut says_bare))
        .map(|(dir, _)| dir.clone())
}

/// A file git would read as a pointer to a git directory (`read_gitfile`): it starts with
/// `gitdir:` (git wants `gitdir: `; the shorter prefix refuses more).
pub(crate) fn is_gitfile(content: &[u8]) -> bool {
    content.starts_with(b"gitdir:")
}

/// `path` with `.` and `..` resolved lexically, then canonicalised as far as it exists (a file a
/// pull could create later is still placed), `\\?\` dropped; lowercase with `/` separators
/// on Windows, for comparison.
fn placed(path: &Path) -> String {
    use std::path::Component;
    let mut lexical = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other),
        }
    }
    let mut existing = lexical.clone();
    let mut rest = Vec::new();
    while !existing.exists() {
        match (
            existing.file_name().map(|n| n.to_os_string()),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut full = std::fs::canonicalize(&existing).unwrap_or(existing);
    for name in rest.into_iter().rev() {
        full.push(name);
    }
    let s = full.to_string_lossy().replace('\\', "/");
    let s = s
        .strip_prefix("//?/")
        .unwrap_or(&s)
        .trim_end_matches('/')
        .to_string();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

fn is_within(path: &str, dir: &str) -> bool {
    path == dir || path.starts_with(&format!("{dir}/"))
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
        self.check_includes()?;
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

    /// MI-11 M-d: the filters git sees here, every scope ([`filter_names`]).
    pub(crate) fn filters(&self) -> Result<Vec<String>, AppError> {
        let o = self.run(&["config", "--list", "--show-scope", "--includes", "-z"])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git config failed: {}", o.stderr)));
        }
        Ok(filter_names(&o.stdout))
    }

    /// PLIC-31 (MI-11 H2): `commit`'s tree holds no git directory ([`repo_shaped_dir`]), refused
    /// `unsupported` otherwise. Run when the plan is resolved, so at the card and again at Start.
    pub(crate) fn check_tree(&self, commit: &str) -> Result<(), AppError> {
        if commit.starts_with('-') {
            return Err(Refusal::Git.error("refusing an argument that reads as an option"));
        }
        let o = self.run(&["ls-tree", "-r", "-z", commit])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git ls-tree failed: {}", o.stderr)));
        }
        // `<mode> <type> <oid>\t<path>`.
        let entries: Vec<(String, String, String)> = o
            .stdout
            .split('\0')
            .filter_map(|e| {
                let (meta, path) = e.split_once('\t')?;
                let mut m = meta.split(' ');
                let (mode, _ty, oid) = (m.next()?, m.next()?, m.next()?);
                Some((mode.to_string(), oid.to_string(), path.to_string()))
            })
            .collect();
        let paths: Vec<String> = entries.iter().map(|(_, _, p)| p.clone()).collect();
        // git's own parser decides `core.bare`: 0 and "true" is bare, 1 is unset, anything else
        // (unreadable, not a configuration) refuses.
        let says_bare = |path: &str| match self.run(&[
            "config",
            "--blob",
            &format!("{commit}:{path}"),
            "--type=bool",
            "core.bare",
        ]) {
            Ok(o) if o.code == 0 => o.stdout.trim() == "true",
            Ok(o) if o.code == 1 => false,
            _ => true,
        };
        if let Some(dir) = repo_shaped_dir(&paths, says_bare) {
            return Err(Refusal::Unsupported.error(format!(
                "the commit holds a git directory ({}), whose configuration git would read if \
                 asked to open it",
                if dir.is_empty() { "at its root" } else { &dir }
            )));
        }
        self.check_gitfiles(commit, &entries)
    }

    /// PLIC-31 (MI-11 H2-b): no blob of `commit` — symbolic links included, which a checkout
    /// with `core.symlinks=false` writes as files — starts with `gitdir:`. git takes such a file
    /// as `--git-dir` / `GIT_DIR` and opens the folder it names, anywhere (a share, another
    /// disk), configuration included. Candidates: what `git grep` finds at a line start (it
    /// does not search links) plus every link; each blob's own first bytes decide.
    fn check_gitfiles(
        &self,
        commit: &str,
        entries: &[(String, String, String)],
    ) -> Result<(), AppError> {
        let o = self.run(&[
            "grep",
            "-l",
            "-z",
            "-G",
            "--no-textconv",
            "-e",
            "^gitdir:",
            commit,
            "--",
        ])?;
        let hits: Vec<String> = match o.code {
            0 => o
                .stdout
                .split('\0')
                .filter_map(|h| h.strip_prefix(commit)?.strip_prefix(':'))
                .map(String::from)
                .collect(),
            1 => Vec::new(),
            _ => return Err(Refusal::Git.error(format!("git grep failed: {}", o.stderr))),
        };
        for (mode, oid, path) in entries {
            if !(mode == "120000" || hits.iter().any(|h| h == path)) {
                continue;
            }
            let o = self.run(&["cat-file", "blob", oid])?;
            if o.code != 0 {
                return Err(Refusal::Git.error(format!("git cat-file failed: {}", o.stderr)));
            }
            if is_gitfile(o.stdout.as_bytes()) {
                return Err(Refusal::Unsupported.error(format!(
                    "the commit holds a file that points git at another git directory ({path})"
                )));
            }
        }
        Ok(())
    }

    /// PLIC-31 (MI-11 F-1): an `include.path` / `includeIf.*.path` of the repository's own
    /// configuration whose file lies in one of its working trees (outside its git dir): it is
    /// re-read on every git call, so a pull during the session could bring a key the launch
    /// never saw. Refused `unsupported`, whether the file exists yet or not.
    fn check_includes(&self) -> Result<(), AppError> {
        let o = self.run(&[
            "config",
            "--type=path",
            "--show-origin",
            "--show-scope",
            "--includes",
            "-z",
            "--get-regexp",
            r"^include(if\..*)?\.path$",
        ])?;
        let listing = match o.code {
            0 => o.stdout,
            1 => return Ok(()),
            _ => return Err(Refusal::Git.error(format!("git config failed: {}", o.stderr))),
        };
        let o = self.run(&["worktree", "list", "--porcelain", "-z"])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git worktree list failed: {}", o.stderr)));
        }
        let trees: Vec<String> = o
            .stdout
            .split('\0')
            .filter_map(|l| l.strip_prefix("worktree "))
            .map(|p| placed(Path::new(p)))
            .collect();
        let o = self.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
        if o.code != 0 {
            return Err(Refusal::Git.error(format!("git rev-parse failed: {}", o.stderr)));
        }
        let git_dir = placed(Path::new(o.stdout.trim()));
        let mut it = listing.split('\0');
        while let (Some(scope), Some(origin), Some(entry)) = (it.next(), it.next(), it.next()) {
            if !matches!(scope, "local" | "worktree") {
                continue;
            }
            let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
            let Some(file) = origin.strip_prefix("file:") else {
                return Err(Refusal::Unsupported
                    .error(format!("{key} comes from {origin}, which cannot be placed")));
            };
            let from = self.root.join(file);
            let target = from.parent().unwrap_or(&self.root).join(value);
            let target = placed(&target);
            if !is_within(&target, &git_dir) && trees.iter().any(|t| is_within(&target, t)) {
                return Err(Refusal::Unsupported.error(format!(
                    "the repository's configuration includes {value} ({key}) from a working \
                     tree: git would read it again on every call"
                )));
            }
        }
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

    /// PLIC-31 (MI-11 M-d): every filter of every scope, `lfs` always, programs emptied.
    #[test]
    fn every_filter_of_every_scope_is_neutralised() {
        let listing = "system\0filter.lfs.process\ngit-lfs filter-process\0global\0\
            filter.Crypt.Smudge\ngit-crypt smudge\0local\0filter.a.b.clean\nx\0local\0\
            core.bare\nfalse\0command\0filter.c.required\ntrue\0";
        assert_eq!(filter_names(listing), ["lfs", "Crypt", "a.b", "c"]);
        let o = filter_overrides(&filter_names(listing));
        assert_eq!(o.len(), 4 * 4);
        for n in ["lfs", "Crypt", "a.b", "c"] {
            for (var, v) in [
                ("smudge", ""),
                ("clean", ""),
                ("process", ""),
                ("required", "false"),
            ] {
                assert!(
                    o.contains(&(format!("filter.{n}.{var}"), v.to_string())),
                    "{n}.{var}"
                );
            }
        }
        assert_eq!(filter_overrides(&[]).len(), 4, "lfs, whatever is found");
    }

    /// PLIC-31 (MI-11 F-n1): Git for Windows' `core.unsetEnvVars` would drop the session's
    /// command scope from child gits.
    #[test]
    fn a_local_unset_env_vars_is_refused() {
        assert!(refused_repo_key("core.unsetenvvars", "GIT_CONFIG_COUNT"));
        assert!(refused_repo_key("Core.UnsetEnvVars", "PERL5LIB"));
        assert!(!refused_repo_key("core.autocrlf", "true"));
    }

    /// PLIC-31 (MI-11 H2-a, H2-b): names NTFS folds into one folder are one folder at the plan,
    /// Unicode case included; a gitfile is any blob that starts with `gitdir:`.
    #[test]
    fn unicode_case_joins_folders_and_gitfiles_are_recognised() {
        let paths: Vec<String> = ["ÉÉ/HEAD", "Éé/config", "éé/objects/x", "éé/refs/x"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(repo_shaped_dir(&paths, |_| false).is_some());
        assert!(is_gitfile(b"gitdir: //host/x.git\n"));
        assert!(is_gitfile(b"gitdir:x"));
        assert!(!is_gitfile(b" gitdir: x"));
        assert!(!is_gitfile(b"# gitdir: x"));
    }

    #[test]
    fn the_mission_branch_is_derived_from_the_key() {
        assert_eq!(mission_branch("DEMO-137"), "mission/DEMO-137");
    }
}
