//! The launch path of a remote-origin session — its own, as the spec asks: never `jira_start`,
//! never `session_create`, never a path that takes a prompt, a mode or a folder from a caller.
//!
//! [`start`] is `pub(crate)` and has **no** Tauri command or pipe verb: MI-8 (PLIC-28) calls it
//! once the person has accepted Francois's card, with the values the card showed. It applies
//! *Launching*: refused key / tool / OS first, then HEAD = the card's commit, then
//! `mission/<KEY>` must not exist, then the worktree through the neutralised git sequence (no
//! fetch), then the session with the read-only ceiling and the marker, then the fenced brief.
//! No Jira write unless the local setting allows it.

use super::program::{self, ProgramId};
use super::{git, neutralize, policy, settings, Refusal, RemoteOrigin};
use crate::diff::GitHost;
use crate::ipc::{AppError, IpcResult};
use crate::jira::TicketRef;
use crate::session::commands::CreatePreset;
use crate::session::worktree::SessionWorktree;
use crate::session::{do_send, uuid, AgentRuntime, Engine, SendSource};
use serde_json::Value;
use tauri::AppHandle;

/// What `CreatePreset.remote` carries into `create_session_impl`.
#[derive(Clone, Debug)]
pub(crate) struct RemotePreset {
    pub origin: RemoteOrigin,
    pub worktree: SessionWorktree,
}

/// PLIC-31 (M3): the programs a launch runs, each by its known absolute path, never a PATH
/// lookup — read off the machine by [`resolve`], so [`plan_of`] stays pure.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Programs {
    /// The tool (Claude Code's native `claude.exe`).
    pub tool: ProgramId,
    /// `claude --version`, at least [`program::CLAUDE_MIN_VERSION`].
    pub tool_version: String,
    pub git: ProgramId,
    /// MI-11 N9: the program git's launcher runs (Windows: `<Git>\mingw64\bin\git.exe`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_core: Option<ProgramId>,
    /// `git --version`, at least [`program::GIT_MIN_VERSION`].
    pub git_version: String,
}

/// Everything a remote launch uses that Francois resolves locally — resolved **once** for the
/// card (MI-8 builds the card and the fingerprint from it), and **again from scratch** just
/// before the launch; [`start`] refuses `changed` unless the two are equal (spec *The
/// fingerprint*). The ticket and its text are not here: they are read once, for the card, and
/// the launch uses exactly that text.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LocalPlan {
    pub project_id: String,
    /// The project's root, as registered.
    pub folder: String,
    /// The commit HEAD points at.
    pub head: String,
    /// `mission/<KEY>` — free when resolved.
    pub branch: String,
    /// Where the worktree will be created (derived by Francois, never by the caller).
    pub worktree: String,
    pub account: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub response_mode: Option<String>,
    /// The mode the session starts in ([`policy::INITIAL_MODE`]).
    pub mode: String,
    /// `<tool profile>+git-v1+git-session-v2`.
    pub neutralisation: String,
    /// What the turn builder appends for this tool under the ceiling ([`policy::enforce_fields`]).
    pub tool_args: Vec<String>,
    /// The environment the launcher's git calls set (`git-v1` and, under it, the session's
    /// `git-session-v2`, which [`Self::env`] carries too).
    pub git_env: Vec<(String, String)>,
    pub include_jira_comments: bool,
    pub jira_start_write: bool,
    /// PLIC-31 (M3): the tool and git by absolute path, with size, time and file id, and git's
    /// version. A program that changed between the card and the launch changes the plan.
    pub programs: Programs,
    /// The full argv of the session's first turn, program included, built by the turn builder
    /// itself ([`crate::session::adapter::native_args`]); the launch refuses any other.
    pub argv: Vec<String>,
    /// What Francois sets in the session's environment, names and values (the inherited
    /// environment is not included) …
    pub env: Vec<(String, String)>,
    /// … and the names it sets per session, whose values only exist once the session does (the
    /// Hameau declarations derived from it; a remote session has no caller identity).
    pub env_per_session: Vec<String>,
}

