//! `__sync_*` libcalls for Windows CE on ARMv5TE.
//!
//! ARMv5TE has no LDREX/STREX, so LLVM lowers atomic RMW/CAS to libcalls.
//! The toolchain sysroot's compiler-rt provides the lock-based
//! `__atomic_*` family; the older `__sync_*` spellings that LLVM emits
//! for this target are implemented here on top of them (all `__sync_*`
//! operations are sequentially consistent). The locks live in the
//! sysroot compiler-rt, so Rust and C/C++ atomics on the same address
//! synchronize with each other within the process.

#![allow(non_snake_case)]

use core::ffi::c_int;

const SEQ_CST: c_int = 5;

unsafe extern "C" {
    fn __atomic_fetch_add_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_add_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_add_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_fetch_sub_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_sub_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_sub_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_fetch_and_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_and_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_and_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_fetch_or_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_or_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_or_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_fetch_xor_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_xor_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_xor_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_fetch_nand_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_fetch_nand_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_fetch_nand_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_exchange_1(ptr: *mut u8, val: u8, order: c_int) -> u8;
    fn __atomic_exchange_2(ptr: *mut u16, val: u16, order: c_int) -> u16;
    fn __atomic_exchange_4(ptr: *mut u32, val: u32, order: c_int) -> u32;
    fn __atomic_compare_exchange_1(
        ptr: *mut u8,
        expected: *mut u8,
        desired: u8,
        weak: bool,
        success: c_int,
        failure: c_int,
    ) -> bool;
    fn __atomic_compare_exchange_2(
        ptr: *mut u16,
        expected: *mut u16,
        desired: u16,
        weak: bool,
        success: c_int,
        failure: c_int,
    ) -> bool;
    fn __atomic_compare_exchange_4(
        ptr: *mut u32,
        expected: *mut u32,
        desired: u32,
        weak: bool,
        success: c_int,
        failure: c_int,
    ) -> bool;
}

macro_rules! sync_fetch {
    ($name:ident, $atomic:ident, $t:ty) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(ptr: *mut $t, val: $t) -> $t {
            unsafe { $atomic(ptr, val, SEQ_CST) }
        }
    };
}

macro_rules! sync_fetch_new {
    ($name:ident, $atomic:ident, $t:ty, $op:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(ptr: *mut $t, val: $t) -> $t {
            let old = unsafe { $atomic(ptr, val, SEQ_CST) };
            let f: fn($t, $t) -> $t = $op;
            f(old, val)
        }
    };
}

sync_fetch!(__sync_fetch_and_add_1, __atomic_fetch_add_1, u8);
sync_fetch!(__sync_fetch_and_add_2, __atomic_fetch_add_2, u16);
sync_fetch!(__sync_fetch_and_add_4, __atomic_fetch_add_4, u32);
sync_fetch!(__sync_fetch_and_sub_1, __atomic_fetch_sub_1, u8);
sync_fetch!(__sync_fetch_and_sub_2, __atomic_fetch_sub_2, u16);
sync_fetch!(__sync_fetch_and_sub_4, __atomic_fetch_sub_4, u32);
sync_fetch!(__sync_fetch_and_and_1, __atomic_fetch_and_1, u8);
sync_fetch!(__sync_fetch_and_and_2, __atomic_fetch_and_2, u16);
sync_fetch!(__sync_fetch_and_and_4, __atomic_fetch_and_4, u32);
sync_fetch!(__sync_fetch_and_or_1, __atomic_fetch_or_1, u8);
sync_fetch!(__sync_fetch_and_or_2, __atomic_fetch_or_2, u16);
sync_fetch!(__sync_fetch_and_or_4, __atomic_fetch_or_4, u32);
sync_fetch!(__sync_fetch_and_xor_1, __atomic_fetch_xor_1, u8);
sync_fetch!(__sync_fetch_and_xor_2, __atomic_fetch_xor_2, u16);
sync_fetch!(__sync_fetch_and_xor_4, __atomic_fetch_xor_4, u32);
sync_fetch!(__sync_fetch_and_nand_1, __atomic_fetch_nand_1, u8);
sync_fetch!(__sync_fetch_and_nand_2, __atomic_fetch_nand_2, u16);
sync_fetch!(__sync_fetch_and_nand_4, __atomic_fetch_nand_4, u32);
sync_fetch!(__sync_lock_test_and_set_1, __atomic_exchange_1, u8);
sync_fetch!(__sync_lock_test_and_set_2, __atomic_exchange_2, u16);
sync_fetch!(__sync_lock_test_and_set_4, __atomic_exchange_4, u32);

