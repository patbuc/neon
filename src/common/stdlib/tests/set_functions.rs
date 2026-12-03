use crate::vm::{InterpretResult, VirtualMachine};

// ============================================================================
// Set Functions - Success Cases
// ============================================================================

#[test]
fn test_set_to_array_mutation_isolated() {
    let program = r#"
        val s = #{[1, 2]}
        val arr = s.toArray()
        arr[0].push(9)
        print(s.contains([1, 2]))
        print(s.toArray()[0])
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\n[1, 2]", vm.get_output());
}

#[test]
fn test_set_for_in_array_element_fresh_copy() {
    let program = r#"
        val s = #{[1, 2]}
        for e in s {
            e.push(9)
        }
        print(s.contains([1, 2]))
        print(s.toArray()[0])
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\n[1, 2]", vm.get_output());
}

#[test]
fn test_set_prints_in_the_same_order_every_run() {
    let program = r#"
        val s = #{"b", [2, 1], 7, true, "a", 3.5}
        s.remove(7)
        print(s)
    "#;

    let mut outputs = Vec::new();
    for _ in 0..2 {
        let mut vm = VirtualMachine::new();
        assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
        outputs.push(vm.get_output());
    }
    assert_eq!(outputs[0], outputs[1]);
}

// ============================================================================
// Set Functions - Error Cases
// ============================================================================

#[test]
fn test_set_add_wrong_arg_count() {
    let program = r#"
        val s = #{1, 2}
        s.add()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_set_contains_wrong_arg_count() {
    let program = r#"
        val s = #{1, 2}
        s.contains()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_set_remove_wrong_arg_count() {
    let program = r#"
        val s = #{1, 2}
        s.remove()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_set_copy_equals_original_in_order() {
    let program = r#"
        val s = #{3, 1, 2}
        val c = s.copy()
        print(c == s)
        print(c.toArray())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\n[3, 1, 2]", vm.get_output());
}

#[test]
fn test_set_copy_add_leaves_original() {
    let program = r#"
        val s = #{1}
        val c = s.copy()
        c.add(2)
        print(s.size())
        print(c.size())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("1\n2", vm.get_output());
}

#[test]
fn test_set_copy_wrong_arg_count() {
    let program = r#"
        val s = #{1}
        s.copy(1)
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("copy() expects no arguments"), "{}", errors);
}
