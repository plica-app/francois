//! FR-11..FR-17: the in-app login — a real `claude` TUI on a core-owned PTY,
//! plus the `<configDir>/.claude.json` identity poll that decides when it
//! succeeded.
//!
//! Raw passthrough, exactly like the SHELL tab: PTY bytes go out verbatim as
//! `account.login.data`, keystrokes come back through `account:loginWrite` and
//! geometry through `account:loginResize` (FR-12).
//!
//! Exactly one login runs at a time (FR-16), and exactly one of its four
//! possible finishers wins: the identity poller (success), the 5-minute deadline
//! (FR-15), the PTY reader's exit path (FR-15), and an explicit cancel (FR-16).
//! `claim` is what makes that exactly-once — it takes the handle OUT of the
//! state, so a second finisher finds nothing.
//!
//! A RE-LOGIN into an existing row (the built-in account included) shares the
//! PTY and the passthrough but not the outcome logic: see relogin.rs.

use super::*;
use crate::ipc::{AppError, ErrorCode};

use portable_pty::{native_pty_system, Child, CommandBuilder, PtySize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The geometry the login terminal starts at; the frontend resizes it to its
/// own once mounted (FR-12). Wide enough that the CLI's onboarding TUI is not
/// wrapped mid-box before the first resize arrives.
pub const LOGIN_COLS: u16 = 100;
pub const LOGIN_ROWS: u16 = 30;
/// FR-15: a login that neither succeeds nor is cancelled within 5 minutes fails.
pub const LOGIN_TIMEOUT_SECS: u64 = 300;
/// FR-13: how often `<configDir>/.claude.json` is checked for an identity.
const IDENTITY_POLL: Duration = Duration::from_secs(1);

// §7 — the exact user-facing message for each failure condition.
pub const MSG_TIMED_OUT: &str = "The login timed out before an account was authenticated.";
pub const MSG_EXITED: &str = "The login ended before an account was authenticated.";
pub const MSG_IN_FLIGHT: &str = "a login is already in progress";
pub const MSG_NO_LOGIN: &str = "no login is in progress";

/// FR-14: the duplicate identity is the feature's isolation check — it must fail
/// LOUDLY and say WHY, rather than silently bill the wrong account.
pub fn duplicate_message(email: &str) -> String {
    format!(
        "{email} is already registered in Francois. This platform's Claude Code credential \
         store may be shared between configuration directories, so this account cannot be \
         isolated from the one already using it."
    )
}

// ---------- spawning the login PTY (FR-11) ----------

/// A freshly spawned login, before its handle reaches the state. The reader and
/// the child are handed to the reader thread; everything else becomes the
/// `LoginHandle`.
pub struct LoginSpawn {
    handle: LoginHandle,
    threads: LoginThreads,
}

/// The half of a spawned login the background threads own. Split from the
/// handle so the caller can register the handle UNDER the same lock that
/// reserved the single-login slot (FR-16), and only then start the threads —
/// no finisher can then race a login the state does not know about yet.
pub struct LoginThreads {
    pub(super) login_id: String,
    /// `None` ⇔ the built-in account: no `CLAUDE_CONFIG_DIR` override.
    pub(super) config_dir: Option<String>,
    /// FR-17: a re-login, whose outcome relogin.rs decides.
    existing: bool,
    pub(super) settled: Arc<AtomicBool>,
    pub(super) reader: Box<dyn Read + Send>,
    pub(super) child: Box<dyn Child + Send + Sync>,
}

impl LoginSpawn {
    /// `(login_id, handle, threads)` — the id is handed back separately because
    /// the handle moves into the state before the ack is built.
    pub fn split(self) -> (String, LoginHandle, LoginThreads) {
        (self.handle.login_id.clone(), self.handle, self.threads)
    }
}

/// FR-11: `claude` on a PTY with `CLAUDE_CONFIG_DIR=<config_dir>`,
/// `TERM=xterm-256color`, cwd = the user's home and the resolved claude PATH.
/// The runtime is ALWAYS native — one Windows-side config dir serves WSL too
/// (FR-24), so there is no `wsl.exe` wrapper here.
///
/// A re-login (`existing`) runs `claude auth login` instead of the onboarding
/// TUI: it does one thing and exits, which is what makes its outcome readable
/// (relogin.rs). `config_dir: None` is the built-in account.
pub fn spawn_login(
    account_id: &str,
    config_dir: Option<&str>,
    label: Option<String>,
    existing: bool,
) -> Result<LoginSpawn, AppError> {
    let mut cmd = CommandBuilder::new("claude");
    if existing {
        cmd.args(["auth", "login"]);
    }
    for (k, v) in std::env::vars() {
        cmd.env(k, v);
    }
    cmd.env("TERM", "xterm-256color");
    if let Some(dir) = config_dir {
        cmd.env("CLAUDE_CONFIG_DIR", dir);
    }
    if let Some(path) = crate::process_util::login_shell_path_env() {
        cmd.env("PATH", path);
    }
    if let Some(home) = dirs::home_dir() {
        cmd.cwd(home);
    }

    open_login(cmd, account_id, config_dir, label, existing)
}

/// Open the login PTY, spawn `cmd` on it and hand back both halves of the login.
fn open_login(
    cmd: CommandBuilder,
    account_id: &str,
    config_dir: Option<&str>,
    label: Option<String>,
    existing: bool,
) -> Result<LoginSpawn, AppError> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: LOGIN_ROWS,
            cols: LOGIN_COLS,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| AppError::new(ErrorCode::PtyError, format!("could not open a pty: {e}")))?;

    let child = pair.slave.spawn_command(cmd).map_err(|e| {
        AppError::new(
            ErrorCode::SpawnFailed,
            format!("could not start claude: {e}"),
        )
    })?;
    drop(pair.slave);
    // PLIC-31 (MI-11 M-c): contained like every other agent process, or not started.
    let child = crate::process_util::contain_pty_child(child).map_err(|e| {
        AppError::new(
            ErrorCode::SpawnFailed,
            format!("could not contain claude: {e}"),
        )
    })?;

    let killer = child.clone_killer();
    let writer = crate::pty_util::writer_of(pair.master.as_ref()).map_err(|e| {
        AppError::new(
            ErrorCode::PtyError,
            format!("could not open login input: {e}"),
        )
    })?;
    let reader = pair.master.try_clone_reader().map_err(|e| {
        AppError::new(
            ErrorCode::PtyError,
            format!("could not read the login output: {e}"),
        )
    })?;

    let login_id = crate::ids::uuid();
    let settled = Arc::new(AtomicBool::new(false));
    Ok(LoginSpawn {
        handle: LoginHandle {
            login_id: login_id.clone(),
            account_id: account_id.to_string(),
            label,
            config_dir: config_dir.map(String::from),
            existing,
            writer,
            master: pair.master,
            killer,
            settled: settled.clone(),
            kind: AccountKind::ClaudeCodeOauth,
        },
        threads: LoginThreads {
            login_id,
            config_dir: config_dir.map(String::from),
            existing,
            settled,
            reader,
            child,
        },
    })
}

