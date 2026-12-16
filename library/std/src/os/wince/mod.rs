//! Windows CE-specific definitions.
//!
//! The target is in the `unix` family because the toolchain sysroot
//! provides a POSIX layer (fd table, pthread, BSD sockets) over coredll/ws2;
//! `std::os::unix` is therefore available, and this module carries the
//! WinCE-specific raw types and metadata extensions, mirroring
//! `std::os::cygwin`.
#![stable(feature = "raw_ext", since = "1.1.0")]
pub mod fs;
pub(crate) mod raw;
