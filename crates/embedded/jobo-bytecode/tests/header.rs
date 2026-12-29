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
            w.extend([table, 13]);
        } else {
            w.extend([table + 13, 0]);
        }
    }
    w.extend([6, 1, 2, 0, 16, 4, 3, 2, 5, 40, 9, 7, 300]);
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
        (
            info.deferral_capacity,
            info.behavior_data,
            info.keymap,
            info.handovers
        ),
        (16, 4, 3, 2)
    );
    assert_eq!((info.claims, info.stack, info.depth), (5, 40, 9));
    assert_eq!((info.chain, info.burst), (7, 300));
    assert_eq!(code.section(Section::Info), (HEADER + 2 * SECTIONS, 13));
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

/// Words of a bytecode whose Types section is `types` and Constants
/// section is `consts`; every other section empty.
fn with(types: Vec<u32>, consts: Vec<u32>) -> Vec<u8> {
    let mut w = vec![MAGIC, VERSION, 0, 0, 0, 0, SECTIONS, 0];
    let mut at = HEADER + 2 * SECTIONS;
    let mut body = Vec::new();
    for s in 0..SECTIONS {
        let words = match s {
            0 => vec![0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0],
            1 => types.clone(),
            2 => consts.clone(),
            10 => vec![],
            _ => vec![0],
        };
        w.extend([at, words.len() as u32]);
        at += words.len() as u32;
        body.extend(words);
    }
    w.extend(body);
    seal(&mut w);
    bytes(&w)
}

#[test]
fn a_type_must_name_earlier_types() {
    // Type 0 is Int, type 1 an option of itself, type 2 a record whose
    // field is type 3, type 3 a set of type 0.
    let b = with(vec![4, 5, 6, 8, 12, 2, 18, 1, 16, 7, 1, 3, 17, 0], vec![]);
    let code = Bytecode::new(&b).unwrap();
    assert!(matches!(code.ty(0), Some(jobo_bytecode::Ty::Int)));
    assert!(code.ty(1).is_none());
    assert!(code.ty(2).is_none());
    assert!(matches!(code.ty(3), Some(jobo_bytecode::Ty::Set(0))));
}

#[test]
fn a_constant_part_must_come_before() {
    let b = with(vec![0], vec![7, 0, 1, 2]);
    let code = Bytecode::new(&b).unwrap();
    // The constant at 2 is [1, 2]: its part at 1 is 2, itself.
    assert_eq!(code.const_part(2, 0), Some(1));
    assert_eq!(code.const_part(2, 1), None);
    assert_eq!(code.const_part(3, 0), Some(2));
    assert_eq!(code.const_part(3, 1), None);
}

#[test]
fn the_table_has_the_hardware_section() {
    // Plan 4 adds section 12, Hardware.
    assert_eq!(SECTIONS, 12);
}

#[test]
fn the_version_is_0_before_the_first_release() {
    assert_eq!(VERSION, 0);
}
