//! What the scope and the state of a server allow (FR-16). The core checks it again on every command.

use super::{McpActions, McpAuth, McpManagerScope, McpManagerStatus, McpTransport};

#[derive(Clone, Copy)]
pub struct Facts {
    pub scope: McpManagerScope,
    pub status: McpManagerStatus,
    pub transport: McpTransport,
    pub auth: McpAuth,
    /// An `Authorization` header is configured: there is no sign-in to undo.
    pub has_authorization: bool,
    /// False when the list was read from the files: nothing that needs the CLI works.
    pub live: bool,
}

pub fn actions(f: Facts) -> McpActions {
    use McpManagerScope as Scope;
    use McpManagerStatus as Status;
    let writable = f.scope.writable().is_some();
    let managed = f.live && (writable || f.scope == Scope::Plugin);
    McpActions {
        // `needsClientId` goes through the client ID first, so it is not here (82c, `edit`).
        sign_in: managed && f.status == Status::NeedsSignIn,
        sign_out: managed
            && f.status == Status::Connected
            && matches!(f.transport, McpTransport::Http | McpTransport::Sse)
            && f.auth != McpAuth::None
            && !f.has_authorization,
        toggle: managed
            && !matches!(
                f.status,
                Status::NeedsApproval | Status::Refused | Status::Checking | Status::NotChecked
            ),
        reconnect: managed
            && matches!(
                f.status,
                Status::Connected | Status::Failed | Status::NeedsSignIn
            ),
        edit: writable,
        remove: writable,
        decide: f.scope == Scope::Project
            && matches!(f.status, Status::NeedsApproval | Status::Refused),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use McpManagerScope as Scope;
    use McpManagerStatus as Status;

    const SCOPES: [Scope; 6] = [
        Scope::Local,
        Scope::Project,
        Scope::User,
        Scope::Plugin,
        Scope::Claudeai,
        Scope::Other,
    ];
    const STATUSES: [Status; 9] = [
        Status::Checking,
        Status::Connected,
        Status::NeedsSignIn,
        Status::NeedsClientId,
        Status::Failed,
        Status::Off,
        Status::NeedsApproval,
        Status::Refused,
        Status::NotChecked,
    ];

    fn facts(scope: Scope, status: Status) -> Facts {
        Facts {
            scope,
            status,
            transport: McpTransport::Http,
            auth: McpAuth::Unknown,
            has_authorization: false,
            live: true,
        }
    }

    #[test]
    fn each_scope_and_status_gives_exactly_the_table() {
        for scope in SCOPES {
            for status in STATUSES {
                let a = actions(facts(scope, status));
                let writable = matches!(scope, Scope::Local | Scope::Project | Scope::User);
                let managed = writable || scope == Scope::Plugin;
                let on = |list: &[Status]| list.contains(&status);
                assert_eq!(a.sign_in, managed && on(&[Status::NeedsSignIn]));
                assert_eq!(a.sign_out, managed && on(&[Status::Connected]));
                assert_eq!(
                    a.toggle,
                    managed
                        && on(&[
                            Status::Connected,
                            Status::NeedsSignIn,
                            Status::NeedsClientId,
                            Status::Failed,
                            Status::Off
                        ])
                );
                assert_eq!(
                    a.reconnect,
                    managed && on(&[Status::Connected, Status::Failed, Status::NeedsSignIn])
                );
                assert_eq!((a.edit, a.remove), (writable, writable));
                assert_eq!(
                    a.decide,
                    scope == Scope::Project && on(&[Status::NeedsApproval, Status::Refused])
                );
            }
        }
    }

    #[test]
    fn signing_out_needs_a_sign_in_to_undo() {
        let base = facts(Scope::User, Status::Connected);
        for f in [
            Facts {
                transport: McpTransport::Stdio,
                ..base
            },
            Facts {
                auth: McpAuth::None,
                ..base
            },
            Facts {
                has_authorization: true,
                ..base
            },
        ] {
            assert!(!actions(f).sign_out);
        }
        assert!(
            actions(Facts {
                transport: McpTransport::Sse,
                ..base
            })
            .sign_out
        );
    }

    #[test]
    fn a_list_read_from_the_files_keeps_only_what_touches_files() {
        let f = Facts {
            live: false,
            ..facts(Scope::Project, Status::Off)
        };
        assert_eq!(
            actions(f),
            McpActions {
                edit: true,
                remove: true,
                ..Default::default()
            }
        );
        assert!(
            actions(Facts {
                status: Status::NeedsApproval,
                ..f
            })
            .decide
        );
    }
}
