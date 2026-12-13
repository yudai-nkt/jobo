use jobo_ir::Value;

#[test]
fn union_with_sorts_and_keeps_each_once() {
    let mut a = Value::Set(vec![Value::Int(1), Value::Int(3)]);
    a.union_with(&Value::Set(vec![Value::Int(2), Value::Int(3)]));
    assert_eq!(
        a,
        Value::Set(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
    );
}

#[test]
fn union_with_leaves_a_non_set_alone() {
    let mut a = Value::Int(1);
    a.union_with(&Value::Set(vec![Value::Int(2)]));
    assert_eq!(a, Value::Int(1));
}
