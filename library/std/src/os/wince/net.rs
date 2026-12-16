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
