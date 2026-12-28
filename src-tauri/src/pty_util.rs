//! What every terminal of the core needs from its PTY, whichever domain opens it.

use std::io::Write;

/// The writer of `master`, whose drop types nothing. On Unix it is a plain copy of the descriptor:
/// the library's own writer types Enter and ⌃D when dropped, which would submit whatever was typed
/// and not sent. Windows' own types nothing.
pub(crate) fn writer_of(
    master: &(dyn portable_pty::MasterPty + Send),
) -> std::io::Result<Box<dyn Write + Send>> {
    #[cfg(unix)]
    {
        let fd = master
            .as_raw_fd()
            .ok_or_else(|| std::io::Error::other("no descriptor"))?;
        // SAFETY: `master` keeps `fd` open for the whole borrow; the clone is our own.
        let fd = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?;
        Ok(Box::new(std::fs::File::from(fd)))
    }
    #[cfg(not(unix))]
    master
        .take_writer()
        .map_err(|e| std::io::Error::other(e.to_string()))
}
