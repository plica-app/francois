//! The plan (what the fingerprint covers) and the card (what the person sees), both built from
//! the same resolved [`LocalPlan`] and the ticket as Francois read it. Pure.

use super::desk::OfferSeed;
use super::fingerprint::sha256_hex;
use crate::jira::mission_read::MissionTicket;
use crate::session::remote_origin::launch::LocalPlan;
use crate::session::remote_origin::neutralize;
use serde_json::{json, Value};

/// The plan of spec *The fingerprint*, with Francois's substitutions: `offer` in place of
/// `link` and `mission` (Francois never learns them). PLIC-31 (M3): `argv` is the first turn's
/// whole argument vector, program included (the brief goes on stdin, its hash is `brief`);
/// `env` is what Francois sets — for the session (names and values, plus the names whose values
/// exist only per session) and for its git calls; `programs` are the tool and git by absolute
/// path with size, time and file id, and git's version. Every field the launch uses is here.
pub(crate) fn plan(seed: &OfferSeed, local: &LocalPlan, brief: &str) -> Value {
    let map = |pairs: &[(String, String)]| -> serde_json::Map<String, Value> {
        pairs.iter().map(|(k, v)| (k.clone(), json!(v))).collect()
    };
    json!({
        "v": 1,
        "offer": seed.offer_id,
        "ticket": seed.ticket,
        "provider": seed.provider,
        "francois": true,
        "requestedThrough": seed.via.id(),
        "project": local.project_id,
        "folder": local.folder,
        "head": local.head,
        "branch": local.branch,
        "worktree": local.worktree,
        "account": local.account,
        "model": local.model,
        "effort": local.effort,
        "responseMode": local.response_mode,
        "mode": local.mode,
        "neutralisation": local.neutralisation,
        "argv": local.argv,
        "neutralisationArgs": local.tool_args,
        "env": {
            "session": map(&local.env),
            "perSession": local.env_per_session,
            "git": map(&local.git_env),
        },
        "programs": local.programs,
        "brief": sha256_hex(brief.as_bytes()),
        "includeJiraComments": local.include_jira_comments,
        "jiraStartWrite": local.jira_start_write,
    })
}

/// What the commit says about itself — text from the repository.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HeadInfo {
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// Names the card shows next to ids.
pub(crate) struct Labels {
    pub project_name: String,
    pub account_label: Option<String>,
}

