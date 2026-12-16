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
use crate::marker::PhantomData;
use crate::mem::ManuallyDrop;
use crate::os::fd::{AsRawFd, FromRawFd, RawFd};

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
        pub fn __wince_pthread_to_handle(thread: libc::pthread_t) -> HANDLE;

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
