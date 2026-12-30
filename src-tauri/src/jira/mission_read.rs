//! PLIC-28 (MI-8): read a mission's ticket with **Francois's own** Jira credentials.
//!
//! A mission names a ticket key and a folder, never a site or an account. The account is the one
//! that maps the key's Jira project **to the project the folder belongs to**; when no account or
//! more than one does, nothing is read (no fallback between accounts, jira-multi-account FR-46).
//! A ticket Jira answers under another key (moved) is refused too: the card would show a ticket
//! the request did not name. Nothing here writes to Jira.

use super::client::JiraClient;
use super::criteria;
use super::route::Routes;
use super::{project_of, JiraComment, TicketRef, COMMENTS_MAX};
use crate::ipc::{AppError, ErrorCode};
use std::sync::Arc;

/// The ticket as the mission's card and brief need it.
#[derive(Clone, Debug, PartialEq)]
pub struct MissionTicket {
    pub ticket: TicketRef,
    /// The description with the criteria section removed.
    pub description: String,
    pub criteria: Vec<String>,
    /// The reporter's display name — who filed the ticket, not necessarily who wrote its text.
    pub reporter: Option<String>,
    /// Jira's `fields.updated`, epoch ms.
    pub updated_at: Option<i64>,
    /// Oldest first; empty unless asked for.
    pub comments: Vec<JiraComment>,
}

fn unreadable(message: &str) -> AppError {
    AppError::new(ErrorCode::JiraNotConnected, message)
}

/// The one account that maps `key`'s Jira project to `project_id`.
fn route_for(
    routes: &Routes,
    key: &str,
    project_id: &str,
) -> Result<(String, Arc<dyn JiraClient>, super::ConnectionSettings), AppError> {
    if !routes.settings().enabled {
        return Err(super::tickets::not_enabled());
    }
    let jira_project = project_of(key);
    let mut found: Vec<_> = routes
        .each()
        .filter(|r| {
            r.settings
                .project_for(jira_project)
                .is_some_and(|m| m.project_id == project_id)
        })
        .collect();
    match found.len() {
        1 => {
            let r = found.remove(0);
            Ok((r.connection.site, r.client, r.settings))
        }
        0 => Err(unreadable(
            "no Jira account maps this ticket's project to this folder's project",
        )),
        _ => Err(unreadable(
            "several Jira accounts map this ticket's project to this folder's project",
        )),
    }
}

