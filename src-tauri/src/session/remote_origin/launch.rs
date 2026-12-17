//! The launch path of a remote-origin session — its own, as the spec asks: never `jira_start`,
//! never `session_create`, never a path that takes a prompt, a mode or a folder from a caller.
//!
//! [`start`] is `pub(crate)` and has **no** Tauri command or pipe verb: MI-8 (PLIC-28) calls it
//! once the person has accepted Francois's card, with the values the card showed. It applies
//! *Launching*: refused key / tool / OS first, then HEAD = the card's commit, then
//! `mission/<KEY>` must not exist, then the worktree through the neutralised git sequence (no
//! fetch), then the session with the read-only ceiling and the marker, then the fenced brief.
//! No Jira write unless the local setting allows it.

use super::{brief, git, neutralize, policy, settings, Refusal, RemoteOrigin};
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

/// The values the card showed and the person accepted (MI-8 builds the card and the
/// fingerprint from them).
pub(crate) struct RemoteLaunch {
    pub project_id: String,
    pub ticket: TicketRef,
    pub tool: AgentRuntime,
    /// The commit the card showed (`NeutralGit::head` when the card was built).
    pub head: String,
    /// The ticket as Francois read it with its own Jira credentials.
    pub text: brief::RemoteTicket,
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
/// module) has established.
pub(crate) fn check_tool(tool: AgentRuntime) -> Result<(), AppError> {
    if !policy::supported(tool) {
        return Err(Refusal::Unsupported.error("this tool cannot run a session of remote origin"));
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

/// Start the session. Every refusal happens before git creates anything; a failure after the
/// worktree exists removes it and its branch again.
pub(crate) fn start(app: &AppHandle, engine: &Engine, l: &RemoteLaunch) -> Result<Value, AppError> {
    let key = l.ticket.key.trim();
    if !valid_ticket_key(key) {
        return Err(Refusal::TicketKey.error("this ticket key cannot be used for a mission"));
    }
    check_tool(l.tool)?;
    let (_, root) = crate::project::name_and_root(app, &l.project_id)?;
    let host = GitHost::of(&root);
    if host != GitHost::Native {
        return Err(Refusal::Unsupported
            .error("a repository inside WSL cannot be started without its git hooks yet"));
    }
    let seed = crate::project::session_seed(app, &l.project_id).unwrap_or_default();
    if seed.runtime.as_deref() == Some("wsl") {
        return Err(
            Refusal::Unsupported.error("a WSL runtime cannot run a session of remote origin yet")
        );
    }
    let known: Vec<(String, AgentRuntime)> = crate::account::known_ids(app)
        .into_iter()
        .map(|id| {
            let (rt, _) = AgentRuntime::from_account_kind(crate::account::kind_of(app, &id));
            (id, rt)
        })
        .collect();
    let account = pick_account(
        seed.account_id.as_deref(),
        &crate::account::default_account_id(app),
        &known,
        l.tool,
    )
    .ok_or_else(|| Refusal::Unsupported.error("no account of this tool on this machine"))?;
    // The project's model and effort belong to its own account; another account gets its defaults.
    let same_account = seed.account_id.as_deref() == Some(account.as_str());

    let git = git::NeutralGit::open(&root)?;
    let head = git.head()?;
    if head != l.head {
        return Err(Refusal::Head.error("the repository moved since the card was shown"));
    }
    let branch = git::mission_branch(key);
    if git.branch_exists(&branch)? {
        return Err(Refusal::BranchExists.error(format!("the branch {branch} already exists")));
    }
    let dest = crate::session::worktree::compute_worktree_path(&host, &root, &branch);
    git.add_worktree(&branch, &dest, &head)?;

    let preset = CreatePreset {
        id: None,
        kind: None,
        parent_id: None,
        ticket: Some(l.ticket.clone()),
        remote: Some(RemotePreset {
            origin: RemoteOrigin {
                marked_at: crate::session::now_ms(),
            },
            worktree: SessionWorktree {
                branch: branch.clone(),
                base_ref: head.clone(),
                base_resolved: None,
                path: dest.clone(),
                source_repo_root: root.clone(),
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
        dest.clone(),
        Some(format!("{key} · remote")),
        if same_account {
            seed.model_id.clone()
        } else {
            None
        },
        if same_account {
            seed.effort.clone()
        } else {
            None
        },
        None, // permissionMode: the ceiling decides (policy::clamp_create)
        Some("native".into()),
        None, // allowGit: forced off
        Some(l.project_id.clone()),
        Some(account),
        None, // worktree: already created, neutralised, from `head`
        None, // systemPrompt: the profile's is ignored
        None, // extraArgs: ignored
        None, // profileId: ignored
        seed.response_mode.clone(),
        None,
        None,
        None,
        None, // env
        Some(preset),
    ));
    let session = match created {
        Ok(v) => v,
        Err(e) => {
            git.remove_worktree(&branch, &dest);
            return Err(e);
        }
    };
    let id = session
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let local = settings::load(app);
    let text = brief::compose_untrusted(&l.text, local.include_jira_comments, &uuid());
    ipc_result(do_send(app, &id, text, uuid(), SendSource::Brief))?;
    if local.jira_start_write {
        let _ = crate::jira::start_write(app, &l.ticket, true);
    }
    Ok(session)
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
    fn only_claude_is_launchable_until_mi6_settles_codex_and_grok() {
        assert!(check_tool(AgentRuntime::ClaudeCode).is_ok());
        for rt in [
            AgentRuntime::Codex,
            AgentRuntime::Grok,
            AgentRuntime::Francois,
            AgentRuntime::Gemini,
            AgentRuntime::Pi,
        ] {
            let e = check_tool(rt).unwrap_err();
            assert_eq!(
                super::super::reason_of(&e).as_deref(),
                Some("unsupported"),
                "{rt:?}"
            );
        }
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
