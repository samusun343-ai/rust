//! Windows CE-specific extensions to general I/O primitives.
//!
//! This module mirrors `std::os::windows::io`: raw, borrowed, and owned
//! `HANDLE`s and `SOCKET`s, with the same trait names and ownership
//! meanings. The one semantic difference is forced by the platform
//! shape and is stated wherever it applies:
//!
//! Portable objects (`File`, stdio, child pipes, sockets) are POSIX
//! file descriptors first. A descriptor is an index into the sysroot
//! POSIX layer's fd table; only some descriptors are backed by a native
//! handle or socket. Directories are path-backed, `/dev/null` and
//! friends are synthetic, stdio has no console behind it, and child
//! pipes may be loopback proxies. For those, `as_raw_handle()` returns
//! null and `as_raw_socket()` returns `INVALID_SOCKET` (`!0`), rather
//! than inventing a handle. Check for null before handing the value to
//! a native API.
//!
//! The fd <-> handle/socket mapping itself is sysroot-internal
//! knowledge, so it is a base contract (the `__wince_*` functions
//! below), not something `std` reconstructs by calling coredll
//! directly. `CloseHandle`, `GetLastError`, and `SetLastError` are the
//! exceptions: they operate on a handle/value the caller already owns,
//! and the sysroot import library provides them by name.

#![stable(feature = "rust1", since = "1.0.0")]

use super::raw::{HANDLE, SOCKET};
use crate::ffi::c_void;
use crate::fmt;
use crate::io;
use crate::marker::PhantomData;
use crate::mem::ManuallyDrop;
use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

/// A raw Windows CE handle. See [`super::raw::HANDLE`].
#[stable(feature = "rust1", since = "1.0.0")]
pub type RawHandle = HANDLE;

/// A raw Winsock socket. See [`super::raw::SOCKET`].
#[stable(feature = "rust1", since = "1.0.0")]
pub type RawSocket = SOCKET;

/// The `INVALID_SOCKET` value returned when a descriptor has no socket
/// behind it.
#[stable(feature = "rust1", since = "1.0.0")]
pub const INVALID_SOCKET: RawSocket = !0;

// Sysroot base contract: fd table <-> native object mapping.
//
// * `__wince_fd_to_handle` / `__wince_fd_to_socket`: borrowed lookup.
//   Returns null / `INVALID_SOCKET` when the descriptor is synthetic
//   (directory, `/dev/null`, stdio, pipe proxy, socket-as-handle and
//   vice versa) or invalid. The caller must not close the result, and
//   must not use it after the descriptor is closed.
// * `__wince_fd_detach_handle` / `__wince_fd_detach_socket`: like the
//   lookup, but on success the fd table entry is removed *without*
//   closing the native object, transferring ownership to the caller.
//   On failure (null / `INVALID_SOCKET`) the descriptor is untouched.
// * `__wince_handle_to_fd` / `__wince_socket_to_fd`: adopt a native
//   object into the fd table. On success (fd >= 0) ownership moves to
//   the descriptor: closing the fd closes the object. On failure
//   (-1, `errno` set) ownership stays with the caller.
// * `__wince_pid_to_handle`: borrowed process handle for a synthetic
//   pid handed out by the spawn layer, or null if the pid is unknown
//   or the child has been reaped. Must not be closed by the caller;
//   the spawn layer owns it until `waitpid` reaps the child.
// * `__wince_pthread_to_handle`: borrowed thread handle for a
//   `pthread_t` created through the pthread layer, or null for the
//   main thread / foreign threads. Must not be closed by the caller.
// * `__wince_duplicate_handle`: duplicates a native handle within
//   this process, returning a new owned handle, or null with `errno`
//   set. The duplicate refers to the same kernel object with the
//   same access rights; closing either does not close the other.
// * `__wince_pid_detach_handle` / `__wince_pthread_detach_handle`:
//   like the borrowed lookups, but ownership of the native handle
//   (and, for a child, wait responsibility; for a thread, the join
//   registration) transfers to the caller and the registry entry is
//   removed. Null on failure, registry untouched.
// * `__wince_std_handle` / `__wince_set_std_handle`: borrowed native
//   std handle for slot 0/1/2 (null when detached/synthetic), and
//   replacement of a slot by a duplicate of the given handle (null
//   detaches to the null device). The fd table slot and the native
//   std handle are updated together, so portable stdio, `isatty`,
//   and native code observe the same object. Returns 0, or -1 with
//   `errno` set; on failure the slot is unchanged.
// * `__wince_native_error_to_errno`: maps a native `GetLastError` /
//   Winsock error code to the POSIX layer's `errno` value for the
//   same condition, or 0 when there is no honest mapping. This is
//   the single place that mapping lives; `std` does not keep a
//   second table that could disagree with the POSIX layer.
// * `__wince_ws2_get_last_error`: the calling thread's Winsock error
//   code (`WSAGetLastError`), kept separate from both `errno` and
//   `GetLastError`.
pub(crate) mod base {
    use super::{HANDLE, SOCKET};
    use crate::ffi::c_int;