/// Start the two threads that race to finish the login: the PTY reader (streams
/// `account.login.data`, and owns the FR-15 "exited without an identity" path)
/// and the identity poller (FR-13 success, FR-15 deadline). Called AFTER the
/// handle is in the state, so neither can settle a login nothing knows about.
pub fn start_login_threads(app: &AppHandle, threads: LoginThreads) {
    // A re-login's config already holds an identity, so "one appeared" proves
    // nothing there: it is settled on the CLI's own answer instead. The built-in
    // account (no dir) is always a re-login.
    let config_dir = match &threads.config_dir {
        Some(dir) if !threads.existing => dir.clone(),
        _ => return crate::account::relogin::start(app, threads),
    };
    let LoginThreads {
        login_id,
        settled,
        reader,
        child,
        ..
    } = threads;
    spawn_reader_thread(
        app.clone(),
        login_id.clone(),
        config_dir.clone(),
        settled.clone(),
        reader,
        child,
    );
    spawn_identity_poller(app.clone(), login_id, config_dir, settled);
}

/// FR-12: verbatim bytes until EOF or until the login settles — the frontend
/// renders them in xterm.js.
pub(super) fn stream_output(
    app: &AppHandle,
    login_id: &str,
    settled: &AtomicBool,
    reader: &mut dyn Read,
) {
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if settled.load(Ordering::SeqCst) {
                    break;
                }
                emit(
                    app,
                    AccountEvent::LoginData {
                        login_id: login_id.to_string(),
                        data: String::from_utf8_lossy(&buf[..n]).into_owned(),
                    },
                );
            }
        }
    }
}

