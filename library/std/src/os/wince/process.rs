//! Windows CE-specific extensions to primitives in the
//! [`std::process`] module.
//!
//! Process creation uses an alternative specification: there is no
//! `fork`, so `Command` is built on `posix_spawn` (which the sysroot
//! implements over native process creation), and the native
//! creation flags are exposed through `CommandExt` instead of being
//! squeezed into a POSIX-shaped option. See the toolchain contract
//! for the alternatives planned for the remaining spawn options.
//!
//! [`std::process`]: crate::process

#![stable(feature = "rust1", since = "1.0.0")]

use super::io::{
    AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle, adopt_handle, base,
    detach_handle, fd_to_handle,
};
use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use crate::process;
use crate::sys::AsInnerMut;

/// Windows CE-specific extensions to [`process::Command`].
///
/// This is the analogue of `std::os::windows::process::CommandExt`,
/// reduced to the part that has a native meaning here. The desktop
/// options are not provided yet rather than accepted-and-ignored:
/// the planned alternatives are spawn-layer contracts for a
/// show-window value, a validated desktop name (single desktop),
/// and a raw command-line / quoting override, since quoting is
/// currently done by the sysroot spawn implementation alone.
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub impl(self) trait CommandExt {
    /// Sets native process-creation flags, passed through to the
    /// sysroot spawn layer and from there to native process creation.
    ///
    /// The flag values are the native `CREATE_*` constants; `std`
    /// does not define them (take them from locally generated
    /// bindings). Flags are OR-accumulated across calls, matching the
    /// desktop Windows behavior. The spawn layer validates them:
    /// unknown or unsupported bits make `spawn` fail with an error
    /// rather than being silently dropped. In particular, do not
    /// assume every desktop flag exists on Windows CE.
    ///
    /// Setting creation flags requires the `posix_spawn` path. If
    /// other `Command` options force the fork path —
    /// `uid`/`gid`/`groups`/`chroot`/`pre_exec`, or a `PATH` lookup
    /// combined with a modified environment — `spawn` currently
    /// returns `Unsupported`; spawn-attribute alternatives for
    /// those options are the planned route, not a final state.
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command;
}

#[stable(feature = "windows_process_extensions", since = "1.16.0")]
impl CommandExt for process::Command {
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command {
        self.as_inner_mut().creation_flags(flags);
        self
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::Child {
    /// The borrowed native process handle behind this child, or null
    /// if the spawn layer no longer holds one (for example after the
    /// child was reaped through another path).
    ///
    /// The handle is owned by the spawn layer until the child is
    /// waited on; do not close it, and do not use it after
    /// `wait`/`try_wait` reports exit. `IntoRawHandle` for `Child`
    /// is not provided yet: the planned alternative is a spawn-layer
    /// detach contract that transfers the process handle together
    /// with wait responsibility, instead of orphaning the child
    /// registry entry. Until then, borrow here and `wait` normally.
    fn as_raw_handle(&self) -> RawHandle {
        unsafe { base::__wince_pid_to_handle(self.id() as crate::ffi::c_int) }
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
