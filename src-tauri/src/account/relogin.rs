//! FR-17: signing an EXISTING Claude row in again — an added account or the
//! built-in one — with `claude auth login` on the login PTY (login.rs).
//!
//! The outcome is the CLI's own answer: exit code 0, then `claude auth status`
//! reporting `loggedIn`. The identity file cannot decide it. An existing config
//! already names an email, and `claude auth login` rewrites `.claude.json` as it
//! starts, so both "an email is there" and "the file changed" are true before the
//! user has signed in. For the built-in account every running session rewrites it
//! too.
//!
//! Nothing here deletes a row's directory: a cancelled or failed re-login leaves
//! the account exactly as it was (`login::disposable_dir`).

use super::login::{claim, settle_failure, stream_output, LoginThreads};
use super::*;
use crate::ipc::{AppError, ErrorCode};

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const EXIT_POLL: Duration = Duration::from_millis(250);
/// `auth status` only reads local credentials; generous for a cold Node start.
const STATUS_TIMEOUT: Duration = Duration::from_secs(15);
const STATUS_OUTPUT_CAP: usize = 64 * 1024;

const MSG_NOT_CONFIRMED: &str = "Claude Code did not confirm the sign-in. Try again.";
const MSG_ROW_GONE: &str = "the account was removed before the login finished";

/// The half of `claude auth status` this module reads.
#[derive(serde::Deserialize, Debug, PartialEq)]
struct AuthStatus {
    #[serde(rename = "loggedIn")]
    logged_in: bool,
    #[serde(default)]
    email: Option<String>,
    #[serde(rename = "orgName", default)]
    organization: Option<String>,
}

fn parse_status(stdout: &[u8]) -> Option<AuthStatus> {
    serde_json::from_slice(stdout).ok()
}

/// Signed out, `auth status` exits 1 and still prints its JSON, so the exit code
/// is not consulted.
fn read_status(config_dir: Option<&str>) -> Option<AuthStatus> {
    let mut cmd = crate::process_util::spawn(crate::process_util::cli_program("claude"))
        .args(["auth", "status"]);
    if let Some(dir) = config_dir {
        cmd = cmd.env("CLAUDE_CONFIG_DIR", dir);
    }
    parse_status(&cmd.run_bounded(STATUS_TIMEOUT, STATUS_OUTPUT_CAP).stdout)
}

/// Two threads: one streams the PTY, one waits for the process. Separate because
/// a Windows ConPTY reader sees no EOF when the child exits, only when the PTY
/// itself is dropped.
pub(super) fn start(app: &AppHandle, threads: LoginThreads) {
    let LoginThreads {
        login_id,
        config_dir,
        settled,
        mut reader,
        mut child,
        ..
    } = threads;
    {
        let (app, login_id, settled) = (app.clone(), login_id.clone(), settled.clone());
        std::thread::spawn(move || stream_output(&app, &login_id, &settled, reader.as_mut()));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(LOGIN_TIMEOUT_SECS);
        let fail = |message: &str| {
            settle_failure(
                &app,
                &login_id,
                ErrorCode::AccountLoginFailed,
                message.into(),
            )
        };
        let signed_in = loop {
            if settled.load(Ordering::SeqCst) {
                let _ = child.wait(); // cancelled: reap the killed process
                return;
            }
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(EXIT_POLL),
                Ok(None) => {
                    fail(MSG_TIMED_OUT);
                    let _ = child.wait();
                    return;
                }
                Err(_) => break false,
            }
        };
        if !signed_in {
            return fail(MSG_EXITED);
        }
        match read_status(config_dir.as_deref()) {
            Some(status) if status.logged_in => settle_success(&app, &login_id, status),
            _ => fail(MSG_NOT_CONFIRMED),
        }
    });
}

fn settle_success(app: &AppHandle, login_id: &str, status: AuthStatus) {
    let Some(handle) = claim(app, login_id) else {
        return;
    };
    let failed = |error| AccountEvent::LoginFailed {
        login_id: login_id.to_string(),
        error,
    };
    let refreshed = refresh_row(app, &handle, status);
    let signed_in = refreshed.is_ok();
    let event = match refreshed {
        Ok((account, None)) => AccountEvent::LoginDone {
            login_id: login_id.to_string(),
            account,
        },
        Ok((_, Some(error))) => failed(error),
        Err(error) => {
            // The row was removed while the CLI was signing in, which recreated
            // the directory `account_remove` had deleted.
            if error.code == ErrorCode::AccountNotFound {
                if let Some(dir) = handle.config_dir.as_deref() {
                    let _ = std::fs::remove_dir_all(dir);
                }
            }
            failed(error)
        }
    };
    emit(app, event);
    if let Some(state) = app.try_state::<AccountState>() {
        let list = state.0.lock().ok().map(|inner| build_list(&inner));
        if let Some(accounts) = list {
            emit(app, AccountEvent::List { accounts }); // FR-7
        }
    }
    if signed_in {
        notify_signed_in(app, &handle.account_id); // no account lock held here
    }
}

/// The refreshed row, and FR-14's clash when the new identity raised one.
type Refreshed = (Account, Option<AppError>);

fn refresh_row(
    app: &AppHandle,
    handle: &LoginHandle,
    status: AuthStatus,
) -> Result<Refreshed, AppError> {
    let unavailable = || AppError::new(ErrorCode::Internal, "account state is unavailable");
    let state = app.try_state::<AccountState>().ok_or_else(unavailable)?;
    let mut inner = state.0.lock().map_err(|_| unavailable())?;
    let refreshed = apply(
        &mut inner,
        &handle.account_id,
        handle.label.as_deref(),
        status,
    )?;
    if handle.account_id != DEFAULT_ACCOUNT_ID {
        if let Err(e) = persist(app, &inner) {
            // FR-1: never fatal — the next successful write records it.
            eprintln!("accounts: could not persist accounts.json: {}", e.message);
        }
    }
    Ok(refreshed)
}

