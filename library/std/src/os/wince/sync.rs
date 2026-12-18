//! Named kernel synchronization objects: mutexes, events, and
//! semaphores that can be shared between processes by name.
//!
//! Classification: **Native**. These are the native named objects
//! (`CreateMutexW`/`CreateEventW`/`CreateSemaphoreW` and their
//! `Open*` counterparts), reached through sysroot base contracts so
//! that error reporting follows the POSIX layer's `errno`
//! convention. They are the cross-process counterpart of
//! [`std::sync`]: a name created by one process can be opened by
//! another, and the object lives until the last handle to it is
//! closed. There is no security-descriptor parameter: this target
//! is single-user, so a named object is accessible to any process
//! that knows the name, and that is stated rather than dressed up
//! as an ACL.
//!
//! Names are compared by the native layer. An empty name, or one
//! containing a NUL, is an [`InvalidInput`](io::ErrorKind::InvalidInput)
//! error here rather than a native call with a truncated name.

#![stable(feature = "rust1", since = "1.0.0")]

use super::ffi::OsStrExt as _;
use super::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle};
use crate::ffi::{OsStr, c_int};
use crate::fmt;
use crate::io;
use crate::marker::PhantomData;
use crate::time::{Duration, Instant};

// Sysroot base contracts for named objects. Creation/opening
// returns an owned handle or null with `errno` set; when creation
// finds an existing object of the same name and kind, it returns a
// handle to that object and sets `*already_exists` to 1 (the
// `ERROR_ALREADY_EXISTS` condition, reported as data rather than as
// an error, because the caller asked to create-or-open). Opening a
// name that does not exist, or that exists as a different kind of
// object, fails with `errno` set. A null name creates an unnamed
// object. Wait returns 0 = signaled/acquired, 1 = timeout,
// 2 = abandoned (mutex only; ownership is acquired), -1 = error
// with `errno` set. The release/set/reset/pulse operations return
// 0 or -1 with `errno` set.
unsafe extern "C" {
    fn __wince_create_mutex(
        name: *const u16,
        initial_owner: c_int,
        already_exists: *mut c_int,
    ) -> RawHandle;
    fn __wince_open_mutex(name: *const u16) -> RawHandle;
    fn __wince_create_event(
        name: *const u16,
        manual_reset: c_int,
        initial_state: c_int,
        already_exists: *mut c_int,
    ) -> RawHandle;
    fn __wince_open_event(name: *const u16) -> RawHandle;
    fn __wince_create_semaphore(
        name: *const u16,
        initial_count: c_int,
        maximum_count: c_int,
        already_exists: *mut c_int,
    ) -> RawHandle;
    fn __wince_open_semaphore(name: *const u16) -> RawHandle;
    fn __wince_wait_for_single_object(handle: RawHandle, timeout_ms: u32) -> c_int;
    fn __wince_release_mutex(handle: RawHandle) -> c_int;
    fn __wince_set_event(handle: RawHandle) -> c_int;
    fn __wince_reset_event(handle: RawHandle) -> c_int;
    fn __wince_pulse_event(handle: RawHandle) -> c_int;
    fn __wince_release_semaphore(
        handle: RawHandle,
        release_count: c_int,
        previous_count: *mut c_int,
    ) -> c_int;
}

fn encode_name(name: Option<&OsStr>) -> io::Result<Option<Vec<u16>>> {
    match name {
        None => Ok(None),
        Some(name) => {
            let mut wide: Vec<u16> = name.encode_wide().collect();
            if wide.is_empty() || wide.contains(&0) {
                return Err(io::const_error!(
                    io::ErrorKind::InvalidInput,
                    "named object name must be non-empty and contain no nul",
                ));
            }
            wide.push(0);
            Ok(Some(wide))
        }
    }
}

fn name_ptr(name: &Option<Vec<u16>>) -> *const u16 {
    name.as_ref().map_or(crate::ptr::null(), |wide| wide.as_ptr())
}

fn check_handle(handle: RawHandle) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

