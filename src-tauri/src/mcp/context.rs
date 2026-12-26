//! Contexts: one (folder, account, native or WSL), its list process and its snapshots (FR-1 to FR-11).
//!
//! A context lives as long as the app, so its id and its revisions stay valid from one visit of the
//! page to the next. Its process does not: it opens with the first user and closes with the last. A
//! user is a watch (`mcp_watch`) or a `Lease` (one command). Commands on a context nobody watches
//! therefore open a process, use it and close it, through the same path.
//!
//! `gate` serialises opening, reading and reopening. `state` is only ever held for a moment, and
//! never while waiting for a process.

use super::control::{ControlError, ControlProcess, Processes, VersionProbe};
use super::files::{self, ConfigFiles};
use super::launch::{Launch, Launcher, Sink};
use super::sign_in::SignIns;
use super::sign_in_record::SignInRecord;
use super::snapshot::{self, CliServer, Knowledge};
use super::{
    control, McpActions, McpErrorDetail, McpEvent, McpManagedServer, McpManagerScope,
    McpManagerStatus, McpNotice, McpServerPage, McpSignIn, McpSignInPhase, McpSnapshot, McpSource,
    McpTool, McpWatch,
};
use crate::ipc::AppError;
use crate::process_util::CommandBuilder;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The first CLI that answers everything this domain asks (FR-7).
pub const MINIMUM_CLI: &str = "2.1.63";
const NOT_CLAUDE: &str =
    "Francois manages the MCP servers of Claude accounts only. For this one, use the MCP tab of a session.";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------- what a target resolves to ----------

#[derive(Clone, Debug, PartialEq)]
pub struct ContextSpec {
    /// Where `claude` runs, in the dialect the launch wants.
    pub folder: String,
    /// The same folder as this process reads it; `None` when a distro's root cannot be found.
    pub host_folder: Option<String>,
    pub account_id: String,
    /// `None`: the ambient `~/.claude`.
    pub config_dir: Option<String>,
    /// `native` or `wsl`.
    pub runtime: String,
    pub distro: Option<String>,
    /// False for another vendor's account: nothing is started (FR-20).
    pub claude: bool,
}

impl ContextSpec {
    pub fn new(
        folder: &str,
        account_id: &str,
        config_dir: Option<String>,
        runtime: &str,
        distro: Option<String>,
        claude: bool,
    ) -> Self {
        let wsl = runtime == "wsl";
        let distro = distro
            .or_else(|| crate::wsl::wsl_unc_to_linux(folder).map(|(d, _)| d))
            .filter(|_| wsl);
        let host_folder = if wsl && folder.starts_with('/') {
            crate::wsl::linux_to_wsl_unc(distro.as_deref(), folder)
        } else {
            Some(folder.to_string())
        };
        ContextSpec {
            folder: folder.into(),
            host_folder,
            account_id: account_id.into(),
            config_dir,
            runtime: if wsl { "wsl" } else { "native" }.into(),
            distro,
            claude,
        }
    }

    fn key(&self) -> String {
        let folder = crate::session::norm_path(self.host_folder.as_ref().unwrap_or(&self.folder));
        let folder = if cfg!(windows) && !crate::wsl::is_wsl_unc_path(&folder) {
            folder.to_lowercase()
        } else {
            folder
        };
        let distro = self.distro.clone().unwrap_or_default().to_lowercase();
        [&self.runtime, &distro, &self.account_id, &folder]
            .map(String::as_str)
            .join("\n")
    }
}

// ---------- how it is wired ----------

/// FR-8 and FR-10. Shortened by the tests.
#[derive(Clone, Copy)]
pub struct Timing {
    pub settle_every: Duration,
    pub settle_for: Duration,
    pub watch_every: Duration,
    pub version: Duration,
    pub status: Duration,
    /// `mcp_toggle`, `mcp_clear_auth`.
    pub change: Duration,
    /// `mcp_authenticate`, `mcp_oauth_callback_url`.
    pub authenticate: Duration,
    pub reconnect: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        let s = Duration::from_secs;
        Timing {
            settle_every: Duration::from_millis(500),
            settle_for: s(30),
            watch_every: s(60),
            version: s(10),
            status: s(10),
            change: s(10),
            authenticate: s(30),
            reconnect: s(35),
        }
    }
}

