//! Signing in to a server: start, follow, paste, cancel (FR-34 to FR-41).
//!
//! A sign-in has a process of its own and a thread that follows it. Claude Code gives no event, so the
//! thread asks: `mcp_status` for a success, and an address without a code to learn whether the CLI
//! still waits (FR-37).
//!
//! The first final phase wins, whoever brings it (the thread, a cancel, an account that changed), and
//! nothing is reported after it: a phase changes and is reported under the sign-in's own lock.
//! LOCK ORDER: a sign-in's `state`, then its context's `state`. It is never held during a request.
//!
//! The link and the pasted address are `Sensitive`; an error says Francois' own words (FR-58, FR-59).

use super::app::{hub_of, resolve};
use super::context::{Context, Hub};
use super::control::{ControlError, ControlProcess};
use super::notify::{self, Change};
use super::{
    browser, clipboard, snapshot, McpErrorDetail, McpInputErrorDetail, McpInputField,
    McpInputProblem, McpManagedServer, McpManagerScope, McpManagerStatus, McpServerInput,
    McpSignIn, McpSignInCancelInput, McpSignInCancelReason, McpSignInEndReason,
    McpSignInFinishInput, McpSignInPhase, McpSignInRef, McpSource, Sensitive,
};
use crate::ipc::{blocking, ok, AppError, IpcResult};
use serde_json::{Map, Value};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// Holds no code, so the CLI refuses it and the sign-in in progress goes on (FR-37).
const NO_CODE_URL: &str = "http://localhost/callback";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// FR-36 and FR-37. Shortened by the tests.
#[derive(Clone, Copy)]
pub struct Pace {
    pub status_every: Duration,
    pub probe_every: Duration,
    /// The whole wait, as in the CLI.
    pub total: Duration,
    /// From here on, an answer that never came explains the end better than a refusal.
    pub late: Duration,
    /// Between the browser's return and `connected`.
    pub grace: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        let s = Duration::from_secs;
        Pace {
            status_every: s(1),
            probe_every: s(2),
            total: s(300),
            late: s(295),
            grace: s(10),
        }
    }
}

type Opener = Box<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>;
type SignedIn = Box<dyn Fn(&Arc<Hub>, &Arc<Context>, &str, McpManagerScope) + Send + Sync>;

/// What a sign-in needs from the running app.
pub struct Outside {
    pub pace: Pace,
    /// Opens a link that was checked.
    pub open: Opener,
    /// Tells the sessions and the other lists (FR-19).
    pub signed_in: SignedIn,
}

struct State {
    sign_in: McpSignIn,
    process: Option<Arc<ControlProcess>>,
    /// Checked by `browser::allowed`.
    link: Option<Sensitive>,
    /// The CLI took a pasted address: only a reconnect shows the result (FR-38).
    pasted: bool,
}

struct Active {
    id: String,
    server_id: String,
    context: Arc<Context>,
    scope: McpManagerScope,
    outside: Outside,
    started: Instant,
    state: Mutex<State>,
    wake: Condvar,
}

/// The sign-ins in progress, held by the `Hub` (`hub.sign_ins`).
#[derive(Default)]
pub struct SignIns {
    active: Mutex<Vec<Arc<Active>>>,
}

impl SignIns {
    fn all(&self) -> Vec<Arc<Active>> {
        lock(&self.active).clone()
    }

    fn find(&self, id: &str) -> Option<Arc<Active>> {
        self.all().into_iter().find(|a| a.id == id)
    }

    /// The one in progress for this server in this context.
    fn of(list: &[Arc<Active>], context: &Context, server_id: &str) -> Option<McpSignIn> {
        list.iter()
            .filter(|a| a.context.id == context.id && a.server_id == server_id)
            .map(|a| a.current())
            .find(|s| !s.is_over())
    }
}

impl Active {
    fn current(&self) -> McpSignIn {
        lock(&self.state).sign_in.clone()
    }

    fn process(&self) -> Option<Arc<ControlProcess>> {
        lock(&self.state).process.clone()
    }

    fn is_over(&self) -> bool {
        lock(&self.state).sign_in.is_over()
    }