/// Read `key` for a mission on `project_id`.
pub fn read(
    routes: &Routes,
    key: &str,
    project_id: &str,
    with_comments: bool,
) -> Result<MissionTicket, AppError> {
    let (site, client, settings) = route_for(routes, key, project_id)?;
    let issue = client.issue(key)?;
    if issue.key != key {
        return Err(unreadable("the ticket was moved to another key"));
    }
    let source = settings.criteria_source.clone();
    let comments = if with_comments {
        client
            .comments(&issue.id, COMMENTS_MAX)?
            .into_iter()
            .map(|c| JiraComment {
                id: c.id,
                author: c.author,
                created_at: c.created_at,
                body: super::adf::to_text(&c.body),
            })
            .collect()
    } else {
        Vec::new()
    };
    let updated_at = issue
        .fields
        .get("updated")
        .and_then(serde_json::Value::as_str)
        .and_then(super::json::parse_time);
    Ok(MissionTicket {
        ticket: TicketRef {
            id: issue.id.clone(),
            key: issue.key.clone(),
            url: issue.url.clone(),
            summary: issue.summary.clone(),
            kind: issue.type_name.clone(),
            site: Some(site),
        },
        description: criteria::description_without_criteria(&issue, &source),
        criteria: criteria::extract_criteria(&issue, &source),
        reporter: issue.reporter.as_ref().map(|u| u.display_name.clone()),
        updated_at,
        comments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jira::client::fake::FakeClient;
    use crate::jira::client::{Comment, Issue, Status};
    use crate::jira::testutil::{mapped, saved};
    use crate::jira::{JiraConnectionOptions, JiraSettings, StatusCategory, UserRef};
    use serde_json::{json, Map};
    use std::collections::HashMap;

    fn issue(key: &str) -> Issue {
        let mut fields = Map::new();
        fields.insert("updated".into(), json!("2026-12-01T10:00:00.000+0000"));
        Issue {
            id: "10042".into(),
            key: key.into(),
            url: format!("https://acme.atlassian.net/browse/{key}"),
            summary: "Fix the login".into(),
            type_name: "Bug".into(),
            status: Status {
                name: "To Do".into(),
                category: StatusCategory::Todo,
            },
            priority: None,
            project_key: project_of(key).into(),
            reporter: Some(UserRef {
                account_id: "u1".into(),
                display_name: "Ada".into(),
            }),
            created_at: Some(1),
            description: json!("Steps to reproduce"),
            sprint: None,
            points: None,
            fields,
        }
    }

    fn fake() -> Arc<FakeClient> {
        let mut issues = HashMap::new();
        issues.insert("DEMO-137".to_string(), issue("DEMO-137"));
        issues.insert("DEMO-9".to_string(), issue("DEMO-10"));
        let mut comments = HashMap::new();
        comments.insert(
            "10042".to_string(),
            vec![Comment {
                id: "1".into(),
                author: "Bob".into(),
                author_id: None,
                created_at: 5,
                body: json!("a comment"),
            }],
        );
        Arc::new(FakeClient {
            issues,
            comments,
            ..FakeClient::default()
        })
    }

    fn routes(maps: &[(&str, &str, &str)], accounts: &[&str], f: &Arc<FakeClient>) -> Routes {
        let settings = JiraSettings {
            mappings: maps.iter().map(|(c, k, p)| mapped(c, k, p)).collect(),
            connections: accounts
                .iter()
                .map(|a| JiraConnectionOptions {
                    connection_id: a.to_string(),
                    ..JiraConnectionOptions::default()
                })
                .collect(),
            ..JiraSettings::default()
        };
        let clients = accounts
            .iter()
            .map(|a| {
                let c: Arc<dyn JiraClient> = f.clone();
                (saved(a, &format!("{a}.atlassian.net")), c)
            })
            .collect();
        Routes::with_clients(settings, clients)
    }

    #[test]
    fn reads_with_the_account_mapped_to_the_folders_project() {
        let f = fake();
        let r = routes(&[("a", "DEMO", "p1")], &["a"], &f);
        let t = read(&r, "DEMO-137", "p1", false).unwrap();
        assert_eq!(t.ticket.key, "DEMO-137");
        assert_eq!(t.ticket.site.as_deref(), Some("a.atlassian.net"));
        assert_eq!(t.reporter.as_deref(), Some("Ada"));
        assert!(t.updated_at.is_some());
        assert!(t.comments.is_empty(), "comments are not read unless asked");
        assert_eq!(f.calls(), ["issue DEMO-137"]);
        let t = read(&r, "DEMO-137", "p1", true).unwrap();
        assert_eq!(t.comments.len(), 1);
    }

    #[test]
    fn another_project_or_two_accounts_read_nothing() {
        let f = fake();
        let r = routes(&[("a", "DEMO", "p2")], &["a"], &f);
        assert!(read(&r, "DEMO-137", "p1", false).is_err());
        let r = routes(&[("a", "DEMO", "p1"), ("b", "DEMO", "p1")], &["a", "b"], &f);
        assert!(read(&r, "DEMO-137", "p1", false).is_err());
        assert!(
            f.calls().is_empty(),
            "no request when the account is not unique"
        );
    }

    #[test]
    fn a_moved_ticket_is_refused() {
        let f = fake();
        let r = routes(&[("a", "DEMO", "p1")], &["a"], &f);
        assert!(read(&r, "DEMO-9", "p1", false).is_err());
    }
}