fn spawn_reader_thread(
    app: AppHandle,
    login_id: String,
    config_dir: String,
    settled: Arc<AtomicBool>,
    mut reader: Box<dyn Read + Send>,
    mut child: Box<dyn Child + Send + Sync>,
) {
    std::thread::spawn(move || {
        stream_output(&app, &login_id, &settled, reader.as_mut());
        let _ = child.wait();
        if settled.load(Ordering::SeqCst) {
            return;
        }
        // FR-13: one last identity check on PTY exit — the CLI may write
        // `.claude.json` and quit inside a single poll interval.
        match read_identity(&config_dir) {
            (Some(email), organization) => settle_success(&app, &login_id, email, organization),
            (None, _) => settle_failure(
                &app,
                &login_id,
                ErrorCode::AccountLoginFailed,
                MSG_EXITED.into(),
            ),
        }
    });
}

fn spawn_identity_poller(
    app: AppHandle,
    login_id: String,
    config_dir: String,
    settled: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let deadline = crate::ids::now_ms() + LOGIN_TIMEOUT_SECS * 1_000;
        loop {
            std::thread::sleep(IDENTITY_POLL);
            if settled.load(Ordering::SeqCst) {
                return;
            }
            if let (Some(email), organization) = read_identity(&config_dir) {
                settle_success(&app, &login_id, email, organization);
                return;
            }
            if crate::ids::now_ms() >= deadline {
                settle_failure(
                    &app,
                    &login_id,
                    ErrorCode::AccountLoginFailed,
                    MSG_TIMED_OUT.into(),
                );
                return;
            }
        }
    });
}

// ---------- finishing a login (exactly once) ----------

/// Take the in-flight login OUT of the state, if it is still `login_id`'s. The
/// removal itself is the exactly-once claim; `settled` only lets the losing
/// threads stop early.
pub(super) fn claim(app: &AppHandle, login_id: &str) -> Option<LoginHandle> {
    let state = app.try_state::<AccountState>()?;
    let mut inner = state.0.lock().ok()?;
    let matches = inner
        .login
        .as_ref()
        .map(|l| l.login_id == login_id)
        .unwrap_or(false);
    if !matches {
        return None;
    }
    let handle = inner.login.take()?;
    handle.settled.store(true, Ordering::SeqCst);
    Some(handle)
}

/// The directory an abandoned login takes with it, if any: only one Francois
/// created for THIS login. Never an existing row's (it holds that account's
/// history and settings, and a cancelled re-login must cost nothing), never the
/// built-in account's (it has none here — `~/.claude` is the user's), and never
/// a Pi account's (pi-provider-auth FR-8).
fn disposable_dir(existing: bool, kind: AccountKind, config_dir: Option<&str>) -> Option<&str> {
    config_dir.filter(|_| !existing && kind != AccountKind::Pi)
}

