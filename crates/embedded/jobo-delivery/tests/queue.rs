//! The queue: order, timing and connecting (Rules 4.20, 4.21; plan 5b,
//! Task 2).

mod common;
use common::*;
use jobo_bytecode::{Bytecode, HEADER, MAGIC, SECTIONS, Section, VERSION, seal};
use jobo_delivery::{Delivery, Report, Settings, backlog_len};
use jobo_runtime::Time;

fn queue() -> Vec<(Time, Report)> {
    vec![(0, Report::default()); 16]
}

#[test]
fn reports_wait_for_their_timestamp() {
    let mut q = queue();
    let mut d = connected(settings(None), &mut q);
    d.commit(5 * MS, kb(0, &[A]));
    d.settle(5 * MS);
    assert_eq!(d.poll(4 * MS), None);
    assert_eq!(d.poll(5 * MS), Some(kb_out(0, &[A])));
}

#[test]
fn the_minimum_interval_spaces_reports() {
    let mut q = queue();
    let s = Settings {
        min_interval: 10 * MS,
        ..settings(None)
    };
    // The connection's two reports, 10 ms apart.
    let mut d = Delivery::new(s, &mut q);
    d.connect(0);
    d.settle(0);
    assert_eq!(d.poll(0), Some(kb_out(0, &[])));
    assert_eq!(d.poll(9 * MS), None);
    assert_eq!(d.poll(10 * MS), Some(cc_out(&[])));
}

#[test]
fn nothing_is_delivered_before_connecting() {
    let mut q = queue();
    let mut d = Delivery::new(settings(None), &mut q);
    d.commit(0, kb(0, &[A]));
    d.commit(50 * MS, kb(0, &[]));
    d.commit(60 * MS, kb(LSHIFT, &[]));
    d.settle(60 * MS);
    assert_eq!(d.poll(99 * MS), None);
    d.connect(100 * MS);
    d.settle(100 * MS);
    assert_eq!(drain(&mut d, 100 * MS), [kb_out(LSHIFT, &[]), cc_out(&[])]);
}

#[test]
fn backlog_len_holds_a_restart() {
    assert_eq!(backlog_len(0), 2);
    assert_eq!(backlog_len(10), 12);
}

/// A bytecode whose Info says `burst`, with no keys or encoders and a
/// host of capacity 6.
fn bytecode(burst: u32) -> Vec<u8> {
    let table = HEADER + 2 * SECTIONS;
    let info = [0, 0, 0, 0, 16, 0, 0, 0, 1, 8, 4, 0, burst];
    let hw = [1000, 0, 1000, 0, 0, 0, 0, 6];
    let mut w = vec![MAGIC, VERSION, 0, 0, 0, 0, SECTIONS, 0];
    let after_info = table + info.len() as u32;
    for s in 0..SECTIONS {
        if s == Section::Info as u32 {
            w.extend([table, info.len() as u32]);
        } else if s == Section::Hardware as u32 {
            w.extend([after_info, hw.len() as u32]);
        } else {
            w.extend([after_info + hw.len() as u32, 0]);
        }
    }
    w.extend(info);
    w.extend(hw);
    seal(&mut w);
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[test]
fn from_bytecode_refuses_a_short_backlog() {
    let b = bytecode(5);
    let code = Bytecode::new(&b).unwrap();
    let mut q = vec![(0, Report::default()); 6];
    assert!(Delivery::from_bytecode(&code, 0, &mut q).is_none());
    let mut q = vec![(0, Report::default()); 7];
    let mut d = Delivery::from_bytecode(&code, 0, &mut q).expect("it fits");
    // The capacity comes from the bytecode.
    d.connect(0);
    d.settle(0);
    drain(&mut d, 0);
    d.commit(MS, kb(0, &[4, 5, 6, 7, 8, 9, 10]));
    d.settle(MS);
    assert_eq!(drain(&mut d, MS), [kb_out(0, &[4, 5, 6, 7, 8, 9])]);
}
