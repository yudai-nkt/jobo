//! What the diagnostics serial port says each second (owner's decision
//! 2): the engine's version, its status, and how deep the stack has
//! gone.

/// The report, line by line, each ended with CR LF, given to `out` in
/// pieces.
pub fn report(out: &mut dyn FnMut(&str)) {
    out("jobo engine ");
    out(env!("CARGO_PKG_VERSION"));
    out("\r\n");
    jobo_device::describe(&crate::status(), out);
    out("\r\n");
    jobo_device::describe_stack(crate::stack::high_water(), crate::stack::size(), out);
    out("\r\n");
}
