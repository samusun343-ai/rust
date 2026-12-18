//! Windows CE-specific extensions to primitives in the
//! [`std::process`] module.
//!
//! Process creation uses an alternative specification: there is no
//! `fork`, so `Command` is built on `posix_spawn` (which the sysroot
//! implements over native process creation), and the native
//! creation options are exposed through `CommandExt` instead of
//! being squeezed into POSIX-shaped options. The unix-shaped spawn
//! options are handled as follows, with no silent no-ops:
//!
//! * `uid`/`gid`/`groups` (unix trait): classification
//!   **Conditional**. There is one identity; requesting it spawns
//!   normally, requesting any other is a permission error.
//! * `chroot` (unix trait): classification **Emulated**, a
//!   per-process root prefix in the POSIX layer for the child.
//! * `pre_exec` (unix trait): refused at spawn, because a closure
//!   cannot run in the child without `fork` and running it in the
//!   parent under that name would be a different, dangerous
//!   meaning. The alternative is [`CommandExt::pre_spawn`]
//!   (parent-side setup, documented as such) plus the spawn
//!   attributes for child state.
//!
//! [`std::process`]: crate::process

#![stable(feature = "rust1", since = "1.0.0")]

use super::ffi::OsStringExt as _;
use super::io::{
    AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle, adopt_handle, base,
    detach_handle, fd_to_handle,
};
use crate::ffi::{OsStr, OsString};
use crate::io;
use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use crate::process;
use crate::sys::{AsInner, AsInnerMut, FromInner};

/// Windows CE-specific extensions to [`process::Command`].
///
/// This is the analogue of `std::os::windows::process::CommandExt`.
/// Every option is validated by the spawn layer: unknown or
/// unhonorable values make `spawn` fail with an error rather than
/// being silently dropped.
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub impl(self) trait CommandExt {
    /// Sets native process-creation flags, passed through to the
    /// sysroot spawn layer and from there to native process creation.
    ///
    /// Classification: **Native**. The flag values are the native
    /// `CREATE_*` constants; `std` does not define them (take them
    /// from locally generated bindings). Flags are OR-accumulated
    /// across calls, matching the desktop Windows behavior. The
    /// spawn layer validates them: unknown or unsupported bits make
    /// `spawn` fail with an error rather than being silently
    /// dropped. In particular, do not assume every desktop flag
    /// exists on Windows CE.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command;

    /// Sets the `SW_*` show-window value for the child's first
    /// window (`STARTUPINFO.wShowWindow` with `STARTF_USESHOWWINDOW`).
    ///
    /// Classification: **Native**. `std` does not define the `SW_*`
    /// constants; take them from locally generated bindings. Values
    /// outside the native range make `spawn` fail. A child that
    /// never creates a window simply never observes the value, as
    /// on desktop Windows.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn show_window(&mut self, cmd_show: u16) -> &mut process::Command;

    /// Sets the desktop the child starts on
    /// (`STARTUPINFO.lpDesktop`).
    ///
    /// Classification: **Conditional**. This target has a single
    /// desktop: naming it spawns normally, naming any other desktop
    /// makes `spawn` fail with an error rather than silently
    /// starting the child on the one desktop that exists. The name
    /// is the native desktop name as a string; `std` does not
    /// define it.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn desktop(&mut self, desktop: impl AsRef<OsStr>) -> &mut process::Command;

    /// Appends an argument without quoting it when the native
    /// command line is built, mirroring the desktop `raw_arg`.
    ///
    /// Classification: **Native** (command-line construction in the
    /// spawn layer). The argument is placed on the command line
    /// verbatim: the caller is responsible for any quoting or
    /// escaping the child's command-line parser expects, and for
    /// the argument not containing a NUL. Ordinary
    /// [`Command::arg`](process::Command::arg) arguments around it
    /// are quoted normally.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn raw_arg(&mut self, arg: impl AsRef<OsStr>) -> &mut process::Command;

    /// Appends an argument that is always quoted when the native
    /// command line is built, even if it contains no spaces or
    /// quotes, mirroring the desktop `force_quotes`.
    ///
    /// Classification: **Native** (command-line construction in the
    /// spawn layer). This matters for children whose command-line
    /// parser distinguishes quoted from unquoted arguments.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn force_quotes(&mut self, arg: impl AsRef<OsStr>) -> &mut process::Command;

    /// Requests asynchronous (overlapped) pipes for the child's
    /// piped stdio, mirroring the desktop `async_pipes`.
    ///
    /// Classification: **Partial**. The capability the desktop
    /// option provides — parent pipe ends that can be waited on
    /// without blocking a thread in a read — is provided here by
    /// making the parent ends nonblocking (and therefore pollable):
    /// reads and writes on `ChildStdout`/`ChildStderr`/`ChildStdin`
    /// may return [`WouldBlock`](io::ErrorKind::WouldBlock), which
    /// the caller must handle. The child ends are ordinary blocking
    /// descriptors, as on desktop Windows. Only pipes created by
    /// `Stdio::piped()` are affected; inherited or redirected stdio
    /// is unchanged. `Command::output`/`wait_with_output` handle
    /// either form.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn async_pipes(&mut self, enabled: bool) -> &mut process::Command;

    /// Sets the child's environment from a raw UTF-16 environment
    /// block, in the native `CreateProcess` form: `KEY=value`
    /// entries, each NUL-terminated, ended by an empty entry.
    ///
    /// Classification: **Native** in form, **Emulated** in
    /// transport (the block is parsed and handed to the spawn layer
    /// as the child's environment). The block is the child's whole
    /// environment, not a delta: combining it with
    /// [`Command::env`](process::Command::env),
    /// [`env_remove`](process::Command::env_remove), or
    /// [`env_clear`](process::Command::env_clear) makes `spawn`
    /// fail rather than merging two specifications. A malformed
    /// block (an entry without `=`, an empty key, unpaired
    /// surrogates) likewise fails at spawn. Entries after the
    /// terminating empty entry are ignored, as the native form
    /// defines. See [`current_env_block`] for the current process's
    /// environment in this form.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn env_block(&mut self, block: &[u16]) -> &mut process::Command;

    /// Schedules a closure to run in the *parent* process
    /// immediately before spawning, once per `spawn` call.
    ///
    /// Classification: **Partial** — this is the alternative
    /// specification for the unix `pre_exec`, which cannot run code
    /// in the child without `fork`. The closure runs with parent
    /// semantics, before the child's pipes are created, so it can
    /// prepare files, directories, or named objects the child will
    /// use; it cannot change the `Command` being spawned, and
    /// anything it mutates in this process stays mutated. Returning
    /// an error aborts the spawn with that error. The closure also
    /// runs when the spawn then fails for another reason. Child
    /// state itself (working directory, environment, stdio,
    /// identity, root prefix, creation flags) is set through the
    /// `Command` options, not through this hook.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn pre_spawn<F>(&mut self, f: F) -> &mut process::Command
    where
        F: FnMut() -> io::Result<()> + Send + Sync + 'static;
}

