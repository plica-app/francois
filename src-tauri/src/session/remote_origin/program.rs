//! PLIC-31 (MI-11 M3): **which program** a remote-origin launch runs — MI-6's *What MI-9 must
//! apply*: binaries by known absolute path, never a PATH lookup, never a `.cmd`/`.bat` shim, and
//! an identity the fingerprint covers so a tool that updated itself (or was swapped) between the
//! card and the launch is a refusal, not a surprise.
//!
//! * [`ProgramId`]: the path, the size, the modification time and the file's id (Windows: the
//!   volume serial and the file index; elsewhere the device and the inode).
//! * [`claude`] / [`git`]: the first **known install location** that holds a regular executable
//!   file — the native installer's `~/.local/bin/claude.exe`; Git for Windows under Program Files
//!   or the per-user Programs folder. `PATH` is never read.
//! * [`check_git_version`]: `git-v1` was proven with git 2.51.2 (`--attr-source`,
//!   `GIT_NO_LAZY_FETCH`); an older git is refused rather than trusted.
//! * [`verify`]: the file at a pinned path is still the one pinned.

use super::Refusal;
use crate::ipc::AppError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The git version `git-v1` was proven with (Hameau's launch matrix, PLIC-26). Older: refused.
pub(crate) const GIT_MIN_VERSION: (u32, u32, u32) = (2, 51, 2);

/// The Claude Code version the closed list (`neutralize::CLAUDE_SETTINGS`, `CLAUDE_TOOLS`) was
/// proven with. Older: refused — `blockReadsOutsideWorkingDirectories` is silently ignored before
/// 2.1.257, and the tools were inventoried on this one.
pub(crate) const CLAUDE_MIN_VERSION: (u32, u32, u32) = (2, 1, 357);

/// A file a launch depends on. Two reads of the same unchanged file are equal; a replaced,
/// rewritten or updated file is not.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProgramId {
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) modified_ms: u64,
    pub(crate) file_id: String,
}

impl ProgramId {
    pub(crate) fn path(&self) -> &str {
        &self.path
    }
}

/// The identity of the regular file at `path`. Refused: a relative path, a link, a folder, a
/// file that cannot be read, and — on Windows — anything but an `.exe` (a `.cmd`/`.bat` runs
/// through `cmd.exe`, which searches the current folder first).
pub(crate) fn identify(path: &Path) -> Result<ProgramId, AppError> {
    let refuse =
        |why: &str| Refusal::Unsupported.error(format!("{}: {why}", path.to_string_lossy()));
    if !path.is_absolute() {
        return Err(refuse("not an absolute path"));
    }
    if cfg!(windows)
        && !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(refuse("not an .exe"));
    }
    let meta = std::fs::symlink_metadata(path).map_err(|e| refuse(&e.to_string()))?;
    if !meta.file_type().is_file() {
        return Err(refuse("not a regular file"));
    }
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .ok_or_else(|| refuse("no modification time"))?;
    Ok(ProgramId {
        path: path.to_string_lossy().into_owned(),
        size: meta.len(),
        modified_ms,
        file_id: file_id(path).map_err(|e| refuse(&e))?,
    })
}

#[cfg(windows)]
fn file_id(path: &Path) -> Result<String, String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    // SAFETY: a zeroed BY_HANDLE_FILE_INFORMATION is a valid out-parameter, and the handle is
    // the open file's, alive for the call.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut info) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(format!(
        "{:08x}-{:08x}{:08x}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    ))
}

#[cfg(not(windows))]
fn file_id(path: &Path) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).map_err(|e| e.to_string())?;
    Ok(format!("{:x}-{:x}", m.dev(), m.ino()))
}

/// `pinned` is still the file at its path: refused `changed` otherwise (the tests' reading of
/// what [`pinned_claude`] enforces).
#[cfg(test)]
pub(crate) fn verify(pinned: &ProgramId) -> Result<(), AppError> {
    match identify(Path::new(&pinned.path)) {
        Ok(now) if now == *pinned => Ok(()),
        _ => Err(Refusal::Changed.error(format!(
            "{} is not the program the card showed",
            pinned.path
        ))),
    }
}