    /// Change the phase and report it. False when the sign-in was over already.
    fn enter(&self, hub: &Hub, phase: McpSignInPhase, reason: Option<McpSignInEndReason>) -> bool {
        let mut state = lock(&self.state);
        if state.sign_in.is_over() {
            return false;
        }
        if state.sign_in.phase != phase {
            state.sign_in.phase = phase;
            state.sign_in.reason = reason;
            if state.sign_in.is_over() {
                state.link = None;
            }
            hub.note_sign_in(&self.context, state.sign_in.clone());
        }
        self.wake.notify_all();
        true
    }

    fn end(&self, hub: &Hub, reason: McpSignInEndReason) -> bool {
        self.enter(hub, McpSignInPhase::Ended, Some(reason))
    }

    /// End it from outside. The process ends on a thread of its own, and wakes the follower.
    fn stop(&self, hub: &Hub, reason: McpSignInEndReason) {
        if !self.end(hub, reason) {
            return;
        }
        if let Some(process) = self.process() {
            std::thread::spawn(move || process.close());
        }
    }

    /// Sleep until something happens to this sign-in, at most `at_most`.
    fn pause(&self, at_most: Duration) {
        let state = lock(&self.state);
        if state.sign_in.is_over() {
            return;
        }
        let _ = self.wake.wait_timeout(state, at_most);
    }
}

// ---------- starting ----------

/// FR-34. Returns as soon as the sign-in is registered; the rest is reported by events.
pub fn start(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
    outside: Outside,
) -> Result<McpSignIn, AppError> {
    if let Some(running) = SignIns::of(&hub.sign_ins.all(), context, server_id) {
        return Ok(running);
    }
    let server = signable(hub, context, server_id)?;
    let now = crate::ids::now_ms();
    let sign_in = McpSignIn {
        id: crate::ids::uuid(),
        context_id: context.id.clone(),
        server_id: server.id,
        server_name: server.name,
        host: server.host,
        account_id: context.spec.account_id.clone(),
        phase: McpSignInPhase::Starting,
        reason: None,
        started_at: now,
        deadline_at: now + outside.pace.total.as_millis() as u64,
    };
    let active = Arc::new(Active {
        id: sign_in.id.clone(),
        server_id: sign_in.server_id.clone(),
        context: context.clone(),
        scope: server.scope,
        outside,
        started: Instant::now(),
        state: Mutex::new(State {
            sign_in: sign_in.clone(),
            process: None,
            link: None,
            pasted: false,
        }),
        wake: Condvar::new(),
    });
    // Reported before anyone else can find it and end it.
    let state = lock(&active.state);
    {
        let mut list = lock(&hub.sign_ins.active);
        // Another call may have been faster while the list settled.
        if let Some(running) = SignIns::of(&list, context, server_id) {
            return Ok(running);
        }
        list.push(active.clone());
    }
    hub.note_sign_in(context, sign_in.clone());
    drop(state);

    let hub = hub.clone();
    std::thread::spawn(move || {
        run(&hub, &active);
        lock(&hub.sign_ins.active).retain(|a| !Arc::ptr_eq(a, &active));
    });
    Ok(sign_in)
}

fn signable(
    hub: &Arc<Hub>,
    context: &Arc<Context>,
    server_id: &str,
) -> Result<McpManagedServer, AppError> {
    let _lease = hub.lease(context);
    let snapshot = hub.settle(context, server_id);
    if let Some(notice) = snapshot.notice {
        return Err(McpErrorDetail::Unavailable { notice }.into_error());
    }
    let server = snapshot
        .servers
        .into_iter()
        .find(|s| s.id == server_id)
        .ok_or_else(|| McpErrorDetail::ServerNotFound.into_error())?;
    if server.status == McpManagerStatus::Connected {
        return Err(McpErrorDetail::AlreadyConnected.into_error());
    }
    if !server.actions.sign_in {
        return Err(McpErrorDetail::NotAllowed.into_error());
    }
    Ok(server)
}

// ---------- following ----------