#[stable(feature = "windows_process_extensions", since = "1.16.0")]
impl CommandExt for process::Command {
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command {
        self.as_inner_mut().creation_flags(flags);
        self
    }

    fn show_window(&mut self, cmd_show: u16) -> &mut process::Command {
        self.as_inner_mut().show_window(cmd_show);
        self
    }

    fn desktop(&mut self, desktop: impl AsRef<OsStr>) -> &mut process::Command {
        self.as_inner_mut().desktop(desktop.as_ref());
        self
    }

    fn raw_arg(&mut self, arg: impl AsRef<OsStr>) -> &mut process::Command {
        self.as_inner_mut().raw_arg(arg.as_ref());
        self
    }

    fn force_quotes(&mut self, arg: impl AsRef<OsStr>) -> &mut process::Command {
        self.as_inner_mut().force_quotes_arg(arg.as_ref());
        self
    }

    fn async_pipes(&mut self, enabled: bool) -> &mut process::Command {
        self.as_inner_mut().async_pipes(enabled);
        self
    }

    fn env_block(&mut self, block: &[u16]) -> &mut process::Command {
        self.as_inner_mut().env_block(block);
        self
    }

    fn pre_spawn<F>(&mut self, f: F) -> &mut process::Command
    where
        F: FnMut() -> io::Result<()> + Send + Sync + 'static,
    {
        self.as_inner_mut().pre_spawn(Box::new(f));
        self
    }
}

