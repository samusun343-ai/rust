//! Windows CE-specific extensions to primitives in the [`std::ffi`] module.
//!
//! The native string form on Windows CE is UTF-16 (`wchar_t` is 2 bytes),
//! as on desktop Windows, so this module mirrors `std::os::windows::ffi`.
//! Unlike desktop Windows, however, the POSIX layer of the sysroot speaks
//! UTF-8: `OsStr`/`OsString` bytes, `argv`, and the environment are UTF-8
//! (see the toolchain contract). The conversions here are therefore
//! UTF-8 <-> UTF-16 transcoding, not a reinterpretation of the stored
//! bytes.
//!
//! Lossy edges, stated plainly instead of being papered over:
//!
//! * `encode_wide` decodes the `OsStr` bytes as UTF-8. Invalid sequences
//!   become U+FFFD, exactly as in [`str::from_utf8_lossy`]. A path that
//!   came from the filesystem is always valid UTF-8 (the POSIX layer
//!   converts names from UTF-16), so this only bites hand-built byte
//!   strings, which the POSIX layer would reject anyway.
//! * `from_wide` decodes UTF-16. Unpaired surrogates become U+FFFD,
//!   exactly as in [`String::from_utf16_lossy`]. There is no WTF-8-style
//!   round-tripping of unpaired surrogates through `OsString` on this
//!   target, because the bytes would not survive the POSIX layer.
//!
//! Neither conversion adds or strips a terminating NUL. Add `0` yourself
//! when handing the result to a native API that expects one.
//!
//! [`std::ffi`]: crate::ffi

#![stable(feature = "rust1", since = "1.0.0")]

use crate::ffi::{OsStr, OsString};
use crate::fmt;
use crate::iter::FusedIterator;
use crate::os::unix::ffi::OsStrExt as _;

/// Windows CE-specific extensions to [`OsString`].
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStringExt {
    /// Creates an `OsString` from a wide-character (UTF-16) slice.
    ///
    /// Unpaired surrogates are replaced with U+FFFD; see the module
    /// documentation. No terminating NUL is stripped: a trailing `0`
    /// in `wide` becomes a NUL character in the result.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn from_wide(wide: &[u16]) -> Self;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStringExt for OsString {
    fn from_wide(wide: &[u16]) -> OsString {
        OsString::from(String::from_utf16_lossy(wide))
    }
}

/// Windows CE-specific extensions to [`OsStr`].
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStrExt {
    /// Encodes this `OsStr` as wide characters (UTF-16).
    ///
    /// Invalid UTF-8 sequences are replaced with U+FFFD; see the module
    /// documentation. No terminating NUL is appended.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn encode_wide(&self) -> EncodeWide<'_>;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStrExt for OsStr {
    fn encode_wide(&self) -> EncodeWide<'_> {
        EncodeWide { inner: self.as_bytes().utf8_chunks(), pending: None, chunk: None, chunk_pos: 0 }
    }
}

/// An iterator over the UTF-16 encoding of an [`OsStr`].
///
/// Created by [`OsStrExt::encode_wide`].
#[stable(feature = "rust1", since = "1.0.0")]
pub struct EncodeWide<'a> {
    inner: crate::str::Utf8Chunks<'a>,
    // The second half of a surrogate pair, or the replacement character
    // queued behind a valid chunk. Kept as a tiny explicit state instead
    // of materializing a `Vec<u16>`.
    pending: Option<u16>,
    chunk: Option<crate::str::Utf8Chunk<'a>>,
    chunk_pos: usize,
}

#[stable(feature = "encode_wide_debug", since = "1.91.0")]
impl fmt::Debug for EncodeWide<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncodeWide").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Iterator for EncodeWide<'_> {
    type Item = u16;

    fn next(&mut self) -> Option<u16> {
        if let Some(unit) = self.pending.take() {
            return Some(unit);
        }
        loop {
            if self.chunk.is_none() {
                self.chunk = self.inner.next();
                self.chunk_pos = 0;
                if self.chunk.is_none() {
                    return None;
                }
            }
            let chunk = self.chunk.as_ref().unwrap();
            let valid = chunk.valid();
            if self.chunk_pos < valid.len() {
                let ch = valid[self.chunk_pos..].chars().next().unwrap();
                self.chunk_pos += ch.len_utf8();
                let mut buf = [0u16; 2];
                let units = ch.encode_utf16(&mut buf);
                if units.len() == 2 {
                    self.pending = Some(units[1]);
                }
                return Some(units[0]);
            }
            // Valid part exhausted: emit one U+FFFD for the invalid part
            // (if any), matching `from_utf8_lossy`, then move on.
            let invalid = !chunk.invalid().is_empty();
            self.chunk = None;
            if invalid {
                return Some(0xFFFD);
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // At least one unit per remaining chunk step is not guaranteed
        // cheaply; the upper bound is one unit per byte plus the pending
        // unit. Callers mostly `collect()`, which uses the upper bound
        // only as a capacity hint via `size_hint`'s lower bound, so keep
        // the lower bound honest and small.
        (0, None)
    }
}

#[stable(feature = "encode_wide_fused_iterator", since = "1.62.0")]
impl FusedIterator for EncodeWide<'_> {}