/// What [`resolve`] reads off the machine, gathered so [`plan_of`] stays pure.
pub(crate) struct PlanInputs<'a> {
    pub project_id: &'a str,
    pub root: &'a str,
    pub key: &'a str,
    pub tool: AgentRuntime,
    pub seed: &'a crate::project::SessionSeed,
    pub default_account: &'a str,
    pub known: &'a [(String, AgentRuntime)],
    pub head: String,
    pub branch_exists: bool,
    pub worktree: String,
    pub settings: settings::RemoteOriginSettings,
    pub programs: Programs,
    /// Every account's config dir (`CLAUDE_CONFIG_DIR`), `None` for the built-in default.
    pub account_home: &'a dyn Fn(&str) -> Option<String>,
    /// Hameau is installed here, so its marker rides every turn (`child_env::hameau_detected`).
    pub hameau_detected: bool,
    /// MI-11 M-d: the filters git sees in the repository (every scope), neutralised.
    pub filters: Vec<String>,
}

/// The plan from what the machine says now. Pure.
pub(crate) fn plan_of(i: PlanInputs<'_>) -> Result<LocalPlan, AppError> {
    let account = pick_account(
        i.seed.account_id.as_deref(),
        i.default_account,
        i.known,
        i.tool,
    )
    .ok_or_else(|| Refusal::Unsupported.error("no account of this tool on this machine"))?;
    let branch = git::mission_branch(i.key);
    if i.branch_exists {
        return Err(Refusal::BranchExists.error(format!("the branch {branch} already exists")));
    }
    // The project's model and effort belong to its own account; another account gets its defaults.
    let same_account = i.seed.account_id.as_deref() == Some(account.as_str());
    let mut mode = policy::INITIAL_MODE.to_string();
    let mut prompt = None;
    let mut tool_args = Vec::new();
    policy::enforce_fields(i.tool, &mut mode, &mut prompt, &mut tool_args);
    let model = same_account.then(|| i.seed.model_id.clone()).flatten();
    let effort = same_account.then(|| i.seed.effort.clone()).flatten();
    let response_mode = match i.seed.response_mode.as_deref() {
        None => crate::session::ResponseMode::Default,
        Some(raw) => crate::session::ResponseMode::parse(raw).ok_or_else(|| {
            Refusal::Unsupported.error("the project's response mode is not one Francois knows")
        })?,
    };
    // The first turn exactly as the turn builder will spawn it: the session is created with
    // these values (`start`), and a remote session carries no profile prompt, no advisor, no
    // `allowGit`, no orchestrator and no resume yet.
    let mut argv = vec![i.programs.tool.path().to_string()];
    argv.extend(crate::session::adapter::native_args(
        &crate::session::adapter::NativeArgs {
            permission_mode: &mode,
            allow_git: false,
            runtime: "native",
            extra_args: &tool_args,
            orchestrator: false,
            model_id: model.as_deref().unwrap_or(crate::session::DEFAULT_MODEL),
            resume: None,
            effort: effort.as_deref(),
            advisor: None,
            system_prompt: None,
            response_mode,
        },
    ));
    let mut env = crate::session::account_env((i.account_home)(&account).as_deref(), "native", &[]);
    // MI-11 N1/N2: a remote session gets no caller identity — nothing per session but the
    // Hameau declarations.
    let mut env_per_session: Vec<String> = Vec::new();
    if i.hameau_detected {
        env.push((
            crate::session::child_env::HAMEAU_CONTROL_VAR.into(),
            crate::session::child_env::HAMEAU_CONTROL_OBSERVED.into(),
        ));
        env.push((
            crate::session::child_env::HAMEAU_HOST_VAR.into(),
            crate::session::child_env::HAMEAU_HOST_FRANCOIS.into(),
        ));
        env_per_session.extend(
            crate::session::child_env::HAMEAU_DECLARED_KEYS
                .iter()
                .map(|k| k.to_string()),
        );
    }
    // MI-11 N1: finished as every claude of the session will be (`remote_origin::env`).
    let env = super::env::apply_with(env, &i.filters);
    Ok(LocalPlan {
        project_id: i.project_id.to_string(),
        folder: i.root.to_string(),
        head: i.head,
        branch,
        worktree: i.worktree,
        account,
        model,
        effort,
        response_mode: i.seed.response_mode.clone(),
        mode,
        neutralisation: format!(
            "{}+{}+{}",
            neutralize::for_tool(i.tool).id,
            git::GIT_PROFILE,
            git::SESSION_GIT_PROFILE
        ),
        tool_args,
        git_env: git::session_env_with(&i.filters),
        include_jira_comments: i.settings.include_jira_comments,
        jira_start_write: i.settings.jira_start_write,
        programs: i.programs,
        argv,
        env,
        env_per_session,
    })
}