/// FR-16 / FR-15: kill the PTY and delete the half-written config dir of a
/// fresh login (`disposable_dir`).
pub(crate) fn discard(handle: &mut LoginHandle) {
    let _ = handle.killer.kill();
    if let Some(dir) = disposable_dir(handle.existing, handle.kind, handle.config_dir.as_deref()) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// FR-13: an identity appeared — kill the PTY, register the row, then emit `account.login.done` followed by `account.list` (FR-7).
/// FR-14: an identity that is already registered fails instead, and the dir goes.
fn settle_success(app: &AppHandle, login_id: &str, email: String, organization: Option<String>) {
    let Some(mut handle) = claim(app, login_id) else {
        return;
    };
    let _ = handle.killer.kill();

    let Some(state) = app.try_state::<AccountState>() else {
        return;
    };
    // A poisoned lock must not brick the account domain — treat it as a login
    // failure (the dir goes, same as any other FR-15 failure) rather than
    // panicking.
    let Ok(mut inner) = state.0.lock() else {
        discard(&mut handle);
        emit(
            app,
            AccountEvent::LoginFailed {
                login_id: login_id.to_string(),
                error: crate::ipc::AppError {
                    code: ErrorCode::Internal,
                    message: "account state is unavailable".into(),
                    detail: None,

                    runtime_failure: None,
                },
            },
        );
        return;
    };
    let outcome = {
        // FR-14: the isolation check.
        if duplicate_email(&inner, &email, None) {
            Err(AppError::new(
                ErrorCode::AccountDuplicate,
                duplicate_message(&email),
            ))
        } else {
            // Only the built-in account has no directory, and relogin.rs
            // settles that one.
            let config_dir = handle.config_dir.clone().unwrap_or_default();
            register(
                &mut inner,
                &handle.account_id,
                &config_dir,
                handle.label.as_deref(),
                email,
                organization,
            )
            .map(|account| {
                let persisted = persist(app, &inner);
                (account, build_list(&inner), persisted)
            })
            .ok_or_else(|| {
                AppError::new(ErrorCode::Internal, "the account could not be registered")
            })
        }
    };

    match outcome {
        Err(AppError { code, message, .. }) => {
            discard(&mut handle); // FR-14: the dir is deleted
            emit(
                app,
                AccountEvent::LoginFailed {
                    login_id: login_id.to_string(),
                    error: crate::ipc::AppError {
                        code,
                        message,
                        detail: None,

                        runtime_failure: None,
                    },
                },
            );
        }
        Ok((account, accounts, persisted)) => {
            if let Err(msg) = persisted {
                // FR-1: a write failure is never fatal — the row lives for this
                // run and the next successful write records it.
                eprintln!("accounts: could not persist accounts.json: {msg}");
            }
            emit(
                app,
                AccountEvent::LoginDone {
                    login_id: login_id.to_string(),
                    account,
                },
            );
            emit(app, AccountEvent::List { accounts }); // FR-7
        }
    }
}

/// FR-15: no identity — kill the PTY, delete a fresh login's dir, report it inline.
pub(super) fn settle_failure(app: &AppHandle, login_id: &str, code: ErrorCode, message: String) {
    let Some(mut handle) = claim(app, login_id) else {
        return;
    };
    discard(&mut handle);
    emit(
        app,
        AccountEvent::LoginFailed {
            login_id: login_id.to_string(),
            error: crate::ipc::AppError {
                code,
                message,
                detail: None,

                runtime_failure: None,
            },
        },
    );
}

/// FR-13: insert the row a fresh login just authenticated.
///
/// Takes the login's fields rather than the `LoginHandle` itself: the handle
/// owns a live PTY, and this is the one part of the flow that is pure state.
fn register(
    inner: &mut AccountInner,
    account_id: &str,
    config_dir: &str,
    label: Option<&str>,
    email: String,
    organization: Option<String>,
) -> Option<Account> {
    let label = label_fallback(label, Some(&email), inner.records.len());
    inner.records.push(AccountRecord {
        id: account_id.to_string(),
        label,
        email: Some(email),
        organization,
        config_dir: config_dir.to_string(),
        created_at: crate::ids::now_ms(),
        // multi-provider-seam FR-12: every login this module drives is
        // the Claude Code CLI OAuth flow — the only kind reachable here.
        kind: AccountKind::ClaudeCodeOauth,
        endpoint: None,
        pi: None,
    });
    // Expected to always find the row just pushed; an Option rather than an
    // `.expect()`, so a broken invariant cannot panic a background thread.
    build_list(inner).into_iter().find(|a| a.id == account_id)
}

// ---------- the passthrough surface (FR-12/FR-16) ----------

pub fn write_login(app: &AppHandle, login_id: &str, data: &str) -> Result<(), AppError> {
    let state = app
        .try_state::<AccountState>()
        .ok_or(AppError::new(ErrorCode::InvalidInput, MSG_NO_LOGIN))?;
    // `AccountLoginAck` (contract/multi-account.ts) documents only
    // `INVALID_INPUT`/`PTY_ERROR` for this ack — a poisoned lock reads as the
    // login terminal being gone, same as any other PTY failure on this path.
    let Ok(mut inner) = state.0.lock() else {
        return Err(AppError::new(
            ErrorCode::PtyError,
            "the login terminal is closed",
        ));
    };
    // pi-provider-auth FR-3: the same passthrough shape serves a Pi setup PTY,
    // parked in `pi_setups` rather than the single `login` slot (mod.rs).
    // Two sequential `if let`s (not a chained `.or_else`) so each borrow of
    // `inner` ends before the next begins.
    if let Some(login) = inner.login.as_mut() {
        if login.login_id == login_id {
            return login
                .writer
                .write_all(data.as_bytes())
                .and_then(|_| login.writer.flush())
                .map_err(|_| AppError::new(ErrorCode::PtyError, "the login terminal is closed"));
        }
    }
    Err(AppError::new(ErrorCode::InvalidInput, MSG_NO_LOGIN))
}

pub fn resize_login(app: &AppHandle, login_id: &str, cols: u16, rows: u16) -> Result<(), AppError> {
    if cols == 0 || rows == 0 {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "cols and rows must be positive",
        ));
    }
    let state = app
        .try_state::<AccountState>()
        .ok_or(AppError::new(ErrorCode::InvalidInput, MSG_NO_LOGIN))?;
    // Same normalization as `write_login`: the ack's contract shape has no
    // `INTERNAL` arm, so a poisoned lock reads as a PTY failure.
    let Ok(inner) = state.0.lock() else {
        return Err(AppError::new(
            ErrorCode::PtyError,
            "the login terminal is closed",
        ));
    };
    // pi-provider-auth FR-3: same dual lookup as `write_login`.
    if let Some(login) = inner.login.as_ref() {
        if login.login_id == login_id {
            return login
                .master
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(|_| {
                    AppError::new(ErrorCode::PtyError, "could not resize the login terminal")
                });
        }
    }
    Err(AppError::new(ErrorCode::InvalidInput, MSG_NO_LOGIN))
}