// ---------- one context ----------

struct View {
    snapshot: McpSnapshot,
    tools: HashMap<String, Vec<McpTool>>,
}

#[derive(Default)]
struct State {
    /// Watches and leases. The process lives while there is one.
    users: usize,
    watchers: usize,
    /// The follower thread in charge; an older one stops.
    follower: u64,
    /// An attempt to open was made for the current users, successful or not.
    opened: bool,
    process: Option<Arc<ControlProcess>>,
    /// What the process was opened with, or what the fallback shows.
    files: Option<Arc<ConfigFiles>>,
    view: Option<View>,
    revision: u64,
    read_at: Option<Instant>,
    pending_since: HashMap<String, Instant>,
    /// The last status of each server that was not `checking`.
    settled: HashMap<String, McpManagerStatus>,
    sign_ins: Vec<McpSignIn>,
}

pub struct Context {
    pub id: String,
    pub spec: ContextSpec,
    gate: Mutex<()>,
    state: Mutex<State>,
    wake: Condvar,
}

impl Context {
    pub fn is_watched(&self) -> bool {
        lock(&self.state).watchers > 0
    }

    pub fn snapshot(&self) -> Option<McpSnapshot> {
        lock(&self.state).view.as_ref().map(|v| v.snapshot.clone())
    }

    /// The files as they were at the last open. Holds secrets.
    pub fn files(&self) -> Option<Arc<ConfigFiles>> {
        lock(&self.state).files.clone()
    }
}

/// One command's use of a context.
pub struct Lease<'a> {
    hub: &'a Hub,
    context: &'a Arc<Context>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.hub.release(self.context, false);
    }
}

/// A sign-in is tied to the project for a local or project server only (FR-15).
pub fn record_root(files: &ConfigFiles, scope: McpManagerScope) -> Option<&str> {
    matches!(scope, McpManagerScope::Local | McpManagerScope::Project)
        .then_some(files.main_root.as_str())
}

// ---------- all of them ----------

pub struct Hub {
    contexts: Mutex<HashMap<String, Arc<Context>>>,
    watches: Mutex<HashMap<String, Arc<Context>>>,
    /// Per (runtime, distro), until `mcp_refresh`.
    versions: Mutex<HashMap<(String, Option<String>), String>>,
    pub processes: Processes,
    pub record: SignInRecord,
    pub sign_ins: SignIns,
    pub timing: Timing,
    launcher: Launcher,
    sink: Sink,
}

struct Refusal {
    files: ConfigFiles,
    notice: McpNotice,
}

impl Hub {
    pub fn new(launcher: Launcher, sink: Sink, timing: Timing, record: SignInRecord) -> Arc<Hub> {
        Arc::new(Hub {
            contexts: Mutex::default(),
            watches: Mutex::default(),
            versions: Mutex::default(),
            processes: Processes::default(),
            record,
            sign_ins: SignIns::default(),
            timing,
            launcher,
            sink,
        })
    }

    pub fn context(&self, spec: ContextSpec) -> Arc<Context> {
        lock(&self.contexts)
            .entry(spec.key())
            .or_insert_with(|| {
                Arc::new(Context {
                    id: crate::ids::uuid(),
                    spec,
                    gate: Mutex::new(()),
                    state: Mutex::default(),
                    wake: Condvar::new(),
                })
            })
            .clone()
    }

    pub fn watched_contexts(&self) -> Vec<Arc<Context>> {
        let all: Vec<_> = lock(&self.contexts).values().cloned().collect();
        all.into_iter().filter(|c| c.is_watched()).collect()
    }

    /// The account is gone, and its config dir with it. Its page moves to another one.
    pub fn close_account(&self, account_id: &str) {
        let all: Vec<_> = lock(&self.contexts).values().cloned().collect();
        for context in all.iter().filter(|c| c.spec.account_id == account_id) {
            let process = lock(&context.state).process.take();
            if let Some(process) = process {
                self.publish_files(context, None, McpNotice::NoAnswer);
                process.close();
            }
        }
    }