fn check_rc(rc: c_int) -> io::Result<()> {
    if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Waits on a handle. Returns the contract wait code (0 signaled,
/// 1 timeout, 2 abandoned). `None` waits forever; a finite timeout
/// longer than one native wait is waited out in chunks against a remaining
/// duration, so it is honored rather than truncated to the native
/// maximum.
fn wait_handle(handle: RawHandle, timeout: Option<Duration>) -> io::Result<c_int> {
    // The native infinite value is 0xFFFF_FFFF; a finite wait must
    // stay below it.
    const MAX_WAIT_MS: u64 = 0xFFFF_FFFE;
    match timeout {
        None => {
            let rc = unsafe { __wince_wait_for_single_object(handle, 0xFFFF_FFFF) };
            if rc < 0 { Err(io::Error::last_os_error()) } else { Ok(rc) }
        }
        Some(timeout) => {
            // Wait out the timeout in chunks against a remaining
            // duration, so a timeout longer than one native wait
            // (or longer than an `Instant` can represent) is
            // honored rather than truncated or panicking.
            let mut remaining = timeout;
            loop {
                let started = Instant::now();
                let ms = remaining.as_millis().min(u128::from(MAX_WAIT_MS)) as u32;
                // A sub-millisecond remainder still gets a 1 ms
                // wait rather than a poll that reports timeout
                // early; the remaining check below bounds the total.
                let ms = if ms == 0 && !remaining.is_zero() { 1 } else { ms };
                let rc = unsafe { __wince_wait_for_single_object(handle, ms) };
                if rc < 0 {
                    return Err(io::Error::last_os_error());
                }
                if rc != 1 {
                    return Ok(rc);
                }
                remaining = remaining.saturating_sub(started.elapsed());
                if remaining.is_zero() {
                    return Ok(1);
                }
            }
        }
    }
}

/// A named (or unnamed) native mutex, shareable between processes.
///
/// Classification: **Native**. Ownership is thread-affine, as with
/// the native object: the thread that acquires the mutex must be
/// the thread that releases it, which the guard type enforces by
/// not being `Send`. A mutex whose owning thread exited without
/// releasing it is *abandoned*: the next acquirer gets ownership
/// and is told so through [`NamedMutexGuard::abandoned`], because
/// the protected state may be inconsistent; it is not hidden.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct NamedMutex {
    handle: OwnedHandle,
    already_existed: bool,
}

impl NamedMutex {
    /// Creates a mutex with the given name, or opens the existing
    /// mutex of that name if there is one. `None` creates an
    /// unnamed mutex. With `initial_owner`, the calling thread
    /// owns a newly created mutex immediately; if the mutex already
    /// existed, initial ownership does not apply (check
    /// [`already_existed`](NamedMutex::already_existed) and lock
    /// normally). The returned guard in that case is the caller's
    /// to construct by locking; this constructor does not hand one
    /// out, so ownership taken here must be released by locking
    /// and dropping a guard on the same thread, or by
    /// [`release`](NamedMutex::release).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn create(name: Option<&OsStr>, initial_owner: bool) -> io::Result<NamedMutex> {
        let name = encode_name(name)?;
        let mut already_exists = 0 as c_int;
        let handle = unsafe {
            __wince_create_mutex(name_ptr(&name), initial_owner as c_int, &mut already_exists)
        };
        Ok(NamedMutex { handle: check_handle(handle)?, already_existed: already_exists != 0 })
    }

    /// Opens an existing named mutex. Fails if no mutex of that
    /// name exists.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn open(name: &OsStr) -> io::Result<NamedMutex> {
        let name = encode_name(Some(name))?;
        let handle = unsafe { __wince_open_mutex(name_ptr(&name)) };
        Ok(NamedMutex { handle: check_handle(handle)?, already_existed: true })
    }

    /// Whether [`create`](NamedMutex::create) found an existing
    /// mutex instead of creating a new one. Always `true` for
    /// [`open`](NamedMutex::open).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn already_existed(&self) -> bool {
        self.already_existed
    }

    /// Acquires the mutex, waiting up to `timeout` (`None` waits
    /// forever). Returns `Ok(None)` on timeout. The guard releases
    /// the mutex on drop, on the acquiring thread.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn lock(&self, timeout: Option<Duration>) -> io::Result<Option<NamedMutexGuard<'_>>> {
        match wait_handle(self.handle.as_raw_handle(), timeout)? {
            0 => Ok(Some(NamedMutexGuard {
                mutex: self,
                abandoned: false,
                _not_send: PhantomData,
            })),
            2 => Ok(Some(NamedMutexGuard {
                mutex: self,
                abandoned: true,
                _not_send: PhantomData,
            })),
            _ => Ok(None),
        }
    }

    /// Acquires the mutex only if it is immediately available.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_lock(&self) -> io::Result<Option<NamedMutexGuard<'_>>> {
        self.lock(Some(Duration::ZERO))
    }

    /// Releases one level of ownership held by the calling thread
    /// without a guard, for ownership taken through
    /// `create(name, true)`. Releasing a mutex the calling thread
    /// does not own is an error.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn release(&self) -> io::Result<()> {
        check_rc(unsafe { __wince_release_mutex(self.handle.as_raw_handle()) })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for NamedMutex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedMutex")
            .field("handle", &self.handle)
            .field("already_existed", &self.already_existed)
            .finish()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for NamedMutex {
    fn as_raw_handle(&self) -> RawHandle {
        self.handle.as_raw_handle()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for NamedMutex {
    fn into_raw_handle(self) -> RawHandle {
        self.handle.into_raw_handle()
    }
}

/// Guard for a held [`NamedMutex`]; releases it on drop.
///
/// Not `Send`: native mutex ownership belongs to the acquiring
/// thread, and releasing from another thread is an error the type
/// system can prevent.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct NamedMutexGuard<'a> {
    mutex: &'a NamedMutex,
    abandoned: bool,
    _not_send: PhantomData<*mut ()>,
}

impl NamedMutexGuard<'_> {
    /// Whether the previous owner exited without releasing the
    /// mutex. The protected state may be inconsistent; the caller
    /// decides how to recover. Ownership is held either way.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn abandoned(&self) -> bool {
        self.abandoned
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for NamedMutexGuard<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedMutexGuard").field("abandoned", &self.abandoned).finish()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Drop for NamedMutexGuard<'_> {
    fn drop(&mut self) {
        // A failed release here (ownership already given up through
        // `release`) has nowhere to be reported; the native object
        // becomes abandoned if the thread exits still owning it,
        // which the next acquirer is told about.
        let _ = self.mutex.release();
    }
}

