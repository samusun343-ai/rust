//! Windows CE-specific raw type definitions.

use crate::ffi::c_void;

/// A raw Windows CE handle, as used by coredll APIs.
///
/// This is the same type as `std::os::windows::raw::HANDLE`. It is *not*
/// interchangeable with a POSIX file descriptor: descriptors are indices
/// into the sysroot POSIX layer's fd table, and only some of them are
/// backed by a native handle at all. Use
/// `AsRawHandle` (in `std::os::wince::io`) to obtain the handle behind a
/// descriptor-backed object, and expect `null` for synthetic descriptors
/// (directories, `/dev/null`, stdio without a console, pipe proxies).
#[stable(feature = "raw_ext", since = "1.1.0")]
pub type HANDLE = *mut c_void;

/// A raw Winsock socket, as used by ws2 APIs.
///
/// This is the same type as `std::os::windows::raw::SOCKET` on 32-bit
/// targets. It is *not* interchangeable with a POSIX file descriptor;
/// use `AsRawSocket` (in `std::os::wince::io`) to obtain the socket
/// behind a descriptor-backed object.
#[stable(feature = "raw_ext", since = "1.1.0")]
pub type SOCKET = u32;

#[stable(feature = "raw_ext", since = "1.1.0")]
pub use libc::{blkcnt_t, blksize_t, dev_t, ino_t, mode_t, nlink_t, off_t, pthread_t, time_t};