/// FR-16: cancel — kill the PTY, delete the dir (unless it is a Pi setup —
/// `discard` never deletes a Pi account's directory, FR-8). No event: the
/// caller asked for this, and the modal returns to the list on its own ack.
pub fn cancel_login(app: &AppHandle, login_id: &str) -> Result<(), AppError> {
    if let Some(mut handle) = claim(app, login_id) {
        discard(&mut handle);
        return Ok(());
    }
    Err(AppError::new(ErrorCode::InvalidInput, MSG_NO_LOGIN))
}

/// FR-8 + FR-16: an account removed while a login into THAT row is in flight
/// cancels it, so a late success cannot resurrect the row that was just removed.
/// Called with the account lock already held (the removal's critical section).
///
/// pi-provider-auth FR-8: also drops any Pi setup PTYs open for that account —
/// defense in depth only, since `account_remove` already refuses a Pi account
/// with an open setup PTY (`ACCOUNT_IN_USE`) before this ever runs for one.
pub fn cancel_login_for_account(inner: &mut AccountInner, account_id: &str) {
    let targeted = inner
        .login
        .as_ref()
        .map(|l| l.account_id == account_id)
        .unwrap_or(false);
    if targeted {
        abandon_login(inner);
    }
}

/// Take the in-flight login out of the state, mark it settled and discard it.
fn abandon_login(inner: &mut AccountInner) {
    if let Some(mut handle) = inner.login.take() {
        handle.settled.store(true, Ordering::SeqCst);
        discard(&mut handle);
    }
}