/// An absolute value of `var`, or nothing (a relative one is never a base).
fn abs(env: &dyn Fn(&str) -> Option<String>, var: &str) -> Option<PathBuf> {
    env(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Where Claude Code's native installer puts it. Pure over `env`.
pub(crate) fn claude_candidates(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let home = if cfg!(windows) {
        abs(env, "USERPROFILE")
    } else {
        abs(env, "HOME")
    };
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    home.map(|h| h.join(".local").join("bin").join(name))
        .into_iter()
        .collect()
}

/// Where git is installed: Git for Windows (machine-wide, then per-user); the system's own
/// elsewhere. Pure over `env`.
pub(crate) fn git_candidates(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        let roots = [
            abs(env, "ProgramW6432"),
            abs(env, "ProgramFiles"),
            abs(env, "LOCALAPPDATA").map(|l| l.join("Programs")),
        ];
        for r in roots.into_iter().flatten() {
            let p = r.join("Git").join("cmd").join("git.exe");
            if !out.contains(&p) {
                out.push(p);
            }
        }
    } else {
        for p in [
            "/usr/bin/git",
            "/usr/local/bin/git",
            "/opt/homebrew/bin/git",
        ] {
            out.push(PathBuf::from(p));
        }
    }
    out
}

/// PLIC-31 (MI-11 N9): Git for Windows' `<Git>\cmd\git.exe` is a **launcher**: it sets up the
/// environment and runs `<Git>\<arch>\bin\git.exe` (`mingw64`, `clangarm64` or `mingw32`).
/// That core program is pinned beside the launcher, in the plan, so a swap of either is a
/// `changed`. Not Windows: no launcher, `None`. A launcher outside a `cmd` folder, or with no
/// core beside it, is not the layout the launch was proven with: `unsupported`.
pub(crate) fn git_core(launcher: &ProgramId) -> Result<Option<ProgramId>, AppError> {
    if !cfg!(windows) {
        return Ok(None);
    }
    let refuse = || {
        Refusal::Unsupported.error(format!(
            "{} is not Git for Windows' launcher beside its core program",
            launcher.path
        ))
    };
    let path = Path::new(&launcher.path);
    let root = path
        .parent()
        .filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("cmd")))
        .and_then(Path::parent)
        .ok_or_else(refuse)?;
    ["mingw64", "clangarm64", "mingw32"]
        .iter()
        .find_map(|arch| identify(&root.join(arch).join("bin").join("git.exe")).ok())
        .map(Some)
        .ok_or_else(refuse)
}

/// The first candidate that is a regular executable file.
pub(crate) fn first_known(candidates: &[PathBuf]) -> Option<ProgramId> {
    candidates.iter().find_map(|c| identify(c).ok())
}

fn process_env(var: &str) -> Option<String> {
    std::env::var(var).ok()
}

/// Claude Code by its known install path. `unsupported` when it is not there.
pub(crate) fn claude() -> Result<ProgramId, AppError> {
    first_known(&claude_candidates(&process_env)).ok_or_else(|| {
        Refusal::Unsupported.error(
            "Claude Code's native install (~/.local/bin) was not found; a mission never runs a \
             program found on PATH",
        )
    })
}

/// git by its known install path. `unsupported` when it is not there.
pub(crate) fn git() -> Result<ProgramId, AppError> {
    first_known(&git_candidates(&process_env)).ok_or_else(|| {
        Refusal::Unsupported.error(
            "git was not found where Git for Windows installs it; a mission never runs a \
             program found on PATH",
        )
    })
}

/// The three leading numbers of a version (`2.1.357 (Claude Code)` → `(2, 1, 357)`).
fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut it = text.trim().split(|c: char| !c.is_ascii_digit());
    let mut next = || it.next()?.parse::<u32>().ok();
    Some((next()?, next()?, next()?))
}

