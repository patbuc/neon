use crate::common::Value;
use crate::vm::{InterpretResult, VirtualMachine};
use std::rc::Rc;

/// Runs `source` and returns how many owners the `args` array has afterwards:
/// 1 when the script kept nothing of it alive.
fn args_owners_after(source: &str) -> usize {
    let mut vm = VirtualMachine::with_args(vec!["a".to_string()]);
    assert_eq!(InterpretResult::Ok, vm.interpret(source.to_string()));
    match &vm.builtin[0] {
        Value::Array(array) => Rc::strong_count(array),
        other => panic!("args is not an array: {:?}", other),
    }
}

#[test]
fn frees_a_local_recursive_fn_when_the_enclosing_call_returns() {
    let source = r#"
fn outer(n) {
    val a = args
    fn rec(k) {
        if k == 0 {
            return a.size()
        }
        return 1 + rec(k - 1)
    }
    return rec(n)
}
outer(3)
"#;
    assert_eq!(1, args_owners_after(source));
}

#[test]
fn frees_one_whose_recursive_call_sits_in_a_lambda_nested_inside_it() {
    let source = r#"
fn outer(n) {
    val a = args
    fn rec(k) {
        if k == 0 {
            return a.size()
        }
        val f = fn(j) {
            val g = fn(i) { return rec(i) }
            return g(j)
        }
        return 1 + f(k - 1)
    }
    return rec(n)
}
outer(3)
"#;
    assert_eq!(1, args_owners_after(source));
}

#[test]
fn frees_a_recursive_fn_declared_in_a_top_level_block() {
    let source = r#"
{
    val a = args
    fn rec(k) {
        if k == 0 {
            return a.size()
        }
        return 1 + rec(k - 1)
    }
    rec(3)
}
"#;
    assert_eq!(1, args_owners_after(source));
}

#[test]
fn frees_a_recursive_local_generator_fn() {
    let source = r#"
fn outer() {
    val a = args
    fn gen(k) {
        if k > 0 {
            yield a.size()
            for x in gen(k - 1) {
                yield x
            }
        }
    }
    var total = 0
    for x in gen(3) {
        total += x
    }
    return total
}
outer()
"#;
    assert_eq!(1, args_owners_after(source));
}

#[test]
fn frees_a_returned_recursive_fn_when_dropped() {
    let source = r#"
fn make() {
    val a = args
    fn rec(k) {
        if k == 0 {
            return a.size()
        }
        return 1 + rec(k - 1)
    }
    return rec
}
var f = make()
f(2)
f = nil
"#;
    assert_eq!(1, args_owners_after(source));
}
