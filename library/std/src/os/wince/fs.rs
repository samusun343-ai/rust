#![stable(feature = "metadata_ext", since = "1.1.0")]
use crate::fs::{Metadata, OpenOptions};
use crate::sys::AsInnerMut;
use crate::sys::AsInner;
/// OS-specific extensions to [`fs::Metadata`].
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
}

/// Windows CE-specific extensions to [`OpenOptions`].
///
/// This is the analogue of `std::os::windows::fs::OpenOptionsExt`,
/// reduced to the parts that have a native meaning here.
/// `access_mode`, `custom_flags`, and `security_qos_flags` are not
/// provided yet. Their planned alternatives are translation layers:
/// a native access mask validated against the portable
/// `read`/`write`/`append` state, native flag bits translated to
/// the POSIX `O_*` word (already exposed on the unix trait), and
/// QoS bits validated against the single-user identity model
/// instead of security-descriptor impersonation. None of these
/// is accepted-and-ignored in the meantime.
///
/// The flag values are the native `FILE_SHARE_*` /
/// `FILE_ATTRIBUTE_*` constants; `std` does not define them (take them
/// from locally generated bindings).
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
}