/// Record the identity the row now signs in with and clear its auth flag.
///
/// The credentials are already written by then, so on an FR-14 clash the row
/// still shows who it really is, and the clash is reported on top. Only a
/// CHANGED identity can raise it: renewing the login a row already had
/// introduces no new clash.
fn apply(
    inner: &mut AccountInner,
    account_id: &str,
    label: Option<&str>,
    status: AuthStatus,
) -> Result<Refreshed, AppError> {
    let non_empty = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
    let email = non_empty(status.email);
    let organization = non_empty(status.organization);

    let previous = if account_id == DEFAULT_ACCOUNT_ID {
        inner.default_organization = organization;
        std::mem::replace(&mut inner.default_email, email.clone())
    } else {
        // Never inserted when missing: that would resurrect a row removed (FR-8)
        // while its login was in flight.
        let record = inner
            .records
            .iter_mut()
            .find(|r| r.id == account_id)
            .ok_or_else(|| AppError::new(ErrorCode::AccountNotFound, MSG_ROW_GONE))?;
        if let Some(label) = label.map(str::trim).filter(|l| !l.is_empty()) {
            record.label = label.to_string();
        }
        record.organization = organization;
        std::mem::replace(&mut record.email, email.clone())
    };
    inner.auth_failed_at.remove(account_id);

    let unchanged = |e: &String| {
        previous
            .as_ref()
            .is_some_and(|p| p.trim().eq_ignore_ascii_case(e.trim()))
    };
    let duplicate = email
        .filter(|e| !unchanged(e) && duplicate_email(inner, e, Some(account_id)))
        .map(|e| AppError::new(ErrorCode::AccountDuplicate, duplicate_message(&e)));
    let account = build_list(inner)
        .into_iter()
        .find(|a| a.id == account_id)
        .ok_or_else(|| AppError::new(ErrorCode::AccountNotFound, MSG_ROW_GONE))?;
    Ok((account, duplicate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::testutil::*;

    fn signed_in(email: &str) -> AuthStatus {
        AuthStatus {
            logged_in: true,
            email: Some(email.into()),
            organization: Some("Acme".into()),
        }
    }

    #[test]
    fn auth_status_is_read_from_the_clis_json() {
        // Shapes captured from claude 2.1.357, signed in and signed out.
        let on =
            br#"{"loggedIn":true,"authMethod":"claude.ai","email":"dev@acme.io","orgName":"Acme"}"#;
        assert_eq!(parse_status(on), Some(signed_in("dev@acme.io")));
        let off = br#"{"loggedIn":false,"authMethod":"none","loginExpiresAt":null}"#;
        assert!(!parse_status(off).unwrap().logged_in);
        assert_eq!(parse_status(b"unknown command"), None);
        assert_eq!(parse_status(b""), None);
    }

    #[test]
    fn the_built_in_account_is_refreshed_without_becoming_a_record() {
        let mut inner = inner_fixture(&["a1"], "a1");
        inner.auth_failed_at.insert(DEFAULT_ACCOUNT_ID.into(), 7);

        let (account, duplicate) = apply(
            &mut inner,
            DEFAULT_ACCOUNT_ID,
            None,
            signed_in("me@acme.io"),
        )
        .unwrap();

        assert!(account.built_in);
        assert_eq!(account.email.as_deref(), Some("me@acme.io"));
        assert_eq!(account.organization.as_deref(), Some("Acme"));
        assert!(account.auth_failed_at.is_none());
        assert!(duplicate.is_none());
        assert_eq!(inner.records.len(), 1, "FR-2: never persisted as a row");
    }

    #[test]
    fn an_added_row_keeps_its_label_and_loses_its_auth_flag() {
        let mut inner = inner_fixture(&["a1"], "a1");
        inner.records[0].email = Some("stale@acme.io".into());
        inner.auth_failed_at.insert("a1".into(), 7);

        let (account, duplicate) = apply(&mut inner, "a1", None, signed_in("dev@acme.io")).unwrap();

        assert_eq!(account.label, "work");
        assert_eq!(account.email.as_deref(), Some("dev@acme.io"));
        assert!(account.is_default);
        assert!(account.auth_failed_at.is_none());
        assert!(duplicate.is_none());
        assert_eq!(inner.records.len(), 1);
    }

    #[test]
    fn a_row_removed_mid_login_is_not_resurrected() {
        let mut inner = inner_fixture(&[], "default");
        let error = apply(&mut inner, "a1", None, signed_in("dev@acme.io")).unwrap_err();
        assert_eq!(error.code, ErrorCode::AccountNotFound);
        assert!(inner.records.is_empty());
    }

    #[test]
    fn switching_to_another_rows_identity_is_reported_and_shown() {
        let mut inner = inner_fixture(&["a1"], "default");
        inner.records[0].email = Some("dev@acme.io".into());
        inner.default_email = Some("me@acme.io".into());

        let (account, duplicate) = apply(
            &mut inner,
            DEFAULT_ACCOUNT_ID,
            None,
            signed_in("DEV@acme.io"),
        )
        .unwrap();
        assert_eq!(duplicate.unwrap().code, ErrorCode::AccountDuplicate);
        assert_eq!(account.email.as_deref(), Some("DEV@acme.io"));

        // Renewing that same login afterwards is not a new clash.
        let (_, again) = apply(
            &mut inner,
            DEFAULT_ACCOUNT_ID,
            None,
            signed_in("dev@acme.io"),
        )
        .unwrap();
        assert!(again.is_none());
    }
}
