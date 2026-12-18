//! Windows CE-specific extensions to primitives in the [`std::net`]
//! module.
//!
//! Sockets are POSIX descriptors first (see [`super::io`]); these impls
//! expose the Winsock `SOCKET` behind a descriptor when there is one.
//! A socket created through the POSIX layer always has one; a
//! descriptor that merely *looks* like a stream (an `AF_UNIX` proxy,
//! a pipe) reports [`INVALID_SOCKET`](super::io::INVALID_SOCKET).
//!
//! [`std::net`]: crate::net

#![stable(feature = "rust1", since = "1.0.0")]

use super::io::{
    AsRawSocket, FromRawSocket, IntoRawSocket, OwnedSocket, RawSocket, adopt_socket,
    detach_socket, fd_to_socket,
};
use crate::os::fd::{AsRawFd, FromRawFd};

macro_rules! impl_socket_for_net_type {
    ($($t:ty),+ $(,)?) => {$(
        #[stable(feature = "rust1", since = "1.0.0")]
        impl AsRawSocket for $t {
            fn as_raw_socket(&self) -> RawSocket {
                fd_to_socket(self.as_raw_fd())
            }
        }

        #[stable(feature = "into_raw_os", since = "1.4.0")]
        impl IntoRawSocket for $t {
            fn into_raw_socket(self) -> RawSocket {
                let socket = detach_socket(self.as_raw_fd());
                let _ = crate::mem::ManuallyDrop::new(self).as_raw_fd();
                socket
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl FromRawSocket for $t {
            unsafe fn from_raw_socket(socket: RawSocket) -> Self {
                unsafe { <$t>::from_raw_fd(adopt_socket(socket)) }
            }
        }

        #[stable(feature = "io_safety", since = "1.63.0")]
        impl From<$t> for OwnedSocket {
            fn from(value: $t) -> OwnedSocket {
                unsafe { OwnedSocket::from_raw_socket(value.into_raw_socket()) }
            }
        }

        #[stable(feature = "io_safety", since = "1.63.0")]
        impl From<OwnedSocket> for $t {
            fn from(socket: OwnedSocket) -> $t {
                unsafe { <$t>::from_raw_socket(socket.into_raw_socket()) }
            }
        }
    )+};
}

impl_socket_for_net_type! {
    crate::net::TcpStream,
    crate::net::TcpListener,
    crate::net::UdpSocket,
}

// Ancillary-data crossing.
//
// `std::os::unix::net` ancillary data (`SCM_RIGHTS`, feature
// `unix_socket_ancillary_data`) is enabled on this target: the
// sysroot's `sendmsg`/`recvmsg` translate descriptor passing into
// native handle duplication into the receiving process, so a
// descriptor sent by one process arrives in the other as a
// descriptor backed by the same kernel object. The helpers below
// are the crossing between that descriptor form and the native
// handle/socket form: a received descriptor can be turned into the
// `OwnedHandle`/`OwnedSocket` behind it, and a handle/socket can be
// turned into a descriptor to send. Classification: **Emulated**
// (descriptor passing over native duplication; the conversions are
// fd-table adoption/detach). The fallible forms return the input
// back on failure instead of panicking like the `From` impls in
// `super::io`.

use super::io::{
    OwnedHandle, OwnedSocket, try_adopt_handle, try_adopt_socket, try_detach_handle,
    try_detach_socket,
};
use crate::io;
use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd};

/// Turns a native handle into a descriptor that can be sent as
/// ancillary data. On failure the handle is returned back with the
/// error; ownership never moves on the error path.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn handle_to_ancillary_fd(handle: OwnedHandle) -> Result<OwnedFd, (OwnedHandle, io::Error)> {
    use super::io::AsRawHandle as _;
    // Peek without consuming first: adoption failure must return
    // the handle, so only consume once adoption has succeeded.
    match try_adopt_handle(handle.as_raw_handle()) {
        Ok(fd) => {
            let _ = crate::mem::ManuallyDrop::new(handle);
            Ok(unsafe { OwnedFd::from_raw_fd(fd) })
        }
        Err(err) => Err((handle, err)),
    }
}

/// Turns a native socket into a descriptor that can be sent as
/// ancillary data. On failure the socket is returned back with the
/// error.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn socket_to_ancillary_fd(socket: OwnedSocket) -> Result<OwnedFd, (OwnedSocket, io::Error)> {
    use super::io::AsRawSocket as _;
    match try_adopt_socket(socket.as_raw_socket()) {
        Ok(fd) => {
            let _ = crate::mem::ManuallyDrop::new(socket).as_raw_socket();
            Ok(unsafe { OwnedFd::from_raw_fd(fd) })
        }
        Err(err) => Err((socket, err)),
    }
}

/// Turns a descriptor received as ancillary data into the native
/// handle behind it. If the descriptor has no native handle (a
/// synthetic descriptor was sent), it is returned back unchanged.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn ancillary_fd_to_handle(fd: OwnedFd) -> Result<OwnedHandle, OwnedFd> {
    use super::io::FromRawHandle as _;
    match try_detach_handle(fd.as_raw_fd()) {
        Some(handle) => {
            let _ = crate::mem::ManuallyDrop::new(fd).as_raw_fd();
            Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
        }
        None => Err(fd),
    }
}

/// Turns a descriptor received as ancillary data into the native
/// socket behind it. If the descriptor has no native socket, it is
/// returned back unchanged.
#[stable(feature = "rust1", since = "1.0.0")]
pub fn ancillary_fd_to_socket(fd: OwnedFd) -> Result<OwnedSocket, OwnedFd> {
    use super::io::FromRawSocket as _;
    match try_detach_socket(fd.as_raw_fd()) {
        Some(socket) => {
            let _ = crate::mem::ManuallyDrop::new(fd).as_raw_fd();
            Ok(unsafe { OwnedSocket::from_raw_socket(socket) })
        }
        None => Err(fd),
    }
}