/// A named (or unnamed) native event, shareable between processes.
///
/// Classification: **Native**. A manual-reset event stays signaled
/// until [`reset`](NamedEvent::reset); an auto-reset event releases
/// exactly one waiter and then clears itself.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct NamedEvent {
    handle: OwnedHandle,
    already_existed: bool,
}

impl NamedEvent {
    /// Creates an event with the given name, or opens the existing
    /// event of that name. `None` creates an unnamed event. The
    /// `manual_reset`/`initial_state` arguments apply only to a
    /// newly created event; check
    /// [`already_existed`](NamedEvent::already_existed).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn create(
        name: Option<&OsStr>,
        manual_reset: bool,
        initial_state: bool,
    ) -> io::Result<NamedEvent> {
        let name = encode_name(name)?;
        let mut already_exists = 0 as c_int;
        let handle = unsafe {
            __wince_create_event(
                name_ptr(&name),
                manual_reset as c_int,
                initial_state as c_int,
                &mut already_exists,
            )
        };
        Ok(NamedEvent { handle: check_handle(handle)?, already_existed: already_exists != 0 })
    }

    /// Opens an existing named event. Fails if none exists.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn open(name: &OsStr) -> io::Result<NamedEvent> {
        let name = encode_name(Some(name))?;
        let handle = unsafe { __wince_open_event(name_ptr(&name)) };
        Ok(NamedEvent { handle: check_handle(handle)?, already_existed: true })
    }

    /// Whether [`create`](NamedEvent::create) found an existing
    /// event. Always `true` for [`open`](NamedEvent::open).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn already_existed(&self) -> bool {
        self.already_existed
    }

    /// Signals the event.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set(&self) -> io::Result<()> {
        check_rc(unsafe { __wince_set_event(self.handle.as_raw_handle()) })
    }

    /// Clears the event to nonsignaled.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn reset(&self) -> io::Result<()> {
        check_rc(unsafe { __wince_reset_event(self.handle.as_raw_handle()) })
    }

    /// Signals the event and immediately clears it, releasing
    /// current waiters (all of them for a manual-reset event, one
    /// for an auto-reset event), as the native `PulseEvent` does.
    /// Waiters that arrive afterwards see a nonsignaled event.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn pulse(&self) -> io::Result<()> {
        check_rc(unsafe { __wince_pulse_event(self.handle.as_raw_handle()) })
    }

    /// Waits up to `timeout` (`None` waits forever) for the event
    /// to be signaled. Returns `true` if signaled, `false` on
    /// timeout. For an auto-reset event, a successful wait
    /// consumes the signal.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn wait(&self, timeout: Option<Duration>) -> io::Result<bool> {
        Ok(wait_handle(self.handle.as_raw_handle(), timeout)? == 0)
    }

    /// Reports whether the event is currently signaled, consuming
    /// the signal for an auto-reset event exactly as a successful
    /// [`wait`](NamedEvent::wait) would.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_wait(&self) -> io::Result<bool> {
        self.wait(Some(Duration::ZERO))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for NamedEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedEvent")
            .field("handle", &self.handle)
            .field("already_existed", &self.already_existed)
            .finish()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for NamedEvent {
    fn as_raw_handle(&self) -> RawHandle {
        self.handle.as_raw_handle()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for NamedEvent {
    fn into_raw_handle(self) -> RawHandle {
        self.handle.into_raw_handle()
    }
}

/// A named (or unnamed) native semaphore, shareable between
/// processes.
///
/// Classification: **Native**. Acquiring decrements the count,
/// releasing increments it up to the maximum; releasing past the
/// maximum is an error and changes nothing.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct NamedSemaphore {
    handle: OwnedHandle,
    already_existed: bool,
}

impl NamedSemaphore {
    /// Creates a semaphore with the given name, or opens the
    /// existing semaphore of that name. `None` creates an unnamed
    /// semaphore. `initial_count` must not exceed `maximum_count`,
    /// and `maximum_count` must be positive; the counts apply only
    /// to a newly created semaphore (check
    /// [`already_existed`](NamedSemaphore::already_existed)).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn create(
        name: Option<&OsStr>,
        initial_count: u32,
        maximum_count: u32,
    ) -> io::Result<NamedSemaphore> {
        if maximum_count == 0 || initial_count > maximum_count {
            return Err(io::const_error!(
                io::ErrorKind::InvalidInput,
                "semaphore counts must satisfy 0 <= initial <= maximum and maximum > 0",
            ));
        }
        let initial = c_int::try_from(initial_count).map_err(|_| {
            io::const_error!(io::ErrorKind::InvalidInput, "semaphore count too large")
        })?;
        let maximum = c_int::try_from(maximum_count).map_err(|_| {
            io::const_error!(io::ErrorKind::InvalidInput, "semaphore count too large")
        })?;
        let name = encode_name(name)?;
        let mut already_exists = 0 as c_int;
        let handle = unsafe {
            __wince_create_semaphore(name_ptr(&name), initial, maximum, &mut already_exists)
        };
        Ok(NamedSemaphore {
            handle: check_handle(handle)?,
            already_existed: already_exists != 0,
        })
    }

    /// Opens an existing named semaphore. Fails if none exists.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn open(name: &OsStr) -> io::Result<NamedSemaphore> {
        let name = encode_name(Some(name))?;
        let handle = unsafe { __wince_open_semaphore(name_ptr(&name)) };
        Ok(NamedSemaphore { handle: check_handle(handle)?, already_existed: true })
    }

    /// Whether [`create`](NamedSemaphore::create) found an existing
    /// semaphore. Always `true` for [`open`](NamedSemaphore::open).
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn already_existed(&self) -> bool {
        self.already_existed
    }

    /// Acquires one unit, waiting up to `timeout` (`None` waits
    /// forever). Returns `Ok(None)` on timeout. The permit releases
    /// the unit on drop.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn acquire(
        &self,
        timeout: Option<Duration>,
    ) -> io::Result<Option<NamedSemaphorePermit<'_>>> {
        match wait_handle(self.handle.as_raw_handle(), timeout)? {
            0 => Ok(Some(NamedSemaphorePermit { semaphore: self })),
            _ => Ok(None),
        }
    }

    /// Acquires one unit only if immediately available.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_acquire(&self) -> io::Result<Option<NamedSemaphorePermit<'_>>> {
        self.acquire(Some(Duration::ZERO))
    }

    /// Releases `count` units, returning the count before the
    /// release. Releasing past the maximum is an error and changes
    /// nothing.
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn release(&self, count: u32) -> io::Result<u32> {
        let count = c_int::try_from(count).map_err(|_| {
            io::const_error!(io::ErrorKind::InvalidInput, "semaphore release count too large")
        })?;
        let mut previous = 0 as c_int;
        check_rc(unsafe {
            __wince_release_semaphore(self.handle.as_raw_handle(), count, &mut previous)
        })?;
        Ok(previous as u32)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for NamedSemaphore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedSemaphore")
            .field("handle", &self.handle)
            .field("already_existed", &self.already_existed)
            .finish()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for NamedSemaphore {
    fn as_raw_handle(&self) -> RawHandle {
        self.handle.as_raw_handle()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for NamedSemaphore {
    fn into_raw_handle(self) -> RawHandle {
        self.handle.into_raw_handle()
    }
}

/// Permit for one acquired [`NamedSemaphore`] unit; releases it on
/// drop.
#[stable(feature = "rust1", since = "1.0.0")]
pub struct NamedSemaphorePermit<'a> {
    semaphore: &'a NamedSemaphore,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for NamedSemaphorePermit<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamedSemaphorePermit").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Drop for NamedSemaphorePermit<'_> {
    fn drop(&mut self) {
        let _ = self.semaphore.release(1);
    }
}

