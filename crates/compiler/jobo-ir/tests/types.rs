//! Types, layouts and the word encoding of values (plan 2a, Task 2).

#![allow(clippy::disallowed_macros)]

use jobo_ir::builtin_constants::HOST_KEYS;
use jobo_ir::{OutputItem, Program, Type, TypeId, Value};

fn program() -> (Program, impl Fn(&mut Program, Type) -> TypeId) {
    let p = Program {
        keys: 3,
        encoders: 2,
        ..Program::default()
    };
    (p, |p: &mut Program, t: Type| p.types.intern(t))
}

#[test]
fn words_of_each_type() {
    let (mut p, t) = program();
    let bool_ = t(&mut p, Type::Bool);
    let int = t(&mut p, Type::Int);
    let host_key = t(&mut p, Type::HostKey);
    let function = t(&mut p, Type::Function);
    let duration = t(&mut p, Type::Duration);
    let modifier = t(&mut p, Type::Modifier);
    let mods = t(&mut p, Type::Set(modifier));
    let keys = t(&mut p, Type::Set(host_key));
    let opt_dur = t(&mut p, Type::Option(duration));
    let rec = t(
        &mut p,
        Type::Record {
            id: 0,
            fields: vec![int, duration],
        },
    );
    let en = t(
        &mut p,
        Type::Enum {
            id: 1,
            variants: vec![vec![], vec![int, int], vec![duration]],
        },
    );
    let behavior = t(&mut p, Type::Behavior);
    p.behavior_data = 4;
    assert_eq!(p.words(bool_), 1);
    assert_eq!(p.words(int), 1);
    assert_eq!(p.words(host_key), 1);
    assert_eq!(p.words(function), 1);
    assert_eq!(p.words(duration), 2);
    assert_eq!(p.words(mods), 1);
    assert_eq!(p.words(keys), HOST_KEYS.len().div_ceil(32) as u32);
    assert_eq!(p.words(opt_dur), 3);
    assert_eq!(p.words(rec), 3);
    assert_eq!(p.words(en), 3);
    assert_eq!(p.words(behavior), 5);
}

#[test]
fn types_are_stored_once() {
    let (mut p, t) = program();
    let a = t(&mut p, Type::Int);
    let b = t(&mut p, Type::Int);
    assert_eq!(a, b);
    assert_eq!(p.types.get(a), &Type::Int);
}

#[test]
fn cardinality_of_keys_and_sources() {
    let (mut p, t) = program();
    let key = t(&mut p, Type::Key);
    let source = t(&mut p, Type::Source);
    let bool_ = t(&mut p, Type::Bool);
    let modifier = t(&mut p, Type::Modifier);
    let int = t(&mut p, Type::Int);
    let layer = t(
        &mut p,
        Type::Enum {
            id: 0,
            variants: vec![vec![], vec![], vec![]],
        },
    );
    let step = t(
        &mut p,
        Type::Enum {
            id: 1,
            variants: vec![vec![], vec![int]],
        },
    );
    assert_eq!(p.cardinality(key), Some(3));
    assert_eq!(p.cardinality(source), Some(7));
    assert_eq!(p.cardinality(bool_), Some(2));
    assert_eq!(p.cardinality(modifier), Some(8));
    assert_eq!(p.cardinality(layer), Some(3));
    assert_eq!(p.cardinality(step), None);
    assert_eq!(p.cardinality(int), None);
}

fn round_trip(p: &Program, v: Value, ty: TypeId) {
    let mut w = Vec::new();
    p.encode(&v, ty, &mut w);
    assert_eq!(w.len() as u32, p.words(ty), "{v:?}: words");
    assert_eq!(p.decode(&w, ty), Some(v.clone()), "{v:?}: round trip");
}

#[test]
fn values_round_trip() {
    let (mut p, t) = program();
    let int = t(&mut p, Type::Int);
    let duration = t(&mut p, Type::Duration);
    let bool_ = t(&mut p, Type::Bool);
    let modifier = t(&mut p, Type::Modifier);
    let key = t(&mut p, Type::Key);
    let intent = t(&mut p, Type::Intent);
    let output = t(&mut p, Type::Output);
    let function = t(&mut p, Type::Function);
    let mods = t(&mut p, Type::Set(modifier));
    let keys = t(&mut p, Type::Set(key));
    let opt_intent = t(&mut p, Type::Option(intent));
    let rec = t(
        &mut p,
        Type::Record {
            id: 4,
            fields: vec![int, bool_],
        },
    );
    let en = t(
        &mut p,
        Type::Enum {
            id: 5,
            variants: vec![vec![], vec![duration]],
        },
    );
    round_trip(&p, Value::Int(i32::MIN), int);
    round_trip(&p, Value::Int(7), int);
    round_trip(&p, Value::Duration((1 << 33) + 5), duration);
    round_trip(&p, Value::Bool(true), bool_);
    round_trip(&p, Value::Function(3), function);
    round_trip(
        &p,
        Value::Set(vec![Value::Modifier(0), Value::Modifier(6)]),
        mods,
    );
    round_trip(&p, Value::Set(vec![Value::Key(0), Value::Key(2)]), keys);
    round_trip(&p, Value::Set(vec![]), keys);
    let i = Value::Intent {
        key: Some(4),
        add: 0b10,
        suppress: 0b100,
    };
    round_trip(&p, Value::Option(Some(Box::new(i.clone()))), opt_intent);
    round_trip(&p, Value::Option(None), opt_intent);
    round_trip(
        &p,
        Value::Intent {
            key: None,
            add: 1,
            suppress: 0,
        },
        intent,
    );
    round_trip(&p, Value::Output(OutputItem::Consumer(9)), output);
    round_trip(
        &p,
        Value::Output(OutputItem::Intent {
            key: Some(0),
            add: 0,
            suppress: 0,
        }),
        output,
    );
    round_trip(
        &p,
        Value::Record(4, vec![Value::Int(-3), Value::Bool(false)]),
        rec,
    );
    round_trip(&p, Value::Variant(5, 0, vec![]), en);
    round_trip(&p, Value::Variant(5, 1, vec![Value::Duration(200_000)]), en);
}
