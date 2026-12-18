//! The virtual console.
//!
//! Classification: **Emulated**. This target has no native console
//! behind stdio by default; the sysroot provides a virtual console
//! that a process can attach to, after which the std slots are
//! backed by it. Attachment is the switch that portable
//! `IsTerminal` observes: while the virtual console is attached
//! and a std slot has not been redirected elsewhere (see
//! `super::io::StdioExt::set_std_handle`), `io::stdin().is_terminal()`
//! and friends report `true` and terminal behavior (line-buffered
//! stdout, console input editing in the sysroot) applies; while
//! detached, or after redirection to a file or pipe, they report
//! `false`. There is one predicate behind both: the sysroot's
//! `isatty` and [`is_terminal_fd`] here consult the same attachment
//! and redirection state, so the portable trait and this module
//! cannot disagree.
//!
//! Mode flags are the native console mode bits (`ENABLE_*`);
//! `std` does not define them (take them from locally generated
//! bindings). The sysroot validates them: unknown bits are an
//! error, never dropped.

#![stable(feature = "rust1", since = "1.0.0")]

use super::ffi::{OsStrExt as _, OsStringExt as _};
use super::io::RawHandle;
use crate::ffi::{OsStr, OsString, c_int};
use crate::io;
use crate::os::fd::{AsRawFd, BorrowedFd};

// Sysroot base contracts for the virtual console. All return 0 or
// -1 with `errno` set, except the predicates, which return 1/0.
// Attaching when already attached, and detaching when detached,
// are errors rather than no-ops, so state confusion is visible.
// Title get follows the two-call shape: with a null buffer it
// returns the required length in code units including the NUL
// (or -1 on error); with a buffer it writes the NUL-terminated
// title and returns its length including the NUL.
unsafe extern "C" {
    fn __wince_console_attach() -> c_int;
    fn __wince_console_detach() -> c_int;
    fn __wince_console_is_attached() -> c_int;
    fn __wince_console_size(columns: *mut u16, rows: *mut u16) -> c_int;
    fn __wince_console_set_size(columns: u16, rows: u16) -> c_int;
    fn __wince_console_title(buf: *mut u16, capacity: usize) -> c_int;
    fn __wince_console_set_title(title: *const u16) -> c_int;
    fn __wince_console_mode(which: c_int, mode: *mut u32) -> c_int;
    fn __wince_console_set_mode(which: c_int, mode: u32) -> c_int;
    fn __wince_console_handle(which: c_int) -> RawHandle;
    fn __wince_fd_is_terminal(fd: c_int) -> c_int;
}

fn check_rc(rc: c_int) -> io::Result<()> {
    if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Attaches this process to the virtual console, backing the std
/// slots that have not been redirected elsewhere with it.
///
/// Classification: **Emulated**. After attachment, portable
/// `IsTerminal` reports `true` for the console-backed std slots.
/// Attaching when already attached is an error. Children spawned
/// afterwards inherit the attachment unless their stdio is
/// redirected.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn attach() -> io::Result<()> {
    check_rc(unsafe { __wince_console_attach() })
}

/// Detaches this process from the virtual console. The std slots
/// that were console-backed become the null device; redirected
/// slots are unaffected. Portable `IsTerminal` reports `false`
/// for the detached slots afterwards. Detaching when not attached
/// is an error.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn detach() -> io::Result<()> {
    check_rc(unsafe { __wince_console_detach() })
}

/// Whether this process is currently attached to the virtual
/// console.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn is_attached() -> bool {
    unsafe { __wince_console_is_attached() != 0 }
}

/// The virtual console size in character cells, `(columns, rows)`,
/// or `None` when no console is attached.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn size() -> io::Result<Option<(u16, u16)>> {
    if !is_attached() {
        return Ok(None);
    }
    let mut columns = 0u16;
    let mut rows = 0u16;
    check_rc(unsafe { __wince_console_size(&mut columns, &mut rows) })?;
    Ok(Some((columns, rows)))
}

/// Sets the virtual console size in character cells. Zero in
/// either dimension is an error, as is setting the size while
/// detached.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn set_size(columns: u16, rows: u16) -> io::Result<()> {
    if columns == 0 || rows == 0 {
        return Err(io::const_error!(
            io::ErrorKind::InvalidInput,
            "console size must be non-zero in both dimensions",
        ));
    }
    check_rc(unsafe { __wince_console_set_size(columns, rows) })
}

