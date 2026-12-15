//! The header and the checksum (plan 2b, Task 1).

use jobo_bytecode::{
    Bytecode, BytecodeError, HEADER, MAGIC, SECTIONS, Section, VERSION, crc32, seal,
};

/// A bytecode whose sections are all empty except Info.
fn words() -> Vec<u32> {
    let table = HEADER + 2 * SECTIONS;
    let mut w = vec![MAGIC, VERSION, 0, 0, 0, 0, SECTIONS, 0];
    for s in 0..SECTIONS {
        if s == Section::Info as u32 {
            w.extend([table, 7]);
        } else {
            w.extend([table + 7, 0]);
        }
    }
    w.extend([6, 1, 2, 0, 16, 4, 3]);
    seal(&mut w);
    w
}

fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[test]
fn crc32_known_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

#[test]
fn a_sealed_header_is_accepted() {
    let b = bytes(&words());
    let code = Bytecode::new(&b).unwrap();
    let info = code.info().unwrap();
    assert_eq!(
        (info.keys, info.encoders, info.indicators, info.halves),
        (6, 1, 2, 0)
    );
    assert_eq!(
        (info.deferral_capacity, info.behavior_data, info.keymap),
        (16, 4, 3)
    );
    assert_eq!(code.section(Section::Info), (HEADER + 2 * SECTIONS, 7));
    assert_eq!(code.word(0), Some(MAGIC));
    assert_eq!(code.word(words().len() as u32), None);
}

#[test]
fn truncated_bytecode_is_rejected() {
    let b = bytes(&words());
    assert_eq!(
        Bytecode::new(&b[..b.len() - 4]).err(),
        Some(BytecodeError::Length)
    );
    assert_eq!(
        Bytecode::new(&b[..4 * HEADER as usize - 4]).err(),
        Some(BytecodeError::TooShort)
    );
    assert_eq!(Bytecode::new(&[]).err(), Some(BytecodeError::TooShort));
}

#[test]
fn length_mismatch_is_rejected() {
    let mut b = bytes(&words());
    b.extend([0, 0, 0, 0]);
    assert_eq!(Bytecode::new(&b).err(), Some(BytecodeError::Length));
    b.truncate(b.len() - 2);
    assert_eq!(Bytecode::new(&b).err(), Some(BytecodeError::Length));
}

#[test]
fn bad_magic_version_checksum_are_rejected() {
    let mut w = words();
    w[0] ^= 1;
    assert_eq!(Bytecode::new(&bytes(&w)).err(), Some(BytecodeError::Magic));
    let mut w = words();
    w[1] = VERSION + 1;
    seal(&mut w);
    assert_eq!(
        Bytecode::new(&bytes(&w)).err(),
        Some(BytecodeError::Version)
    );
    let mut w = words();
    let last = w.len() - 1;
    w[last] ^= 1;
    assert_eq!(
        Bytecode::new(&bytes(&w)).err(),
        Some(BytecodeError::Checksum)
    );
}

#[test]
fn a_section_past_the_end_is_rejected() {
    let mut w = words();
    let n = w.len() as u32;
    w[HEADER as usize + 2 * Section::States as usize] = n - 1;
    w[HEADER as usize + 2 * Section::States as usize + 1] = 2;
    seal(&mut w);
    assert_eq!(
        Bytecode::new(&bytes(&w)).err(),
        Some(BytecodeError::Section)
    );
    // A ref and length whose sum overflows.
    let mut w = words();
    w[HEADER as usize + 2 * Section::States as usize] = u32::MAX;
    w[HEADER as usize + 2 * Section::States as usize + 1] = 2;
    seal(&mut w);
    assert_eq!(
        Bytecode::new(&bytes(&w)).err(),
        Some(BytecodeError::Section)
    );
    // A section count that is not the format's.
    let mut w = words();
    w[6] = SECTIONS - 1;
    seal(&mut w);
    assert_eq!(
        Bytecode::new(&bytes(&w)).err(),
        Some(BytecodeError::Section)
    );
}