/// The whole life of one sign-in. Its process is gone when this returns.
fn run(hub: &Arc<Hub>, active: &Arc<Active>) {
    let opened = hub.open_sign_in_process(&active.context, &active.server_id);
    let Ok(process) = opened else {
        active.end(hub, McpSignInEndReason::Stopped);
        return;
    };
    {
        // Whoever ended it meanwhile found no process to close: `follow` returns at once.
        lock(&active.state).process = Some(process.clone());
    }
    match follow(hub, active, &process) {
        Outcome::Over => {}
        Outcome::Ended(reason) => {
            active.end(hub, reason);
        }
        Outcome::Connected => {
            if active.enter(hub, McpSignInPhase::Connected, None) {
                announce(hub, active);
            }
        }
    }
    process.close();
}

enum Outcome {
    /// Ended by someone else.
    Over,
    Connected,
    Ended(McpSignInEndReason),
}

fn follow(hub: &Arc<Hub>, active: &Active, process: &ControlProcess) -> Outcome {
    match prepare(hub, active, process) {
        Ok(link) => {
            {
                let mut state = lock(&active.state);
                if state.sign_in.is_over() {
                    return Outcome::Over;
                }
                state.link = Some(link.clone());
            }
            if let Err(e) = (active.outside.open)(link.expose()) {
                // The wait goes on: the link can still be copied (spec §7).
                eprintln!("mcp: could not open the browser: {}", e.kind());
            }
            active.enter(hub, McpSignInPhase::Waiting, None);
            wait(hub, active, process)
        }
        Err(outcome) => outcome,
    }
}

/// Until the link is there: the server has settled, and is not connected already (that would erase a
/// working token).
fn prepare(hub: &Hub, active: &Active, process: &ControlProcess) -> Result<Sensitive, Outcome> {
    use McpSignInEndReason as Reason;
    let id = active.server_id.as_str();
    let started = Instant::now();
    loop {
        if active.is_over() {
            return Err(Outcome::Over);
        }
        match read_status(hub, process, id).map_err(Outcome::Ended)? {
            Seen::Connected => return Err(Outcome::Connected),
            Seen::NeedsAuth => break,
            Seen::NeedsClientId => return Err(Outcome::Ended(Reason::ClientIdRequired)),
            Seen::Other => return Err(Outcome::Ended(Reason::Stopped)),
            Seen::Starting if started.elapsed() >= hub.timing.settle_for => {
                return Err(Outcome::Ended(Reason::Stopped))
            }
            Seen::Starting => active.pause(hub.timing.settle_every),
        }
    }
    if active.is_over() {
        return Err(Outcome::Over);
    }
    let reply = match process.about("mcp_authenticate", id, hub.timing.authenticate) {
        Ok(reply) => reply,
        Err(ControlError::Refused(r)) if r.is("mcp_client_registration_unavailable") => {
            return Err(Outcome::Ended(Reason::ClientIdRequired))
        }
        Err(_) => return Err(Outcome::Ended(Reason::Stopped)),
    };
    let link = reply.value().get("authUrl").and_then(Value::as_str);
    let link = link.ok_or(Outcome::Ended(Reason::Stopped))?;
    browser::allowed(link).ok_or(Outcome::Ended(Reason::LinkBlocked))
}

/// What `mcp_status` says of the server signing in, in its own process.
enum Seen {
    Starting,
    Connected,
    NeedsAuth,
    NeedsClientId,
    Other,
}

fn read_status(
    hub: &Hub,
    process: &ControlProcess,
    server_id: &str,
) -> Result<Seen, McpSignInEndReason> {
    let reply = process
        .request("mcp_status", Map::new(), hub.timing.status)
        .map_err(|_| McpSignInEndReason::Stopped)?;
    let servers = snapshot::parse_status(reply.value()).ok_or(McpSignInEndReason::Stopped)?;
    let Some(server) = servers.into_iter().find(|s| s.id == server_id) else {
        return Ok(Seen::Starting); // not listed yet
    };
    let client_id = server.error_code.as_deref() == Some("CLIENT_REGISTRATION_UNAVAILABLE");
    Ok(match server.status.as_str() {
        "pending" => Seen::Starting,
        "connected" => Seen::Connected,
        "needs-auth" => Seen::NeedsAuth,
        "failed" if client_id => Seen::NeedsClientId,
        _ => Seen::Other,
    })
}