/// FR-16: app exit cancels the in-flight login the same way — no orphan PTY,
/// no orphan half-written config dir. pi-provider-auth: every open Pi setup
/// PTY goes the same way (process killed, directory untouched — FR-8).
pub fn cancel_all_logins(app: &AppHandle) {
    let Some(state) = app.try_state::<AccountState>() else {
        return;
    };
    let Ok(mut inner) = state.0.lock() else {
        return;
    };
    abandon_login(&mut inner);
}

// Unix-only: a ConPTY waits for its terminal to answer before the program runs.
#[cfg(all(test, unix))]
#[path = "login_process_tests.rs"]
mod process_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::testutil::*;

    #[test]
    fn only_a_fresh_logins_own_directory_is_disposable() {
        let claude = AccountKind::ClaudeCodeOauth;
        assert_eq!(
            disposable_dir(false, claude, Some("/a/new")),
            Some("/a/new")
        );
        assert_eq!(
            disposable_dir(true, claude, Some("/a/row")),
            None,
            "cancelling a re-login must not delete the account's history"
        );
        assert_eq!(disposable_dir(true, claude, None), None, "the built-in row");
        assert_eq!(disposable_dir(false, AccountKind::Pi, Some("/pi")), None);
    }

    #[test]
    fn the_duplicate_message_names_the_shared_credential_store() {
        // FR-14: it must say WHY — a silent second row would bill the wrong account.
        let msg = duplicate_message("dev@acme.io");
        assert!(msg.contains("dev@acme.io"));
        assert!(msg.contains("credential"));
        assert!(msg.to_lowercase().contains("shared"));
    }

    #[test]
    fn the_login_deadline_is_five_minutes() {
        assert_eq!(LOGIN_TIMEOUT_SECS, 300); // FR-15
    }

    #[test]
    fn registering_a_fresh_identity_appends_a_row_with_the_email_as_its_label() {
        // FR-5/FR-13: label defaults to the email captured at login.
        let mut inner = inner_fixture(&[], "default");
        let account = register(
            &mut inner,
            "a1",
            "/tmp/accounts/a1",
            None,
            "dev@acme.io".into(),
            Some("Acme".into()),
        )
        .expect("a fresh login always registers");

        assert_eq!(inner.records.len(), 1);
        assert_eq!(inner.records[0].id, "a1");
        assert_eq!(inner.records[0].label, "dev@acme.io");
        assert_eq!(inner.records[0].config_dir, "/tmp/accounts/a1");
        assert_eq!(account.email.as_deref(), Some("dev@acme.io"));
        assert_eq!(account.organization.as_deref(), Some("Acme"));
        assert!(!account.built_in);
        assert!(!account.is_default, "FR-4: adding never steals the flag");
    }

    #[test]
    fn a_supplied_label_wins_over_the_email() {
        let mut inner = inner_fixture(&[], "default");
        register(
            &mut inner,
            "a1",
            "/tmp/accounts/a1",
            Some("work"),
            "dev@acme.io".into(),
            None,
        );
        assert_eq!(inner.records[0].label, "work");
    }
}
