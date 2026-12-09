//! The standard library as the tests' loader gives it.
#![allow(dead_code)]

use jobo_sema::{Analysis, Modules};

/// The modules of the top-level `std/` directory.
pub const STD: &[(&str, &str)] = &[
    (
        "std.behaviors",
        include_str!("../../../../std/behaviors.jobo"),
    ),
    (
        "std.tap_hold",
        include_str!("../../../../std/tap_hold.jobo"),
    ),
    (
        "std.overrides",
        include_str!("../../../../std/overrides.jobo"),
    ),
    ("std.us", include_str!("../../../../std/us.jobo")),
    ("std.jis", include_str!("../../../../std/jis.jobo")),
];

/// Checks `src` with the standard library available.
pub fn check(src: &str) -> Analysis {
    jobo_sema::check(src, &Modules(STD))
}
