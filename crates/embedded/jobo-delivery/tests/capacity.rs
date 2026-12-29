//! Report capacity: the items that entered the report earliest are
//! delivered (Rule 4.22; plan 5b, Task 2).

mod common;
use common::*;
use jobo_delivery::Report;
use jobo_runtime::Time;

fn queue() -> Vec<(Time, Report)> {
    vec![(0, Report::default()); 16]
}

#[test]
fn the_earliest_items_are_delivered() {
    let mut q = queue();
    let mut d = connected(settings(Some(2)), &mut q);
    for r in [
        kb(0, &[A]),
        kb(0, &[A, B]),
        kb(0, &[A, B, C]),
        kb(0, &[B, C]),
    ] {
        d.commit(MS, r);
    }
    d.settle(MS);
    // `kb{A, B, C}` delivers nothing: it would not differ.
    assert_eq!(
        drain(&mut d, MS),
        [kb_out(0, &[A]), kb_out(0, &[A, B]), kb_out(0, &[B, C])]
    );
}

#[test]
fn an_item_added_back_enters_again() {
    let mut q = queue();
    let mut d = connected(settings(Some(2)), &mut q);
    for r in [
        kb(0, &[A, B]),
        kb(0, &[B]),
        kb(0, &[A, B]),
        kb(0, &[A, B, C]),
        kb(0, &[A, C]),
    ] {
        d.commit(MS, r);
    }
    d.settle(MS);
    // `A` came back after `B`, so with `B` gone, `C` joins `A`.
    assert_eq!(drain(&mut d, MS).last(), Some(&kb_out(0, &[A, C])));
}

#[test]
fn modifiers_are_not_limited() {
    let mut q = queue();
    let mut d = connected(settings(Some(2)), &mut q);
    d.commit(MS, kb(LSHIFT | LCTRL, &[A, B, C]));
    d.settle(MS);
    assert_eq!(drain(&mut d, MS), [kb_out(LSHIFT | LCTRL, &[A, B])]);
}

#[test]
fn consumer_controls_are_limited() {
    let mut q = queue();
    let mut d = connected(settings(Some(2)), &mut q);
    for r in [cc(&[0]), cc(&[0, 1]), cc(&[0, 1, 2]), cc(&[1, 2])] {
        d.commit(MS, r);
    }
    d.settle(MS);
    assert_eq!(
        drain(&mut d, MS),
        [cc_out(&[0]), cc_out(&[0, 1]), cc_out(&[1, 2])]
    );
}

#[test]
fn an_unlimited_capacity_delivers_every_item() {
    let mut q = queue();
    let mut d = connected(settings(None), &mut q);
    let keys: Vec<u8> = (4..40).collect();
    d.commit(MS, kb(0, &keys));
    d.settle(MS);
    assert_eq!(drain(&mut d, MS), [kb_out(0, &keys)]);
}

#[test]
fn the_boot_protocol_leaves_consumer_controls_as_declared() {
    // Rule 4.22: the boot protocol limits host keys to six; consumer
    // controls have no boot format and keep the declared capacity.
    let mut q = queue();
    let mut d = connected(settings(None), &mut q);
    d.protocol(MS, jobo_delivery::Protocol::Boot);
    let keys: Vec<u8> = (4..11).collect();
    let controls: Vec<u16> = (0..7).collect();
    d.commit(MS, kb(0, &keys));
    d.commit(MS, cc(&controls));
    d.settle(MS);
    assert_eq!(
        drain(&mut d, MS),
        [kb_out(0, &keys[..6]), cc_out(&controls)]
    );
}
