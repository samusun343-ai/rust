//! Windows CE-specific extensions to primitives in the [`std::fs`]
//! module.
//!
//! Two shapes coexist here, deliberately: the `st_*` accessors are
//! the POSIX layer's view of a file (the same values
//! `std::os::unix::fs::MetadataExt` reports), and the
//! `file_attributes` / `*_time` / `file_size` accessors are the
//! native Windows CE view, mirroring `std::os::windows::fs::MetadataExt`.
//! They are captured together at stat time, so they describe the
//! same file at the same moment; neither is derived from the other
//! after the fact.
//!
//! [`std::fs`]: crate::fs

#![stable(feature = "metadata_ext", since = "1.1.0")]

use crate::ffi::c_int;
use crate::fs::{File, Metadata, OpenOptions, Permissions};
use crate::io;
use crate::os::fd::AsRawFd;
use crate::path::Path;
use crate::sys::AsInner;
use crate::sys::AsInnerMut;
use crate::sys::FromInner;

/// OS-specific extensions to [`fs::Metadata`].
///
/// The `st_*` methods are classification **Emulated**: the POSIX
/// layer's `stat` view (single-user identity, synthesized inode
/// numbers, and so on, exactly as the unix trait reports them).
/// The remaining methods are classification **Native**: the
/// `FILE_ATTRIBUTE_*` mask and `FILETIME` tick counts the native
/// filesystem recorded, captured with the stat. A tick count of 0
/// means the filesystem recorded no such time; it is returned as 0,
/// as on desktop Windows, not replaced with another time. See
/// [`Metadata::created`](crate::fs::Metadata::created) for the
/// portable creation-time accessor, which errors in that case
/// instead of returning the epoch.
///
/// [`fs::Metadata`]: crate::fs::Metadata
#[stable(feature = "metadata_ext", since = "1.1.0")]
pub trait MetadataExt {
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_dev(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ino(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mode(&self) -> u32;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_nlink(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_uid(&self) -> u32;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_gid(&self) -> u32;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_rdev(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_size(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_atime(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_atime_nsec(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mtime(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mtime_nsec(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ctime(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ctime_nsec(&self) -> i64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_blksize(&self) -> u64;
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_blocks(&self) -> u64;

    /// The native `FILE_ATTRIBUTE_*` mask. `std` does not define
    /// the attribute constants; take them from locally generated
    /// bindings.
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn file_attributes(&self) -> u32;

    /// Creation time as a `FILETIME` tick count (100 ns intervals
    /// since 1601-01-01), or 0 if none was recorded. Convert with
    /// `std::os::wince::time::SystemTimeExt::from_filetime_ticks`.
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn creation_time(&self) -> u64;

    /// Last access time as a `FILETIME` tick count, or 0 if none
    /// was recorded.
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn last_access_time(&self) -> u64;

    /// Last write time as a `FILETIME` tick count, or 0 if none
    /// was recorded.
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn last_write_time(&self) -> u64;

    /// The native 64-bit file size. This is the same size
    /// [`Metadata::len`] reports; it is not a different quantity.
    ///
    /// [`Metadata::len`]: crate::fs::Metadata::len
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn file_size(&self) -> u64;
}
#[stable(feature = "metadata_ext", since = "1.1.0")]
impl MetadataExt for Metadata {
    fn st_dev(&self) -> u64 {
        self.as_inner().as_inner().st_dev as u64
    }
    fn st_ino(&self) -> u64 {
        self.as_inner().as_inner().st_ino as u64
    }
    fn st_mode(&self) -> u32 {
        self.as_inner().as_inner().st_mode as u32
    }
    fn st_nlink(&self) -> u64 {
        self.as_inner().as_inner().st_nlink as u64
    }
    fn st_uid(&self) -> u32 {
        self.as_inner().as_inner().st_uid as u32
    }
    fn st_gid(&self) -> u32 {
        self.as_inner().as_inner().st_gid as u32
    }
    fn st_rdev(&self) -> u64 {
        self.as_inner().as_inner().st_rdev as u64
    }
    fn st_size(&self) -> u64 {
        self.as_inner().as_inner().st_size as u64
    }
    fn st_atime(&self) -> i64 {
        self.as_inner().as_inner().st_atim.tv_sec as i64
    }
    fn st_atime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_atim.tv_nsec as i64
    }
    fn st_mtime(&self) -> i64 {
        self.as_inner().as_inner().st_mtim.tv_sec as i64
    }
    fn st_mtime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_mtim.tv_nsec as i64
    }
    fn st_ctime(&self) -> i64 {
        self.as_inner().as_inner().st_ctim.tv_sec as i64
    }
    fn st_ctime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_ctim.tv_nsec as i64
    }
    fn st_blksize(&self) -> u64 {
        self.as_inner().as_inner().st_blksize as u64
    }
    fn st_blocks(&self) -> u64 {
        self.as_inner().as_inner().st_blocks as u64
    }
    fn file_attributes(&self) -> u32 {
        // Native metadata is captured with every stat on this
        // target; the fallback is only for a `Metadata` that did
        // not come from a stat entry point, where the honest
        // attributes are the ones the mode itself states
        // (read-only, directory) and nothing more is claimed.
        match self.as_inner().native() {
            Some(native) => native.attributes,
            None => {
                let mode = self.st_mode();
                let mut attributes = 0u32;
                if mode & 0o222 == 0 {
                    attributes |= 0x1; // FILE_ATTRIBUTE_READONLY
                }
                if mode & 0o170000 == 0o040000 {
                    attributes |= 0x10; // FILE_ATTRIBUTE_DIRECTORY
                }
                attributes
            }
        }
    }
    fn creation_time(&self) -> u64 {
        self.as_inner().native().map_or(0, |native| native.creation_ticks)
    }
    fn last_access_time(&self) -> u64 {
        self.as_inner().native().map_or(0, |native| native.access_ticks)
    }
    fn last_write_time(&self) -> u64 {
        self.as_inner().native().map_or(0, |native| native.write_ticks)
    }
    fn file_size(&self) -> u64 {
        self.as_inner().native().map_or_else(|| self.st_size(), |native| native.file_size)
    }
}

/// Windows CE-specific extensions to [`Permissions`].
///
/// Classification: **Native** for the attribute mask, **Partial**
/// in that only the read-only attribute has a portable mode
/// meaning. A `Permissions` obtained from metadata carries the
/// native `FILE_ATTRIBUTE_*` mask alongside the mode; applying it
/// with `set_permissions` applies both. A `Permissions` built from
/// a mode alone carries no mask ([`file_attributes`] returns
/// `None`), and applying it leaves non-read-only attributes alone
/// rather than clearing them to a fabricated mask.
///
/// [`file_attributes`]: PermissionsExt::file_attributes
#[stable(feature = "fs_ext", since = "1.1.0")]
pub impl(self) trait PermissionsExt {
    /// The native `FILE_ATTRIBUTE_*` mask carried by this value,
    /// or `None` if it was built from a mode alone and therefore
    /// makes no claim about attributes beyond read-only.
    #[stable(feature = "fs_ext", since = "1.1.0")]
    fn file_attributes(&self) -> Option<u32>;

    /// Sets the native attribute mask to apply with this value.
    /// The read-only bit is mirrored into the mode, so
    /// [`Permissions::readonly`] and the mask cannot disagree.
    /// Unknown or unsettable attribute bits make the eventual
    /// `set_permissions` call fail; they are not dropped here.
    #[stable(feature = "fs_ext", since = "1.1.0")]
    fn set_file_attributes(&mut self, attributes: u32);

    /// Creates a `Permissions` carrying the given native attribute
    /// mask. The mode is the ordinary file mode, with write bits
    /// removed iff the read-only attribute is set.
    #[stable(feature = "fs_ext", since = "1.1.0")]
    fn from_file_attributes(attributes: u32) -> Self;
}

#[stable(feature = "fs_ext", since = "1.1.0")]
impl PermissionsExt for Permissions {
    fn file_attributes(&self) -> Option<u32> {
        self.as_inner().file_attributes()
    }

    fn set_file_attributes(&mut self, attributes: u32) {
        self.as_inner_mut().set_file_attributes(attributes);
    }

    fn from_file_attributes(attributes: u32) -> Permissions {
        Permissions::from_inner(crate::sys::fs::FilePermissions::from_file_attributes(attributes))
    }
}

/// Windows CE-specific extensions to [`File`], mirroring
/// `std::os::windows::fs::FileExt`.
///
/// Classification: **Emulated**. The sysroot performs the seek and
/// the transfer as one fd-table operation, so the cursor movement
/// below is atomic with respect to other operations through the
/// same descriptor, as the desktop overlapped-offset form is.
#[stable(feature = "file_offset", since = "1.15.0")]
pub impl(self) trait FileExt {
    /// Seeks to `offset` and reads into `buf`, returning the number
    /// of bytes read. The file cursor ends at `offset` plus the
    /// number of bytes read. This is *not* `read_at`: the cursor
    /// moves, exactly as the desktop `seek_read` moves it. A short
    /// read is not an error.
    #[stable(feature = "file_offset", since = "1.15.0")]
    fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;

    /// Seeks to `offset` and writes `buf`, returning the number of
    /// bytes written. The file cursor ends at `offset` plus the
    /// number of bytes written. This is *not* `write_at`: the
    /// cursor moves. A short write is not an error. On a file
    /// opened for append, the append semantics of the descriptor
    /// win over `offset`, as they do for `write_at`.
    #[stable(feature = "file_offset", since = "1.15.0")]
    fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
}

#[stable(feature = "file_offset", since = "1.15.0")]
impl FileExt for File {
    fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        // Sysroot base contract: seek to `offset` and read, as one
        // fd-table operation; returns the byte count or -1 with
        // `errno` set, and leaves the cursor after the bytes read.
        unsafe extern "C" {
            fn __wince_seek_read(fd: c_int, buf: *mut u8, len: usize, offset: u64) -> isize;
        }
        let len = buf.len().min(isize::MAX as usize);
        let rc = unsafe { __wince_seek_read(self.as_raw_fd(), buf.as_mut_ptr(), len, offset) };
        if rc < 0 { Err(io::Error::last_os_error()) } else { Ok(rc as usize) }
    }

    fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        // Sysroot base contract: seek to `offset` and write, as one
        // fd-table operation; returns the byte count or -1 with
        // `errno` set, and leaves the cursor after the bytes
        // written. Append-mode descriptors append instead.
        unsafe extern "C" {
            fn __wince_seek_write(fd: c_int, buf: *const u8, len: usize, offset: u64) -> isize;
        }
        let len = buf.len().min(isize::MAX as usize);
        let rc = unsafe { __wince_seek_write(self.as_raw_fd(), buf.as_ptr(), len, offset) };
        if rc < 0 { Err(io::Error::last_os_error()) } else { Ok(rc as usize) }
    }
}

/// Creates a symbolic link to a file, mirroring
/// `std::os::windows::fs::symlink_file`.
///
/// Classification: **Emulated**. The link is stored by the sysroot
/// POSIX layer with its target verbatim (relative targets stay
/// relative) and the declared target kind recorded, which the
/// native link representation needs at creation time. Path
/// resolution follows the link, `symlink_metadata` reports it as a
/// symlink, and `read_link` returns the stored target, exactly as
/// for `std::os::unix::fs::symlink`; the file/directory distinction
/// records the target kind and does not change those semantics.
/// Declaring the wrong kind is not checked against the target,
/// which may not exist yet, as on desktop Windows.
#[stable(feature = "symlink", since = "1.1.0")]
pub fn symlink_file<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    crate::sys::fs::symlink_wince(original.as_ref(), link.as_ref(), false)
}

/// Creates a symbolic link to a directory, mirroring
/// `std::os::windows::fs::symlink_dir`.
///
/// Classification: **Emulated**; see [`symlink_file`].
#[stable(feature = "symlink", since = "1.1.0")]
pub fn symlink_dir<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    crate::sys::fs::symlink_wince(original.as_ref(), link.as_ref(), true)
}

/// Windows CE-specific extensions to [`OpenOptions`].
///
/// This is the analogue of `std::os::windows::fs::OpenOptionsExt`.
/// Classification: **Native** for `share_mode`/`attributes`,
/// **Partial** for `access_mode`/`custom_flags`/`security_qos_flags`:
/// those masks are validated and translated by the sysroot open
/// contract against what Windows CE and the single-user identity
/// model can honor, and bits that cannot be honored make `open`
/// fail with an error. Nothing here is accepted-and-ignored. Note
/// the name collision with the unix trait: this `custom_flags`
/// takes the native `FILE_FLAG_*` mask (`u32`), the unix one takes
/// POSIX `O_*` flags (`i32`); import the trait whose flags you mean.
///
/// The flag values are the native `FILE_SHARE_*` /
/// `FILE_ATTRIBUTE_*` / `GENERIC_*` / `FILE_FLAG_*` / `SECURITY_*`
/// constants; `std` does not define them (take them from locally
/// generated bindings).
#[stable(feature = "open_options_ext", since = "1.10.0")]
pub impl(self) trait OpenOptionsExt {
    /// Sets the native share mode: which operations other openers may
    /// perform while this file is open.
    ///
    /// The default, if this is never called, is the POSIX layer
    /// default (share read and write), which is what makes ordinary
    /// POSIX open/unlink/rename behavior work. Passing `0` requests
    /// exclusive access. Only the read/write share bits exist on
    /// Windows CE; in particular there is no share-delete bit, and
    /// passing it (or any other unknown bit) makes `open` fail with
    /// an error rather than being silently dropped. Note the
    /// interaction with POSIX semantics: an exclusively-opened file
    /// cannot be unlinked or renamed by name until it is closed,
    /// including by this same process.
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn share_mode(&mut self, val: u32) -> &mut Self;

    /// Sets the native file attributes to apply when the file is
    /// created.
    ///
    /// Attributes are only applied on creation; opening an existing
    /// file does not change its attributes (use the portable
    /// `set_permissions` for the read-only bit, which is the only
    /// attribute POSIX permissions map to). Unknown attribute bits
    /// make `open` fail with an error rather than being silently
    /// dropped.
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn attributes(&mut self, val: u32) -> &mut Self;

    /// Sets the native desired-access mask (`GENERIC_READ`,
    /// `GENERIC_WRITE`, `GENERIC_EXECUTE`, `GENERIC_ALL`, and the
    /// specific rights such as `FILE_APPEND_DATA`).
    ///
    /// When set, this overrides the portable
    /// `read`/`write`/`append` booleans, as on desktop Windows:
    /// the sysroot derives the descriptor's access from the mask.
    /// A mask with no read, write, or append meaning (for example
    /// execute-only, or zero) combined with `create`/`truncate`
    /// makes `open` fail, as does any bit the sysroot cannot honor
    /// with the requested creation mode. `GENERIC_EXECUTE` alone
    /// opens the file for execute access where the native layer
    /// supports it and does not silently become read access.
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn access_mode(&mut self, val: u32) -> &mut Self;

    /// Sets the native `FILE_FLAG_*` mask (for example
    /// `FILE_FLAG_WRITE_THROUGH`, `FILE_FLAG_RANDOM_ACCESS`,
    /// `FILE_FLAG_SEQUENTIAL_SCAN`, `FILE_FLAG_DELETE_ON_CLOSE`,
    /// `FILE_FLAG_BACKUP_SEMANTICS`, `FILE_FLAG_OPEN_REPARSE_POINT`,
    /// `FILE_FLAG_NO_BUFFERING`, `FILE_FLAG_OVERLAPPED`).
    ///
    /// Each bit is translated to the POSIX-layer behavior with the
    /// same meaning where one exists (write-through to synchronous
    /// writes, delete-on-close to unlink-on-last-close, overlapped
    /// to a nonblocking descriptor, and so on); a bit with no honest
    /// translation on this target, or an unknown bit, makes `open`
    /// fail rather than being dropped. This overwrites any
    /// previously set native custom flags; it does not affect the
    /// POSIX `O_*` flags set through the unix trait.
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn custom_flags(&mut self, val: u32) -> &mut Self;

    /// Sets the native security quality-of-service flags
    /// (`SECURITY_SQOS_PRESENT` combined with an impersonation
    /// level).
    ///
    /// Windows CE here is single-user: there is no second identity
    /// to impersonate. The anonymous and identification levels,
    /// which claim no more than the caller's own identity, are
    /// honored as such; impersonation and delegation levels make
    /// `open` fail with a permission error rather than being
    /// silently downgraded to the caller's identity, and malformed
    /// flag combinations (a level without `SECURITY_SQOS_PRESENT`,
    /// unknown bits) fail as invalid input.
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn security_qos_flags(&mut self, val: u32) -> &mut Self;
}

#[stable(feature = "open_options_ext", since = "1.10.0")]
impl OpenOptionsExt for OpenOptions {
    fn share_mode(&mut self, share: u32) -> &mut OpenOptions {
        self.as_inner_mut().share_mode(share);
        self
    }

    fn attributes(&mut self, attributes: u32) -> &mut OpenOptions {
        self.as_inner_mut().attributes(attributes);
        self
    }

    fn access_mode(&mut self, access_mode: u32) -> &mut OpenOptions {
        self.as_inner_mut().access_mode(access_mode);
        self
    }

    fn custom_flags(&mut self, flags: u32) -> &mut OpenOptions {
        self.as_inner_mut().wince_custom_flags(flags);
        self
    }

    fn security_qos_flags(&mut self, flags: u32) -> &mut OpenOptions {
        self.as_inner_mut().security_qos_flags(flags);
        self
    }
}
