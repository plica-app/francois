//! Native child ownership; provider protocols remain in their adapters.
mod framed_pipe;
use super::CommandBuilder;
use crate::ipc::{AppError, ErrorCode};
pub(crate) use framed_pipe::FrameStream;
use std::io::{self, BufRead, Read};
use std::process::{Child, ChildStdin, ChildStdout, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) const FRAME_LIMIT: usize = 8 * 1024 * 1024;
const DIAGNOSTIC_LIMIT: usize = 64 * 1024;
const CLOSE_GRACE: Duration = Duration::from_secs(2);
// Native interactive transports use this bound; exec has no handshake.
pub(crate) const HANDSHAKE_DEADLINE: Duration = Duration::from_secs(10);

pub(crate) struct FrameReader<R> {
    reader: R,
}
impl<R: BufRead> FrameReader<R> {
    pub fn new(reader: R) -> Self {
        Self { reader }
    }
    pub fn read_frame(&mut self) -> Result<Option<String>, AppError> {
        let mut frame = Vec::new();
        loop {
            let available = self.reader.fill_buf().map_err(|_| {
                AppError::new(
                    ErrorCode::RuntimeUnavailable,
                    "native output channel closed",
                )
            })?;
            if available.is_empty() {
                return if frame.is_empty() {
                    Ok(None)
                } else {
                    Err(AppError::new(
                        ErrorCode::RuntimeProtocolError,
                        "native output ended with an incomplete frame",
                    ))
                };
            }
            let newline = available.iter().position(|byte| *byte == b'\n');
            let take = newline.map_or(available.len(), |i| i + 1);
            let bytes_before_newline = take - usize::from(newline.is_some());
            if frame.len() + bytes_before_newline > FRAME_LIMIT {
                return Err(AppError::new(
                    ErrorCode::RuntimeProtocolError,
                    "native output frame exceeds 8 MiB",
                ));
            }
            frame.extend_from_slice(&available[..take]);
            self.reader.consume(take);
            if newline.is_some() {
                frame.pop();
                if frame.last() == Some(&b'\r') {
                    frame.pop();
                }
                return String::from_utf8(frame).map(Some).map_err(|_| {
                    AppError::new(
                        ErrorCode::RuntimeProtocolError,
                        "native output is not valid UTF-8",
                    )
                });
            }
        }
    }
}
#[derive(Default)]
struct DiagnosticTail {
    bytes: Vec<u8>,
    truncated: bool,
}
impl DiagnosticTail {
    fn push(&mut self, chunk: &[u8]) {
        if chunk.len() >= DIAGNOSTIC_LIMIT {
            self.truncated |= !self.bytes.is_empty() || chunk.len() > DIAGNOSTIC_LIMIT;
            self.bytes.clear();
            self.bytes
                .extend_from_slice(&chunk[chunk.len() - DIAGNOSTIC_LIMIT..]);
        } else {
            let excess = (self.bytes.len() + chunk.len()).saturating_sub(DIAGNOSTIC_LIMIT);
            if excess > 0 {
                self.bytes.drain(..excess);
                self.truncated = true;
            }
            self.bytes.extend_from_slice(chunk);
        }
    }
    /// The last `lines` non-blank lines, lossily decoded — what a CLI prints
    /// right before it dies ("Error: Unknown feature flag: …").
    fn last_lines(&self, lines: usize) -> Option<String> {
        let text = String::from_utf8_lossy(&self.bytes);
        let mut tail: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .rev()
            .take(lines)
            .collect();
        tail.reverse();
        (!tail.is_empty()).then(|| tail.join("\n"))
    }
}
pub(crate) struct OwnedChild {
    child: Mutex<Child>,
    tree_stopped: Mutex<bool>,
    stderr: Mutex<Option<std::thread::JoinHandle<()>>>,
    // Only the last few lines ever leave, and only once the child has died
    // (`exit_diagnostic`): that is the one moment they explain something.
    diagnostic: Arc<Mutex<DiagnosticTail>>,
    #[cfg(windows)]
    job: windows::Job,
}
impl CommandBuilder {
    pub(crate) fn start_owned(mut self) -> io::Result<OwnedChild> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            self.cmd.process_group(0);
        }
        self.cmd.stderr(Stdio::piped());
        // PLIC-31 (MI-11 M-c): created suspended and resumed once in its job (Windows).
        #[cfg(windows)]
        let (mut child, job) = windows::spawn_in_job(&mut self.cmd)?;
        #[cfg(not(windows))]
        let mut child = self.cmd.spawn()?;
        let diagnostic = Arc::new(Mutex::new(DiagnosticTail::default()));
        let stderr = child.stderr.take().map(|mut reader| {
            let tail = diagnostic.clone();
            std::thread::spawn(move || {
                let mut buf = [0; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => tail.lock().unwrap().push(&buf[..n]),
                    }
                }
            })
        });
        Ok(OwnedChild {
            child: Mutex::new(child),
            tree_stopped: Mutex::new(false),
            stderr: Mutex::new(stderr),
            diagnostic,
            #[cfg(windows)]
            job,
        })
    }
}
/// PLIC-31 (MI-11 N2): is `process` (opened with `PROCESS_QUERY_LIMITED_INFORMATION`) inside a
/// job Francois created for a child it supervises — a session's agent, or anything that agent
/// started? `Err` when the system could not answer.
#[cfg(windows)]
pub(crate) fn in_supervised_job(
    process: windows_sys::Win32::Foundation::HANDLE,
) -> io::Result<bool> {
    windows::in_any_job(process)
}

