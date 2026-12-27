// ---------- shell commands (contract/shell-terminal.ts, multiple-shells §5,
// unbound-panes FR-6..FR-11/§5) ----------

use super::{
    group, shell_spawn_target, Program, PtyHandles, Registry, Ring, Shared, ShellEnsureData,
    ShellEvent, ShellInfo, ShellOwner, ShellRestartData, WriteOutcome, EVENT_CHANNEL,
};
use crate::ipc::{err, ok, IpcResult};
use crate::ipc::{AppError, ErrorCode};
use crate::session;
use portable_pty::{native_pty_system, CommandBuilder, PtyPair, PtySize};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

/// Open a PTY pair sized `cols`x`rows`. Split out of the spawn path (FR: keep
/// the happy-path readable) — the only thing that can fail here is the OS PTY
/// allocation itself.
fn open_session_pty(cols: u16, rows: u16) -> Result<PtyPair, AppError> {
    native_pty_system()
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| pty_error(format!("could not open a pty: {e}")))
}

/// core-architecture-wave3 FR-6: PTY_ERROR is the one code the four command
/// sites in this file stamped on every failure the spawn chain produced —
/// raised at the failure now, so the chain carries `Result<T, AppError>` end to
/// end and the commands convert with `.into()` instead of re-coding.
fn pty_error(message: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::PtyError, message)
}

/// A freshly spawned shell child plus the handles the caller needs to keep
/// (registry entry) or hand to the reader thread.
struct SpawnedShell {
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    reader: Box<dyn Read + Send>,
    killer: Box<dyn portable_pty::ChildKiller + Send + Sync>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}

/// The writer of `master`, whose drop types nothing. On Unix it is a plain copy of the descriptor:
/// the library's own writer types Enter and ⌃D when dropped, which would submit whatever was typed
/// and not sent. Windows' own types nothing.
pub(super) fn writer_of(
    master: &(dyn portable_pty::MasterPty + Send),
) -> Result<Box<dyn Write + Send>, AppError> {
    let failed = |e: String| pty_error(format!("could not open shell input: {e}"));
    #[cfg(unix)]
    {
        let fd = master
            .as_raw_fd()
            .ok_or_else(|| failed("no descriptor".into()))?;
        // SAFETY: `master` keeps `fd` open for the whole borrow; the clone is our own.
        let fd = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .map_err(|e| failed(e.to_string()))?;
        Ok(Box::new(std::fs::File::from(fd)))
    }
    #[cfg(not(unix))]
    master.take_writer().map_err(|e| failed(e.to_string()))
}

/// Build `program`'s command and spawn it on `pair`'s slave side, then take the
/// master-side writer/reader.
fn spawn_shell_child(pair: PtyPair, program: &Program) -> Result<SpawnedShell, AppError> {
    let exe = &program.exe;
    let mut cmd = CommandBuilder::new(exe);
    for a in &program.args {
        cmd.arg(a);
    }
    if let Some(dir) = &program.spawn_cwd {
        cmd.cwd(dir);
    }
    for (k, v) in std::env::vars() {
        cmd.env(k, v);
    }
    for (k, v) in &program.env {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        }
    }

    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| pty_error(format!("could not start {exe}: {e}")))?;
    drop(pair.slave);

    let killer = child.clone_killer();
    let writer = writer_of(pair.master.as_ref())?;
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| pty_error(format!("could not open shell output: {e}")))?;

    Ok(SpawnedShell {
        master: pair.master,
        writer,
        reader,
        killer,
        child,
    })
}

/// A session's or a project's shell in `cwd`, via the same `shell_spawn_target`
/// resolution every shell uses (FR-6, wsl-filesystem).
fn shell_program(cwd: &str, runtime: &str, account_config_dir: Option<&str>) -> Program {
    let (exe, args, name, spawn_cwd) = shell_spawn_target(runtime, cwd);
    // multi-account FR-21: every shell of a session must match that session's
    // account. FR-14 (unchanged): forward TERM into the distro — `account_env`
    // merges both entries into the one WSLENV list (multi-account FR-24). A
    // project-owned shell (unbound-panes FR-6) has no account of its own, so
    // `account_config_dir` is None and this runs on the default account.
    let mut env = vec![("TERM".to_string(), Some("xterm-256color".to_string()))];
    env.extend(
        session::account_env(account_config_dir, runtime, &["TERM/u"])
            .into_iter()
            .map(|(k, v)| (k, Some(v))),
    );
    Program {
        exe,
        args,
        name,
        spawn_cwd, // native only — wsl positions itself via `--cd` (FR-11)
        cwd: cwd.to_string(),
        env,
    }
}

