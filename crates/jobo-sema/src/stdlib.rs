//! The standard library's modules (Rule 10.14). Modules written in Jobo
//! are files of the top-level `std/` directory, embedded here so that
//! the compiler reads no files; `std.mcu` holds MCU descriptions, which
//! a program cannot declare (Rule 10.10), and is native.

/// A module of the package `std`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StdModule {
    /// `std.behaviors`, from `std/behaviors.jobo`.
    Behaviors,
    /// `std.mcu`: the MCUs this implementation runs programs on.
    Mcu,
    /// A module of a later step (Rule 7.26), named for the diagnostic.
    LeftOut(&'static str),
}

/// The source of `std.behaviors`.
pub(crate) const BEHAVIORS: &str = include_str!("../../../std/behaviors.jobo");

/// The declarations of `std.behaviors` that come with a later step.
pub(crate) const BEHAVIORS_LEFT_OUT: [&str; 1] = ["linger"];

/// The MCU descriptions of `std.mcu`: the simulated MCU of the host
/// (design §5.4).
pub(crate) const MCUS: [&str; 1] = ["HostSim"];

pub(crate) fn std_module(path: &[&str]) -> Option<StdModule> {
    match path {
        ["std", "behaviors"] => Some(StdModule::Behaviors),
        ["std", "mcu"] => Some(StdModule::Mcu),
        ["std", "tap_hold"] => Some(StdModule::LeftOut("std.tap_hold")),
        ["std", "overrides"] => Some(StdModule::LeftOut("std.overrides")),
        ["std", "us"] => Some(StdModule::LeftOut("std.us")),
        ["std", "jis"] => Some(StdModule::LeftOut("std.jis")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_modules() {
        assert_eq!(
            std_module(&["std", "behaviors"]),
            Some(StdModule::Behaviors)
        );
        assert_eq!(std_module(&["std", "mcu"]), Some(StdModule::Mcu));
        assert_eq!(
            std_module(&["std", "tap_hold"]),
            Some(StdModule::LeftOut("std.tap_hold"))
        );
        assert_eq!(std_module(&["std", "nope"]), None);
    }

    #[test]
    fn library_source_parses() {
        let p = jobo_syntax::parse_module(BEHAVIORS);
        assert!(p.diagnostics.is_empty());
        assert_eq!(p.tree.items.len(), 1);
    }
}
