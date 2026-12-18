//! Windows CE-specific definitions.
//!
//! The target is in the `unix` family because the toolchain sysroot
//! provides a POSIX layer (fd table, pthread, BSD sockets) over coredll/ws2;
//! `std::os::unix` is therefore available and carries the portable POSIX
//! semantics. This module carries the native Windows CE semantics that
//! POSIX cannot express, mirroring `std::os::windows` where the meaning
//! is the same (UTF-16 strings, `HANDLE`/`SOCKET`, creation flags, file
//! share modes and attributes, `FILETIME` ticks, `GetLastError`).
//!
//! Where the two extension surfaces use the same trait name
//! (`OsStrExt`, `MetadataExt`, `CommandExt`, `OpenOptionsExt`), the
//! traits are distinct: import the one whose semantics you mean, and
//! qualify the other. The prelude below re-exports only the Windows CE
//! traits; it does not glob `std::os::unix::prelude`.
//!
//! Device-specific APIs do not belong here. They are exposed through
//! bindings generated locally from the user's own device image, which
//! compose with the raw types and traits in this module.

#![stable(feature = "raw_ext", since = "1.1.0")]

pub mod console;
pub mod ffi;
pub mod fs;
pub mod io;
pub mod net;
pub mod process;
#[stable(feature = "raw_ext", since = "1.1.0")]
pub mod raw;
pub mod sync;
#[stable(feature = "thread_extensions", since = "1.9.0")]
pub mod thread;
pub mod time;

/// A prelude for conveniently writing Windows CE-specific code.
///
/// Includes the Windows CE extension traits. Note the name collisions
/// with `std::os::unix::prelude` (`OsStrExt`, `MetadataExt`,
/// `CommandExt`, `OpenOptionsExt`, `PermissionsExt`, `FileExt`,
/// `ExitStatusExt`): glob-importing both preludes makes
/// those names ambiguous, which is deliberate — the semantics differ.
#[stable(feature = "rust1", since = "1.0.0")]
pub mod prelude {
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::ffi::{EncodeWide, OsStrExt, OsStringExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::fs::{FileExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::io::{
        AsHandle, AsRawHandle, AsRawSocket, AsSocket, BorrowedHandle, BorrowedSocket,
        FromRawHandle, FromRawSocket, IntoRawHandle, IntoRawSocket, OwnedHandle, OwnedSocket,
        RawHandle, RawSocket, StdioExt,
    };
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::process::{CommandExt, ExitStatusExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::time::SystemTimeExt;
}