/// Open + spawn `program` at (cols, rows). Returns the handles the registry
/// keeps plus the reader/child the caller hands to `run_shell_reader`.
#[allow(clippy::type_complexity)]
fn open_and_spawn(
    program: Program,
    cols: u16,
    rows: u16,
) -> Result<
    (
        PtyHandles,
        Box<dyn Read + Send>,
        Box<dyn portable_pty::Child + Send + Sync>,
    ),
    AppError,
> {
    let pair = open_session_pty(cols, rows)?;
    let spawned = spawn_shell_child(pair, &program)?;
    Ok((
        PtyHandles {
            master: spawned.master,
            writer: spawned.writer,
            killer: spawned.killer,
            shell_name: program.name,
            cwd: program.cwd,
            cols,
            rows,
        },
        spawned.reader,
        spawned.child,
    ))
}

fn fresh_shared() -> Arc<Mutex<Shared>> {
    Arc::new(Mutex::new(Shared {
        alive: true,
        exit_code: None,
        disposed: false,
        ring: Ring::new(),
        group: None,
        closing: false,
    }))
}

/// How long the flusher waits after output first arrives before emitting it —
/// long enough to fold a flood (a build, a `git log`) from one event per 8 KiB
/// `read()` into a handful of events per second, short enough that interactive
/// echo stays imperceptible.
const SHELL_EMIT_COALESCE: std::time::Duration = std::time::Duration::from_millis(8);

/// The pending output shared between the PTY read loop and the flusher thread.
struct PendingOutput {
    data: String,
    /// The output position after `data`.
    end: u64,
    reader_done: bool,
    /// Set when the read loop stopped because the shell was disposed: whatever
    /// is still buffered is dropped instead of emitted, so a disposed shell
    /// never gets a late `shell.data` — its `shell.exit` is suppressed too.
    discarded: bool,
}

/// Lock `PendingOutput` without caring about poisoning. It guards a string and
/// two flags that are only ever swapped wholesale, so a panic elsewhere cannot
/// leave it half-written — and unwrapping here would turn one panic into a
/// flusher thread stranded on the condvar.
fn lock_pending(lock: &Mutex<PendingOutput>) -> std::sync::MutexGuard<'_, PendingOutput> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sets `reader_done` and wakes the flusher when the read loop is left — on the
/// normal path *and* on an unwind. Without it a panic inside the loop (a
/// poisoned `shared.lock().unwrap()`, say) would skip the hand-off below and
/// leave the flusher waiting on the condvar forever: one leaked thread per
/// affected shell.
struct ReaderDone(Arc<(Mutex<PendingOutput>, std::sync::Condvar)>);

impl Drop for ReaderDone {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.0;
        lock_pending(lock).reader_done = true;
        cvar.notify_one();
    }
}