    unsafe extern "C" {
        pub fn __wince_fd_to_handle(fd: c_int) -> HANDLE;
        pub fn __wince_fd_detach_handle(fd: c_int) -> HANDLE;
        pub fn __wince_handle_to_fd(handle: HANDLE) -> c_int;
        pub fn __wince_fd_to_socket(fd: c_int) -> SOCKET;
        pub fn __wince_fd_detach_socket(fd: c_int) -> SOCKET;
        pub fn __wince_socket_to_fd(socket: SOCKET) -> c_int;
        pub fn __wince_pid_to_handle(pid: c_int) -> HANDLE;
        pub fn __wince_pid_detach_handle(pid: c_int) -> HANDLE;
        pub fn __wince_pthread_to_handle(thread: libc::pthread_t) -> HANDLE;
        pub fn __wince_pthread_detach_handle(thread: libc::pthread_t) -> HANDLE;
        pub fn __wince_duplicate_handle(handle: HANDLE) -> HANDLE;
        pub fn __wince_std_handle(which: c_int) -> HANDLE;
        pub fn __wince_set_std_handle(which: c_int, handle: HANDLE) -> c_int;
        pub fn __wince_native_error_to_errno(code: u32) -> c_int;
        pub fn __wince_ws2_get_last_error() -> c_int;

        // Provided by name by the sysroot coredll/ws2 import libraries.
        pub fn CloseHandle(handle: HANDLE) -> c_int;
        pub fn GetLastError() -> u32;
        pub fn SetLastError(code: u32);
        #[link_name = "__wince_ws2_closesocket"]
        pub fn closesocket(socket: SOCKET) -> c_int;
    }
}

pub(crate) fn fd_to_handle(fd: RawFd) -> RawHandle {
    unsafe { base::__wince_fd_to_handle(fd) }
}

pub(crate) fn fd_to_socket(fd: RawFd) -> RawSocket {
    unsafe { base::__wince_fd_to_socket(fd) }
}

/// Returns the calling thread's native error code, as `GetLastError`
/// reports it.
///
/// This is *not* `errno`, and it is not what
/// [`io::Error::raw_os_error`](crate::io::Error::raw_os_error) returns:
/// portable `std` errors carry the POSIX layer's `errno`, which is the
/// honest, stable contract for portable code. The native code is only
/// meaningful immediately after a direct native API call (for example
/// through locally generated bindings); any intervening POSIX-layer or
/// `std` call may overwrite it, and the POSIX layer does not promise
/// to preserve it.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn get_last_error() -> u32 {
    unsafe { base::GetLastError() }
}

/// Sets the calling thread's native error code, as `SetLastError` does.
///
/// See [`get_last_error`] for why this is separate from `errno`.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn set_last_error(code: u32) {
    unsafe { base::SetLastError(code) }
}

/// Builds an [`io::Error`] from a native error code, as reported by
/// [`get_last_error`] or [`wsa_get_last_error`].
///
/// Classification: **Emulated** (translation). The native code is
/// mapped to the POSIX layer's `errno` for the same condition by the
/// sysroot, which owns that mapping, and the resulting error is the
/// ordinary portable error for that `errno`:
/// [`raw_os_error`](io::Error::raw_os_error) therefore returns the
/// `errno`, *not* the native code. When the sysroot has no honest
/// mapping for the code, this returns an
/// [`Uncategorized`](io::ErrorKind::Uncategorized) error whose
/// message carries the native code, rather than inventing a
/// different condition. A code of 0 (no error) likewise yields an
/// `Uncategorized` error stating so; it is not turned into success.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn error_from_native_code(code: u32) -> io::Error {
    if code != 0 {
        let errno = unsafe { base::__wince_native_error_to_errno(code) };
        if errno != 0 {
            return io::Error::from_raw_os_error(errno);
        }
    }
    io::Error::new(
        io::ErrorKind::Uncategorized,
        format!("native Windows CE error {code} (no errno mapping)"),
    )
}

