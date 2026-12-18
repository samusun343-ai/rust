# os::wince completion — changes and sysroot base contracts

Scope: the 22 remaining `std::os::wince` items (#12, 13, 15, 19, 20, 21,
22, 24, 27, 28, 31, 32, 33, 35, 37, 39, 40, 41, 43, 44, 45, 47, 48, 49).
Edits are confined to `rust-src/`; no push/CI/QEMU was run, and this tree
has no Rust toolchain, so nothing here is compile-verified yet.

Classification labels used in doc comments: **Native** (the native
object/value itself), **Emulated** (same meaning provided by the sysroot
POSIX layer), **Partial** (the capability, with a stated difference),
**Conditional** (works for the values this target can honor, errors for
the rest). No item ends at `Unsupported` as a final state, and no API
returns a value of a different meaning than its name states; where a
value cannot be had honestly, the API errors or returns `None`/null as
documented.

## Item map

| # | Item | Where | Class |
|---|------|-------|-------|
| 12 | `OwnedHandle::try_clone` (+ `BorrowedHandle::try_clone_to_owned`) | `os/wince/io.rs` | Native |
| 13 | `StdioExt::{std_handle,set_std_handle}` for Stdin/Stdout/Stderr | `os/wince/io.rs` | Emulated |
| 15 | `Child: IntoRawHandle`, `From<Child> for OwnedHandle` | `os/wince/process.rs` | Native |
| 19 | `CommandExt::{desktop,show_window}` | `os/wince/process.rs`, spawn attrs | Conditional / Native |
| 20 | `CommandExt::{raw_arg,force_quotes,async_pipes}` | `os/wince/process.rs`, `sys/process` | Native / Native / Partial |
| 21 | `ExitStatusExt::{native_code,from_native_code}` | `os/wince/process.rs`, `sys/process/unix/unix.rs` | Native |
| 22 | uid/gid/groups/chroot/pre_exec alternatives | `sys/process/unix/unix.rs` (identity validation, chroot attr, pre_exec refusal), `CommandExt::pre_spawn`, unix trait doc notes | Conditional / Emulated / Partial |
| 24 | `JoinHandle: IntoRawHandle`, `From<JoinHandle<T>> for OwnedHandle` | `os/wince/thread.rs` | Native |
| 27 | windows-shaped `MetadataExt` (`file_attributes`, `creation_time`, `last_access_time`, `last_write_time`, `file_size`; `st_*` kept) | `os/wince/fs.rs`, native capture in `sys/fs/unix.rs` | Native (st_*: Emulated) |
| 28 | `PermissionsExt::{file_attributes,set_file_attributes,from_file_attributes}` | `os/wince/fs.rs`, `sys/fs/unix.rs` | Native / Partial |
| 31 | `OpenOptionsExt::{access_mode,custom_flags,security_qos_flags}` | `os/wince/fs.rs`, `__wince_open_ex` in `sys/fs/unix.rs` | Partial |
| 32 | `FileExt::{seek_read,seek_write}` | `os/wince/fs.rs` | Emulated |
| 33 | `symlink_file` / `symlink_dir` | `os/wince/fs.rs`, `sys::fs::symlink_wince` | Emulated |
| 35 | `chroot` / `mkfifo` gate removal | `sys/fs/unix.rs` wince branches, unix fs doc notes | Emulated |
| 37 | `Metadata::created()` | `sys/fs/unix.rs` `FileAttr::created` wince branch | Native, Conditional (0 ticks = not recorded → error) |
| 39 | ancillary crossing | `os/unix/net/mod.rs` cfg (wince enabled), `os/wince/net.rs` helpers, `From` conversions in `os/wince/io.rs` | Emulated |
| 40 | env block | `CommandExt::env_block`, `current_env_block()`, parse in `sys/process/unix/common.rs` | Native form / Emulated transport |
| 41 | raw command line | `raw_command_line()` / `command_line()` in `os/wince/process.rs` (`__wince_current_command_line` contract: sysroot composes quoted module path + `GetCommandLineW` arguments, descriptor tokens stripped; CE's native string is arguments-only and empty with no arguments, so it is never returned as-is; unobtainable panics, never empty) | Native + Emulated correction |
| 43 | `error_from_last_error` (+ `error_from_native_code`) | `os/wince/io.rs` | Emulated (translation) |
| 44 | `wsa_get_last_error` (+ `error_from_wsa_last_error`) | `os/wince/io.rs` | Native / Emulated |
| 45 | `raw::HMODULE` + conversions + `current_module()` | `os/wince/raw.rs` | Native |
| 47 | `os::wince::sync` named Mutex/Event/Semaphore | `os/wince/sync.rs` (new) | Native |
| 48 | IsTerminal / virtual console linkage | `os/wince/console.rs` predicate + `isatty` contract below | Emulated |
| 49 | `os::wince::console` virtual console | `os/wince/console.rs` (new) | Emulated |

Also: `os/wince/mod.rs` registers `console`/`sync` and extends the
prelude (`FileExt`, `PermissionsExt`, `StdioExt`, `CommandExt`,
`ExitStatusExt`).

## Conventions for all contracts

- C ABI, `extern "C"`. Paths are NUL-terminated UTF-8 (POSIX layer
  form); names/titles/command lines are NUL-terminated UTF-16.
- Fallible functions return `0`/a handle/an fd on success and
  `-1`/null/`INVALID_SOCKET` on failure with `errno` set to the POSIX
  layer's errno for the condition, unless stated otherwise
  (spawn-attribute setters return the errno value directly, like the
  other `posix_spawnattr` setters).
- Unknown or unhonorable flag bits are an error, never silently
  dropped or approximated.
- Ownership transfers exactly as stated per function; on failure,
  ownership stays with the caller and the object is untouched.

## Pre-existing contracts (already declared before this change)

- `__wince_fd_to_handle(fd) -> HANDLE`, `__wince_fd_detach_handle(fd) -> HANDLE`,
  `__wince_handle_to_fd(handle) -> c_int`, and the socket trio
  `__wince_fd_to_socket` / `__wince_fd_detach_socket` / `__wince_socket_to_fd`:
  fd-table ↔ native object lookup/detach/adopt (see `os/wince/io.rs`).
- `__wince_pid_to_handle(pid) -> HANDLE`,
  `__wince_pthread_to_handle(thread) -> HANDLE`: borrowed lookups.
- `__wince_open(path, flags, mode, share_mode, attributes) -> c_int`:
  share-mode/attributes open. Still used when only those are set.
- `__wince_posix_spawnattr_set_creation_flags(attr, flags) -> c_int`.
- `__wince_ws2_closesocket(socket) -> c_int` (linked as `closesocket`).
- By-name coredll imports (sysroot import library): `CloseHandle`,
  `GetLastError`, `SetLastError`. This change adds one more by-name
  import of the same character (caller's own process, no fd-table
  knowledge): `GetModuleHandleW(name: *const u16) -> HMODULE`.
  (`GetCommandLineW` @1231 is not imported by std: its CE string
  is the arguments only, so the sysroot composes the full command
  line behind `__wince_current_command_line`, below.)

## Existing contracts whose signature this change assumes — confirm

These were stated to exist already; the signatures below are what the
new std code declares. If the sysroot side differs, reconcile here
first; std does not guess a second form.

- `__wince_duplicate_handle(handle: HANDLE) -> HANDLE`
  New owned duplicate of the same kernel object, same access rights;
  null + `errno` on failure. (#12)
- `__wince_child_native_exit_code(pid: c_int, code: *mut u32) -> c_int`
  0 and writes the native exit code; -1 + `errno` when the child has
  not exited, is unknown, or was signal-terminated without a native
  code. The code must remain available after `waitpid` reaps the
  child, until the pid is reused or the handle is detached via
  `__wince_pid_detach_handle`, because std captures it after the
  wait. Related encoding rule: the wait-status exit byte reported by
  `waitpid` is the low byte of the native code, except a nonzero code
  whose low byte is 0 is reported as `0xff`, so zero/nonzero (and
  therefore `ExitStatus::success`) is never lost. (#21)
- `__wince_ws2_get_last_error() -> c_int`
  Calling thread's Winsock error code (`WSAGetLastError`), separate
  from `errno` and `GetLastError`. (#44)

## New contracts defined by this change (sysroot/llvm side to implement)

### Handles, stdio, errors (`os/wince/io.rs`)

- `__wince_pid_detach_handle(pid: c_int) -> HANDLE`
  Transfers the child's process handle and wait responsibility to the
  caller and removes the spawn-registry entry (no reaping, native
  exit code no longer available). Null on failure, registry
  untouched. (#15)
- `__wince_pthread_detach_handle(thread: pthread_t) -> HANDLE`
  Transfers the thread handle and removes the join registration; the
  layer drops the result value and runs TLS cleanup when the thread
  exits. Null on failure, registration untouched. (#24)
- `__wince_std_handle(which: c_int) -> HANDLE`
  Borrowed native handle behind std slot 0/1/2; null when synthetic
  or detached. Must not be closed by the caller. (#13)
- `__wince_set_std_handle(which: c_int, handle: HANDLE) -> c_int`
  Replaces std slot 0/1/2 with a duplicate of `handle` (caller keeps
  the original); null detaches to the null device (read = EOF,
  write = discard, `isatty` = false). The fd-table slot and the
  native std handle change together. 0, or -1 + `errno` with the
  slot unchanged. (#13, #48)
- `__wince_native_error_to_errno(code: u32) -> c_int`
  The single native-code → errno mapping (covers `GetLastError` and
  Winsock codes). Returns 0 when there is no honest mapping; std
  then reports `Uncategorized` carrying the native code. (#43, #44)

### Filesystem (`sys/fs/unix.rs`, `os/wince/fs.rs`)

- `__wince_stat_ex(path, follow: c_int, stat: *mut stat64, native: *mut NativeFileAttr) -> c_int`
  `__wince_fstat_ex(fd, stat: *mut stat64, native: *mut NativeFileAttr) -> c_int`
  One query filling both the POSIX `stat` result and native metadata:
  `NativeFileAttr { attributes: u32, reserved: u32, creation_ticks: u64,
  access_ticks: u64, write_ticks: u64, file_size: u64 }` (`#[repr(C)]`,
  ticks are FILETIME, 0 = not recorded). For synthetic objects the
  sysroot reports the attributes/times it synthesizes for the POSIX
  layer; a stat the POSIX layer can answer must not fail here.
  (#27, #28, #37)
- `__wince_set_file_attributes(path, attributes: u32) -> c_int`
  `__wince_fset_file_attributes(fd, attributes: u32) -> c_int`
  Apply a `FILE_ATTRIBUTE_*` mask; unknown/unsettable bits are an
  error. Called after `chmod`/`fchmod` when a `Permissions` carrying
  a mask is applied. (#28)
- `__wince_open_ex(path, flags, mode, options: *const WinceOpenEx) -> c_int`
  `WinceOpenEx { share_mode: c_int, attributes: u32, access_mode: u32,
  custom_flags: u32, security_qos_flags: u32, present: u32 }`
  (`#[repr(C)]`; `present` bits 1/2/4/8/16 select the fields).
  Used when access_mode/custom_flags/security_qos_flags is set.
  `access_mode` (GENERIC_*/specific rights) overrides the POSIX
  access bits in `flags` and is validated against the creation mode
  in `flags`; execute-only or zero access with create/truncate is an
  error, and execute access must not silently become read access.
  `custom_flags` is the `FILE_FLAG_*` mask, each bit translated to
  the same-meaning POSIX behavior (write-through → synchronous,
  delete-on-close → unlink-on-last-close, overlapped → nonblocking
  descriptor, …) or an error. `security_qos_flags`: anonymous /
  identification levels honored (single-user identity),
  impersonation/delegation → permission error, malformed
  combinations → invalid input. (#31)
- `__wince_seek_read(fd, buf: *mut u8, len: usize, offset: u64) -> isize`
  `__wince_seek_write(fd, buf: *const u8, len: usize, offset: u64) -> isize`
  Seek + transfer as one fd-table operation; cursor ends after the
  bytes transferred; append-mode descriptors append on write.
  Byte count, or -1 + `errno`. (#32)
- `__wince_symlink(original, link, is_dir: c_int) -> c_int`
  Creates a link storing `original` verbatim (relative stays
  relative) with the declared target kind recorded; `EEXIST` if
  `link` exists. Resolution/`lstat`/`readlink` behave as for a POSIX
  symlink. (#33)
- `__wince_chroot(dir) -> c_int`
  Per-process root prefix in the POSIX layer: absolute POSIX paths
  in this process and in subsequently spawned children resolve under
  `dir`, `..` at the root stays. Native coredll paths are not
  rewritten (stated boundary). `dir` must exist and be a directory;
  failure leaves the previous root. Does not change cwd. (#35, #22)
- `__wince_mkfifo(path, mode: u32) -> c_int`
  FIFO node backed by a named pipe / loopback channel: blocking
  open rendezvous (unless `O_NONBLOCK`), ordered data, `stat`
  reports FIFO, `unlink` removes the node without disturbing open
  ends. `EEXIST` if `path` exists. (#35)

### Process (`sys/process/unix/{common,unix}.rs`, `os/wince/process.rs`)

Spawn-attribute setters return an errno value directly (0 = ok).

- `__wince_posix_spawnattr_set_show_window(attr, cmd_show: u16) -> c_int`
  `STARTF_USESHOWWINDOW` + `wShowWindow`; out-of-range values error. (#19)
- `__wince_posix_spawnattr_set_desktop(attr, desktop: *const c_char) -> c_int`
  Single desktop: naming it is ok, any other name errors. (#19)
- `__wince_posix_spawnattr_set_chroot(attr, dir: *const c_char) -> c_int`
  Child root prefix as in `__wince_chroot`; unset inherits the
  parent's prefix. Nonexistent/non-directory errors. (#22)
- `__wince_posix_spawnattr_set_arg_quoting(attr, modes: *const u8, len: usize) -> c_int`
  Per-argument quoting modes parallel to argv (index 0 = program):
  0 = quote normally, 1 = raw (verbatim), 2 = force quotes. The
  spawn layer builds the native command line accordingly. (#20)
- `__wince_current_identity(uid: *mut u32, gid: *mut u32, groups: *mut u32, capacity: usize) -> c_int`
  Reports the single-user identity the POSIX layer presents; returns
  the supplementary-group count (writing up to `capacity`), or -1 +
  `errno`. std validates `uid`/`gid`/`groups` spawn options against
  it: exact identity spawns, anything else is `PermissionDenied`. (#22)
- `__wince_strip_descriptor_tokens(cmdline: *const u16, out: *mut u16, capacity: usize) -> usize`
  Copies the native command line with the spawn layer's stdio
  descriptor tokens removed, NUL-terminated; returns the length in
  code units including the NUL. Null `out`/too-small `capacity`
  writes nothing and returns the required capacity. The token format
  is sysroot-owned; std never parses it. (#41)
- `__wince_current_command_line(out: *mut u16, capacity: usize) -> usize`
  This process's full command line: quoted module path (argv[0])
  plus the native `GetCommandLineW` arguments with descriptor
  tokens removed, NUL-terminated; returns the length including
  the NUL, two-call as above. CE's native string is arguments-only
  (empty for a no-argument process), so composing argv[0] is the
  sysroot's correction, not std's. Returns 0 when the command
  line cannot be obtained; std panics rather than returning an
  empty string as the command line. (#41)

No new contract for: `async_pipes` (parent pipe ends are made
nonblocking by std through the existing pipe layer), `env_block`
(parsed by std into the ordinary envp), `pre_spawn` (parent-side
closure run by std; `pre_exec` is refused by std with the alternative
named), identity validation logic (std, over
`__wince_current_identity`).

### Named synchronization objects (`os/wince/sync.rs`)

Creation returns an owned handle or null + `errno`; finding an
existing object of the same name and kind returns a handle to it and
sets `*already_exists = 1`. Opening a nonexistent name, or a name of
a different kind, fails. Null name = unnamed object. No security
descriptor: single-user, any process that knows the name can open it.

- `__wince_create_mutex(name: *const u16, initial_owner: c_int, already_exists: *mut c_int) -> HANDLE`
- `__wince_open_mutex(name: *const u16) -> HANDLE`
- `__wince_create_event(name, manual_reset: c_int, initial_state: c_int, already_exists: *mut c_int) -> HANDLE`
- `__wince_open_event(name) -> HANDLE`
- `__wince_create_semaphore(name, initial_count: c_int, maximum_count: c_int, already_exists: *mut c_int) -> HANDLE`
- `__wince_open_semaphore(name) -> HANDLE`
- `__wince_wait_for_single_object(handle, timeout_ms: u32) -> c_int`
  0 = signaled/acquired, 1 = timeout, 2 = abandoned mutex
  (ownership acquired), -1 + `errno`. `timeout_ms = 0xFFFF_FFFF`
  waits forever; std chunks longer finite timeouts itself.
- `__wince_release_mutex(handle) -> c_int` (error if not owner)
- `__wince_set_event(handle) -> c_int`,
  `__wince_reset_event(handle) -> c_int`,
  `__wince_pulse_event(handle) -> c_int`
- `__wince_release_semaphore(handle, release_count: c_int, previous_count: *mut c_int) -> c_int`
  Releasing past the maximum errors and changes nothing. (#47)

### Virtual console (`os/wince/console.rs`)

All return 0 or -1 + `errno`, except predicates (1/0) and title get.

- `__wince_console_attach() -> c_int` / `__wince_console_detach() -> c_int`
  Attach backs non-redirected std slots with the virtual console;
  detach turns console-backed slots into the null device. Double
  attach/detach is an error, not a no-op. Children inherit
  attachment unless stdio is redirected.
- `__wince_console_is_attached() -> c_int`
- `__wince_console_size(columns: *mut u16, rows: *mut u16) -> c_int`
- `__wince_console_set_size(columns: u16, rows: u16) -> c_int`
- `__wince_console_title(buf: *mut u16, capacity: usize) -> c_int`
  Two-call: null buf returns required length incl. NUL; otherwise
  writes the NUL-terminated title and returns its length incl. NUL.
  -1 + `errno` on error.
- `__wince_console_set_title(title: *const u16) -> c_int`
- `__wince_console_mode(which: c_int, mode: *mut u32) -> c_int`
- `__wince_console_set_mode(which: c_int, mode: u32) -> c_int`
  `which` = 0/1/2 (input/output/error); mode is the native
  `ENABLE_*` mask, unknown bits error.
- `__wince_console_handle(which: c_int) -> HANDLE`
  Borrowed handle behind a console stream; null when detached or
  that slot is redirected. Caller must not close it.
- `__wince_fd_is_terminal(fd: c_int) -> c_int`
  1 iff the descriptor is backed by the attached virtual console
  and not redirected. **Linkage requirement (#48):** the sysroot's
  `isatty` must report exactly this predicate, so portable
  `IsTerminal` (which goes through `isatty`) and
  `os::wince::console::is_terminal_fd` cannot disagree, and
  attach/detach/`set_std_handle` are immediately reflected in both.
  (#48, #49)

### Ancillary data (#39)

No new symbol. Enabling `unix_socket_ancillary_data` for wince
requires the sysroot's `sendmsg`/`recvmsg` to support `SCM_RIGHTS`:
sending a descriptor duplicates the native object into the receiving
process, where it arrives as a descriptor backed by the same kernel
object (synthetic descriptors either arrive synthetic or the send
fails with an error — never as a descriptor to a different object).
std provides the crossing to native form:
`os::wince::net::{handle_to_ancillary_fd, socket_to_ancillary_fd,
ancillary_fd_to_handle, ancillary_fd_to_socket}` and the `From`
conversions between `OwnedFd` and `OwnedHandle`/`OwnedSocket`.

## Notes / verification points for the integrating side

- Nothing was compiled (no toolchain in this tree). First build
  should watch: `sys::fs::FilePermissions` / `sys::process::ExitStatus`
  re-export paths used from `os/wince/{fs,process}.rs`; ancillary
  module internals under `target_os = "wince"` (only its cfg gate was
  changed here, its source was not in this tree); `libc` declarations
  assumed unchanged.
- `ExitStatus` equality now includes the captured native code on
  wince (derived `PartialEq` over wait status + `Option<u32>`).
- `Permissions` equality stays mode-only; a carried attribute mask is
  applied by `set_permissions` but is not part of identity.
