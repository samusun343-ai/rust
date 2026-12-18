//! Windows CE-specific extensions to primitives in the [`std::thread`]
//! module.
//!
//! [`std::thread`]: crate::thread

use super::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle, base};
use crate::os::unix::thread::JoinHandleExt as _;
use crate::thread::JoinHandle;

#[stable(feature = "thread_extensions", since = "1.9.0")]
impl<T> AsRawHandle for JoinHandle<T> {
    /// The borrowed native thread handle behind this join handle, or
    /// null if the pthread layer has none for it.
    ///
    /// Classification: **Native**. The handle is owned by the
    /// pthread layer; do not close it, and do not use it after
    /// joining. To take ownership instead, use `IntoRawHandle`,
    /// which transfers the handle together with the join
    /// registration.
    fn as_raw_handle(&self) -> RawHandle {
        unsafe { base::__wince_pthread_to_handle(self.as_pthread_t()) }
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl<T> IntoRawHandle for JoinHandle<T> {
    /// Consumes the join handle, transferring ownership of the
    /// native thread handle to the caller.
    ///
    /// Classification: **Native**, with the join registration
    /// transferred as part of the same operation: the pthread layer
    /// removes its join record, arranges for the thread's result
    /// value and TLS cleanup to be dropped when the thread exits
    /// (the value itself is no longer retrievable — that is what
    /// giving up the `JoinHandle` means), and the caller becomes
    /// responsible for waiting on the handle (for example
    /// `WaitForSingleObject` through generated bindings) and
    /// closing it. The thread is not detached in the pthread sense
    /// and not joined; it runs to completion either way.
    ///
    /// # Panics
    ///
    /// Panics if the pthread layer holds no native handle for this
    /// thread (check `as_raw_handle()` for null first). On panic
    /// the pthread identity has already been consumed and cannot be
    /// recovered; the thread itself is unaffected.
    fn into_raw_handle(self) -> RawHandle {
        let thread = self.into_pthread_t();
        let handle = unsafe { base::__wince_pthread_detach_handle(thread) };
        assert!(
            !handle.is_null(),
            "pthread layer holds no native handle for this thread; \
             check as_raw_handle() for null before into_raw_handle()"
        );
        handle
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T> From<JoinHandle<T>> for OwnedHandle {
    /// Transfers the thread handle and join registration; see
    /// `IntoRawHandle for JoinHandle`.
    fn from(handle: JoinHandle<T>) -> OwnedHandle {
        unsafe { OwnedHandle::from_raw_handle(handle.into_raw_handle()) }
    }
}