/// Builds an [`io::Error`] from the calling thread's current native
/// error code ([`get_last_error`]).
///
/// Classification: **Emulated** (translation); see
/// [`error_from_native_code`] for the mapping rules. Call this
/// immediately after the failing native call, before any intervening
/// POSIX-layer or `std` call can overwrite the code.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn error_from_last_error() -> io::Error {
    error_from_native_code(get_last_error())
}

/// Returns the calling thread's Winsock error code, as
/// `WSAGetLastError` reports it.
///
/// Classification: **Native**. This is neither `errno` nor
/// [`get_last_error`]: Winsock failures report here, and only here,
/// when the failing call was made directly through native bindings.
/// Portable socket errors carry the POSIX layer's `errno` as usual.
/// The code is only meaningful immediately after a direct Winsock
/// call.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn wsa_get_last_error() -> i32 {
    unsafe { base::__wince_ws2_get_last_error() }
}

/// Builds an [`io::Error`] from the calling thread's current Winsock
/// error code ([`wsa_get_last_error`]).
///
/// Classification: **Emulated** (translation); see
/// [`error_from_native_code`]. Winsock codes are native codes and go
/// through the same sysroot mapping.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn error_from_wsa_last_error() -> io::Error {
    error_from_native_code(wsa_get_last_error() as u32)
}

/// A borrowed Windows CE handle.
///
/// Analogous to `&'a T`: it does not close the handle on drop, and the
/// lifetime ties it to the object it was borrowed from. It may still
/// be null (see the module documentation); check [`is_null`] before
/// native use.
///
/// [`is_null`]: BorrowedHandle::is_null
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct BorrowedHandle<'handle> {
    handle: RawHandle,
    _marker: PhantomData<&'handle ()>,
}

impl BorrowedHandle<'_> {
    /// Borrows a raw handle without taking ownership.
    ///
    /// # Safety
    ///
    /// The handle must remain open for the whole lifetime `'handle`,
    /// and must not be closed through another owner while borrowed.
    /// A null handle is permitted and simply propagates.
    #[stable(feature = "io_safety", since = "1.63.0")]
    #[rustc_const_stable(feature = "io_safety", since = "1.63.0")]
    pub const unsafe fn borrow_raw(handle: RawHandle) -> Self {
        BorrowedHandle { handle, _marker: PhantomData }
    }

    /// Whether this borrowed handle is null, meaning the object it came
    /// from has no native handle behind it.
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn is_null(&self) -> bool {
        self.handle.is_null()
    }

    /// Duplicates the borrowed handle into a new owned handle
    /// referring to the same kernel object.
    ///
    /// Classification: **Partial** (handle duplication in the
    /// sysroot base layer; see [`OwnedHandle::try_clone`]). Closing
    /// the duplicate does not close the original, and vice versa.
    /// A null borrowed handle is an
    /// [`InvalidInput`](io::ErrorKind::InvalidInput) error, not a
    /// duplicated null.
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedHandle> {
        duplicate_handle(self.handle)
    }
}

fn duplicate_handle(handle: RawHandle) -> io::Result<OwnedHandle> {
    if handle.is_null()
        || handle == crate::ptr::with_exposed_provenance_mut::<c_void>(usize::MAX)
    {
        return Err(io::const_error!(
            io::ErrorKind::InvalidInput,
            "cannot duplicate a null or invalid handle"
        ));
    }
    let dup = unsafe { base::__wince_duplicate_handle(handle) };
    if dup.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(OwnedHandle { handle: dup })
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for BorrowedHandle<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedHandle").field("handle", &self.handle).finish()
    }
}

/// An owned Windows CE handle.
///
/// Analogous to `Box<T>`: dropping it calls `CloseHandle`. Constructing
/// one from a raw handle transfers ownership; see
/// [`FromRawHandle::from_raw_handle`].
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct OwnedHandle {
    handle: RawHandle,
}

