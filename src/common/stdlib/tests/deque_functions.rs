use crate::common::Value;
use crate::common::stdlib::deque_functions::{
    native_deque_constructor, native_deque_is_empty, native_deque_pop_front, native_deque_push_back,
};
use crate::vm::{InterpretResult, VirtualMachine};

fn run(program: &str) -> (InterpretResult, String) {
    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    (result, vm.get_output())
}

#[test]
fn test_deque_fifo_order() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.pushBack(1)
        d.pushBack(2)
        d.pushBack(3)
        print(d.popFront(), d.popFront(), d.popFront())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("1 2 3", output);
}

#[test]
fn test_deque_push_front_pops_last_pushed_first() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.pushFront(1)
        d.pushFront(2)
        print(d.popFront(), d.popFront())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("2 1", output);
}

#[test]
fn test_deque_pop_back_returns_last_push_back() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.pushBack(1)
        d.pushBack(2)
        print(d.popBack(), d.popBack())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("2 1", output);
}

#[test]
fn test_deque_empty_returns_nil() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        print(d.popFront(), d.popBack(), d.peekFront(), d.peekBack())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("nil nil nil nil", output);
}

#[test]
fn test_deque_peek_does_not_remove() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.pushBack(1)
        d.pushBack(2)
        print(d.peekFront(), d.peekBack(), d.size())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("1 2 2", output);
}

#[test]
fn test_deque_size_and_is_empty() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        print(d.size(), d.isEmpty())
        d.pushBack(1)
        d.pushFront(2)
        print(d.size(), d.isEmpty())
        d.popBack()
        d.popBack()
        print(d.size(), d.isEmpty())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("0 true\n2 false\n0 true", output);
}

#[test]
fn test_deque_print_front_to_back() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.pushBack(2)
        d.pushFront(1)
        d.pushBack("x")
        print(d)
        print(deque.new())
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[1, 2, x]\nDeque[]", output);
}

#[test]
fn test_deque_equality_is_identity() {
    let (result, output) = run(r#"
        use "std/deque"
        val a = deque.new()
        val b = deque.new()
        print(a == a, a == b)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("true false", output);
}

#[test]
fn test_deque_200000_push_back_then_pop_front() {
    let deque = native_deque_constructor(&[]).unwrap();
    let start = std::time::Instant::now();
    for i in 0..200_000 {
        native_deque_push_back(&[deque.clone(), Value::Int(i)]).unwrap();
    }
    for i in 0..200_000 {
        let value = native_deque_pop_front(std::slice::from_ref(&deque)).unwrap();
        assert!(matches!(value, Value::Int(v) if v == i));
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "200,000 pushBack + popFront took {elapsed:?}; popFront must be O(1)"
    );
    assert!(matches!(
        native_deque_is_empty(&[deque]).unwrap(),
        Value::Boolean(true)
    ));
}

#[test]
fn test_deque_rotate_positive() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        for i in 1..=5 { d.pushBack(i) }
        d.rotate(1)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[5, 1, 2, 3, 4]", output);
}

#[test]
fn test_deque_rotate_negative() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        for i in 1..=5 { d.pushBack(i) }
        d.rotate(-2)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[3, 4, 5, 1, 2]", output);
}

#[test]
fn test_deque_rotate_wraps_modulo_size() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        for i in 1..=5 { d.pushBack(i) }
        d.rotate(7)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[4, 5, 1, 2, 3]", output);
}

#[test]
fn test_deque_rotate_zero() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        for i in 1..=5 { d.pushBack(i) }
        d.rotate(0)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[1, 2, 3, 4, 5]", output);
}

#[test]
fn test_deque_rotate_empty() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        d.rotate(3)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[]", output);
}

#[test]
fn test_deque_rotate_i64_min() {
    let (result, output) = run(r#"
        use "std/deque"
        val d = deque.new()
        for i in 1..=5 { d.pushBack(i) }
        d.rotate(-9223372036854775807 - 1)
        print(d)
    "#);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("Deque[4, 5, 1, 2, 3]", output);
}

#[test]
fn test_deque_rotate_non_integer_errors() {
    for count in [r#""a""#, "1.5"] {
        let program = format!(
            r#"
        use "std/deque"
        val d = deque.new()
        d.rotate({})
    "#,
            count
        );
        let mut vm = VirtualMachine::new();
        assert_eq!(InterpretResult::RuntimeError, vm.interpret(program));
        let errors = vm.get_runtime_errors();
        assert!(errors.contains("rotate()"), "{}", errors);
    }
}
