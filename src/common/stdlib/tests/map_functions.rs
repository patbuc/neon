use crate::vm::{InterpretResult, VirtualMachine};

// ============================================================================
// Map Functions - Success Cases
// ============================================================================

#[test]
fn test_map_remove() {
    let program = r#"
        val m = {"a": 1, "b": 2, "c": 3}
        print(m.size())
        print(m.remove("b"))
        print(m.size())
        print(m.contains("b"))
        print(m.remove("b"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("3\n2\n2\nfalse\nnil", vm.get_output());
}

#[test]
fn test_map_number_keys() {
    let program = r#"
        val m = {}
        m[1] = "one"
        m[2] = "two"
        print(m.get(1))
        print(m.get(2))
        print(m.contains(1))
        print(m.contains(3))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("one\ntwo\ntrue\nfalse", vm.get_output());
}

// ============================================================================
// Map Functions - Error Cases
// ============================================================================

#[test]
fn test_map_get_wrong_arg_count() {
    let program = r#"
        val m = {"a": 1}
        m.get()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_map_contains_wrong_arg_count() {
    let program = r#"
        val m = {"a": 1}
        m.contains()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_map_remove_wrong_arg_count() {
    let program = r#"
        val m = {"a": 1}
        m.remove()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_map_copy_equals_original_in_order() {
    let program = r#"
        val m = {"b": 1, "a": 2, "c": 3}
        val c = m.copy()
        print(c == m)
        print(c.keys())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\n[b, a, c]", vm.get_output());
}

#[test]
fn test_map_copy_set_leaves_original() {
    let program = r#"
        val m = {"a": 1}
        val c = m.copy()
        c["a"] = 9
        c["b"] = 2
        print(m.size())
        print(m["a"])
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("1\n1", vm.get_output());
}

#[test]
fn test_map_copy_shares_nested_values() {
    let program = r#"
        val m = {"a": [1]}
        val c = m.copy()
        c["a"].push(2)
        print(m["a"])
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("[1, 2]", vm.get_output());
}

#[test]
fn test_map_copy_wrong_arg_count() {
    let program = r#"
        val m = {"a": 1}
        m.copy(1)
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("copy() expects no arguments"), "{}", errors);
}