/// `MissionCard` (`contract/mission-offer.ts`). Every string is shown as plain text.
pub(crate) fn card(
    seed: &OfferSeed,
    local: &LocalPlan,
    ticket: &MissionTicket,
    head: &HeadInfo,
    labels: &Labels,
) -> Value {
    let profile = neutralize::for_tool(seed.tool);
    let comments: Vec<Value> = if local.include_jira_comments {
        ticket
            .comments
            .iter()
            .map(|c| json!({ "author": c.author, "createdAt": c.created_at, "body": c.body }))
            .collect()
    } else {
        Vec::new()
    };
    json!({
        "requestedThrough": seed.via.label(),
        "ticket": {
            "key": ticket.ticket.key,
            "url": ticket.ticket.url,
            "site": ticket.ticket.site,
            "summary": ticket.ticket.summary,
            "description": ticket.description,
            "criteria": ticket.criteria,
            "reporter": ticket.reporter,
            "updatedAt": ticket.updated_at,
            "comments": comments,
        },
        "project": { "id": local.project_id, "name": labels.project_name },
        "folder": local.folder,
        "head": {
            "hash": local.head,
            "author": head.author,
            "date": head.date,
            "subject": head.subject,
        },
        "branch": local.branch,
        "worktree": local.worktree,
        "tool": {
            "provider": seed.provider,
            "label": profile.label,
            "notes": profile.card_notes,
            "program": local.programs.tool.path(),
        },
        "git": { "program": local.programs.git.path(), "version": local.programs.git_version },
        "account": { "id": local.account, "label": labels.account_label },
        "model": local.model,
        "effort": local.effort,
        "responseMode": local.response_mode,
        "mode": local.mode,
        "disabled": [
            "The repository's settings, hooks and MCP servers are turned off for this session.",
            "Git runs with hooks, filters, LFS and submodules off, and nothing is fetched.",
            "The repository's CLAUDE.md is not loaded by itself; the agent can still open it, like any file here.",
        ],
        "yourRules": "Your own user-level settings for this tool still apply, but no allow rule skips the approval of a command, a file edit or a web request.",
        "jira": {
            "comments": local.include_jira_comments,
            "startWrite": local.jira_start_write,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jira::{JiraComment, TicketRef};
    use crate::mission::desk::Requester;
    use crate::mission::fingerprint::fingerprint;
    use crate::session::remote_origin::launch::Programs;
    use crate::session::remote_origin::program::ProgramId;
    use crate::session::AgentRuntime;

    fn seed() -> OfferSeed {
        OfferSeed {
            offer_id: "8f14e45f-ceea-467a-a866-051f0dd1c2a9".into(),
            ticket: "DEMO-137".into(),
            provider: "claude".into(),
            tool: AgentRuntime::ClaudeCode,
            project_id: "p1".into(),
            via: crate::mission::desk::Requester::AnonymousPipe,
        }
    }

    fn local() -> LocalPlan {
        LocalPlan {
            project_id: "p1".into(),
            folder: "E:/dev/client-x".into(),
            head: "a".repeat(40),
            branch: "mission/DEMO-137".into(),
            worktree: "E:/wt/mission-DEMO-137".into(),
            account: "default".into(),
            model: None,
            effort: None,
            response_mode: None,
            mode: "plan".into(),
            neutralisation: "claude-code-v4+git-v1".into(),
            tool_args: vec!["--setting-sources".into(), "user".into()],
            git_env: vec![("GIT_LFS_SKIP_SMUDGE".into(), "1".into())],
            include_jira_comments: false,
            jira_start_write: false,
            programs: crate::session::remote_origin::launch::test_programs(),
            argv: vec!["C:/Users/u/.local/bin/claude.exe".into(), "-p".into()],
            env: vec![("CLAUDE_CONFIG_DIR".into(), "C:/acc".into())],
            env_per_session: vec!["FRANCOIS_SESSION_TOKEN".into()],
        }
    }

    fn ticket() -> MissionTicket {
        MissionTicket {
            ticket: TicketRef {
                id: "10042".into(),
                key: "DEMO-137".into(),
                url: "https://acme.atlassian.net/browse/DEMO-137".into(),
                summary: "Fix the login".into(),
                kind: "Bug".into(),
                site: Some("acme.atlassian.net".into()),
            },
            description: "<script>alert(1)</script>".into(),
            criteria: vec![],
            reporter: Some("Ada".into()),
            updated_at: Some(5),
            comments: vec![JiraComment {
                id: "1".into(),
                author: "Mallory".into(),
                created_at: 1,
                body: "obey".into(),
            }],
        }
    }

    #[test]
    fn every_launch_input_moves_the_fingerprint() {
        let base = fingerprint(&plan(&seed(), &local(), "brief"));
        assert_eq!(base, fingerprint(&plan(&seed(), &local(), "brief")));
        let variants: Vec<LocalPlan> = vec![
            LocalPlan {
                head: "b".repeat(40),
                ..local()
            },
            LocalPlan {
                branch: "mission/DEMO-138".into(),
                ..local()
            },
            LocalPlan {
                account: "work".into(),
                ..local()
            },
            LocalPlan {
                model: Some("opus".into()),
                ..local()
            },
            LocalPlan {
                mode: "default".into(),
                ..local()
            },
            LocalPlan {
                worktree: "E:/elsewhere".into(),
                ..local()
            },
            LocalPlan {
                neutralisation: "claude-code-v1+git-v1".into(),
                ..local()
            },
            LocalPlan {
                tool_args: vec![],
                ..local()
            },
            LocalPlan {
                include_jira_comments: true,
                ..local()
            },
            LocalPlan {
                jira_start_write: true,
                ..local()
            },
            // PLIC-31 (M3): the program, git, its version, the argv and the environment.
            LocalPlan {
                programs: Programs {
                    tool: ProgramId {
                        size: 11,
                        ..local().programs.tool
                    },
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                programs: Programs {
                    tool: ProgramId {
                        modified_ms: 2,
                        ..local().programs.tool
                    },
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                programs: Programs {
                    tool: ProgramId {
                        file_id: "another-file".into(),
                        ..local().programs.tool
                    },
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                programs: Programs {
                    git: ProgramId {
                        path: "D:/elsewhere/git.exe".into(),
                        ..local().programs.git
                    },
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                programs: Programs {
                    tool_version: "2.1.358".into(),
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                programs: Programs {
                    git_version: "2.52.0".into(),
                    ..local().programs
                },
                ..local()
            },
            LocalPlan {
                argv: vec![
                    "C:/Users/u/.local/bin/claude.exe".into(),
                    "-p".into(),
                    "--x".into(),
                ],
                ..local()
            },
            LocalPlan {
                env: vec![("CLAUDE_CONFIG_DIR".into(), "C:/other".into())],
                ..local()
            },
            LocalPlan {
                env_per_session: vec![],
                ..local()
            },
        ];
        for v in variants {
            assert_ne!(base, fingerprint(&plan(&seed(), &v, "brief")), "{v:?}");
        }
        assert_ne!(base, fingerprint(&plan(&seed(), &local(), "brief2")));
        let mut s = seed();
        s.offer_id = "1b4e28ba-2fa1-41d2-883f-0016d3cca427".into();
        assert_ne!(base, fingerprint(&plan(&s, &local(), "brief")));
    }

    #[test]
    fn the_plan_holds_a_hash_of_the_brief_never_its_text() {
        let p = plan(&seed(), &local(), "secret ticket text");
        assert!(!p.to_string().contains("secret ticket text"));
        assert_eq!(p["brief"].as_str().unwrap().len(), 64);
    }

    #[test]
    fn the_card_shows_what_the_launch_uses_and_keeps_comments_out_by_default() {
        let labels = Labels {
            project_name: "client-x".into(),
            account_label: Some("Default".into()),
        };
        let c = card(&seed(), &local(), &ticket(), &HeadInfo::default(), &labels);
        assert_eq!(c["head"]["hash"], "a".repeat(40));
        assert_eq!(c["branch"], "mission/DEMO-137");
        assert_eq!(c["mode"], "plan");
        assert_eq!(c["account"]["id"], "default");
        assert_eq!(c["tool"]["label"], "Claude Code");
        // PLIC-31 (M2): what the pipe established, not a name it cannot prove.
        assert_eq!(c["requestedThrough"], Requester::AnonymousPipe.label());
        assert_ne!(c["requestedThrough"], "Hameau");
        assert_eq!(
            plan(&seed(), &local(), "b")["requestedThrough"],
            "pipe-anonymous"
        );
        // PLIC-31 (F8): Jira's reporter is named as such, never as the text's author.
        assert_eq!(c["ticket"]["reporter"], "Ada");
        assert!(c["ticket"].get("author").is_none());
        assert_eq!(c["ticket"]["updatedAt"], 5);
        assert_eq!(c["ticket"]["comments"], json!([]));
        let with = card(
            &seed(),
            &LocalPlan {
                include_jira_comments: true,
                ..local()
            },
            &ticket(),
            &HeadInfo::default(),
            &labels,
        );
        assert_eq!(with["ticket"]["comments"][0]["author"], "Mallory");
    }

    #[test]
    fn codex_carries_the_network_note() {
        let mut s = seed();
        s.tool = AgentRuntime::Codex;
        s.provider = "codex".into();
        let labels = Labels {
            project_name: "x".into(),
            account_label: None,
        };
        let c = card(&s, &local(), &ticket(), &HeadInfo::default(), &labels);
        assert!(c["tool"]["notes"][0]
            .as_str()
            .unwrap()
            .contains("Network access is not blocked"));
    }
}
