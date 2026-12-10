//! Run-time arithmetic saturates (Rules 7.8, 7.9).

use jobo_ir::arith::{self, DURATION_MAX};

#[test]
fn integers_saturate() {
    assert_eq!(arith::add(i32::MAX, 1), i32::MAX);
    assert_eq!(arith::sub(0, i32::MIN), i32::MAX);
    assert_eq!(arith::mul(i32::MIN, 2), i32::MIN);
    assert_eq!(arith::neg(i32::MIN), i32::MAX);
}

#[test]
fn division_truncates_and_saturates() {
    assert_eq!(arith::div(i32::MIN, -1), i32::MAX);
    assert_eq!(arith::div(-7, 2), -3);
    assert_eq!(arith::rem(-7, 2), -1);
}

#[test]
fn durations_saturate() {
    assert_eq!(arith::duration_sub(5, 10), 0);
    assert_eq!(arith::duration_add(DURATION_MAX, 1), DURATION_MAX);
    assert_eq!(arith::duration_mul(10, -1), 0);
    assert_eq!(arith::duration_mul(DURATION_MAX, 2), DURATION_MAX);
}