/// The shell reader thread's body: pump PTY output into the ring buffer + emit
/// `shell.data` events until the child's side closes, then emit `shell.exit`.
/// Both events carry `shellId` and `owner` (FR-10, FR-14, unbound-panes §5).
///
/// Emission is COALESCED: the read loop appends into `PendingOutput` and a
/// flusher thread drains it at most once per `SHELL_EMIT_COALESCE` window.
/// Emitting straight from the read loop (the previous shape) meant one webview
/// event per `read()` return — a flood from any single shell (multiplied by
/// every mounted terminal's listener) starved the renderer enough to lag
/// typing once a few sessions were open. The ring is still fed per chunk, so
/// scrollback replay is unchanged; only the live event stream is batched.
fn run_shell_reader(
    emit: impl Fn(ShellEvent) + Clone + Send + 'static,
    shell_id: String,
    owner: ShellOwner,
    mut reader: Box<dyn Read + Send>,
    mut child: Box<dyn portable_pty::Child + Send + Sync>,
    shared: Arc<Mutex<Shared>>,
) {
    let pending = Arc::new((
        Mutex::new(PendingOutput {
            data: String::new(),
            end: 0,
            reader_done: false,
            discarded: false,
        }),
        std::sync::Condvar::new(),
    ));

    let flusher = {
        let pending = Arc::clone(&pending);
        let emit = emit.clone();
        let shell_id = shell_id.clone();
        let owner = owner.clone();
        std::thread::spawn(move || {
            let (lock, cvar) = &*pending;
            loop {
                let mut guard = lock_pending(lock);
                while guard.data.is_empty() && !guard.reader_done {
                    guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                if guard.discarded || guard.data.is_empty() {
                    return; // disposed, or reader done and everything flushed
                }
                drop(guard);
                // Accumulate window: whatever else the PTY produces in the next
                // few ms rides in the same event.
                std::thread::sleep(SHELL_EMIT_COALESCE);
                let (data, end) = {
                    let mut guard = lock_pending(lock);
                    if guard.discarded {
                        return;
                    }
                    (std::mem::take(&mut guard.data), guard.end)
                };
                emit(ShellEvent::Data {
                    shell_id: shell_id.clone(),
                    owner: owner.clone(),
                    data,
                    end,
                });
            }
        })
    };
    let reader_done = ReaderDone(Arc::clone(&pending));

    let mut disposed = false;
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let chunk = String::from_utf8_lossy(&buf[..n]);
                let end = {
                    let mut state = shared.lock().unwrap();
                    if state.disposed {
                        disposed = true;
                        // Drained until its group is killed, so that what it writes while
                        // recording does not fail.
                        if state.closing {
                            continue;
                        }
                        break;
                    }
                    state.ring.push(&chunk);
                    state.ring.end
                };
                let (lock, cvar) = &*pending;
                {
                    let mut pending = lock_pending(lock);
                    pending.data.push_str(&chunk);
                    pending.end = end;
                }
                cvar.notify_one();
            }
        }
    }
    // Wake the flusher for a final drain and wait for it, so the last
    // `shell.data` is on the wire before `shell.exit` follows it. A disposed
    // shell drops that drain instead — `shell.exit` is suppressed for it below,
    // so one more `shell.data` after teardown would contradict that guard.
    if disposed {
        lock_pending(&pending.0).discarded = true;
    }
    drop(reader_done);
    let _ = flusher.join();

    let code = group::wait_exit(child.as_mut(), &shared);
    if shared.lock().unwrap().disposed {
        return;
    }
    emit(ShellEvent::Exit {
        shell_id,
        owner,
        exit_code: code,
    });
}

fn emitter(app: &AppHandle) -> impl Fn(ShellEvent) + Clone + Send + 'static {
    let app = app.clone();
    move |event| {
        let _ = app.emit(EVENT_CHANNEL, event);
    }
}

/// Start `program` for `owner`, register it and pump its output. The one way another domain
/// opens a program in a PTY.
pub(crate) fn open_program(
    app: &AppHandle,
    owner: ShellOwner,
    program: Program,
) -> Result<String, AppError> {
    let reg = app
        .try_state::<Registry>()
        .ok_or_else(|| pty_error("terminals are not available"))?;
    open_in(&reg, emitter(app), owner, program)
}

fn open_in(
    reg: &Registry,
    emit: impl Fn(ShellEvent) + Clone + Send + 'static,
    owner: ShellOwner,
    program: Program,
) -> Result<String, AppError> {
    let (pty, reader, child) = open_and_spawn(program, 80, 24)?;
    let shell_id = uuid::Uuid::new_v4().to_string();
    let shared = fresh_shared();
    if cfg!(unix) && matches!(owner, ShellOwner::Cohorte { .. }) {
        shared.lock().unwrap().group = child.process_id();
    }
    reg.insert(shell_id.clone(), owner.clone(), pty, shared.clone());
    let id = shell_id.clone();
    std::thread::spawn(move || run_shell_reader(emit, id, owner, reader, child, shared));
    Ok(shell_id)
}