    /// A `claude` for this folder and account that is not a control process.
    pub fn command(&self, spec: &ContextSpec, launch: &Launch) -> CommandBuilder {
        (self.launcher)(spec, launch)
    }

    pub fn emit(&self, event: McpEvent) {
        (self.sink)(event);
    }

    // ---------- users ----------

    pub fn lease<'a>(&'a self, context: &'a Arc<Context>) -> Lease<'a> {
        lock(&context.state).users += 1;
        Lease { hub: self, context }
    }

    fn release(&self, context: &Arc<Context>, watcher: bool) {
        let process = {
            let mut state = lock(&context.state);
            state.users -= 1;
            if watcher {
                state.watchers -= 1;
            }
            if state.users > 0 {
                None
            } else {
                state.opened = false;
                state.process.take()
            }
        };
        context.wake.notify_all();
        if let Some(process) = process {
            process.close();
        }
    }

    pub fn watch(self: &Arc<Self>, context: &Arc<Context>) -> McpWatch {
        let watch_id = crate::ids::uuid();
        let follower = {
            let mut state = lock(&context.state);
            state.users += 1;
            state.watchers += 1;
            (state.watchers == 1).then(|| {
                state.follower += 1;
                state.follower
            })
        };
        lock(&self.watches).insert(watch_id.clone(), context.clone());
        let snapshot = self.current(context);
        if let Some(turn) = follower {
            let (hub, context) = (Arc::downgrade(self), context.clone());
            std::thread::spawn(move || follow(&hub, &context, turn));
        }
        McpWatch { watch_id, snapshot }
    }

    /// An unknown id is a success. Returns once the process is gone, if this was the last user.
    pub fn unwatch(&self, watch_id: &str) {
        let context = lock(&self.watches).remove(watch_id);
        if let Some(context) = context {
            self.release(&context, true);
        }
    }

    pub fn stop_all(&self) {
        self.processes.stop_all();
    }

    // ---------- reading ----------

    /// The snapshot of a context that has a user, opening its process first if nobody did.
    pub fn current(&self, context: &Arc<Context>) -> McpSnapshot {
        let _gate = lock(&context.gate);
        let opened = lock(&context.state).opened;
        match context.snapshot().filter(|_| opened) {
            Some(snapshot) => snapshot,
            None => self.open(context),
        }
    }

    /// Read again now, without reopening.
    pub fn read(&self, context: &Arc<Context>) -> McpSnapshot {
        let _gate = lock(&context.gate);
        self.read_gated(context, true)
    }

    /// `mcp_refresh`: read again, or reopen when the process is gone or no longer matches the files.
    pub fn refresh(&self, context: &Arc<Context>) -> McpSnapshot {
        let _lease = self.lease(context);
        lock(&self.versions).clear();
        let _gate = lock(&context.gate);
        let (process, files) = {
            let mut state = lock(&context.state);
            state.pending_since.clear();
            (state.process.clone(), state.files.clone())
        };
        let same = process.is_some_and(|p| p.is_alive())
            && files.is_some_and(|f| f.fingerprint == files::read(&context.spec).fingerprint);
        if same {
            self.read_gated(context, true)
        } else {
            self.open(context)
        }
    }

    /// A new process: what must not start is fixed when one is spawned (FR-5).
    pub fn reopen(&self, context: &Arc<Context>) -> McpSnapshot {
        let _lease = self.lease(context);
        let _gate = lock(&context.gate);
        self.open(context)
    }

    /// Read until this server is no longer `checking`, at most FR-10's 30 s.
    pub fn settle(&self, context: &Arc<Context>, server_id: &str) -> McpSnapshot {
        let mut snapshot = self.current(context);
        while snapshot
            .server(server_id)
            .is_some_and(|s| s.status == McpManagerStatus::Checking)
        {
            std::thread::sleep(self.timing.settle_every);
            let _gate = lock(&context.gate);
            snapshot = self.read_gated(context, false);
        }
        snapshot
    }

