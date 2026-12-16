// Baseline settings for Windows CE targets using our LLVM fork
// (WinCE triple, COFF, subsystem windowsce, ordinal imports, EHABI).
//
// Design: design/rust-toolchain.md / design/rust-target.md in the
// llvm-wince sandbox. The linker is LLD, driven through the clang
// driver (which supplies crt/sysroot/import-lib defaults), so the
// linker flavor is the GNU cc flavor and the driver is told the
// target triple explicitly.
//
// Full-support goal (not a minimal/no_std-only target): complete
// core/alloc, full std (io/fs/thread/sync/net/time/process/env/args/
// rand; Unsupported only where the OS has no such facility),
// panic=unwind via EHABI (shared with C++ exceptions, catch_unwind),
// emutls TLS, lock-based __atomic_* atomics (Arc etc. usable),
// `cargo build` in one step, and DLL generation (cdylib with ordinal
// exports). The values marked INITIAL below are starting values only,
// to be flipped as the corresponding pieces land; they must not be
// read as the final shape of the target.

use crate::spec::{
    BinaryFormat, Cc, DebuginfoKind, Env, LinkerFlavor, Lld, Os, PanicStrategy, RelocModel,
    TargetOptions,
};

pub(crate) fn opts() -> TargetOptions {
    // Note: link_args takes the Lld::No flavor and registers the
    // same args for the Lld::Yes flavor as well.
    let pre_link_args = TargetOptions::link_args(
        LinkerFlavor::Gnu(Cc::Yes, Lld::No),
        &["--target=armv5te-unknown-wince"],
    );

    TargetOptions {
        os: Os::Wince,
        // No environment suffix: our libc is neither msvc nor gnu, and
        // an env would trigger wrong cfg(target_env) branches in crates.
        env: Env::Unspecified,
        vendor: "unknown".into(),
        // Neither "windows" nor "unix" family: both would make crates
        // take desktop-Win32 / POSIX-desktop branches that do not hold
        // here. Revisit when the std PAL lands.
        families: Default::default(),
        linker_flavor: LinkerFlavor::Gnu(Cc::Yes, Lld::Yes),
        // The bundled clang driver; it invokes LLD with WinCE defaults.
        linker: Some("clang".into()),
        pre_link_args,
        binary_format: BinaryFormat::Coff,
        is_like_windows: true,
        // INITIAL: DLL generation (cdylib, ordinal exports) is part of
        // the full-support goal; flip to true when the DLL link path
        // (crt0_dll, export handling) is wired up for Rust.
        dynamic_linking: false,
        executables: true,
        dll_prefix: "".into(),
        dll_suffix: ".dll".into(),
        exe_suffix: ".exe".into(),
        staticlib_prefix: "lib".into(),
        staticlib_suffix: ".a".into(),
        // Static, self-contained executables are the default shape.
        crt_static_default: true,
        crt_static_respected: true,
        relocation_model: RelocModel::Static,
        // INITIAL: panic=unwind via EHABI (shared with C++ exceptions,
        // catch_unwind) is part of the full-support goal; abort only
        // until the unwind runtime is wired up for Rust.
        panic_strategy: PanicStrategy::Abort,
        requires_uwtable: true,
        eh_frame_header: false,
        debuginfo_kind: DebuginfoKind::Dwarf,
        emit_debug_gdb_scripts: false,
        // TLS goes through emutls (__emutls_get_address from
        // compiler-rt/libc), not the PE TLS directory.
        tls_model: crate::spec::TlsModel::Emulated,
        has_thread_local: true,
        // crt0 provides argc/argv (UTF-8 converted) to main.
        main_needs_argc_argv: true,
        // The bundled clang driver supplies the default libraries
        // (crt0/libc/libm/libunwind/builtins and the coredll/ws2
        // import libs) for this target; -nodefaultlibs would strip
        // mainCRTStartup and the EHABI unwind helpers from every
        // link, including no_std ones.
        no_default_libraries: false,
        ..Default::default()
    }
}