/// Programs for tests: fixed identities, never read off the machine.
#[cfg(test)]
pub(crate) fn test_programs() -> Programs {
    let id = |path: &str, size| ProgramId {
        path: path.into(),
        size,
        modified_ms: 1,
        file_id: format!("id-{size}"),
    };
    Programs {
        tool: id("C:/Users/u/.local/bin/claude.exe", 10),
        tool_version: "2.1.357".into(),
        git: id("C:/Program Files/Git/cmd/git.exe", 20),
        git_core: Some(id("C:/Program Files/Git/mingw64/bin/git.exe", 30)),
        git_version: "2.51.2".into(),
    }
}

/// Every account on this machine with the runtime it drives.
pub(crate) fn known_accounts(app: &AppHandle) -> Vec<(String, AgentRuntime)> {
    crate::account::known_ids(app)
        .into_iter()
        .map(|id| {
            let (rt, _) = AgentRuntime::from_account_kind(crate::account::kind_of(app, &id));
            (id, rt)
        })
        .collect()
}

/// Resolve the plan of a remote launch of `tool` on `project_id` for ticket `key`, from local
/// data only. Refused: a key outside the missions pattern, a tool or OS without a proven
/// neutralisation, a WSL repository or runtime, no account of the tool, an unreadable HEAD, an
/// existing `mission/<KEY>`. Creates nothing.
pub(crate) fn resolve(
    app: &AppHandle,
    project_id: &str,
    tool: AgentRuntime,
    key: &str,
) -> Result<LocalPlan, AppError> {
    let key = key.trim();
    if !valid_ticket_key(key) {
        return Err(Refusal::TicketKey.error("this ticket key cannot be used for a mission"));
    }
    check_tool(tool)?;
    let (_, root) = crate::project::name_and_root(app, project_id)?;
    let host = GitHost::of(&root);
    if host != GitHost::Native {
        return Err(Refusal::Unsupported
            .error("a repository inside WSL cannot be started without its git hooks yet"));
    }
    let seed = crate::project::session_seed(app, project_id).unwrap_or_default();
    if seed.runtime.as_deref() == Some("wsl") {
        return Err(
            Refusal::Unsupported.error("a WSL runtime cannot run a session of remote origin yet")
        );
    }
    let known = known_accounts(app);
    // PLIC-31 (M3): the tool and git by their known install paths, never PATH; git old enough
    // to lack what `git-v1` relies on is refused before it reads anything.
    let tool_program = program::claude()?;
    // An older Claude Code would ignore part of the closed list without a word (N-3).
    let tool_version = program::claude_version(&tool_program)?;
    let git = git::NeutralGit::open(&root)?;
    let git_version = git.checked_version()?;
    let programs = Programs {
        tool: tool_program,
        tool_version,
        git_core: program::git_core(git.program())?,
        git: git.program().clone(),
        git_version,
    };
    // PLIC-31: what the session's git environment cannot override, refused before the card.
    git.check_session_config()?;
    let filters = git.filters()?;
    let head = git.head()?;
    // PLIC-31 (MI-11 H2): a git directory committed in that tree, refused (plan and Start).
    git.check_tree(&head)?;
    let branch = git::mission_branch(key);
    let branch_exists = git.branch_exists(&branch)?;
    let worktree = crate::session::worktree::compute_worktree_path(&host, &root, &branch);
    plan_of(PlanInputs {
        project_id,
        root: &root,
        key,
        tool,
        seed: &seed,
        default_account: &crate::account::default_account_id(app),
        known: &known,
        head,
        branch_exists,
        worktree,
        settings: settings::load(app),
        programs,
        account_home: &|id| crate::account::config_dir_of(app, id),
        hameau_detected: crate::session::child_env::hameau_detected(),
        filters,
    })
}

/// **OPEN QUESTION 5** (spec): missions accept `^[A-Z][A-Z0-9]{1,9}-[1-9][0-9]{0,6}$` — stricter
/// than publication (no `_`, prefix up to 10).
pub(crate) fn valid_ticket_key(key: &str) -> bool {
    let Some((prefix, number)) = key.split_once('-') else {
        return false;
    };
    let p = prefix.as_bytes();
    let n = number.as_bytes();
    (2..=10).contains(&p.len())
        && p[0].is_ascii_uppercase()
        && p[1..]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && (1..=7).contains(&n.len())
        && (b'1'..=b'9').contains(&n[0])
        && n.iter().all(u8::is_ascii_digit)
}

/// The tool may run a remote session here: one of the three, with a neutralisation MI-6 (or this
/// module) has established, on an OS where MI-6 proved it.
pub(crate) fn check_tool(tool: AgentRuntime) -> Result<(), AppError> {
    check_tool_on(tool, cfg!(windows))
}