/// Windows CE-specific extensions to [`process::ExitStatus`].
///
/// Classification: **Native**. The portable
/// [`ExitStatus::code`](process::ExitStatus::code) is the POSIX
/// layer's 8-bit exit byte; the native exit code is the full
/// 32-bit value the child exited with, captured at wait time. The
/// two are not interchangeable: a child exiting with code 300 has
/// `code() == Some(44)` and `native_code() == Some(300)`, and a
/// nonzero native code whose low byte is 0 is reported by the
/// POSIX layer as exit byte 0xff so that zero/nonzero is never
/// lost (`success()` stays honest).
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub impl(self) trait ExitStatusExt {
    /// The full native exit code, if this status came from waiting
    /// on a child and the spawn layer held the code. `None` for a
    /// status built from a raw wait status, and for a child
    /// terminated by a signal with no native termination code. The
    /// truncated exit byte is never presented as the native code.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn native_code(&self) -> Option<u32>;

    /// Creates an `ExitStatus` from a native exit code, retaining
    /// the full code for [`native_code`](ExitStatusExt::native_code)
    /// and encoding the wait status the way the POSIX layer reports
    /// it (low byte, with a nonzero code whose low byte is 0
    /// reported as 0xff).
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn from_native_code(code: u32) -> Self;
}

#[stable(feature = "windows_process_extensions", since = "1.16.0")]
impl ExitStatusExt for process::ExitStatus {
    fn native_code(&self) -> Option<u32> {
        self.as_inner().native_code()
    }

