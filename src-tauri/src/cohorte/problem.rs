//! FR-1: why a project's tickets are not shown (contract `CohorteProblem`). First match wins.

use super::lane::{sanitize, sanitize_lines};
use serde::Serialize;
use std::io::ErrorKind;

const MAX_SCHEMA: usize = 80;
const MAX_DETAIL: usize = 300;
/// What a shell exits with when it cannot find the program.
const NOT_FOUND_CODE: i32 = 127;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CohorteProblem {
    NotInstalled {
        #[serde(skip_serializing_if = "Option::is_none")]
        distro: Option<String>,
    },
    Newer {
        schema: String,
    },
    OtherAccount {
        account_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
    },
    NoAnswer,
    Stopped {
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    Unreadable,
    /// The project's own `cohorteDir` is not a Claude folder, or is gone.
    WrongFolder,
}

/// FR-9: the schema is Cohorte's text.
pub(super) fn newer(schema: &str) -> CohorteProblem {
    CohorteProblem::Newer {
        schema: sanitize(schema, MAX_SCHEMA),
    }
}

/// The process did not start. `on_path` is asked only when the system says "not found".
pub(super) fn not_started(
    kind: ErrorKind,
    distro: Option<&str>,
    on_path: impl FnOnce() -> bool,
) -> CohorteProblem {
    // Inside WSL what failed to start is `wsl.exe`, which says nothing about Cohorte.
    if distro.is_none() && kind == ErrorKind::NotFound && !on_path() {
        CohorteProblem::NotInstalled { distro: None }
    } else {
        CohorteProblem::Unreadable
    }
}

/// The process ended by itself. A native 127 is `stopped`: the program was there.
pub(super) fn ended(
    distro: Option<&str>,
    code: Option<i32>,
    stderr: Option<String>,
) -> CohorteProblem {
    match distro {
        Some(distro) if code == Some(NOT_FOUND_CODE) => CohorteProblem::NotInstalled {
            distro: Some(distro.to_string()),
        },
        _ => CohorteProblem::Stopped {
            detail: stderr.and_then(|text| tail(&text)),
        },
    }
}

/// The last `MAX_DETAIL` characters: the end of an error says the most.
fn tail(text: &str) -> Option<String> {
    let skip = text.chars().count().saturating_sub(MAX_DETAIL);
    let end: String = text.chars().skip(skip).collect();
    Some(sanitize_lines(&end, MAX_DETAIL)).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use CohorteProblem as P;

    #[test]
    fn only_a_program_missing_from_the_path_is_not_installed() {
        let found = |yes: bool| move || yes;
        assert_eq!(
            not_started(ErrorKind::NotFound, None, found(false)),
            P::NotInstalled { distro: None }
        );
        assert_eq!(
            not_started(ErrorKind::NotFound, None, found(true)),
            P::Unreadable
        );
        assert_eq!(
            not_started(ErrorKind::PermissionDenied, None, found(false)),
            P::Unreadable
        );
        assert_eq!(
            not_started(ErrorKind::NotFound, Some("Ubuntu"), found(false)),
            P::Unreadable
        );
    }

    #[test]
    fn exit_127_means_not_installed_only_inside_wsl() {
        assert_eq!(
            ended(Some("Ubuntu"), Some(127), Some("env: cohorte".into())),
            P::NotInstalled {
                distro: Some("Ubuntu".into())
            }
        );
        assert_eq!(
            ended(None, Some(127), Some("node: not found".into())),
            P::Stopped {
                detail: Some("node: not found".into())
            }
        );
        assert_eq!(
            ended(Some("Ubuntu"), Some(1), None),
            P::Stopped { detail: None }
        );
        assert_eq!(
            ended(None, None, Some(" \n".into())),
            P::Stopped { detail: None }
        );
    }

    #[test]
    fn the_texts_are_sanitized_and_bounded() {
        let P::Stopped { detail } = ended(
            None,
            Some(1),
            Some(format!("{}\u{1b}\u{202e}\nlast line", "x".repeat(500))),
        ) else {
            panic!("not stopped");
        };
        let detail = detail.unwrap();
        assert!(detail.chars().count() <= 300);
        assert!(detail.ends_with("x\nlast line"), "{detail}");
        let P::Newer { schema } = newer(&format!("cohorte.watch-event/2\u{0}{}", "y".repeat(200)))
        else {
            panic!("not newer");
        };
        assert_eq!(schema.chars().count(), 80);
        assert!(schema.starts_with("cohorte.watch-event/2y"));
    }

    #[test]
    fn each_problem_serializes_to_the_contract_shape() {
        let of = |p: P| serde_json::to_value(p).unwrap();
        assert_eq!(
            of(P::NotInstalled { distro: None }),
            json!({"kind": "notInstalled"})
        );
        assert_eq!(
            of(P::NotInstalled {
                distro: Some("U".into())
            }),
            json!({"kind": "notInstalled", "distro": "U"})
        );
        assert_eq!(of(newer("s/2")), json!({"kind": "newer", "schema": "s/2"}));
        assert_eq!(
            of(P::OtherAccount {
                account_id: "a".into(),
                folder: Some("/f".into())
            }),
            json!({"kind": "otherAccount", "accountId": "a", "folder": "/f"})
        );
        assert_eq!(
            of(P::OtherAccount {
                account_id: "default".into(),
                folder: None
            }),
            json!({"kind": "otherAccount", "accountId": "default"})
        );
        assert_eq!(of(P::NoAnswer), json!({"kind": "noAnswer"}));
        assert_eq!(of(P::Stopped { detail: None }), json!({"kind": "stopped"}));
        assert_eq!(of(P::Unreadable), json!({"kind": "unreadable"}));
        assert_eq!(of(P::WrongFolder), json!({"kind": "wrongFolder"}));
    }
}
