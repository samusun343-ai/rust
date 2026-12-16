//! Windows CE on ARMv5TE (ARM926EJ-S: Thumb-1 only, no LDREX/STREX,
//! no FPU, soft-float, wchar_t is 2 bytes).
//!
//! Requires our LLVM fork, which knows the `armv5te-unknown-wince`
//! triple (COFF, subsystem windowsce, ordinal imports, EHABI).

use crate::spec::{Arch, CfgAbi, FloatAbi, Target, TargetMetadata, TargetOptions, base};

pub(crate) fn target() -> Target {
    Target {
        llvm_target: "armv5te-unknown-wince".into(),
        metadata: TargetMetadata {
            description: Some("Armv5TE Windows CE".into()),
            tier: Some(3),
            host_tools: Some(false),
            // Full std (io/fs/thread/sync/net/time/process/env/
            // args/rand) on the unix PAL over our POSIX sysroot;
            // provided by our toolchain bundle.
            std: Some(true),
        },
        pointer_width: 32,
        // Measured from our clang 23.1.7
        // (-target armv5te-unknown-wince -emit-llvm); identical to
        // armv5te-unknown-linux-gnueabi.
        data_layout: "e-m:e-p:32:32-Fi8-i64:64-v128:64:128-a:0:32-n32-S64".into(),
        arch: Arch::Arm,
        options: TargetOptions {
            cpu: "arm926ej-s".into(),
            cfg_abi: CfgAbi::Eabi,
            llvm_floatabi: Some(FloatAbi::Soft),
            features: "+soft-float,+strict-align".into(),
            // ARMv5TE has no LDREX/STREX: no hardware CAS. With
            // atomic_cas enabled and max_atomic_width 32, LLVM lowers
            // CAS (and 64-bit atomics) to lock-based __atomic_* calls
            // from compiler-rt, sharing the lock pool with C/C++
            // atomics; that is what makes Arc and friends usable on
            // this CPU. (Same arrangement as espidf and as
            // armv5te-unknown-linux-gnueabi's compiler-builtins
            // atomics.)
            atomic_cas: true,
            max_atomic_width: Some(32),
            has_thumb_interworking: true,
            ..base::wince::opts()
        },
    }
}