sync_fetch_new!(__sync_add_and_fetch_1, __atomic_fetch_add_1, u8, |a, b| a.wrapping_add(b));
sync_fetch_new!(__sync_add_and_fetch_2, __atomic_fetch_add_2, u16, |a, b| a.wrapping_add(b));
sync_fetch_new!(__sync_add_and_fetch_4, __atomic_fetch_add_4, u32, |a, b| a.wrapping_add(b));
sync_fetch_new!(__sync_sub_and_fetch_1, __atomic_fetch_sub_1, u8, |a, b| a.wrapping_sub(b));
sync_fetch_new!(__sync_sub_and_fetch_2, __atomic_fetch_sub_2, u16, |a, b| a.wrapping_sub(b));
sync_fetch_new!(__sync_sub_and_fetch_4, __atomic_fetch_sub_4, u32, |a, b| a.wrapping_sub(b));
sync_fetch_new!(__sync_and_and_fetch_1, __atomic_fetch_and_1, u8, |a, b| a & b);
sync_fetch_new!(__sync_and_and_fetch_2, __atomic_fetch_and_2, u16, |a, b| a & b);
sync_fetch_new!(__sync_and_and_fetch_4, __atomic_fetch_and_4, u32, |a, b| a & b);
sync_fetch_new!(__sync_or_and_fetch_1, __atomic_fetch_or_1, u8, |a, b| a | b);
sync_fetch_new!(__sync_or_and_fetch_2, __atomic_fetch_or_2, u16, |a, b| a | b);
sync_fetch_new!(__sync_or_and_fetch_4, __atomic_fetch_or_4, u32, |a, b| a | b);
sync_fetch_new!(__sync_xor_and_fetch_1, __atomic_fetch_xor_1, u8, |a, b| a ^ b);
sync_fetch_new!(__sync_xor_and_fetch_2, __atomic_fetch_xor_2, u16, |a, b| a ^ b);
sync_fetch_new!(__sync_xor_and_fetch_4, __atomic_fetch_xor_4, u32, |a, b| a ^ b);
sync_fetch_new!(__sync_nand_and_fetch_1, __atomic_fetch_nand_1, u8, |a, b| !(a & b));
sync_fetch_new!(__sync_nand_and_fetch_2, __atomic_fetch_nand_2, u16, |a, b| !(a & b));
sync_fetch_new!(__sync_nand_and_fetch_4, __atomic_fetch_nand_4, u32, |a, b| !(a & b));

macro_rules! sync_cas {
    ($name:ident, $atomic:ident, $t:ty) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(ptr: *mut $t, expected: $t, desired: $t) -> $t {
            let mut exp = expected;
            unsafe {
                $atomic(ptr, &mut exp, desired, false, SEQ_CST, SEQ_CST);
            }
            exp
        }
    };
}

sync_cas!(__sync_val_compare_and_swap_1, __atomic_compare_exchange_1, u8);
sync_cas!(__sync_val_compare_and_swap_2, __atomic_compare_exchange_2, u16);
sync_cas!(__sync_val_compare_and_swap_4, __atomic_compare_exchange_4, u32);

macro_rules! sync_bool_cas {
    ($name:ident, $atomic:ident, $t:ty) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(ptr: *mut $t, expected: $t, desired: $t) -> bool {
            let mut exp = expected;
            unsafe { $atomic(ptr, &mut exp, desired, false, SEQ_CST, SEQ_CST) }
        }
    };
}

sync_bool_cas!(__sync_bool_compare_and_swap_1, __atomic_compare_exchange_1, u8);
sync_bool_cas!(__sync_bool_compare_and_swap_2, __atomic_compare_exchange_2, u16);
sync_bool_cas!(__sync_bool_compare_and_swap_4, __atomic_compare_exchange_4, u32);