/// [`check_tool`] with the OS as a value. **Decision (Antoine, PLIC-19)**: Linux and macOS are
/// excluded in V1 until a proof exists — MI-6 proved the neutralisations on Windows only.
pub(crate) fn check_tool_on(tool: AgentRuntime, windows: bool) -> Result<(), AppError> {
    if !windows {
        return Err(Refusal::Unsupported
            .error("missions run on Windows only until the launch is proved on this OS"));
    }
    if !policy::supported(tool) {
        return Err(Refusal::Unsupported.error("this tool cannot run a session of remote origin"));
    }
    // Decision D1 (Antoine, PLIC-31): V1 is Claude Code only. Codex and Grok are excluded, with
    // or without Francois — a decision, not a proof still to come.
    if tool != AgentRuntime::ClaudeCode {
        return Err(Refusal::Unsupported
            .error("missions run Claude Code only in V1: Codex and Grok are excluded"));
    }
    if !neutralize::for_tool(tool).verified {
        return Err(Refusal::Unsupported.error(
            "the repository's settings, hooks and MCP servers cannot be neutralised for this tool yet",
        ));
    }
    Ok(())
}

/// The account a remote session of `tool` runs under: the project's own when it is of that tool,
/// else the app default when it is, else the first account of that tool by id. Pure.
pub(crate) fn pick_account(
    project_account: Option<&str>,
    default_account: &str,
    known: &[(String, AgentRuntime)],
    tool: AgentRuntime,
) -> Option<String> {
    let of_tool = |id: &str| known.iter().any(|(k, rt)| k == id && *rt == tool);
    if let Some(id) = project_account.filter(|id| of_tool(id)) {
        return Some(id.to_string());
    }
    if of_tool(default_account) {
        return Some(default_account.to_string());
    }
    let mut ids: Vec<&String> = known
        .iter()
        .filter(|(_, rt)| *rt == tool)
        .map(|(id, _)| id)
        .collect();
    ids.sort();
    ids.first().map(|id| id.to_string())
}

fn ipc_result<T: serde::Serialize>(r: IpcResult<T>) -> Result<T, AppError> {
    match r {
        IpcResult::Ok { data, .. } => Ok(data),
        IpcResult::Err { error, .. } => Err(error),
    }
}

/// Start the session the person accepted. `confirmed` is the plan the card was built from;
/// the plan is resolved again here and anything different is refused `changed` before git
/// creates anything. `brief` is the exact text whose hash the card's fingerprint holds. A
/// failure after the worktree exists removes it and its branch again.
pub(crate) fn start(
    app: &AppHandle,
    engine: &Engine,
    tool: AgentRuntime,
    ticket: &TicketRef,
    confirmed: &LocalPlan,
    brief: &str,
) -> Result<Value, AppError> {
    let key = ticket.key.trim();
    let fresh = resolve(app, &confirmed.project_id, tool, key)?;
    if fresh != *confirmed {
        return Err(Refusal::Changed.error("the plan changed since the card was shown"));
    }
    let p = fresh;
    let git = git::NeutralGit::open(&p.folder)?;
    // PLIC-31 (M3): the git that creates the worktree is the one the card showed.
    if *git.program() != p.programs.git {
        return Err(Refusal::Changed.error("git is not the program the card showed"));
    }
    git.add_worktree(&p.branch, &p.worktree, &p.head)?;
    // Again in the worktree: an `includeIf onbranch:mission/**` or `gitdir:` include only
    // applies there.
    if let Err(e) = git::NeutralGit::open(&p.worktree).and_then(|w| w.check_session_config()) {
        git.remove_worktree(&p.branch, &p.worktree);
        return Err(e);
    }
    // PLIC-31 (MI-11 H2-a/b): the tree as written on disk — 8.3 aliases and case folding join
    // paths the plan saw apart. Nothing has run in it: the worktree and its branch go.
    if let Err(e) = super::disk_shape::check(&p.worktree) {
        git.remove_worktree(&p.branch, &p.worktree);
        return Err(e);
    }
    // Francois's own git reads it under the session's git environment from now on.
    super::worktrees::register(&p.worktree);

    let preset = CreatePreset {
        id: None,
        kind: None,
        parent_id: None,
        ticket: Some(ticket.clone()),
        remote: Some(RemotePreset {
            origin: RemoteOrigin {
                marked_at: crate::session::now_ms(),
                program: Some(p.programs.tool.clone()),
            },
            worktree: SessionWorktree {
                branch: p.branch.clone(),
                base_ref: p.head.clone(),
                base_resolved: None,
                path: p.worktree.clone(),
                source_repo_root: p.folder.clone(),
                created_branch: true,
                fetched: false,
                fetch_error: None,
                detached: None,
                adopted: None,
            },
        }),
    };
    let created = ipc_result(crate::session::create_session_impl(
        app.clone(),
        engine,
        p.worktree.clone(),
        Some(format!("{key} · remote")),
        p.model.clone(),
        p.effort.clone(),
        None, // permissionMode: the ceiling decides (policy::clamp_create)
        Some("native".into()),
        None, // allowGit: forced off
        Some(p.project_id.clone()),
        Some(p.account.clone()),
        None, // worktree: already created, neutralised, from `head`
        None, // systemPrompt: the profile's is ignored
        None, // extraArgs: ignored
        None, // profileId: ignored
        p.response_mode.clone(),
        None,
        None,
        None,
        None, // env
        Some(preset),
    ));
    let session = match created {
        Ok(v) => v,
        Err(e) => {
            git.remove_worktree(&p.branch, &p.worktree);
            return Err(e);
        }
    };
    let id = session
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    // PLIC-31 (M3): the turn the brief would start is the plan's, program included — else
    // nothing is sent.
    if let Err(e) = check_first_turn(engine, &id, &p) {
        crate::session::turn::fail_session_error(app, &id, e.clone());
        // Nothing ran: the worktree and its branch go, so a new offer is not `branchExists`.
        git.remove_worktree(&p.branch, &p.worktree);
        return Err(e);
    }
    ipc_result(do_send(
        app,
        &id,
        brief.to_string(),
        uuid(),
        SendSource::Brief,
    ))?;
    if p.jira_start_write {
        let _ = crate::jira::start_write(app, ticket, true);
    }
    Ok(session)
}