/// A job around a process Francois started outside [`CommandBuilder`] (a PTY child), so it
/// counts as a supervised tree on the CLI pipe (PLIC-31 MI-11 N2). Dropping it closes the job,
/// killing what is left of the tree. A no-op off Windows.
pub(crate) struct PidJob {
    #[cfg(windows)]
    _job: windows::Job,
}

/// [`PidJob`] around `pid`.
pub(crate) fn contain_pid(
    #[cfg_attr(not(windows), allow(unused_variables))] pid: u32,
) -> io::Result<PidJob> {
    Ok(PidJob {
        #[cfg(windows)]
        _job: windows::Job::attach_pid(pid)?,
    })
}

/// A child started in its own job ([`CommandBuilder::start_in_job`]): its stdio stays the
/// caller's, the job is closed — killing whatever is left of its tree — when this is dropped.
pub(crate) struct JobChild {
    pub child: Child,
    #[cfg(windows)]
    _job: windows::Job,
}

impl CommandBuilder {
    /// `start`, plus (Windows) a job object around the child — the same containment
    /// [`start_owned`](Self::start_owned) gives — without taking its stderr. For agent-driven
    /// processes that read their own output (PLIC-31 MI-11 N2: they must count as a session's
    /// tree on the CLI pipe).
    pub(crate) fn start_in_job(mut self) -> io::Result<JobChild> {
        // PLIC-31 (MI-11 M-c): created suspended and resumed once in its job (Windows), so
        // nothing it runs — nor anything it starts — is ever outside the job.
        #[cfg(windows)]
        let (child, job) = windows::spawn_in_job(&mut self.cmd)?;
        #[cfg(not(windows))]
        let child = self.cmd.spawn()?;
        Ok(JobChild {
            child,
            #[cfg(windows)]
            _job: job,
        })
    }
}

impl JobChild {
    /// The child and its job apart (a caller that keeps a plain [`Child`]); the job must be kept
    /// as long as the child should count as supervised.
    pub(crate) fn split(self) -> (Child, PidJob) {
        (
            self.child,
            PidJob {
                #[cfg(windows)]
                _job: self._job,
            },
        )
    }
}

