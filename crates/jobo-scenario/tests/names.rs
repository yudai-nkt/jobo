//! The built-in name tables, and a program's symbols.

mod common;

use common::{ORDER_MD, compile_with_symbols};
use jobo_ir::builtin_constants::{self, HOST_KEYS};

#[test]
fn the_symbols_of_order_md() {
    let (_, symbols) = compile_with_symbols(ORDER_MD);
    assert_eq!(symbols.keys, ["K0", "K1", "K2", "K3", "KE"]);
    assert_eq!(symbols.encoders, ["E0"]);
    assert_eq!(symbols.indicators, ["CapsInd"]);
    assert_eq!(symbols.functions, ["keys"]);
}

#[test]
fn the_host_key_table() {
    assert_eq!(HOST_KEYS[53], "CapsLock");
    assert_eq!(builtin_constants::index(HOST_KEYS, "CapsLock"), Some(53));
}