    pub fn page(&self, context: &Arc<Context>, server_id: &str) -> Result<McpServerPage, AppError> {
        let _lease = self.lease(context);
        self.current(context);
        let state = lock(&context.state);
        let view = state.view.as_ref();
        let server = view
            .and_then(|v| v.snapshot.server(server_id))
            .ok_or_else(|| McpErrorDetail::ServerNotFound.into_error())?;
        Ok(McpServerPage {
            server: server.clone(),
            tools: view
                .and_then(|v| v.tools.get(server_id))
                .cloned()
                .unwrap_or_default(),
            defined_in: state
                .files
                .as_ref()
                .and_then(|f| f.entry(server_id, server.scope))
                .map(|e| e.file.to_string_lossy().into_owned()),
        })
    }

    // ---------- acting ----------

    /// One request about one server, checked against its rights (FR-16), then a fresh read.
    /// `job` sees the server as it is once it has settled.
    pub fn act(
        &self,
        context: &Arc<Context>,
        server_id: &str,
        allowed: impl FnOnce(&McpActions) -> bool,
        job: impl FnOnce(&ControlProcess, &McpManagedServer) -> Result<(), ControlError>,
    ) -> Result<McpSnapshot, AppError> {
        let _lease = self.lease(context);
        let snapshot = self.settle(context, server_id);
        if let Some(notice) = snapshot.notice {
            return Err(McpErrorDetail::Unavailable { notice }.into_error());
        }
        let server = snapshot
            .servers
            .into_iter()
            .find(|s| s.id == server_id)
            .ok_or_else(|| McpErrorDetail::ServerNotFound.into_error())?;
        if !allowed(&server.actions) {
            return Err(McpErrorDetail::NotAllowed.into_error());
        }
        let process = lock(&context.state).process.clone().ok_or_else(|| {
            let notice = McpNotice::NoAnswer;
            McpErrorDetail::Unavailable { notice }.into_error()
        })?;
        let outcome = job(&process, &server);
        let missed = match &outcome {
            Err(ControlError::NoAnswer) => Some(McpNotice::NoAnswer),
            Err(ControlError::Unsupported) => Some(McpNotice::CliUnsupported),
            _ => None,
        };
        let _gate = lock(&context.gate);
        if let Some(notice) = missed {
            self.give_up(context, &process, notice.clone());
            return Err(McpErrorDetail::Unavailable { notice }.into_error());
        }
        lock(&context.state).pending_since.remove(server_id);
        let snapshot = self.read_gated(context, true);
        match outcome {
            Ok(()) => Ok(snapshot),
            Err(_) => Err(McpErrorDetail::CliFailed.into_error()),
        }
    }

    /// FR-11. Needing a sign-in is a state, not a failure, and so is a server that failed again: the
    /// row says so.
    pub fn reconnect(
        &self,
        context: &Arc<Context>,
        server_id: &str,
    ) -> Result<McpSnapshot, AppError> {
        self.act(
            context,
            server_id,
            |a| a.reconnect,
            |process, _| match process.about("mcp_reconnect", server_id, self.timing.reconnect) {
                Err(ControlError::Refused(r)) if r.is("mcp_server_needs_auth") => Ok(()),
                other => other.map(|_| ()),
            },
        )
        .or_else(|error| {
            let failed = context.snapshot().filter(|s| {
                s.notice.is_none()
                    && s.server(server_id).is_some_and(|s| {
                        s.actions.reconnect && s.status != McpManagerStatus::Connected
                    })
            });
            failed.ok_or(error)
        })
    }

    // ---------- signing in (for MC-5) ----------

    /// FR-3: a process of its own for one sign-in, under the same rules as the list's. The caller
    /// closes it.
    pub fn open_sign_in_process(
        &self,
        context: &Arc<Context>,
        server_id: &str,
    ) -> Result<Arc<ControlProcess>, AppError> {
        self.launch(&context.spec, |files| files.held_for_sign_in(server_id))
            .map(|(process, _)| process)
            .map_err(|refusal| {
                let notice = refusal.notice;
                McpErrorDetail::Unavailable { notice }.into_error()
            })
    }