/// A Cohorte ticket's terminal is only attached to, written, resized and disposed of.
fn refuse_cohorte(owner: &ShellOwner) -> Result<(), AppError> {
    match owner {
        ShellOwner::Cohorte { .. } => Err(AppError::new(
            ErrorCode::InvalidInput,
            "a Cohorte terminal is opened from its ticket",
        )),
        ShellOwner::Session { .. } | ShellOwner::Project { .. } => Ok(()),
    }
}

/// The part of `shell_ensure` that attaches. `None`: the owner has no shell and may get one.
fn attach(
    reg: &Registry,
    owner: &ShellOwner,
    shell_id: Option<&str>,
) -> Option<IpcResult<ShellEnsureData>> {
    let missing = || err(ErrorCode::ShellNotFound, "no such shell");
    let sid = match shell_id {
        // FR-5: an explicit shellId attaches, never spawns.
        Some(sid) if reg.belongs_to(sid, owner) == Some(true) => sid.to_string(),
        Some(_) => return Some(missing()),
        None if refuse_cohorte(owner).is_err() => return Some(missing()),
        // No shellId: attach to the owner's first shell, in creation order.
        None => reg.first_of_owner(owner)?,
    };
    Some(attached(reg, owner, sid))
}

fn attached(reg: &Registry, owner: &ShellOwner, shell_id: String) -> IpcResult<ShellEnsureData> {
    let Some((cols, rows)) = reg.size(&shell_id) else {
        return err(ErrorCode::ShellNotFound, "no such shell");
    };
    let (replay, replay_end, exit_code) = reg.replay(&shell_id).unwrap_or_default();
    ok(ShellEnsureData {
        shell_id,
        shells: reg.shells_of_owner(owner),
        cols,
        rows,
        scrollback_replay: replay,
        replay_end,
        exit_code,
    })
}

/// What a shell owner resolves to before it can spawn: the cwd, the claude
/// runtime, and (for a session owner) its account's config dir override.
#[cfg_attr(test, derive(Debug))]
struct OwnerTarget {
    cwd: String,
    runtime: String,
    account_config_dir: Option<String>,
}

/// Pure decision logic for a project owner once its root lookup is known
/// (success or failure) — split out of `resolve_owner_target` so the
/// `PROJECT_NOT_FOUND`/`PROJECT_ROOT_MISSING` precedence (owned by
/// `project::root_of`, surfaced here via `root_for_shell`) and the
/// WSL-vs-native runtime pick are unit-testable without an `AppHandle` or a
/// `ProjectRegistry` fixture.
fn project_owner_target(root_lookup: Result<String, AppError>) -> Result<OwnerTarget, AppError> {
    let root = root_lookup?;
    let runtime = if crate::wsl::is_wsl_unc_path(&root) {
        "wsl".to_string()
    } else {
        "native".to_string()
    };
    Ok(OwnerTarget {
        cwd: root,
        runtime,
        account_config_dir: None,
    })
}

fn apply_runtime_override(target: &mut OwnerTarget, runtime: Option<&str>) -> Result<(), AppError> {
    match runtime {
        None => Ok(()),
        Some("native") => {
            target.runtime = "native".into();
            target.account_config_dir = None;
            Ok(())
        }
        _ => Err(AppError::new(
            ErrorCode::InvalidInput,
            "Only a native host shell override is supported",
        )),
    }
}
/// unbound-panes §5: resolve `owner` to where/how its shell spawns. A session
/// owner reads its live cwd/runtime/account off the engine exactly as before
/// (`SESSION_NOT_FOUND` if unknown). A project owner resolves to the
/// project's `root` (`PROJECT_NOT_FOUND`/`PROJECT_ROOT_MISSING`, checked
/// BEFORE spawning) with no account override, and a runtime derived from the
/// root's own shape — a WSL UNC root resolves to `"wsl"`, exactly how a
/// session's runtime reads off a WSL UNC cwd (wsl-filesystem).
fn resolve_owner_target(
    app: &AppHandle,
    engine: &session::Engine,
    owner: &ShellOwner,
) -> Result<OwnerTarget, AppError> {
    match owner {
        ShellOwner::Session { session_id } => {
            engine.ensure_available(session_id)?;
            let cwd = engine.cwd_of(session_id).ok_or(AppError::new(
                ErrorCode::SessionNotFound,
                "no such session".to_string(),
            ))?;
            let runtime = engine
                .runtime_of(session_id)
                .unwrap_or_else(|| "native".to_string());
            // multi-account FR-21 / multi-provider-codex FR-18: the session's
            // account, resolved to its *Claude* config dir — `None` for the
            // built-in `default` account AND for a codex/openai one, since this
            // becomes `CLAUDE_CONFIG_DIR` and `claude` initializes whatever
            // directory it is handed.
            let account_config_dir = engine
                .account_of(session_id)
                .and_then(|id| crate::account::claude_config_dir_of(app, &id));
            Ok(OwnerTarget {
                cwd,
                runtime,
                account_config_dir,
            })
        }
        ShellOwner::Project { project_id } => {
            project_owner_target(crate::project::root_for_shell(app, project_id))
        }
        ShellOwner::Cohorte { .. } => Err(refuse_cohorte(owner)
            .err()
            .unwrap_or_else(|| pty_error("no shell for this owner"))),
    }
}

