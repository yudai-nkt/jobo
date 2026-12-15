//! Run-time arithmetic: saturating, as Rules 7.8 and 7.9 say. It lives
//! here, beside the format, so that the interpreter and the compiler
//! (`jobo_ir::arith`) share it. The compile-time evaluator of
//! `jobo-sema` has its own, which also reports saturation.

/// `Duration.MAX`, in microseconds (Rule 7.9).
pub const DURATION_MAX: u64 = (1 << 63) - 1;

fn int(n: i64) -> i32 {
    n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn add(a: i32, b: i32) -> i32 {
    int(i64::from(a) + i64::from(b))
}

pub fn sub(a: i32, b: i32) -> i32 {
    int(i64::from(a) - i64::from(b))
}

pub fn mul(a: i32, b: i32) -> i32 {
    int(i64::from(a) * i64::from(b))
}

/// Truncating toward zero. A zero divisor never reaches run time: the
/// divisor is a compile-time value (Rule 7.8); it gives 0 here.
pub fn div(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        int(i64::from(a) / i64::from(b))
    }
}

/// With the sign of the left operand (Rule 7.8).
pub fn rem(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        int(i64::from(a) % i64::from(b))
    }
}

pub fn neg(a: i32) -> i32 {
    int(-i64::from(a))
}

fn duration(n: i128) -> u64 {
    n.clamp(0, i128::from(DURATION_MAX)) as u64
}

pub fn duration_add(a: u64, b: u64) -> u64 {
    duration(i128::from(a) + i128::from(b))
}

pub fn duration_sub(a: u64, b: u64) -> u64 {
    duration(i128::from(a) - i128::from(b))
}

pub fn duration_mul(d: u64, n: i32) -> u64 {
    duration(i128::from(d) * i128::from(n))
}
