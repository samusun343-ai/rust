//! Windows CE-specific extensions to primitives in the [`std::thread`]
//! module.
//!
//! [`std::thread`]: crate::thread

use super::io::{AsRawHandle, RawHandle, base};
use crate::os::unix::thread::JoinHandleExt as _;
use crate::thread::JoinHandle;

#[stable(feature = "thread_extensions", since = "1.9.0")]
impl<T> AsRawHandle for JoinHandle<T> {
    /// The borrowed native thread handle behind this join handle, or
    /// null if the pthread layer has none for it.
    ///
    /// The handle is owned by the pthread layer; do not close it, and
    /// do not use it after joining. `IntoRawHandle` for
    /// `JoinHandle` is not provided yet, because the result value
    /// and TLS cleanup are owned by the pthread layer's descriptor;
    /// transferring the bare handle alone would orphan them. Use
    /// `std::os::unix::thread::JoinHandleExt::into_pthread_t` if you
    /// need to take over the pthread identity itself.
    fn as_raw_handle(&self) -> RawHandle {
        unsafe { base::__wince_pthread_to_handle(self.as_pthread_t()) }
    }
}