// Handles are process-wide kernel objects; like the desktop Windows
// type, an owned handle may move between threads and be shared for
// APIs that accept a borrowed handle.
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for OwnedHandle {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    /// Duplicates this handle into a new owned handle referring to
    /// the same kernel object, with the same access rights.
    ///
    /// Classification: **Partial**, mirroring
    /// `std::os::windows::io::OwnedHandle::try_clone` in shape.
    /// `DuplicateHandle` with the desktop current-process
    /// pseudo-handle fails on this device and there is no
    /// `GetCurrentProcess` import, so a file handle known to the
    /// sysroot fd layer is duplicated by reopening the same path
    /// with the same access at the same starting position: a real,
    /// independently closable handle to the same file, but a
    /// second open description whose position then moves
    /// independently (desktop duplication shares one position),
    /// and a file deleted since the original open cannot be
    /// cloned. Foreign handles (mutex/event/thread/process) use
    /// native duplication when the device provides it and
    /// otherwise fail rather than inventing a handle. Closing
    /// either handle does not close the other. A null or
    /// `INVALID_HANDLE_VALUE` owned handle is an
    /// [`InvalidInput`](io::ErrorKind::InvalidInput) error, not a
    /// duplicated invalid value.
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn try_clone(&self) -> io::Result<OwnedHandle> {
        duplicate_handle(self.handle)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for OwnedHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedHandle").field("handle", &self.handle).finish()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != crate::ptr::with_exposed_provenance_mut::<c_void>(usize::MAX) {
            unsafe {
                base::CloseHandle(self.handle);
            }
        }
    }
}

/// A borrowed Winsock socket. See [`BorrowedHandle`] for the ownership
/// analogy; the invalid value here is [`INVALID_SOCKET`].
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct BorrowedSocket<'socket> {
    socket: RawSocket,
    _marker: PhantomData<&'socket ()>,
}

impl BorrowedSocket<'_> {
    /// Borrows a raw socket without taking ownership.
    ///
    /// # Safety
    ///
    /// The socket must remain open for the whole lifetime `'socket`,
    /// and must not be closed through another owner while borrowed.
    #[stable(feature = "io_safety", since = "1.63.0")]
    #[rustc_const_stable(feature = "io_safety", since = "1.63.0")]
    pub const unsafe fn borrow_raw(socket: RawSocket) -> Self {
        BorrowedSocket { socket, _marker: PhantomData }
    }

    /// Whether this borrowed socket is [`INVALID_SOCKET`], meaning the
    /// object it came from has no native socket behind it.
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn is_invalid(&self) -> bool {
        self.socket == INVALID_SOCKET
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for BorrowedSocket<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedSocket").field("socket", &self.socket).finish()
    }
}

/// An owned Winsock socket. Dropping it calls `closesocket`.
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct OwnedSocket {
    socket: RawSocket,
}

#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for OwnedSocket {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for OwnedSocket {}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for OwnedSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedSocket").field("socket", &self.socket).finish()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for OwnedSocket {
    fn drop(&mut self) {
        if self.socket != INVALID_SOCKET {
            unsafe {
                base::closesocket(self.socket);
            }
        }
    }
}

/// Extracts the raw handle from an underlying object, without taking
/// ownership. The result may be null; see the module documentation.
#[stable(feature = "rust1", since = "1.0.0")]
pub trait AsRawHandle {
    /// Extracts the raw handle, without taking ownership.
    ///
    /// The handle is only guaranteed valid while `self` is alive, and
    /// must not be closed by the caller.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_raw_handle(&self) -> RawHandle;
}