/// `claude --version`'s text is at least [`CLAUDE_MIN_VERSION`]: the version, or `unsupported`.
pub(crate) fn check_claude_version(text: &str) -> Result<String, AppError> {
    let min = CLAUDE_MIN_VERSION;
    match parse_version(text) {
        Some(v) if v >= min => Ok(format!("{}.{}.{}", v.0, v.1, v.2)),
        _ => Err(Refusal::Unsupported.error(format!(
            "Claude Code {} is older than {}.{}.{}, the version a mission's tool list was proven \
             with: update it",
            text.trim(),
            min.0,
            min.1,
            min.2
        ))),
    }
}

/// `claude --version` of the pinned program, checked. Run from the temporary folder under the
/// remote environment: no repository around it, no self-update.
pub(crate) fn claude_version(tool: &ProgramId) -> Result<String, AppError> {
    let o = super::env::inherit(true, crate::process_util::spawn(tool.path()))
        .arg("--version")
        .current_dir(std::env::temp_dir())
        .envs(super::env::apply(Vec::new()))
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Refusal::Unsupported.error(format!("could not run Claude Code: {e}")))?;
    check_claude_version(&String::from_utf8_lossy(&o.stdout))
}

/// `git version 2.51.2.windows.1` → `(2, 51, 2)`.
pub(crate) fn parse_git_version(text: &str) -> Option<(u32, u32, u32)> {
    parse_version(text.trim().strip_prefix("git version ")?)
}

/// The claude a remote-origin session spawns: always the known install path — never PATH. A
/// pin naming another path (a record edited on disk) is refused, never followed. `strict` (the
/// launch, up to the session's first turn): only while the file is still the very one the card
/// showed. Afterwards the path alone is held, so Claude Code updating itself does not end a
/// session the person already accepted.
pub(crate) fn pinned_claude(pin: Option<&ProgramId>, strict: bool) -> Result<ProgramId, AppError> {
    let known = claude()?;
    match pin {
        None => Ok(known),
        Some(p) if *p == known || (!strict && p.path == known.path) => Ok(known),
        Some(p) => Err(Refusal::Changed.error(format!(
            "{} is not the Claude Code this session was started with",
            p.path
        ))),
    }
}

/// PLIC-31 (MI-11 N8): a remote-origin session runs claude **natively** — the only runtime the
/// pin (a Windows path) applies to and the launch was proven on. Any other runtime (`wsl`, a
/// record edited on disk) would spawn a claude found by another route, so it is refused.
pub(crate) fn require_native(runtime: &str) -> Result<(), AppError> {
    if runtime == "native" {
        Ok(())
    } else {
        Err(Refusal::Unsupported.error(format!(
            "a session of remote origin runs Claude Code natively only, not under `{runtime}`"
        )))
    }
}

/// The claude every spawn of a remote-origin session runs: [`require_native`], then
/// [`pinned_claude`].
pub(crate) fn remote_claude(
    pin: Option<&ProgramId>,
    strict: bool,
    runtime: &str,
) -> Result<ProgramId, AppError> {
    require_native(runtime)?;
    pinned_claude(pin, strict)
}

/// `git --version`'s text is at least [`GIT_MIN_VERSION`]: the version (`2.51.2`) or `unsupported`.
pub(crate) fn check_git_version(text: &str) -> Result<String, AppError> {
    match parse_git_version(text) {
        Some(v) if v >= GIT_MIN_VERSION => Ok(format!("{}.{}.{}", v.0, v.1, v.2)),
        _ => Err(Refusal::Unsupported.error(format!(
            "git {} is older than {}.{}.{}, the version the mission's git profile was proven with",
            text.trim(),
            GIT_MIN_VERSION.0,
            GIT_MIN_VERSION.1,
            GIT_MIN_VERSION.2
        ))),
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