/// The virtual console title, or `None` when no console is
/// attached.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn title() -> io::Result<Option<OsString>> {
    if !is_attached() {
        return Ok(None);
    }
    let required = unsafe { __wince_console_title(crate::ptr::null_mut(), 0) };
    if required < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buf = vec![0u16; required as usize];
    let written = unsafe { __wince_console_title(buf.as_mut_ptr(), buf.len()) };
    if written < 0 {
        return Err(io::Error::last_os_error());
    }
    buf.truncate((written as usize).min(buf.len()).saturating_sub(1));
    Ok(Some(OsString::from_wide(&buf)))
}

/// Sets the virtual console title. A title containing a NUL is an
/// error rather than a silently truncated title.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn set_title(title: &OsStr) -> io::Result<()> {
    let mut wide: Vec<u16> = title.encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::const_error!(
            io::ErrorKind::InvalidInput,
            "console title must not contain a nul",
        ));
    }
    wide.push(0);
    check_rc(unsafe { __wince_console_set_title(wide.as_ptr()) })
}

/// Which console stream a mode or handle query applies to.
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsoleStream {
    /// Standard input.
    Input,
    /// Standard output.
    Output,
    /// Standard error.
    Error,
}

impl ConsoleStream {
    fn which(self) -> c_int {
        match self {
            ConsoleStream::Input => 0,
            ConsoleStream::Output => 1,
            ConsoleStream::Error => 2,
        }
    }
}

/// The console mode flags (`ENABLE_*`) for a stream. An error when
/// no console is attached.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn mode(stream: ConsoleStream) -> io::Result<u32> {
    let mut mode = 0u32;
    check_rc(unsafe { __wince_console_mode(stream.which(), &mut mode) })?;
    Ok(mode)
}

/// Sets the console mode flags (`ENABLE_*`) for a stream. Unknown
/// bits are an error, never dropped.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn set_mode(stream: ConsoleStream, mode: u32) -> io::Result<()> {
    check_rc(unsafe { __wince_console_set_mode(stream.which(), mode) })
}

/// The native handle behind a console stream, or null when no
/// console is attached or that std slot is redirected elsewhere.
///
/// Classification: **Emulated**. The handle is borrowed from the
/// console/std slot: do not close it, and do not use it after
/// [`detach`] or after the corresponding std slot is replaced
/// through `StdioExt::set_std_handle`. It is returned raw, rather
/// than as a `BorrowedHandle` with an invented lifetime, because
/// attachment state is process-global and no Rust value owns it.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn handle(stream: ConsoleStream) -> RawHandle {
    unsafe { __wince_console_handle(stream.which()) }
}

/// Whether a descriptor is a terminal: backed by the attached
/// virtual console and not redirected elsewhere.
///
/// Classification: **Emulated**. This is the same predicate the
/// sysroot's `isatty` reports, and therefore the same answer
/// portable `IsTerminal` gives for the corresponding object; it is
/// exposed here for descriptors that have no portable object (for
/// example one received as ancillary data).
#[stable(feature = "rust1", since = "1.0.0")]
pub fn is_terminal_fd(fd: BorrowedFd<'_>) -> bool {
    unsafe { __wince_fd_is_terminal(fd.as_raw_fd()) != 0 }
}

/// Whether standard input is currently a terminal. Equivalent to
/// `io::stdin().is_terminal()`; see the module documentation for
/// the attachment/redirection rules.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn stdin_is_terminal() -> bool {
    unsafe { __wince_fd_is_terminal(0) != 0 }
}

/// Whether standard output is currently a terminal. Equivalent to
/// `io::stdout().is_terminal()`.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn stdout_is_terminal() -> bool {
    unsafe { __wince_fd_is_terminal(1) != 0 }
}

/// Whether standard error is currently a terminal. Equivalent to
/// `io::stderr().is_terminal()`.
///
/// Classification: **Emulated**.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn stderr_is_terminal() -> bool {
    unsafe { __wince_fd_is_terminal(2) != 0 }
}