    /// Every phase change of a sign-in: the event, the list of those in progress, and the record.
    pub fn note_sign_in(&self, context: &Arc<Context>, sign_in: McpSignIn) {
        if sign_in.phase == McpSignInPhase::Connected {
            self.with_record_key(context, &sign_in.server_id, |record, root| {
                record.add(&context.spec.account_id, &sign_in.server_id, root)
            });
        }
        let mut state = lock(&context.state);
        state.sign_ins.retain(|s| s.id != sign_in.id);
        if !sign_in.is_over() {
            state.sign_ins.push(sign_in.clone());
        }
        let sign_ins = state.sign_ins.clone();
        self.emit(McpEvent::SignIn { sign_in });
        if let Some(mut snapshot) = state.view.as_ref().map(|v| v.snapshot.clone()) {
            snapshot.sign_ins = sign_ins;
            self.publish(context, &mut state, snapshot, None, false);
        }
    }

    /// After a sign-out or a removal.
    pub fn forget_sign_in(&self, context: &Arc<Context>, server_id: &str) {
        self.with_record_key(context, server_id, |record, root| {
            record.remove(&context.spec.account_id, server_id, root)
        });
    }

    fn with_record_key(
        &self,
        context: &Arc<Context>,
        server_id: &str,
        f: impl FnOnce(&SignInRecord, Option<&str>),
    ) {
        let scope = context
            .snapshot()
            .and_then(|s| s.server(server_id).map(|s| s.scope));
        let files = context.files();
        let root = scope
            .zip(files.as_ref())
            .and_then(|(s, f)| record_root(f, s));
        f(&self.record, root);
    }

    // ---------- opening ----------

    fn version_of(&self, spec: &ContextSpec) -> Result<bool, McpNotice> {
        let key = (spec.runtime.clone(), spec.distro.clone());
        let cached = lock(&self.versions).get(&key).cloned();
        let probed = cached.is_none();
        let found = match cached {
            Some(found) => found,
            None => {
                let command = (self.launcher)(spec, &Launch::Version);
                match self.processes.version(command, self.timing.version) {
                    VersionProbe::Missing => return Err(McpNotice::CliMissing),
                    VersionProbe::Unreadable => return Ok(true),
                    VersionProbe::Found(found) => {
                        lock(&self.versions).insert(key, found.clone());
                        found
                    }
                }
            }
        };
        if control::is_older(&found, MINIMUM_CLI) {
            return Err(McpNotice::CliTooOld {
                found,
                minimum: MINIMUM_CLI.into(),
            });
        }
        Ok(probed)
    }

    /// FR-5 to FR-7: the only place that starts a control process. The files are read right before.
    fn launch(
        &self,
        spec: &ContextSpec,
        held: impl Fn(&ConfigFiles) -> Vec<String>,
    ) -> Result<(Arc<ControlProcess>, ConfigFiles), Box<Refusal>> {
        let readable = |files: ConfigFiles| {
            let notice = if let Some(file) = &files.unreadable {
                McpNotice::ProjectFileUnreadable {
                    file: file.to_string_lossy().into_owned(),
                }
            } else if !files.trusted {
                McpNotice::FolderNotTrusted
            } else {
                return Ok(files);
            };
            Err(Box::new(Refusal { files, notice }))
        };
        // Before the version too: an untrusted folder opens no process at all.
        let mut files = readable(files::read(spec))?;
        match self.version_of(spec) {
            // The probe took a while: what may start could have changed.
            Ok(true) => files = readable(files::read(spec))?,
            Ok(false) => {}
            Err(notice) => return Err(Box::new(Refusal { files, notice })),
        }
        let settings = files::launch_settings(&held(&files));
        match self
            .processes
            .start((self.launcher)(spec, &Launch::Control(&settings)))
        {
            Ok(process) => Ok((process, files)),
            Err(e) => {
                eprintln!("mcp: could not start claude: {}", e.kind());
                let notice = McpNotice::NoAnswer;
                Err(Box::new(Refusal { files, notice }))
            }
        }
    }