/// Borrows the handle from an underlying object.
#[stable(feature = "io_safety", since = "1.63.0")]
pub trait AsHandle {
    /// Borrows the handle.
    #[stable(feature = "io_safety", since = "1.63.0")]
    fn as_handle(&self) -> BorrowedHandle<'_>;
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsRawHandle + ?Sized> AsHandle for T {
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

/// Consumes an object, transferring ownership of its raw handle to the
/// caller. The caller is responsible for eventually closing it.
#[stable(feature = "into_raw_os", since = "1.4.0")]
pub trait IntoRawHandle {
    /// Consumes `self`, returning the raw handle and transferring
    /// ownership to the caller.
    ///
    /// # Panics
    ///
    /// Panics if the object has no native handle behind it (a
    /// synthetic descriptor; see the module documentation), because
    /// there is no handle whose ownership could transfer. Check
    /// `as_raw_handle()` for null first if that is a possibility.
    #[stable(feature = "into_raw_os", since = "1.4.0")]
    fn into_raw_handle(self) -> RawHandle;
}

/// Constructs an object from a raw handle, taking ownership of it.
#[stable(feature = "rust1", since = "1.0.0")]
pub trait FromRawHandle {
    /// Constructs `Self` from `handle`, taking ownership.
    ///
    /// For descriptor-backed types (`File`, child pipes, `Stdio`) the
    /// handle is adopted into the POSIX fd table; closing the
    /// resulting object closes the handle.
    ///
    /// # Safety
    ///
    /// `handle` must be a valid, open handle of the kind `Self`
    /// expects, and ownership must be transferred: the caller must not
    /// close it or use it through another owner afterwards.
    ///
    /// # Panics
    ///
    /// Panics if the handle cannot be adopted (for example it is not a
    /// file handle where a file is expected). On panic the handle is
    /// *not* closed; ownership remains with the caller, who can
    /// recover it only if the panic is caught — prefer checking the
    /// handle kind beforehand.
    #[stable(feature = "rust1", since = "1.0.0")]
    unsafe fn from_raw_handle(handle: RawHandle) -> Self;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for BorrowedHandle<'_> {
    fn as_raw_handle(&self) -> RawHandle {
        self.handle
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for OwnedHandle {
    fn as_raw_handle(&self) -> RawHandle {
        self.handle
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for OwnedHandle {
    fn into_raw_handle(self) -> RawHandle {
        ManuallyDrop::new(self).handle
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl FromRawHandle for OwnedHandle {
    unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        OwnedHandle { handle }
    }
}

/// Extracts the raw socket from an underlying object, without taking
/// ownership. The result may be [`INVALID_SOCKET`]; see the module
/// documentation.
#[stable(feature = "rust1", since = "1.0.0")]
pub trait AsRawSocket {
    /// Extracts the raw socket, without taking ownership.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_raw_socket(&self) -> RawSocket;
}

/// Borrows the socket from an underlying object.
#[stable(feature = "io_safety", since = "1.63.0")]
pub trait AsSocket {
    /// Borrows the socket.
    #[stable(feature = "io_safety", since = "1.63.0")]
    fn as_socket(&self) -> BorrowedSocket<'_>;
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsRawSocket + ?Sized> AsSocket for T {
    fn as_socket(&self) -> BorrowedSocket<'_> {
        unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
    }
}

/// Consumes an object, transferring ownership of its raw socket.
#[stable(feature = "into_raw_os", since = "1.4.0")]
pub trait IntoRawSocket {
    /// Consumes `self`, returning the raw socket and transferring
    /// ownership to the caller.
    ///
    /// # Panics
    ///
    /// Panics if the object has no native socket behind it. Check
    /// `as_raw_socket()` first if that is a possibility.
    #[stable(feature = "into_raw_os", since = "1.4.0")]
    fn into_raw_socket(self) -> RawSocket;
}

/// Constructs an object from a raw socket, taking ownership of it.
#[stable(feature = "rust1", since = "1.0.0")]
pub trait FromRawSocket {
    /// Constructs `Self` from `socket`, taking ownership.
    ///
    /// # Safety
    ///
    /// `socket` must be a valid, open socket of the kind `Self`
    /// expects, and ownership must be transferred.
    ///
    /// # Panics
    ///
    /// Panics if the socket cannot be adopted into the fd table. On
    /// panic the socket is *not* closed.
    #[stable(feature = "rust1", since = "1.0.0")]
    unsafe fn from_raw_socket(socket: RawSocket) -> Self;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawSocket for BorrowedSocket<'_> {
    fn as_raw_socket(&self) -> RawSocket {
        self.socket
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawSocket for OwnedSocket {
    fn as_raw_socket(&self) -> RawSocket {
        self.socket
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawSocket for OwnedSocket {
    fn into_raw_socket(self) -> RawSocket {
        ManuallyDrop::new(self).socket
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl FromRawSocket for OwnedSocket {
    unsafe fn from_raw_socket(socket: RawSocket) -> Self {
        OwnedSocket { socket }
    }
}

// Descriptor-backed handle impls. `into_raw_handle` detaches the
// native object from the fd table; the descriptor number itself is
// consumed without closing anything (the fd entry is already gone).
pub(crate) fn detach_handle(fd: RawFd) -> RawHandle {
    let handle = unsafe { base::__wince_fd_detach_handle(fd) };
    assert!(
        !handle.is_null(),
        "object has no native handle behind its descriptor; \
         check as_raw_handle() for null before into_raw_handle()"
    );
    handle
}

pub(crate) fn adopt_handle(handle: RawHandle) -> RawFd {
    let fd = unsafe { base::__wince_handle_to_fd(handle) };
    assert!(fd >= 0, "handle could not be adopted into the fd table");
    fd
}

pub(crate) fn detach_socket(fd: RawFd) -> RawSocket {
    let socket = unsafe { base::__wince_fd_detach_socket(fd) };
    assert!(
        socket != INVALID_SOCKET,
        "object has no native socket behind its descriptor; \
         check as_raw_socket() before into_raw_socket()"
    );
    socket
}

pub(crate) fn adopt_socket(socket: RawSocket) -> RawFd {
    let fd = unsafe { base::__wince_socket_to_fd(socket) };
    assert!(fd >= 0, "socket could not be adopted into the fd table");
    fd
}

/// Fallible adoption: on failure ownership of the handle stays with
/// the caller (see the base contract above).
pub(crate) fn try_adopt_handle(handle: RawHandle) -> io::Result<RawFd> {
    let fd = unsafe { base::__wince_handle_to_fd(handle) };
    if fd >= 0 { Ok(fd) } else { Err(io::Error::last_os_error()) }
}

/// Fallible adoption: on failure ownership of the socket stays with
/// the caller (see the base contract above).
pub(crate) fn try_adopt_socket(socket: RawSocket) -> io::Result<RawFd> {
    let fd = unsafe { base::__wince_socket_to_fd(socket) };
    if fd >= 0 { Ok(fd) } else { Err(io::Error::last_os_error()) }
}

/// Fallible detach: `None` when the descriptor has no native handle
/// behind it, in which case the descriptor is untouched.
pub(crate) fn try_detach_handle(fd: RawFd) -> Option<RawHandle> {
    let handle = unsafe { base::__wince_fd_detach_handle(fd) };
    if handle.is_null() { None } else { Some(handle) }
}

/// Fallible detach: `None` when the descriptor has no native socket
/// behind it, in which case the descriptor is untouched.
pub(crate) fn try_detach_socket(fd: RawFd) -> Option<RawSocket> {
    let socket = unsafe { base::__wince_fd_detach_socket(fd) };
    if socket == INVALID_SOCKET { None } else { Some(socket) }
}

macro_rules! impl_handle_for_fd_type {
    ($($t:ty),+ $(,)?) => {$(
        #[stable(feature = "rust1", since = "1.0.0")]
        impl AsRawHandle for $t {
            fn as_raw_handle(&self) -> RawHandle {
                fd_to_handle(self.as_raw_fd())
            }
        }
    )+};
}

impl_handle_for_fd_type! {
    crate::fs::File,
    crate::io::Stdin,
    crate::io::StdinLock<'_>,
    crate::io::Stdout,
    crate::io::StdoutLock<'_>,
    crate::io::Stderr,
    crate::io::StderrLock<'_>,
    crate::io::PipeReader,
    crate::io::PipeWriter,
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for crate::fs::File {
    fn into_raw_handle(self) -> RawHandle {
        // Detach first (panics, leaving `self` to drop normally, if
        // there is no handle), then consume the descriptor number
        // without closing: the fd entry no longer exists.
        let handle = detach_handle(self.as_raw_fd());
        let _ = ManuallyDrop::new(self).as_raw_fd();
        handle
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl FromRawHandle for crate::fs::File {
    unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        unsafe { crate::fs::File::from_raw_fd(adopt_handle(handle)) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::fs::File> for OwnedHandle {
    fn from(file: crate::fs::File) -> OwnedHandle {
        OwnedHandle { handle: file.into_raw_handle() }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedHandle> for crate::fs::File {
    fn from(handle: OwnedHandle) -> crate::fs::File {
        unsafe { crate::fs::File::from_raw_handle(handle.into_raw_handle()) }
    }
}

/// Windows CE-specific extensions to the standard I/O handles
/// ([`Stdin`](io::Stdin), [`Stdout`](io::Stdout),
/// [`Stderr`](io::Stderr)).
///
/// Classification: **Emulated**. There is no native console behind
/// stdio by default (see [`super::console`] for the virtual
/// console); the std slots are fd-table entries 0/1/2 that may or
/// may not be backed by a native handle. Replacing a slot updates
/// the fd table and the native std handle together, so portable
/// stdio, `IsTerminal`, and native code that asks for the std
/// handle all observe the same object afterwards. This mirrors the
/// desktop `StdioExt::set_std_handle` in meaning, with the fd-table
/// slot as the thing being replaced.
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait StdioExt {
    /// The borrowed native handle currently behind this std slot,
    /// or null when the slot is synthetic (null device, pipe proxy,
    /// no virtual console attached). Do not close it.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn std_handle(&self) -> BorrowedHandle<'_>;

    /// Replaces this std slot with a duplicate of `handle`.
    ///
    /// The caller keeps ownership of `handle`; the slot holds its
    /// own duplicate, so closing the original afterwards does not
    /// break stdio. Passing a null handle detaches the slot to the
    /// null device: reads return end-of-file, writes are discarded,
    /// and `IsTerminal` reports `false`. On error the slot is
    /// unchanged. Note that already-created locks
    /// (`StdinLock` and friends) write through the slot, so they
    /// follow the replacement; buffered data not yet flushed is
    /// flushed to the *new* slot on the next write, so flush before
    /// replacing if ordering matters.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn set_std_handle(&self, handle: BorrowedHandle<'_>) -> io::Result<()>;
}

macro_rules! impl_stdio_ext {
    ($($t:ty => $which:expr),+ $(,)?) => {$(
        #[stable(feature = "rust1", since = "1.0.0")]
        impl StdioExt for $t {
            fn std_handle(&self) -> BorrowedHandle<'_> {
                // The handle is owned by the std slot; the borrow is
                // tied to `&self`, and replacement through another
                // handle object is the documented hazard of the
                // desktop API as well.
                unsafe { BorrowedHandle::borrow_raw(base::__wince_std_handle($which)) }
            }

            fn set_std_handle(&self, handle: BorrowedHandle<'_>) -> io::Result<()> {
                let rc = unsafe { base::__wince_set_std_handle($which, handle.as_raw_handle()) };
                if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
            }
        }
    )+};
}

impl_stdio_ext! {
    io::Stdin => 0,
    io::Stdout => 1,
    io::Stderr => 2,
}

// Ancillary-data crossing: a descriptor received as `SCM_RIGHTS`
// ancillary data (see `std::os::unix::net`) is an ordinary fd-table
// descriptor, and a native handle/socket can be sent the same way by
// first adopting it into the fd table. These conversions are that
// crossing. Classification: **Emulated** (the sysroot duplicates the
// native object into the receiving process when ancillary data is
// sent; the conversions themselves are fd-table adoption/detach).
//
// The `From` impls panic when there is nothing to convert, matching
// `IntoRawHandle`/`FromRawHandle`; the fallible helpers in
// `super::net` return the input back instead.

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedHandle> for OwnedFd {
    /// Adopts the handle into the fd table, for example to send it
    /// as ancillary data. Panics if the handle cannot be adopted;
    /// on panic the handle is not closed.
    fn from(handle: OwnedHandle) -> OwnedFd {
        unsafe { OwnedFd::from_raw_fd(adopt_handle(handle.into_raw_handle())) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedFd> for OwnedHandle {
    /// Detaches the native handle behind the descriptor, for
    /// example one received as ancillary data. Panics if the
    /// descriptor has no native handle behind it; check
    /// `as_raw_handle()` for null first if that is a possibility.
    fn from(fd: OwnedFd) -> OwnedHandle {
        let handle = detach_handle(fd.as_raw_fd());
        let _ = ManuallyDrop::new(fd).as_raw_fd();
        OwnedHandle { handle }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedSocket> for OwnedFd {
    /// Adopts the socket into the fd table, for example to send it
    /// as ancillary data. Panics if the socket cannot be adopted;
    /// on panic the socket is not closed.
    fn from(socket: OwnedSocket) -> OwnedFd {
        unsafe { OwnedFd::from_raw_fd(adopt_socket(socket.into_raw_socket())) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedFd> for OwnedSocket {
    /// Detaches the native socket behind the descriptor, for
    /// example one received as ancillary data. Panics if the
    /// descriptor has no native socket behind it; check
    /// `as_raw_socket()` first if that is a possibility.
    fn from(fd: OwnedFd) -> OwnedSocket {
        let socket = detach_socket(fd.as_raw_fd());
        let _ = ManuallyDrop::new(fd).as_raw_fd();
        OwnedSocket { socket }
    }
}