/// What the CLI says when it is given an address without a code.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flow {
    Open,
    /// No sign-in in progress any more, and the CLI says that it failed.
    Failed,
    /// No sign-in in progress any more, without a word: the code is being exchanged, it succeeded, or
    /// this CLI is an old one.
    Gone,
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Wait,
    /// The browser came back: `connected` should follow.
    Grace,
    End(McpSignInEndReason),
}

/// The table of FR-37. The time comes first: the CLI has one code for a timeout and a refusal.
fn verdict(flow: Flow, elapsed: Duration, pace: &Pace) -> Verdict {
    match flow {
        Flow::Open => Verdict::Wait,
        _ if elapsed >= pace.late => Verdict::End(McpSignInEndReason::TimedOut),
        Flow::Failed => Verdict::End(McpSignInEndReason::Refused),
        Flow::Gone => Verdict::Grace,
    }
}

fn callback(process: &ControlProcess, hub: &Hub, id: &str, url: &str) -> Result<(), ControlError> {
    let mut fields = Map::new();
    fields.insert("serverName".into(), id.into());
    fields.insert("callbackUrl".into(), url.into());
    process
        .request("mcp_oauth_callback_url", fields, hub.timing.authenticate)
        .map(|_| ())
}

/// FR-36: until `connected`, a refusal or the end of the time. The status is always read first, so
/// a success that comes with the deadline, or is found after a sleep, is a success.
fn wait(hub: &Arc<Hub>, active: &Active, process: &ControlProcess) -> Outcome {
    use McpSignInEndReason as Reason;
    let id = active.server_id.as_str();
    let pace = &active.outside.pace;
    let mut probed = Instant::now();
    let mut reconnected: Option<Instant> = None;
    let mut grace: Option<Instant> = None;
    loop {
        if active.is_over() {
            return Outcome::Over;
        }
        let pasted = lock(&active.state).pasted;
        if pasted && reconnected.is_none_or(|at| at.elapsed() >= pace.probe_every) {
            // Refused as long as the server needs a sign-in: the status below is what counts.
            let _ = process.about("mcp_reconnect", id, hub.timing.reconnect);
            reconnected = Some(Instant::now());
        }
        match read_status(hub, process, id) {
            Ok(Seen::Connected) => return Outcome::Connected,
            Ok(_) => {}
            Err(reason) => return Outcome::Ended(reason),
        }
        if turned_off_or_removed(active, id) {
            return Outcome::Ended(Reason::Cancelled);
        }
        match grace {
            Some(since) if since.elapsed() >= pace.grace => return Outcome::Ended(Reason::Stopped),
            None if active.started.elapsed() >= pace.total => {
                return Outcome::Ended(Reason::TimedOut)
            }
            _ => {}
        }
        // During the grace too: while it exchanges the code, the CLI does not say yet that it failed.
        if probed.elapsed() >= pace.probe_every {
            probed = Instant::now();
            let flow = match callback(process, hub, id, NO_CODE_URL) {
                Err(ControlError::NoAnswer) => return Outcome::Ended(Reason::Stopped),
                Err(ControlError::Refused(r)) if r.says("No active OAuth flow") => {
                    if r.is("mcp_sign_in_failed") {
                        Flow::Failed
                    } else {
                        Flow::Gone
                    }
                }
                _ => Flow::Open,
            };
            // What counts is when the answer came, not when its exchange failed.
            let answered = grace.unwrap_or_else(Instant::now);
            match verdict(flow, answered - active.started, pace) {
                Verdict::Wait => {}
                Verdict::Grace => {
                    grace = Some(answered);
                    active.enter(hub, McpSignInPhase::Finishing, None);
                }
                Verdict::End(reason) => return Outcome::Ended(reason),
            }
        }
        active.pause(pace.status_every);
    }
}