impl OwnedChild {
    pub fn take_stdin(&self) -> Option<ChildStdin> {
        self.child.lock().unwrap().stdin.take()
    }
    pub fn take_stdout(&self) -> Option<ChildStdout> {
        self.child.lock().unwrap().stdout.take()
    }
    pub fn try_wait(&self) -> io::Result<Option<ExitStatus>> {
        self.child.lock().unwrap().try_wait()
    }
    pub fn wait(&self) -> io::Result<ExitStatus> {
        loop {
            if let Some(status) = self.try_wait()? {
                self.stop_tree()?;
                if let Some(pump) = self.stderr.lock().unwrap().take() {
                    let deadline = Instant::now() + CLOSE_GRACE;
                    while !pump.is_finished() {
                        if Instant::now() >= deadline {
                            return Err(io::Error::new(
                                io::ErrorKind::TimedOut,
                                "native stderr did not close after tree termination",
                            ));
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let _ = pump.join();
                }
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn stop_tree(&self) -> io::Result<()> {
        let mut stopped = self.tree_stopped.lock().unwrap();
        if *stopped {
            return Ok(());
        }
        #[cfg(unix)]
        {
            let child = self.child.lock().unwrap();
            let result = unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            if result != 0 && io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH) {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(windows)]
        self.job.terminate()?;
        *stopped = true;
        Ok(())
    }
    /// Why the child died, in its own words: once it has exited (waiting at
    /// most `grace` for that, and for its stderr to drain), the last few lines
    /// it wrote to stderr. `None` while it is still running or when it said
    /// nothing. Does not reap or stop the tree — `wait`/`terminate` still own that.
    pub fn exit_diagnostic(&self, grace: Duration) -> Option<String> {
        let deadline = Instant::now() + grace;
        while !matches!(self.try_wait(), Ok(Some(_))) {
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        while self
            .stderr
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|pump| !pump.is_finished())
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.diagnostic.lock().unwrap().last_lines(3)
    }
    pub fn terminate(&self) -> io::Result<ExitStatus> {
        self.stop_tree()?;
        self.wait()
    }
    pub fn close(&self) -> io::Result<ExitStatus> {
        // A protocol-specific graceful shutdown is sent by the adapter first.
        let deadline = Instant::now() + CLOSE_GRACE;
        loop {
            if self.try_wait()?.is_some() {
                return self.wait();
            }
            if Instant::now() >= deadline {
                return self.terminate();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for OwnedChild {
    fn drop(&mut self) {
        if let Err(error) = self.terminate() {
            eprintln!("native child cleanup failed: {error}");
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME,
    };

    /// A child that has run nothing yet, already in its job. Killed and reaped on failure.
    pub(super) fn spawn_suspended(cmd: &mut Command) -> io::Result<(Child, Job)> {
        // `creation_flags` replaces what `no_window` set, so both are passed.
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = cmd.spawn()?;
        #[cfg(test)]
        super::before_attach();
        match Job::attach(&child) {
            Ok(job) => Ok((child, job)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(error)
            }
        }
    }

    /// Resumes the threads of a suspended child. `std` keeps the main thread's handle to
    /// itself, so it is found in a snapshot of the system's threads.
    pub(super) fn resume(child: &Child) -> io::Result<()> {
        // SAFETY: a valid snapshot handle is owned by nothing else.
        let snapshot = unsafe {
            let handle = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if handle == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            OwnedHandle::from_raw_handle(handle)
        };
        // SAFETY: zero is a valid THREADENTRY32.
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut resumed = false;
        // SAFETY: the snapshot is open and `entry` carries its size.
        let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
        while more != 0 {
            if entry.th32OwnerProcessID == child.id() {
                // SAFETY: a plain call; a non-null handle is owned by nothing else.
                let thread = unsafe {
                    let handle = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    if handle.is_null() {
                        return Err(io::Error::last_os_error());
                    }
                    OwnedHandle::from_raw_handle(handle)
                };
                // SAFETY: the thread handle is open.
                if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                    return Err(io::Error::last_os_error());
                }
                resumed = true;
            }
            // SAFETY: as for `Thread32First`.
            more = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
        }
        if resumed {
            Ok(())
        } else {
            Err(io::Error::other("the suspended child has no thread"))
        }
    }

    pub(crate) struct Job(HANDLE);
    // Job handles are kernel-owned and the APIs used here are thread-safe.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    /// PLIC-31 (MI-11 N2): every live job handle, so the CLI pipe can tell whether a client
    /// process descends from a child Francois supervises (a session's agent). A job's members
    /// stay members — their descendants included — since no job here allows breakaway. The
    /// lock is held while a handle is queried and while it is closed, so a query never reads a
    /// closed handle.
    static LIVE: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    fn live() -> std::sync::MutexGuard<'static, Vec<usize>> {
        LIVE.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Is `process` (a handle with `PROCESS_QUERY_LIMITED_INFORMATION`) in any live job?
    /// `Err` when the system could not answer for one of them.
    pub(crate) fn in_any_job(process: HANDLE) -> io::Result<bool> {
        for &job in live().iter() {
            let mut member = 0;
            // SAFETY: `job` is live while the lock is held; `process` is the caller's handle.
            if unsafe { IsProcessInJob(process, job as HANDLE, &mut member) } == 0 {
                return Err(io::Error::last_os_error());
            }
            if member != 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `cmd` created suspended, put in a new job, then resumed: no instruction of the child runs
    /// outside the job. Killed when any step fails.
    pub(crate) fn spawn_in_job(cmd: &mut Command) -> io::Result<(Child, Job)> {
        let (mut child, job) = spawn_suspended(cmd)?;
        if let Err(error) = resume(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, job))
    }

    impl Job {
        /// A job around the process `pid` started elsewhere (a PTY child).
        pub fn attach_pid(pid: u32) -> io::Result<Self> {
            use windows_sys::Win32::System::Threading::{
                OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
            };
            // SAFETY: plain call; a null result is checked, the handle closed below.
            let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if process.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self::around(process);
            // SAFETY: `process` was opened above and is closed exactly once.
            unsafe { CloseHandle(process) };
            job
        }

        pub fn attach(child: &Child) -> io::Result<Self> {
            Self::around(child.as_raw_handle() as HANDLE)
        }

        fn around(process: HANDLE) -> io::Result<Self> {
            unsafe {
                let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if handle.is_null() {
                    return Err(io::Error::last_os_error());
                }
                live().push(handle as usize);
                let job = Self(handle);
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &limits as *const _ as *const _,
                    std::mem::size_of_val(&limits) as u32,
                ) == 0
                    || AssignProcessToJobObject(handle, process) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(job)
            }
        }
        pub fn terminate(&self) -> io::Result<()> {
            if unsafe { TerminateJobObject(self.0, 1) } == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            let mut live = live();
            live.retain(|h| *h != self.0 as usize);
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(all(test, windows))]
thread_local! {
    /// Run between creating a child and attaching its job (tests: a late attach).
    static BEFORE_ATTACH: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}
#[cfg(all(test, windows))]
fn before_attach() {
    if let Some(f) = BEFORE_ATTACH.with(|h| h.borrow_mut().take()) {
        f();
    }
}

/// A PTY child and the job around it ([`contain_pty_child`]).
struct ContainedPty {
    inner: Box<dyn portable_pty::Child + Send + Sync>,
    _job: PidJob,
}

impl std::fmt::Debug for ContainedPty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.fmt(f)
    }
}

impl portable_pty::ChildKiller for ContainedPty {
    fn kill(&mut self) -> io::Result<()> {
        self.inner.kill()
    }
    fn clone_killer(&self) -> Box<dyn portable_pty::ChildKiller + Send + Sync> {
        self.inner.clone_killer()
    }
}

impl portable_pty::Child for ContainedPty {
    fn try_wait(&mut self) -> io::Result<Option<portable_pty::ExitStatus>> {
        self.inner.try_wait()
    }
    fn wait(&mut self) -> io::Result<portable_pty::ExitStatus> {
        self.inner.wait()
    }
    fn process_id(&self) -> Option<u32> {
        self.inner.process_id()
    }
    #[cfg(windows)]
    fn as_raw_handle(&self) -> Option<std::os::windows::io::RawHandle> {
        self.inner.as_raw_handle()
    }
}

/// PLIC-31 (MI-11 M-c): a PTY child (an agent CLI) in a job of its own, so it — and whatever it
/// starts — counts as a supervised tree on the CLI pipe. The job lives as long as the returned
/// child; dropping it ends what is left of the tree. Not contained → killed and refused. The
/// PTY layer creates the process itself, so the job comes right after `spawn_command`: a short
/// window the suspended creation of [`CommandBuilder::start_in_job`] does not have (SECURITY.md).
pub(crate) fn contain_pty_child(
    mut child: Box<dyn portable_pty::Child + Send + Sync>,
) -> io::Result<Box<dyn portable_pty::Child + Send + Sync>> {
    let job = child
        .process_id()
        .ok_or_else(|| io::Error::other("no process id"))
        .and_then(contain_pid);
    match job {
        Ok(job) => Ok(Box::new(ContainedPty {
            inner: child,
            _job: job,
        })),
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error)
        }
    }
}

#[cfg(test)]
#[path = "supervision_containment_tests.rs"]
mod containment_tests;
#[cfg(test)]
#[path = "supervision_tests.rs"]
mod tests;