/// PLIC-31 (M3): the first turn `session_id` would spawn now — the pinned program and the turn
/// builder's own argv — is exactly the plan's; refused `changed` otherwise.
pub(crate) fn check_first_turn(
    engine: &Engine,
    session_id: &str,
    plan: &LocalPlan,
) -> Result<(), AppError> {
    let changed = || Refusal::Changed.error("the first turn is not the one the card showed");
    let ctx = crate::session::turn::build_turn_context(
        engine,
        session_id,
        String::new(),
        String::new(),
        crate::session::TurnMode::Normal,
    )
    .ok_or_else(changed)?;
    let pin = engine
        .with_session(session_id, |s| {
            s.remote_origin.as_ref().and_then(|o| o.program.clone())
        })
        .flatten()
        .ok_or_else(changed)?;
    if pin != plan.programs.tool {
        return Err(changed());
    }
    let mut argv = vec![pin.path().to_string()];
    argv.extend(crate::session::adapter::native_turn_args(&ctx));
    if argv != plan.argv {
        return Err(changed());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_missions_key_pattern() {
        for ok in ["DEMO-137", "AB-1", "A1B2C3D4E5-9999999", "X9-10"] {
            assert!(valid_ticket_key(ok), "{ok}");
        }
        for bad in [
            "",
            "DEMO",
            "demo-1",
            "D-1",
            "DEMO_X-1",
            "ABCDEFGHIJK-1",
            "DEMO-0",
            "DEMO-01",
            "DEMO-12345678",
            "DEMO-1a",
            "1DEMO-1",
            "DEMO-1-2",
            "-DEMO-1",
            "DEMO-1 ",
            "DÉMO-1",
        ] {
            assert!(!valid_ticket_key(bad), "{bad}");
        }
    }

    #[test]
    fn v1_launches_claude_code_only_codex_and_grok_are_excluded() {
        assert!(check_tool_on(AgentRuntime::ClaudeCode, true).is_ok());
        // Decision D1 (Antoine): excluded from V1, not waiting on a proof.
        for rt in [AgentRuntime::Codex, AgentRuntime::Grok] {
            let e = check_tool_on(rt, true).unwrap_err();
            assert!(e.message.contains("Claude Code only"), "{rt:?}: {e:?}");
        }
        for rt in [
            AgentRuntime::Codex,
            AgentRuntime::Grok,
            AgentRuntime::Francois,
            AgentRuntime::Gemini,
            AgentRuntime::Pi,
        ] {
            let e = check_tool_on(rt, true).unwrap_err();
            assert_eq!(
                super::super::reason_of(&e).as_deref(),
                Some("unsupported"),
                "{rt:?}"
            );
        }
    }

    #[test]
    fn linux_and_macos_are_excluded_in_v1() {
        let e = check_tool_on(AgentRuntime::ClaudeCode, false).unwrap_err();
        assert_eq!(super::super::reason_of(&e).as_deref(), Some("unsupported"));
    }

    fn seed() -> crate::project::SessionSeed {
        crate::project::SessionSeed {
            root: "/r".into(),
            model_id: Some("opus".into()),
            effort: Some("high".into()),
            permission_mode: Some("bypassPermissions".into()),
            account_id: Some("work".into()),
            ..Default::default()
        }
    }

    fn inputs<'a>(
        seed: &'a crate::project::SessionSeed,
        known: &'a [(String, AgentRuntime)],
    ) -> PlanInputs<'a> {
        PlanInputs {
            project_id: "p1",
            root: "/r",
            key: "DEMO-137",
            tool: AgentRuntime::ClaudeCode,
            seed,
            default_account: "default",
            known,
            head: "abc".into(),
            branch_exists: false,
            worktree: "/wt/mission-DEMO-137".into(),
            settings: settings::RemoteOriginSettings::default(),
            programs: test_programs(),
            account_home: &|_| None,
            hameau_detected: false,
            filters: Vec::new(),
        }
    }

    #[test]
    fn the_plan_is_read_only_neutralised_and_ignores_the_projects_mode() {
        let known = vec![("work".to_string(), AgentRuntime::ClaudeCode)];
        let s = seed();
        let p = plan_of(inputs(&s, &known)).unwrap();
        assert_eq!(p.mode, "plan");
        assert_eq!(p.branch, "mission/DEMO-137");
        assert_eq!(p.account, "work");
        assert_eq!(p.model.as_deref(), Some("opus"));
        assert_eq!(p.neutralisation, "claude-code-v6+git-v1+git-session-v2");
        // PLIC-31 (S1): the "every command asks" settings are in the plan, hence the fingerprint.
        assert!(p
            .tool_args
            .windows(2)
            .any(|w| w == ["--settings", neutralize::CLAUDE_SETTINGS]));
        assert!(p
            .argv
            .windows(2)
            .any(|w| w == ["--settings", neutralize::CLAUDE_SETTINGS]));
        assert!(p.tool_args.contains(&"--strict-mcp-config".to_string()));
        assert!(!p.include_jira_comments && !p.jira_start_write);
        // Deterministic: the same inputs give the same plan.
        assert_eq!(plan_of(inputs(&s, &known)).unwrap(), p);
    }

    #[test]
    fn another_account_does_not_inherit_the_projects_model() {
        let known = vec![("default".to_string(), AgentRuntime::ClaudeCode)];
        let s = seed();
        let p = plan_of(inputs(&s, &known)).unwrap();
        assert_eq!(p.account, "default");
        assert_eq!(p.model, None);
        assert_eq!(p.effort, None);
    }

    #[test]
    fn an_existing_branch_or_no_account_is_refused() {
        let known = vec![("work".to_string(), AgentRuntime::ClaudeCode)];
        let s = seed();
        let mut i = inputs(&s, &known);
        i.branch_exists = true;
        let e = plan_of(i).unwrap_err();
        assert_eq!(super::super::reason_of(&e).as_deref(), Some("branchExists"));
        let none: Vec<(String, AgentRuntime)> = vec![];
        let e = plan_of(inputs(&s, &none)).unwrap_err();
        assert_eq!(super::super::reason_of(&e).as_deref(), Some("unsupported"));
    }

    #[test]
    fn the_account_follows_the_tool() {
        let known = vec![
            ("default".to_string(), AgentRuntime::ClaudeCode),
            ("work".to_string(), AgentRuntime::ClaudeCode),
            ("cx-b".to_string(), AgentRuntime::Codex),
            ("cx-a".to_string(), AgentRuntime::Codex),
        ];
        let claude = AgentRuntime::ClaudeCode;
        assert_eq!(
            pick_account(Some("work"), "default", &known, claude).as_deref(),
            Some("work")
        );
        assert_eq!(
            pick_account(Some("cx-b"), "default", &known, claude).as_deref(),
            Some("default")
        );
        assert_eq!(
            pick_account(Some("work"), "default", &known, AgentRuntime::Codex).as_deref(),
            Some("cx-a")
        );
        assert_eq!(
            pick_account(None, "default", &known, AgentRuntime::Grok),
            None
        );
    }
}