    /// Under the gate, with at least one user.
    fn open(&self, context: &Arc<Context>) -> McpSnapshot {
        let old = {
            let mut state = lock(&context.state);
            state.opened = state.users > 0;
            state.pending_since.clear();
            state.process.take()
        };
        if let Some(old) = old {
            old.close();
        }
        if !context.spec.claude {
            let notice = McpNotice::RuntimeLimited {
                message: NOT_CLAUDE.into(),
            };
            return self.publish_files(context, None, notice);
        }
        let (process, files) = match self.launch(&context.spec, ConfigFiles::held) {
            Ok(opened) => opened,
            Err(refusal) => {
                return self.publish_files(context, Some(refusal.files), refusal.notice)
            }
        };
        let unused = {
            let mut state = lock(&context.state);
            state.files = Some(Arc::new(files));
            if state.users == 0 {
                Some(process)
            } else {
                state.process = Some(process);
                None
            }
        };
        if let Some(process) = unused {
            process.close();
        }
        self.read_gated(context, true)
    }

    fn read_gated(&self, context: &Arc<Context>, force: bool) -> McpSnapshot {
        let (process, files) = {
            let state = lock(&context.state);
            (state.process.clone(), state.files.clone())
        };
        if let Some((process, files)) = process.zip(files) {
            let answer = process.request("mcp_status", Default::default(), self.timing.status);
            let parsed = match answer {
                Ok(reply) => snapshot::parse_status(reply.value()).ok_or(McpNotice::CliUnsupported),
                Err(ControlError::Unsupported) => Err(McpNotice::CliUnsupported),
                Err(_) => Err(McpNotice::NoAnswer),
            };
            match parsed {
                Ok(servers) => self.publish_live(context, &process, &servers, &files, force),
                Err(notice) => self.give_up(context, &process, notice),
            }
        }
        context
            .snapshot()
            .unwrap_or_else(|| self.publish_files(context, None, McpNotice::NoAnswer))
    }