/// Open + spawn + start the reader thread for a brand-new shell of `owner`, at
/// the fixed 80x24 initial size every freshly created shell gets. Returns
/// what the registry needs to install it — doesn't touch the registry itself,
/// so callers control exactly when/how the entry lands (`shell_create` inserts
/// directly; `shell_ensure`'s create-if-none path hands this to
/// `Registry::ensure_first` so a racing concurrent `shell_ensure` attaches
/// instead of spawning a duplicate, §multiple-shells FR-5).
fn spawn_shell(
    app: &AppHandle,
    owner: ShellOwner,
    cwd: &str,
    runtime: &str,
    account_config_dir: Option<&str>,
) -> Result<(String, PtyHandles, Arc<Mutex<Shared>>), AppError> {
    let (cols, rows) = (80u16, 24u16);
    let program = shell_program(cwd, runtime, account_config_dir);
    let (pty, reader, child) = open_and_spawn(program, cols, rows)?;

    let shell_id = uuid::Uuid::new_v4().to_string();
    let shared = fresh_shared();
    {
        let emit = emitter(app);
        let sid = shell_id.clone();
        let owner = owner.clone();
        let shared = shared.clone();
        std::thread::spawn(move || run_shell_reader(emit, sid, owner, reader, child, shared));
    }
    Ok((shell_id, pty, shared))
}

/// Spawn a brand-new shell for `owner` and register it under a fresh
/// `ShellId`. Used by `shell_create` (the cap check runs first, in the
/// caller); `shell_ensure`'s create-if-none path goes through `spawn_shell` +
/// `Registry::ensure_first` instead, never this.
fn spawn_and_register(
    app: &AppHandle,
    reg: &Registry,
    owner: ShellOwner,
    cwd: &str,
    runtime: &str,
    account_config_dir: Option<&str>,
) -> Result<ShellInfo, AppError> {
    let (shell_id, pty, shared) =
        spawn_shell(app, owner.clone(), cwd, runtime, account_config_dir)?;
    Ok(reg.insert(shell_id, owner, pty, shared))
}

#[tauri::command(async)]
pub fn shell_ensure(
    app: AppHandle,
    reg: State<'_, Registry>,
    engine: State<'_, session::Engine>,
    owner: ShellOwner,
    shell_id: Option<String>,
) -> IpcResult<ShellEnsureData> {
    if let Some(answer) = attach(&reg, &owner, shell_id.as_deref()) {
        return answer;
    }

    // The owner has none (yet, as far as we've seen): create-if-none (FR-5),
    // never capped — it only ever goes 0 -> 1 (FR-2). `Registry::ensure_first`
    // reserves the owner's creation slot across the check+spawn+insert so a
    // concurrent `shell_ensure({owner})` racing this one attaches to
    // whichever call wins instead of both spawning a shell.
    let target = match resolve_owner_target(&app, &engine, &owner) {
        Ok(t) => t,
        Err(e) => return e.into(),
    };
    let shell_id = match reg.ensure_first(&owner, || {
        spawn_shell(
            &app,
            owner.clone(),
            &target.cwd,
            &target.runtime,
            target.account_config_dir.as_deref(),
        )
    }) {
        Ok(id) => id,
        Err(e) => return e.into(),
    };
    attached(&reg, &owner, shell_id)
}

