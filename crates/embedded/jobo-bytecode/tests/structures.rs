//! Behavior structures and layouts (plan 2c, Task 1).

#![allow(clippy::disallowed_macros)]

use jobo_bytecode::{
    Bytecode, HEADER, Layout, MAGIC, NONE, SECTIONS, Section, StructureKind, VERSION, seal,
};

fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A bytecode with these Info, Types and Structures sections; every
/// other section empty. Info's later words are zero.
fn with(info: [u32; 7], types: &[Vec<u32>], structures: &[Vec<u32>]) -> Vec<u8> {
    let mut info = info.to_vec();
    info.resize(13, 0);
    let table = |entries: &[Vec<u32>]| {
        let mut w = vec![entries.len() as u32];
        let mut at = 1 + entries.len() as u32;
        for e in entries {
            w.push(at);
            at += e.len() as u32;
        }
        w.extend(entries.iter().flatten());
        w
    };
    let mut w = vec![MAGIC, VERSION, 0, 0, 0, 0, SECTIONS, 0];
    let mut at = HEADER + 2 * SECTIONS;
    let mut body = Vec::new();
    for s in 0..SECTIONS {
        let words = if s == Section::Info as u32 {
            info.clone()
        } else if s == Section::Types as u32 {
            table(types)
        } else if s == Section::Structures as u32 {
            table(structures)
        } else if s == Section::Reserved as u32 {
            vec![]
        } else {
            vec![0]
        };
        w.extend([at, words.len() as u32]);
        at += words.len() as u32;
        body.extend(words);
    }
    w.extend(body);
    seal(&mut w);
    bytes(&w)
}

fn base() -> Vec<Vec<u32>> {
    vec![vec![0, 0, 2, 0], vec![1, 0, 0, 0], vec![2, 0, 0, 0]]
}

#[test]
fn a_structure_must_name_earlier_structures() {
    let mut s = base();
    s.push(vec![3, 7, 4, 2, 0, 0]);
    s.push(vec![3, 7, 6, 2, 4, NONE]);
    s.push(vec![3, 8, 4, 2, 3, NONE]);
    let b = with([0; 7], &[], &s);
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(code.structures_len(), 6);
    let v = code.structure(3).unwrap();
    assert_eq!((v.kind, v.data), (StructureKind::Decl(7), 4));
    assert_eq!(v.children.collect::<Vec<_>>(), vec![0, 0]);
    assert_eq!(code.structure(0).unwrap().kind, StructureKind::Hold);
    assert_eq!(code.structure(0).unwrap().data, 2);
    assert!(code.structure(4).is_none());
    let v = code.structure(5).unwrap();
    assert_eq!(v.children.collect::<Vec<_>>(), vec![3, NONE]);
    assert!(code.structure(6).is_none());
}

#[test]
fn find_structure_finds_by_id_and_children() {
    let mut s = base();
    s.push(vec![3, 7, 4, 2, 0, 0]);
    s.push(vec![3, 7, 2, 2, 0, NONE]);
    let b = with([0; 7], &[], &s);
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(code.find_structure(7, &[0, 0]), Some(3));
    assert_eq!(code.find_structure(7, &[0, NONE]), Some(4));
    assert_eq!(code.find_structure(7, &[0, 1]), None);
    assert_eq!(code.find_structure(8, &[0, 0]), None);
    assert_eq!(code.find_structure(7, &[0]), None);
}

#[test]
fn layouts_of_every_type() {
    let types = vec![
        vec![2],                    // 0 Int
        vec![13],                   // 1 Behavior
        vec![16, 0, 2, 0, 1],       // 2 { Int, Behavior }
        vec![15, 1, 2, 2, 1, 1, 0], // 3 enum { V(Behavior, Behavior), W }
        vec![18, 1],                // 4 Option<Behavior>
        vec![1],                    // 5 Bool
        vec![17, 5],                // 6 Set<Bool>
        vec![3],                    // 7 Duration
        vec![11],                   // 8 Key
        vec![17, 8],                // 9 Set<Key>
        vec![15, 2, 3, 0, 0, 0],    // 10 enum { A, B, C }
        vec![17, 10],               // 11 Set of it
        vec![17, 13],               // 12 Set<HostKey>
        vec![4],                    // 13 HostKey (after its set: ill-formed 12)
    ];
    // 40 keys; behavior_data 4.
    let b = with([40, 0, 0, 0, 16, 4, 0], &types, &base());
    let code = Bytecode::new(&b).unwrap();
    let mut out = [Layout::default(); 14];
    let l = |words, skeleton, positions| Layout {
        words,
        skeleton,
        positions,
    };
    // Set<HostKey> names a later type: the table is ill-formed.
    assert_eq!(code.layouts(&mut out), None);
    let b = with([40, 0, 0, 0, 16, 4, 0], &types[..12], &base());
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(code.layouts(&mut out[..11]), None, "too short a table");
    assert_eq!(code.layouts(&mut out[..12]), Some(()));
    assert_eq!(
        out[..12],
        [
            l(1, 1, 0),
            l(5, 0, 1),
            l(6, 1, 1),
            l(11, 1, 2),
            l(6, 1, 1),
            l(1, 1, 0),
            l(1, 1, 0),
            l(2, 2, 0),
            l(1, 1, 0),
            l(2, 2, 0),
            l(1, 1, 0),
            l(1, 1, 0),
        ]
    );
}
