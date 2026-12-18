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

/// A raw Windows CE module handle, as used by coredll loader APIs
/// (`GetModuleHandleW`, `GetProcAddress`, `FreeLibrary`).
///
/// This is the same type as `std::os::windows::raw::HMODULE`. A module
/// handle identifies a loaded executable or DLL image; it is *not* a
/// kernel-object handle, even though the representation coincides.
/// In particular it must not be closed with `CloseHandle` and must
/// not be wrapped in `OwnedHandle` (whose drop calls `CloseHandle`):
/// a module obtained from `LoadLibrary`-family APIs is released with
/// `FreeLibrary`, and a module obtained from `GetModuleHandleW`
/// (including [`current_module`]) is borrowed and released by nobody.
/// The conversion functions below exist so that code which must pass
/// a module handle through a `HANDLE`-typed slot does so explicitly,
/// with that ownership warning attached, instead of by an anonymous
/// cast.
///
/// Classification: **Native**.
#[stable(feature = "raw_ext", since = "1.1.0")]
pub type HMODULE = *mut c_void;

/// Converts a module handle to the `HANDLE` representation.
///
/// Classification: **Native** (identity). This is a representation
/// conversion only: it does not make the value a kernel-object
/// handle, does not transfer ownership, and the result must not be
/// closed with `CloseHandle` or wrapped in `OwnedHandle`. See
/// [`HMODULE`].
#[stable(feature = "raw_ext", since = "1.1.0")]
pub fn hmodule_to_handle(module: HMODULE) -> HANDLE {
    module
}

/// Converts a `HANDLE` that is known to hold a module handle back to
/// [`HMODULE`].
///
/// Classification: **Native** (identity).
///
/// # Safety
///
/// `handle` must actually be a module handle (from a loader API or
/// from [`hmodule_to_handle`]), not a kernel-object handle. The
/// conversion itself is a no-op; the safety obligation is about the
/// loader APIs the result is handed to, which will interpret the
/// value as an image base.
#[stable(feature = "raw_ext", since = "1.1.0")]
pub unsafe fn handle_to_hmodule(handle: HANDLE) -> HMODULE {
    handle
}

/// Returns the module handle of the current process's executable
/// image, as `GetModuleHandleW(NULL)` reports it.
///
/// Classification: **Native**. The handle is borrowed: it stays valid
/// for the life of the process and must not be passed to
/// `FreeLibrary` or `CloseHandle`. It is the value to hand to
/// `GetProcAddress`-family APIs (through locally generated bindings)
/// to resolve exports of the main executable, and to resource APIs
/// that take a module handle. Returns null only if the loader cannot
/// identify the main image, which does not happen for a normally
/// started process; check for null before native use regardless.
#[stable(feature = "raw_ext", since = "1.1.0")]
pub fn current_module() -> HMODULE {
    unsafe extern "C" {
        // Provided by name by the sysroot coredll import library,
        // like `CloseHandle`/`GetLastError` in `super::io`: it
        // operates on the caller's own process image and needs no
        // fd-table knowledge.
        fn GetModuleHandleW(name: *const u16) -> HMODULE;
    }
    unsafe { GetModuleHandleW(crate::ptr::null()) }
}

#[stable(feature = "raw_ext", since = "1.1.0")]
pub use libc::{blkcnt_t, blksize_t, dev_t, ino_t, mode_t, nlink_t, off_t, pthread_t, time_t};
