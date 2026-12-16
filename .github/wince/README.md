# WinCE std vendoring (generated at build time)

`library/Cargo.toml` patches crates-io `libc` to `library/libc`.
That directory is not committed; it is generated before the build by
`vendor-libc.sh` (crates.io libc 0.2.189 + `02-libc-crate-wince.patch`,
the `target_os = "wince"` module). CI runs it automatically; for a
manual build run `sh .github/wince/vendor-libc.sh .` first.
`05-backtrace-wince.patch` is applied to the `library/backtrace`
submodule the same way (COFF object + mmap_unix selection).

These patches are LLM-generated. Per the rust upstream LLM usage
policy they must not be submitted upstream (rust-lang/rust, the libc
crate, backtrace-rs) without disclosure and a named reviewer. They
are for this fork's WinCE toolchain only.