#[tauri::command(async)]
pub fn shell_create(
    app: AppHandle,
    reg: State<'_, Registry>,
    engine: State<'_, session::Engine>,
    owner: ShellOwner,
    runtime: Option<String>,
) -> IpcResult<ShellInfo> {
    let mut target = match resolve_owner_target(&app, &engine, &owner) {
        Ok(t) => t,
        Err(e) => return e.into(),
    };
    if let Err(error) = apply_runtime_override(&mut target, runtime.as_deref()) {
        return error.into();
    }
    // FR-2: checked BEFORE spawning — a refused create spawns nothing.
    if reg.at_cap(&owner) {
        return err(
            ErrorCode::ShellLimitReached,
            "at most 6 shells per session or project",
        );
    }
    let result = spawn_and_register(
        &app,
        &reg,
        owner,
        &target.cwd,
        &target.runtime,
        target.account_config_dir.as_deref(),
    );
    if runtime.as_deref() == Some("native") {
        if let Ok(info) = &result {
            reg.pin_native(&info.id);
        }
    }
    result.into()
}

#[tauri::command(async)]
pub fn shell_restart(
    app: AppHandle,
    reg: State<'_, Registry>,
    engine: State<'_, session::Engine>,
    shell_id: String,
) -> IpcResult<ShellRestartData> {
    let info = match changeable(&reg, &shell_id) {
        Ok(info) => info,
        Err(e) => return e.into(),
    };
    if let ShellOwner::Session { session_id } = &info.owner {
        if let Err(e) = engine.ensure_available(session_id) {
            return e.into();
        }
    }
    let Some((cols, rows)) = reg.size(&shell_id) else {
        return err(ErrorCode::ShellNotFound, "no such shell");
    };
    // The owner may have moved on (a project's root, an account) since this
    // shell was first spawned — re-resolve rather than reuse stale values,
    // same as the original spawn path.
    let (mut runtime, mut account_config_dir) = match &info.owner {
        ShellOwner::Session { session_id } => (
            engine
                .runtime_of(session_id)
                .unwrap_or_else(|| "native".to_string()),
            engine
                .account_of(session_id)
                .and_then(|id| crate::account::claude_config_dir_of(&app, &id)),
        ),
        ShellOwner::Project { .. } | ShellOwner::Cohorte { .. } => (
            if crate::wsl::is_wsl_unc_path(&info.cwd) {
                "wsl".to_string()
            } else {
                "native".to_string()
            },
            None,
        ),
    };
    if let Some(pinned) = reg.runtime_override(&shell_id) {
        runtime = pinned;
        account_config_dir = None;
    }
    let program = shell_program(&info.cwd, &runtime, account_config_dir.as_deref());
    let (pty, reader, mut child) = match open_and_spawn(program, cols, rows) {
        Ok(v) => v,
        Err(e) => return e.into(),
    };

    // FR-7: fresh ring for the restarted PTY.
    let shared = fresh_shared();
    // Commit to the registry BEFORE starting the reader thread: if
    // `shell_dispose` raced us and the entry is already gone, `reg.restart`
    // returns None and nothing else has a reference to this child yet — kill
    // it ourselves rather than leaking an orphaned process.
    let (cols, rows) = match reg.restart(&shell_id, pty, shared.clone()) {
        Some(size) => size,
        None => {
            let _ = child.kill();
            return err(ErrorCode::ShellNotFound, "no such shell"); // disposed racing the restart
        }
    };
    {
        let emit = emitter(&app);
        let sid = shell_id.clone();
        let owner = info.owner.clone();
        std::thread::spawn(move || run_shell_reader(emit, sid, owner, reader, child, shared));
    }
    ok(ShellRestartData { cols, rows })
}