/// Spec §7: a server that is turned off or removed meanwhile has nothing left to wait for.
fn turned_off_or_removed(active: &Active, server_id: &str) -> bool {
    let snapshot = active.context.snapshot();
    snapshot
        .filter(|s| s.source == McpSource::Live && !s.settling)
        .is_some_and(|s| {
            s.server(server_id)
                .is_none_or(|server| server.status == McpManagerStatus::Off)
        })
}

/// FR-19. `notify` leaves out the context the change comes from, but its list process did not see
/// the sign-in either.
fn announce(hub: &Arc<Hub>, active: &Active) {
    let id = active.server_id.as_str();
    (active.outside.signed_in)(hub, &active.context, id, active.scope);
    if active.context.is_watched() && hub.reconnect(&active.context, id).is_err() {
        hub.reopen(&active.context);
    }
}

// ---------- acting on one in progress ----------

fn ended() -> AppError {
    McpErrorDetail::SignInEnded.into_error()
}

fn could_not(message: &str) -> AppError {
    let mut error = McpErrorDetail::CliFailed.into_error();
    error.message = message.into();
    error
}

fn link_of(hub: &Hub, sign_in_id: &str) -> Result<(Arc<Active>, Sensitive), AppError> {
    let active = hub.sign_ins.find(sign_in_id).ok_or_else(ended)?;
    let link = {
        let state = lock(&active.state);
        if state.sign_in.is_over() {
            return Err(ended());
        }
        state.link.clone()
    };
    link.map(|link| (active, link))
        .ok_or_else(|| could_not("The sign-in link is not ready yet."))
}

/// "Open again".
pub fn open_again(hub: &Hub, sign_in_id: &str) -> Result<(), AppError> {
    let (active, link) = link_of(hub, sign_in_id)?;
    (active.outside.open)(link.expose())
        .map_err(|_| could_not("Francois could not open the browser. Copy the link."))
}

/// "Copy link". `write` answers whether the clipboard took it.
pub fn copy_link(
    hub: &Hub,
    sign_in_id: &str,
    write: impl FnOnce(&str) -> bool,
) -> Result<(), AppError> {
    let (_, link) = link_of(hub, sign_in_id)?;
    if write(link.expose()) {
        Ok(())
    } else {
        Err(could_not("Francois could not copy the link."))
    }
}

fn bad_address(problem: McpInputProblem, message: &str) -> AppError {
    McpInputErrorDetail {
        field: McpInputField::CallbackUrl,
        problem,
        item: None,
    }
    .into_error(message)
}

/// FR-38. The sign-in goes on whatever the address was, except when it had ended.
pub fn finish(hub: &Hub, sign_in_id: &str, address: &Sensitive) -> Result<McpSignIn, AppError> {
    let active = hub.sign_ins.find(sign_in_id).ok_or_else(ended)?;
    if active.is_over() {
        return Err(ended());
    }
    let address = address.expose().trim();
    if address.is_empty() {
        return Err(bad_address(
            McpInputProblem::Required,
            "Paste the full address of the last page.",
        ));
    }
    let process = active.process().ok_or_else(ended)?;
    match callback(&process, hub, &active.server_id, address) {
        Ok(()) => {
            lock(&active.state).pasted = true;
            active.enter(hub, McpSignInPhase::Finishing, None);
            Ok(active.current())
        }
        Err(ControlError::Refused(r)) if r.says("No active OAuth flow") => Err(ended()),
        Err(ControlError::Refused(r)) if r.says("different sign-in attempt") => Err(bad_address(
            McpInputProblem::OtherSignIn,
            "This address is from another attempt.",
        )),
        Err(ControlError::Refused(_)) => Err(bad_address(
            McpInputProblem::NoCode,
            "This address has no sign-in code. Copy the whole address.",
        )),
        Err(_) => Err(ended()),
    }
}

/// FR-39. An unknown or ended sign-in is a success.
pub fn cancel(hub: &Hub, sign_in_id: &str, reason: McpSignInCancelReason) {
    if let Some(active) = hub.sign_ins.find(sign_in_id) {
        active.stop(
            hub,
            match reason {
                McpSignInCancelReason::User => McpSignInEndReason::Cancelled,
                McpSignInCancelReason::AccountChanged => McpSignInEndReason::AccountChanged,
            },
        );
    }
}