    fn from_native_code(code: u32) -> process::ExitStatus {
        process::ExitStatus::from_inner(crate::sys::process::ExitStatus::from_native_code(code))
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::Child {
    /// The borrowed native process handle behind this child, or null
    /// if the spawn layer no longer holds one (for example after the
    /// child was reaped through another path).
    ///
    /// Classification: **Native**. The handle is owned by the spawn
    /// layer until the child is waited on; do not close it, and do
    /// not use it after `wait`/`try_wait` reports exit. To take
    /// ownership instead, use `IntoRawHandle`, which transfers wait
    /// responsibility with the handle.
    fn as_raw_handle(&self) -> RawHandle {
        unsafe { base::__wince_pid_to_handle(self.id() as crate::ffi::c_int) }
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for process::Child {
    /// Consumes the child, transferring ownership of its native
    /// process handle — and wait responsibility — to the caller.
    ///
    /// Classification: **Native**. The spawn layer removes its
    /// registry entry: it will not reap the child, and the native
    /// exit code will no longer be available through `ExitStatus`.
    /// The caller must wait on the handle (for example
    /// `WaitForSingleObject` through generated bindings, then
    /// `GetExitCodeProcess`) and close it. Child pipes still
    /// attached to the `Child` are closed; take them out first
    /// (`child.stdout.take()` and friends) to keep them.
    ///
    /// # Panics
    ///
    /// Panics if the spawn layer holds no process handle for this
    /// child (check `as_raw_handle()` for null first). On panic the
    /// child is dropped normally.
    fn into_raw_handle(self) -> RawHandle {
        let handle = unsafe { base::__wince_pid_detach_handle(self.id() as crate::ffi::c_int) };
        assert!(
            !handle.is_null(),
            "spawn layer holds no process handle for this child; \
             check as_raw_handle() for null before into_raw_handle()"
        );
        // Close any pipes still attached; wait responsibility has
        // already transferred with the handle above.
        drop(self);
        handle
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<process::Child> for OwnedHandle {
    /// Transfers the child's process handle and wait responsibility;
    /// see `IntoRawHandle for Child`.
    fn from(child: process::Child) -> OwnedHandle {
        unsafe { OwnedHandle::from_raw_handle(child.into_raw_handle()) }
    }
}

macro_rules! impl_handle_for_child_pipe {
    ($($t:ty),+ $(,)?) => {$(
        #[stable(feature = "process_extensions", since = "1.2.0")]
        impl AsRawHandle for $t {
            fn as_raw_handle(&self) -> RawHandle {
                fd_to_handle(self.as_raw_fd())
            }
        }

        #[stable(feature = "into_raw_os", since = "1.4.0")]
        impl IntoRawHandle for $t {
            fn into_raw_handle(self) -> RawHandle {
                let handle = detach_handle(self.as_raw_fd());
                let _ = crate::mem::ManuallyDrop::new(self).as_raw_fd();
                handle
            }
        }

        #[stable(feature = "child_stream_from_fd", since = "1.74.0")]
        impl From<OwnedHandle> for $t {
            fn from(handle: OwnedHandle) -> $t {
                unsafe { <$t>::from(OwnedFd::from_raw_fd(adopt_handle(handle.into_raw_handle()))) }
            }
        }
    )+};
}

impl_handle_for_child_pipe! {
    process::ChildStdin,
    process::ChildStdout,
    process::ChildStderr,
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl FromRawHandle for process::Stdio {
    unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        // Adopt into the fd table first; `Stdio` then owns the
        // descriptor, and closing it (after spawn, or on drop of an
        // unused `Stdio`) closes the handle.
        let fd = adopt_handle(handle);
        unsafe { process::Stdio::from_raw_fd(fd) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedHandle> for process::Stdio {
    fn from(handle: OwnedHandle) -> process::Stdio {
        unsafe { process::Stdio::from_raw_handle(handle.into_raw_handle()) }
    }
}

/// The current process's raw command line, as UTF-16 code units
/// without a terminating NUL: the quoted module path, followed by
/// the native argument string.
///
/// Classification: **Native**, with **Emulated** corrections,
/// both applied by the sysroot (which owns the spawn token format
/// and the CE command-line convention): on Windows CE the native
/// `GetCommandLineW` string carries the arguments only — process
/// creation takes the program name separately — so it is empty
/// for a process started with no arguments, and the module path
/// `std::env::args` reports as `argv[0]` is prepended here,
/// quoted when it contains a space. The spawn layer's descriptor
/// tokens are likewise removed from the argument string, so the
/// result is the command line the parent actually specified —
/// the same arguments `std::env::args` reports, in native form,
/// including any `raw_arg`/`force_quotes` quoting the parent
/// requested. A custom `arg0` the parent may have set is not
/// recoverable from the native command line and is not reported;
/// `argv[0]` is the module path, as in `std::env::args`. The
/// result is never empty.
///
/// # Panics
///
/// Panics if the command line cannot be obtained from the system.
/// An empty string is never returned as if it were the command
/// line.
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub fn raw_command_line() -> Vec<u16> {
    unsafe extern "C" {
        // Sysroot base contract: writes this process's full
        // command line (quoted module path plus the native
        // arguments, descriptor tokens removed), NUL-terminated,
        // and returns the length in code units including the NUL.
        // With `out` null or `capacity` too small, writes nothing
        // and returns the required capacity. Returns 0 when the
        // command line cannot be obtained.
        fn __wince_current_command_line(out: *mut u16, capacity: usize) -> usize;
    }
    unsafe {
        let required = __wince_current_command_line(crate::ptr::null_mut(), 0);
        assert!(required > 1, "could not obtain the process command line");
        let mut buf = vec![0u16; required];
        let written = __wince_current_command_line(buf.as_mut_ptr(), buf.len());
        // `written` includes the terminating NUL and cannot differ
        // from the first call for the same immutable command line;
        // anything else means the value could not be obtained, and
        // an empty or truncated string must not pass as it.
        assert!(
            written == required && buf[required - 1] == 0,
            "could not obtain the process command line"
        );
        buf.truncate(required - 1);
        buf
    }
}

/// The current process's raw native command line as an `OsString`.
/// See [`raw_command_line`] for what is and is not included.
///
/// Classification: **Native** with the same corrections;
/// unpaired surrogates become U+FFFD, as in
/// `OsStringExt::from_wide`. Panics under the same condition as
/// [`raw_command_line`].
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub fn command_line() -> OsString {
    OsString::from_wide(&raw_command_line())
}

/// The current process's environment as a raw UTF-16 environment
/// block: `KEY=value` entries, each NUL-terminated, ended by an
/// empty entry. Suitable for [`CommandExt::env_block`] (after any
/// editing the caller wants) and for native `CreateProcess` calls
/// through generated bindings.
///
/// Classification: **Emulated** (built from the POSIX layer's
/// environment, which is the environment `std::env` reports; there
/// is no second native environment to disagree with it). Entry
/// order is unspecified. An empty environment is a single empty
/// entry.
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub fn current_env_block() -> Vec<u16> {
    let mut block = Vec::new();
    for (key, value) in crate::env::vars_os() {
        let mut entry = key;
        entry.push("=");
        entry.push(&value);
        block.extend(super::ffi::OsStrExt::encode_wide(entry.as_os_str()));
        block.push(0);
    }
    block.push(0);
    block
}
