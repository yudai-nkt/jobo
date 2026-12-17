//! Run-time arithmetic: saturating, as Rules 7.8 and 7.9 say. It lives
//! here, beside the format, so that the interpreter and the compiler
//! (`jobo_ir::arith`) share it. Every operator has a `_sat` form that
//! also says whether it saturated, which `jobo-sema`'s compile-time
//! evaluator reports.

/// `Duration.MAX`, in microseconds (Rule 7.9).
pub const DURATION_MAX: u64 = (1 << 63) - 1;

/// `n` as an `Int`, and whether it had to saturate.
fn int(n: i64) -> (i32, bool) {
    let c = n.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    (c as i32, c != n)
}

/// `n` as a `Duration`, and whether it had to saturate.
fn duration(n: i128) -> (u64, bool) {
    let c = n.clamp(0, i128::from(DURATION_MAX));
    (c as u64, c != n)
}

pub fn add_sat(a: i32, b: i32) -> (i32, bool) {
    int(i64::from(a) + i64::from(b))
}

pub fn sub_sat(a: i32, b: i32) -> (i32, bool) {
    int(i64::from(a) - i64::from(b))
}

pub fn mul_sat(a: i32, b: i32) -> (i32, bool) {
    int(i64::from(a) * i64::from(b))
}

/// Truncating toward zero. A zero divisor never reaches run time: the
/// divisor is a compile-time value (Rule 7.8); it gives 0 here.
pub fn div_sat(a: i32, b: i32) -> (i32, bool) {
    if b == 0 {
        (0, false)
    } else {
        int(i64::from(a) / i64::from(b))
    }
}

/// With the sign of the left operand (Rule 7.8).
pub fn rem_sat(a: i32, b: i32) -> (i32, bool) {
    if b == 0 {
        (0, false)
    } else {
        int(i64::from(a) % i64::from(b))
    }
}

pub fn neg_sat(a: i32) -> (i32, bool) {
    int(-i64::from(a))
}

pub fn duration_add_sat(a: u64, b: u64) -> (u64, bool) {
    duration(i128::from(a) + i128::from(b))
}

pub fn duration_sub_sat(a: u64, b: u64) -> (u64, bool) {
    duration(i128::from(a) - i128::from(b))
}

pub fn duration_mul_sat(d: u64, n: i32) -> (u64, bool) {
    duration(i128::from(d) * i128::from(n))
}

pub fn add(a: i32, b: i32) -> i32 {
    add_sat(a, b).0
}

pub fn sub(a: i32, b: i32) -> i32 {
    sub_sat(a, b).0
}

pub fn mul(a: i32, b: i32) -> i32 {
    mul_sat(a, b).0
}

pub fn div(a: i32, b: i32) -> i32 {
    div_sat(a, b).0
}

pub fn rem(a: i32, b: i32) -> i32 {
    rem_sat(a, b).0
}

pub fn neg(a: i32) -> i32 {
    neg_sat(a).0
}

pub fn duration_add(a: u64, b: u64) -> u64 {
    duration_add_sat(a, b).0
}

pub fn duration_sub(a: u64, b: u64) -> u64 {
    duration_sub_sat(a, b).0
}

pub fn duration_mul(d: u64, n: i32) -> u64 {
    duration_mul_sat(d, n).0
}
