//! Windows CE-specific extensions to primitives in the [`std::time`] module.
//!
//! Native Windows CE timestamps are `FILETIME` values: unsigned 64-bit
//! counts of 100-nanosecond intervals since 1601-01-01T00:00:00Z. The
//! POSIX layer already converts them to `timespec` for `stat` and
//! `clock_gettime`, so portable code never needs this module. It exists
//! for code that talks to native APIs (through locally generated
//! bindings) and receives or must produce raw `FILETIME` ticks.
//!
//! The tick count is exposed as a plain `u64`, mirroring
//! `std::os::windows::fs::MetadataExt`, which returns `FILETIME` ticks
//! as `u64` rather than defining a public `FILETIME` struct. The
//! two-`u32` struct layout belongs to the native bindings, not to `std`.
//!
//! [`std::time`]: crate::time

#![stable(feature = "rust1", since = "1.0.0")]

use crate::time::{Duration, SystemTime, UNIX_EPOCH};

/// Seconds between the `FILETIME` epoch (1601-01-01) and the Unix epoch
/// (1970-01-01).
const FILETIME_EPOCH_OFFSET_SECS: u64 = 11_644_473_600;
/// `FILETIME` ticks (100 ns units) per second.
const TICKS_PER_SEC: u64 = 10_000_000;

/// Windows CE-specific extensions to [`SystemTime`].
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait SystemTimeExt {
    /// Converts this time to a `FILETIME` tick count: 100-nanosecond
    /// intervals since 1601-01-01T00:00:00Z.
    ///
    /// Returns `None` if the time is before the `FILETIME` epoch or
    /// past the largest representable tick count. Sub-100ns precision
    /// is truncated, as `FILETIME` cannot represent it. Note that a
    /// tick count of 0 is also how the filesystem reports "no time
    /// recorded"; this conversion does not special-case it.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn to_filetime_ticks(&self) -> Option<u64>;

    /// Creates a `SystemTime` from a `FILETIME` tick count: 100-nanosecond
    /// intervals since 1601-01-01T00:00:00Z.
    ///
    /// Returns `None` if the tick count is past the largest time
    /// `SystemTime` can represent on this target. A tick count of 0
    /// converts to 1601-01-01; callers that treat 0 as "unset" (as the
    /// filesystem does) must check for it themselves.
    #[stable(feature = "rust1", since = "1.0.0")]
    fn from_filetime_ticks(ticks: u64) -> Option<SystemTime>;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl SystemTimeExt for SystemTime {
    fn to_filetime_ticks(&self) -> Option<u64> {
        // Seconds since the FILETIME epoch, as a signed value so times
        // before 1601 are detected instead of wrapping.
        let (secs, nanos) = match self.duration_since(UNIX_EPOCH) {
            Ok(d) => (i128::from(d.as_secs()), d.subsec_nanos()),
            Err(e) => {
                let d = e.duration();
                if d.subsec_nanos() == 0 {
                    (-i128::from(d.as_secs()), 0)
                } else {
                    // duration_since reports the magnitude; a time
                    // 1.5 s before the epoch is secs = -2, nanos = 0.5e9
                    // in floor form.
                    (-i128::from(d.as_secs()) - 1, 1_000_000_000 - d.subsec_nanos())
                }
            }
        };
        let secs = secs + i128::from(FILETIME_EPOCH_OFFSET_SECS);
        if secs < 0 {
            return None;
        }
        let ticks = u64::try_from(secs).ok()?.checked_mul(TICKS_PER_SEC)?;
        ticks.checked_add(u64::from(nanos / 100))
    }

    fn from_filetime_ticks(ticks: u64) -> Option<SystemTime> {
        let secs = ticks / TICKS_PER_SEC;
        let nanos = ((ticks % TICKS_PER_SEC) * 100) as u32;
        if secs >= FILETIME_EPOCH_OFFSET_SECS {
            UNIX_EPOCH.checked_add(Duration::new(secs - FILETIME_EPOCH_OFFSET_SECS, nanos))
        } else {
            // Before the Unix epoch: subtract the remaining distance.
            // `checked_sub` on SystemTime is not available on all
            // targets' internal representation, so go through the
            // duration-before-epoch form.
            let before = Duration::new(FILETIME_EPOCH_OFFSET_SECS - secs, 0)
                .checked_sub(Duration::new(0, nanos))?;
            UNIX_EPOCH.checked_sub(before)
        }
    }
}