    /// FR-8: the process is closed and not started again by itself.
    fn give_up(&self, context: &Arc<Context>, process: &Arc<ControlProcess>, notice: McpNotice) {
        let ours = {
            let mut state = lock(&context.state);
            let ours = state
                .process
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(p, process));
            if ours {
                state.process = None;
            }
            ours
        };
        // Otherwise it was closed on purpose, by its last user.
        if ours {
            self.publish_files(context, None, notice);
            process.close();
        }
    }

    // ---------- publishing ----------

    fn publish_live(
        &self,
        context: &Arc<Context>,
        process: &Arc<ControlProcess>,
        cli: &[CliServer],
        files: &ConfigFiles,
        force: bool,
    ) {
        let account = &context.spec.account_id;
        let mut state = lock(&context.state);
        let current = state.process.as_ref();
        if !current.is_some_and(|p| Arc::ptr_eq(p, process)) {
            return;
        }
        let now = Instant::now();
        state.read_at = Some(now);
        state
            .pending_since
            .retain(|id, _| cli.iter().any(|s| s.id == *id && s.status == "pending"));
        for server in cli {
            if server.status == "pending" {
                state.pending_since.entry(server.id.clone()).or_insert(now);
            }
            let signed_in = server.status == "connected"
                && !server.has_authorization
                && state.settled.get(&server.id) == Some(&McpManagerStatus::NeedsSignIn);
            if signed_in {
                self.record
                    .add(account, &server.id, record_root(files, server.scope));
            }
        }
        let known = Knowledge {
            signed_in: &|id, scope| self.record.has(account, id, record_root(files, scope)),
            overdue: &|id| {
                state
                    .pending_since
                    .get(id)
                    .is_some_and(|since| now.duration_since(*since) >= self.timing.settle_for)
            },
        };
        let servers = snapshot::live(cli, files, &known);
        for server in &servers {
            if server.status != McpManagerStatus::Checking {
                state.settled.insert(server.id.clone(), server.status);
            }
        }
        let tools = cli
            .iter()
            .map(|s| (s.id.clone(), s.tools.clone()))
            .collect();
        let draft = self.draft(context, &state, McpSource::Live, None, servers);
        self.publish(context, &mut state, draft, Some(tools), force);
    }

    /// FR-9: the list without the CLI, and why.
    fn publish_files(
        &self,
        context: &Arc<Context>,
        files: Option<ConfigFiles>,
        notice: McpNotice,
    ) -> McpSnapshot {
        let files = files.or_else(|| context.spec.claude.then(|| files::read(&context.spec)));
        let servers = files.as_ref().map(snapshot::from_files).unwrap_or_default();
        let mut state = lock(&context.state);
        state.files = files.map(Arc::new);
        let draft = self.draft(context, &state, McpSource::Files, Some(notice), servers);
        self.publish(context, &mut state, draft, Some(HashMap::new()), true)
    }

    fn draft(
        &self,
        context: &Context,
        state: &State,
        source: McpSource,
        notice: Option<McpNotice>,
        servers: Vec<McpManagedServer>,
    ) -> McpSnapshot {
        McpSnapshot {
            context_id: context.id.clone(),
            revision: 0,
            source,
            notice,
            settling: servers
                .iter()
                .any(|s| s.status == McpManagerStatus::Checking),
            checked_at: 0,
            servers,
            sign_ins: state.sign_ins.clone(),
        }
    }

    /// A new revision when something changed, or when asked. Sent under the state's lock, so that an
    /// older one never leaves last.
    fn publish(
        &self,
        context: &Context,
        state: &mut State,
        mut snapshot: McpSnapshot,
        tools: Option<HashMap<String, Vec<McpTool>>>,
        force: bool,
    ) -> McpSnapshot {
        let (last, old_tools) = match state.view.take() {
            Some(view) => (Some(view.snapshot), view.tools),
            None => (None, HashMap::new()),
        };
        let tools_changed = tools.as_ref().is_some_and(|t| *t != old_tools);
        let tools = tools.unwrap_or(old_tools);
        if let Some(last) = last.filter(|_| !force && !tools_changed) {
            snapshot.revision = last.revision;
            snapshot.checked_at = last.checked_at;
            if snapshot == last {
                state.view = Some(View { snapshot, tools });
                return last;
            }
        }
        state.revision += 1;
        snapshot.revision = state.revision;
        snapshot.checked_at = crate::ids::now_ms();
        state.view = Some(View {
            snapshot: snapshot.clone(),
            tools,
        });
        context.wake.notify_all(); // it may have to be followed more closely now
        if state.watchers > 0 {
            self.emit(McpEvent::Snapshot {
                snapshot: snapshot.clone(),
            });
        }
        snapshot
    }
}

/// FR-10: every 500 ms while a server is starting, then every 60 s, for as long as someone watches.
fn follow(hub: &Weak<Hub>, context: &Arc<Context>, turn: u64) {
    let Some(timing) = hub.upgrade().map(|h| h.timing) else {
        return;
    };
    let over = |s: &State| s.watchers == 0 || s.follower != turn;
    loop {
        {
            let mut state = lock(&context.state);
            loop {
                if over(&state) {
                    return;
                }
                let settling = state.view.as_ref().is_some_and(|v| v.snapshot.settling);
                let every = if settling && state.process.is_some() {
                    timing.settle_every
                } else {
                    timing.watch_every
                };
                let since = state.read_at.map_or(Duration::ZERO, |at| at.elapsed());
                let left = every.saturating_sub(since);
                if left.is_zero() && state.process.is_some() {
                    break;
                }
                let wait = if left.is_zero() { every } else { left };
                state = context
                    .wake
                    .wait_timeout(state, wait)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
        let Some(hub) = hub.upgrade() else {
            return;
        };
        let _gate = lock(&context.gate);
        if !over(&lock(&context.state)) {
            hub.read_gated(context, false);
        }
    }
}