#[tauri::command(async)]
pub fn shell_rename(
    reg: State<'_, Registry>,
    shell_id: String,
    name: String,
) -> IpcResult<ShellInfo> {
    if let Err(e) = changeable(&reg, &shell_id) {
        return e.into();
    }
    match reg.rename(&shell_id, &name) {
        Some(info) => ok(info),
        None => err(ErrorCode::ShellNotFound, "no such shell"),
    }
}

/// The shell `shell_restart` and `shell_rename` may act on.
fn changeable(reg: &Registry, shell_id: &str) -> Result<ShellInfo, AppError> {
    let info = reg
        .get_info(shell_id)
        .ok_or_else(|| AppError::new(ErrorCode::ShellNotFound, "no such shell"))?;
    refuse_cohorte(&info.owner)?;
    Ok(info)
}

#[tauri::command(async)]
pub fn shell_dispose(reg: State<'_, Registry>, shell_id: String) -> IpcResult<()> {
    if reg.dispose(&shell_id) {
        ok(())
    } else {
        err(ErrorCode::ShellNotFound, "no such shell")
    }
}

#[tauri::command(async)]
pub fn shell_write(reg: State<'_, Registry>, shell_id: String, data: String) -> IpcResult<()> {
    match reg.write(&shell_id, &data) {
        WriteOutcome::Ok | WriteOutcome::Dropped => ok(()),
        WriteOutcome::NotFound => err(ErrorCode::ShellNotFound, "no such shell"),
        WriteOutcome::Failed(e) => {
            err(ErrorCode::ShellNotFound, format!("shell input closed: {e}"))
        }
    }
}

#[tauri::command(async)]
pub fn shell_resize(
    reg: State<'_, Registry>,
    shell_id: String,
    cols: u16,
    rows: u16,
) -> IpcResult<()> {
    if cols == 0 || rows == 0 {
        return err(ErrorCode::InvalidInput, "cols and rows must be positive");
    }
    if reg.resize(&shell_id, cols, rows) {
        ok(())
    } else {
        err(ErrorCode::ShellNotFound, "no such shell")
    }
}

// ---------- project owner target resolution (unbound-panes FR-6/§5) ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_owner_target_resolves_native_root_and_no_account_override() {
        let target = project_owner_target(Ok("/repo/acme".to_string())).unwrap();
        assert_eq!(target.cwd, "/repo/acme");
        assert_eq!(target.runtime, "native");
        assert_eq!(target.account_config_dir, None);
    }

    #[test]
    fn project_owner_target_resolves_wsl_unc_root_to_the_wsl_runtime() {
        let target =
            project_owner_target(Ok("\\\\wsl$\\Ubuntu\\home\\u\\api".to_string())).unwrap();
        assert_eq!(target.cwd, "\\\\wsl$\\Ubuntu\\home\\u\\api");
        assert_eq!(target.runtime, "wsl");
        assert_eq!(target.account_config_dir, None);
    }

    #[test]
    fn project_owner_target_propagates_project_not_found_before_any_spawn() {
        let err = project_owner_target(Err(AppError::new(
            ErrorCode::ProjectNotFound,
            "no such project",
        )))
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ProjectNotFound);
        assert_eq!(err.message, "no such project");
    }

    #[test]
    fn project_owner_target_propagates_project_root_missing_before_any_spawn() {
        let err = project_owner_target(Err(AppError::new(
            ErrorCode::ProjectRootMissing,
            "root not set",
        )))
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ProjectRootMissing);
        assert_eq!(err.message, "root not set");
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod program_tests;

#[cfg(test)]
mod host_override_tests {
    use super::*;
    #[test]
    fn native_service_shell_preserves_host_path_and_drops_session_environment_override() {
        let mut target = OwnerTarget {
            cwd: r"\\wsl$\Ubuntu\home\repo".into(),
            runtime: "wsl".into(),
            account_config_dir: Some("wsl-account".into()),
        };
        apply_runtime_override(&mut target, Some("native")).unwrap();
        assert_eq!(target.runtime, "native");
        assert_eq!(target.cwd, r"\\wsl$\Ubuntu\home\repo");
        assert!(target.account_config_dir.is_none());
        assert!(apply_runtime_override(&mut target, Some("unrecognized")).is_err());
    }
}