/// Before this server is signed out, edited or removed (spec §7).
pub fn cancel_for_server(hub: &Hub, context: &Context, server_id: &str) {
    if let Some(running) = SignIns::of(&hub.sign_ins.all(), context, server_id) {
        cancel(hub, &running.id, McpSignInCancelReason::User);
    }
}

/// FR-40: this account was removed, is signing in as someone else, or signed out. Its sign-ins end
/// as `accountChanged`. Called by `notify::AccountObserver`; must not block.
pub fn account_changed(hub: &Arc<Hub>, account_id: &str) {
    for active in hub.sign_ins.all() {
        if active.context.spec.account_id == account_id {
            active.stop(hub, McpSignInEndReason::AccountChanged);
        }
    }
}

// ---------- commands ----------

fn answer<T: serde::Serialize>(result: Result<T, AppError>) -> IpcResult<T> {
    match result {
        Ok(data) => ok(data),
        Err(e) => e.into(),
    }
}

/// francois:mcp:signIn
#[tauri::command]
pub async fn mcp_sign_in(app: AppHandle, input: McpServerInput) -> IpcResult<McpSignIn> {
    blocking(move || {
        answer(resolve(&app, &input.target).and_then(|(hub, context)| {
            let outside = Outside {
                pace: Pace::default(),
                open: Box::new(browser::open),
                signed_in: Box::new(move |hub, context, id, scope| {
                    notify::server_changed(&app, hub, context, id, scope, Change::SignedIn)
                }),
            };
            start(&hub, &context, &input.server_id, outside)
        }))
    })
    .await
}

/// francois:mcp:signInOpen ("Open again")
#[tauri::command]
pub async fn mcp_sign_in_open(app: AppHandle, input: McpSignInRef) -> IpcResult<Option<()>> {
    blocking(move || {
        answer(hub_of(&app).and_then(|hub| open_again(&hub, &input.sign_in_id).map(|()| None)))
    })
    .await
}

/// francois:mcp:signInCopyLink: the core writes the clipboard.
#[tauri::command]
pub async fn mcp_sign_in_copy_link(app: AppHandle, input: McpSignInRef) -> IpcResult<Option<()>> {
    blocking(move || {
        answer(hub_of(&app).and_then(|hub| {
            copy_link(&hub, &input.sign_in_id, |link| clipboard::copy(&app, link)).map(|()| None)
        }))
    })
    .await
}

/// francois:mcp:signInFinish
#[tauri::command]
pub async fn mcp_sign_in_finish(
    app: AppHandle,
    input: McpSignInFinishInput,
) -> IpcResult<McpSignIn> {
    blocking(move || {
        answer(hub_of(&app).and_then(|hub| finish(&hub, &input.sign_in_id, &input.callback_url)))
    })
    .await
}

/// francois:mcp:signInCancel
#[tauri::command]
pub async fn mcp_sign_in_cancel(
    app: AppHandle,
    input: McpSignInCancelInput,
) -> IpcResult<Option<()>> {
    blocking(move || {
        answer(hub_of(&app).map(|hub| {
            cancel(&hub, &input.sign_in_id, input.reason);
            None
        }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_read_before_the_code() {
        use McpSignInEndReason::{Refused, TimedOut};
        let pace = Pace::default();
        let at = |flow, secs: u64, ms: u64| {
            verdict(flow, Duration::from_millis(secs * 1000 + ms), &pace)
        };
        assert_eq!(at(Flow::Open, 299, 0), Verdict::Wait);
        assert_eq!(at(Flow::Failed, 3, 0), Verdict::End(Refused));
        assert_eq!(at(Flow::Failed, 294, 999), Verdict::End(Refused));
        assert_eq!(at(Flow::Failed, 295, 0), Verdict::End(TimedOut));
        assert_eq!(at(Flow::Gone, 294, 999), Verdict::Grace);
        assert_eq!(at(Flow::Gone, 295, 0), Verdict::End(TimedOut));
    }
}
