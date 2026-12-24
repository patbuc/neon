use crate::common::opcodes::OpCode;
use crate::common::runtime_error::TraceFrame;
use crate::common::{Chunk, Value};
use crate::vm::{InterpretResult, VirtualMachine};
use crate::{as_number, number};
use std::rc::Rc;

#[test]
fn array_index_read_out_of_bounds_halts() {
    let program = r#"
        print([1, 2][5])
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn array_index_read_out_of_bounds_reports_exactly_one_error() {
    let program = r#"
        print([1, 2][5])
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert_eq!("", vm.get_output());
}

#[test]
fn array_index_write_out_of_bounds_halts() {
    let program = r#"
        val a = [1, 2]
        a[5] = 3
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn get_field_missing_halts() {
    let program = r#"
        struct P { val x }
        fn get_y(p) { return p.y }
        print(get_y(P(1)))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn set_field_missing_halts() {
    let program = r#"
        struct P { val x }
        fn set_y(p) { p.y = 2 }
        set_y(P(1))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn create_map_invalid_key_reports_exactly_one_error() {
    let program = r#"
        print({nil: 2})
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert_eq!("", vm.get_output());
}

#[test]
fn create_set_invalid_element_reports_exactly_one_error() {
    let program = r#"
        print(#{nil})
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert_eq!("", vm.get_output());
}

#[test]
fn nothing_after_a_runtime_error_executes() {
    let program = r#"
        struct P { val x }
        fn get_y(p) { return p.y }
        print(get_y(P(1)))
        print("after")
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(!vm.get_output().contains("after"));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "GetLocal slot 0 is past the stack top")]
fn get_local_out_of_range_slot_panics() {
    // Stack is empty, so slot 0 is exactly one past the last valid slot.
    let mut chunk = Chunk::new("get_local_oob");
    chunk.write_indexed(OpCode::GetLocal, 0, 0, 0);

    VirtualMachine::new().run_chunk(chunk);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "SetLocal slot 1 is past the stack top")]
fn set_local_out_of_range_slot_panics() {
    // One value on the stack, so slot 1 is exactly one past the last valid slot.
    let mut chunk = Chunk::new("set_local_oob");
    chunk.write_constant(number!(42.0), 0, 0);
    chunk.write_indexed(OpCode::SetLocal, 1, 0, 0);

    VirtualMachine::new().run_chunk(chunk);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "GetGlobal slot 0 is past the stack top")]
fn get_global_unknown_slot_panics() {
    // Stack is empty, so slot 0 is exactly one past the last valid slot.
    let mut chunk = Chunk::new("get_global_unknown");
    chunk.write_indexed(OpCode::GetGlobal, 0, 0, 0);

    VirtualMachine::new().run_chunk(chunk);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "SetGlobal slot 1 is past the stack top")]
fn set_global_out_of_range_slot_panics() {
    // One value on the stack, so slot 1 is exactly one past the last valid slot.
    let mut chunk = Chunk::new("set_global_oob");
    chunk.write_constant(number!(42.0), 0, 0);
    chunk.write_indexed(OpCode::SetGlobal, 1, 0, 0);

    VirtualMachine::new().run_chunk(chunk);
}

#[test]
fn global_val_function_called_before_its_declaration() {
    let program = "fn g() { return f() }\nprint(g())\nval f = fn() { return 1 }\n";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'f' used before initialization"),
        "{}",
        errors
    );
}

#[test]
fn get_builtin_unknown_index_halts() {
    let mut chunk = Chunk::new("get_builtin_unknown");
    chunk.write_indexed(OpCode::GetBuiltin, 9999, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn iterator_done_without_iterator_halts() {
    let mut chunk = Chunk::new("iterator_done_without_iterator");
    chunk.write_indexed(OpCode::IteratorDone, 0, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn iterator_done_with_only_the_array_slot_halts() {
    let mut chunk = Chunk::new("iterator_done_with_only_the_array_slot");
    chunk.write_op_code(OpCode::Nil, 0, 0);
    chunk.write_indexed(OpCode::IteratorDone, 0, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn invalid_opcode_byte_halts() {
    let mut chunk = Chunk::new("invalid_opcode");
    chunk.write_op_code(OpCode::Nil, 1, 1);
    chunk.instructions[0] = 0xFF;

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(vm.get_runtime_errors().contains("Unknown opcode 0xff"));
}

#[test]
fn subtract_with_non_number_operand_reports_operator_location() {
    let program = r#"
        val a = 1
        val b = a - "x"
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(vm.get_runtime_errors().starts_with("[3:19]"));
}

#[test]
fn add_int_overflow_with_non_constant_operands() {
    let program = r#"
        val a = 9223372036854775807
        val b = 1
        print(a + b)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(vm.get_runtime_errors().contains("integer overflow in +"));
}

#[test]
fn add_int_overflow_with_a_literal_right_operand() {
    let program = r#"
        fn f(a) {
            return a + 1
        }
        print(f(9223372036854775807))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(vm.get_runtime_errors().contains("integer overflow in +"));
}

#[test]
fn int_overflow_through_a_fused_local_constant_reports_the_operator_location() {
    let cases = [
        (
            "a + 1",
            "9223372036854775807",
            "[3:14] integer overflow in +",
        ),
        (
            "a - 1",
            "-9223372036854775807 - 1",
            "[3:14] integer overflow in -",
        ),
        (
            "a * 2",
            "9223372036854775807",
            "[3:14] integer overflow in *",
        ),
    ];
    for (expr, arg, expected) in cases {
        let program =
            format!("fn f(a) {{\n    val b = 0\n    return {expr}\n}}\nprint(f({arg}))\n");

        let mut vm = VirtualMachine::new();
        let result = vm.interpret(program);
        assert_eq!(InterpretResult::RuntimeError, result, "{expr}");
        let errors = vm.get_runtime_errors();
        assert_eq!(Some(expected), errors.lines().next(), "{expr}: {errors}");
    }
}

#[test]
fn int_overflow_in_increment_local_reports_the_operator_location() {
    let cases = [
        ("i = i + 1", "[3:11] integer overflow in +"),
        ("i = i +\n        1", "[3:11] integer overflow in +"),
        ("i += 1", "[3:5] integer overflow in +"),
        ("print(i += 1)", "[3:11] integer overflow in +"),
    ];
    for (statement, expected) in cases {
        let program = format!(
            "fn f() {{\n    var i = 9223372036854775807\n    {statement}\n    return i\n}}\nf()\n"
        );

        let mut vm = VirtualMachine::new();
        let result = vm.interpret(program);
        assert_eq!(InterpretResult::RuntimeError, result, "{statement}");
        let errors = vm.get_runtime_errors();
        assert_eq!(
            Some(expected),
            errors.lines().next(),
            "{statement}: {errors}"
        );
    }
}

#[test]
fn bad_operand_type_errors() {
    let cases: &[(&str, &str)] = &[
        (
            r#"print(1 - "a")"#,
            "Operands of '-' must be numbers, got number and string",
        ),
        (
            r#"print("a" - 1)"#,
            "Operands of '-' must be numbers, got string and number",
        ),
        (
            "print(true - 1)",
            "Operands of '-' must be numbers, got boolean and number",
        ),
        (
            r#"print(5 * "x")"#,
            "Operands of '*' must be numbers, got number and string",
        ),
        (
            "print(nil * 5)",
            "Operands of '*' must be numbers, got nil and number",
        ),
        (
            r#"print(5 / "x")"#,
            "Operands of '/' must be numbers, got number and string",
        ),
        (
            "print([1] / 5)",
            "Operands of '/' must be numbers, got array and number",
        ),
        (
            r#"print(5 % "x")"#,
            "Operands of '%' must be numbers, got number and string",
        ),
        (
            "print(5 % true)",
            "Operands of '%' must be numbers, got number and boolean",
        ),
        (
            r#"print(5 ** "x")"#,
            "Operands of '**' must be numbers, got number and string",
        ),
        (
            "print(5 ** nil)",
            "Operands of '**' must be numbers, got number and nil",
        ),
        (
            r#"print(5 & "x")"#,
            "Operands of '&' must be numbers, got number and string",
        ),
        (
            "print(5 & [1])",
            "Operands of '&' must be numbers, got number and array",
        ),
        (
            r#"print(5 | "x")"#,
            "Operands of '|' must be numbers, got number and string",
        ),
        (
            "print(5 | {1: 2})",
            "Operands of '|' must be numbers, got number and map",
        ),
        (
            r#"print(5 ^ "x")"#,
            "Operands of '^' must be numbers, got number and string",
        ),
        (
            "print(5 ^ true)",
            "Operands of '^' must be numbers, got number and boolean",
        ),
        (
            r#"print(5 << "x")"#,
            "Operands of '<<' must be numbers, got number and string",
        ),
        (
            "print(5 << nil)",
            "Operands of '<<' must be numbers, got number and nil",
        ),
        (
            r#"print(5 >> "x")"#,
            "Operands of '>>' must be numbers, got number and string",
        ),
        (
            "print(5 >> [1])",
            "Operands of '>>' must be numbers, got number and array",
        ),
        (
            r#"print(1 < "a")"#,
            "Operands of a comparison must be two numbers, two strings or two arrays, got number and string",
        ),
        (
            r#"print("a" < 1)"#,
            "Operands of a comparison must be two numbers, two strings or two arrays, got string and number",
        ),
        (
            "print(nil < 1)",
            "Operands of a comparison must be two numbers, two strings or two arrays, got nil and number",
        ),
        (
            "print(true < false)",
            "Operands of a comparison must be two numbers, two strings or two arrays, got boolean and boolean",
        ),
        (
            r#"print(1 > "a")"#,
            "Operands of a comparison must be two numbers, two strings or two arrays, got number and string",
        ),
        (
            "print([1] > [nil])",
            "Operands of a comparison must be two numbers, two strings or two arrays, got number and nil",
        ),
        (
            r#"print(1 <= "a")"#,
            "Operands of a comparison must be two numbers, two strings or two arrays, got number and string",
        ),
        (
            r#"print(1 >= "a")"#,
            "Operands of a comparison must be two numbers, two strings or two arrays, got number and string",
        ),
    ];

    for (program, expected_message) in cases {
        let mut vm = VirtualMachine::new();
        let result = vm.interpret(program.to_string());
        assert_eq!(
            InterpretResult::RuntimeError,
            result,
            "expected runtime error for: {}",
            program
        );
        let errors = vm.get_runtime_errors();
        assert!(
            errors.contains(expected_message),
            "program {:?}: expected {:?} in {:?}",
            program,
            expected_message,
            errors
        );
    }
}

#[test]
fn unbounded_recursion_reports_stack_overflow_at_the_call_site() {
    let program = "fn f(n) { return 1 + f(n + 1) }\nf(0)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("Stack overflow"), "{}", errors);
    assert!(errors.contains("[1:23]"), "{}", errors);
}

#[test]
fn native_callback_runtime_error_reports_exactly_one_error() {
    let program = r#"
        fn boom(x) { return x + true }
        print([1, 2, 3].map(boom))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert_eq!("", vm.get_output());
}

#[test]
fn native_callback_wrong_arity_reports_exactly_one_error() {
    let program = r#"
        fn needs_two(a, b) { return a + b }
        print([1, 2, 3].map(needs_two))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert!(
        vm.get_runtime_errors().contains("Expected 2 arguments"),
        "{}",
        vm.get_runtime_errors()
    );
}

#[test]
fn native_callback_stack_overflow_reports_exactly_one_error() {
    let program = r#"
        fn recurse(n) { return 1 + recurse(n + 1) }
        print([1].map(recurse))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, vm.get_runtime_errors().lines().count());
    assert!(
        vm.get_runtime_errors().contains("Stack overflow"),
        "{}",
        vm.get_runtime_errors()
    );
}

#[test]
fn native_callback_error_reports_a_single_location_prefix() {
    let program = "fn boom(x) { return x + true }\nprint([1, 2].map(boom))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert_eq!(1, errors.lines().count());
    assert_eq!("[1:23] Operands must be two numbers or two strings", errors);
}

#[test]
fn nested_native_callback_error_reports_a_single_location_prefix() {
    let program =
        "fn boom(x) { return x + true }\nprint([[1]].map(fn(row) { return row.map(boom) }))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert_eq!(1, errors.lines().count());
    assert_eq!("[1:23] Operands must be two numbers or two strings", errors);
}

/// Runs `program` on a thread with the 8 MB stack the binary's main thread
/// gets. In a debug build, MAX_NATIVE_CALL_DEPTH levels of `call_value` (the
/// natives not yet in a native frame) need more than a test thread's 2 MB.
fn interpret_with_main_thread_stack(program: &str) -> (InterpretResult, String) {
    let program = program.to_string();
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let mut vm = VirtualMachine::new();
            let result = vm.interpret(program);
            (result, vm.get_runtime_errors())
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn recursive_callback_through_flat_map_reports_stack_overflow_once() {
    let program = r#"
        fn r(n) {
            if (n == 0) { return [0] }
            return [n - 1].flatMap(r)
        }
        print(r(1000))
        "#;

    let (result, errors) = interpret_with_main_thread_stack(program);
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, errors.lines().count());
    assert!(errors.contains("Stack overflow"), "{}", errors);
}

#[test]
fn unconditional_callback_recursion_through_flat_map_reports_stack_overflow_once() {
    let program = r#"
        fn recurse(n) { return [n].flatMap(recurse) }
        recurse(0)
        "#;

    let (result, errors) = interpret_with_main_thread_stack(program);
    assert_eq!(InterpretResult::RuntimeError, result);
    assert_eq!(1, errors.lines().count());
    assert!(errors.contains("Stack overflow"), "{}", errors);
}

#[test]
fn unconditional_callback_recursion_through_map_reports_stack_overflow_once() {
    let program = r#"
        fn recurse(n) { return [n].map(recurse) }
        recurse(0)
        "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
    let errors = vm.get_runtime_errors();
    assert_eq!(1, errors.lines().count());
    assert!(errors.contains("Stack overflow"), "{}", errors);
}

#[test]
fn map_over_a_large_array_produces_correct_output() {
    let program = r#"
        fn identity(x) { return x }
        val result = (0..100000).map(identity)
        print(result.size())
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("100000", vm.get_output());
}

#[test]
fn vm_is_usable_after_a_callback_error() {
    let failing = "fn boom(x) { return x + true }\n[1, 2].map(boom)";

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(failing.to_string())
    );

    let program = r#"
        fn add(a, b) { return a + b }
        var total = 0
        for i in 0..5 {
            total = add(total, i)
        }
        print(total)
        "#;

    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("10", vm.get_output());

    let mut fresh_vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, fresh_vm.interpret(program.to_string()));
    assert_eq!("10", fresh_vm.get_output());

    assert_eq!(fresh_vm.stack.len(), vm.stack.len());
}

#[test]
fn method_arity_error_excludes_self() {
    let program = r#"
        struct Point { val x val y }
        impl Point {
            fn dist(self, o) { return 1 }
        }
        fn call_dist(p) { return p.dist() }
        call_dist(Point(1, 2))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("Expected 1 arguments but got 0"),
        "{}",
        errors
    );
    assert!(errors.contains("dist"), "{}", errors);
}

#[test]
fn undefined_method_on_unresolved_receiver_type_halts_at_runtime() {
    let program = r#"
        struct Point { val x val y }
        impl Point {
            fn len(self) { return self.x }
        }
        fn call_len(p) { return p.lne() }
        call_len(Point(1, 2))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    assert!(
        vm.get_runtime_errors().contains("lne"),
        "{}",
        vm.get_runtime_errors()
    );
}

#[test]
fn instance_call_on_static_method_halts_at_runtime() {
    let program = r#"
        struct Point { val x val y }
        impl Point {
            fn origin() { return Point(0, 0) }
        }
        fn call_origin(p) { return p.origin() }
        call_origin(Point(1, 2))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("origin"), "{}", errors);
    assert!(errors.contains("static"), "{}", errors);
}

#[test]
fn static_call_on_instance_method_halts_at_runtime() {
    let program = r#"
        struct Point { val x val y }
        impl Point {
            fn len(self) { return self.x }
        }
        fn call_len(t) { return t.len() }
        call_len(Point)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("len"), "{}", errors);
    assert!(errors.contains("instance"), "{}", errors);
}

#[test]
fn method_named_this_is_static_on_untyped_receiver_halts_at_runtime() {
    let program = r#"
        struct Point { val x val y }
        impl Point {
            fn len(this) { return this.x }
        }
        fn call_len(p) { return p.len() }
        call_len(Point(1, 2))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("len"), "{}", errors);
    assert!(errors.contains("static"), "{}", errors);
}

#[test]
fn call_field_holding_number_is_not_callable() {
    let program = r#"
        struct S { val f }
        fn call_f(s) { return s.f(2) }
        call_f(S(1))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("not callable"), "{}", errors);
}

#[test]
fn call_name_that_is_neither_method_nor_field_is_unknown_method() {
    let program = r#"
        struct S { val f }
        fn call_g(s) { return s.g(2) }
        call_g(S(1))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("Unknown method 'g' for type S"),
        "{}",
        errors
    );
}

#[test]
fn top_level_fn_reads_later_val_before_init() {
    let program = r#"
fn f() {
    return y
}
print(f())
val y = 2
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'y' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[3:"), "{}", errors);
}

#[test]
fn top_level_fn_assigns_later_var_before_init() {
    let program = r#"
fn f() {
    x = 5
}
f()
var x = 3
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'x' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[3:"), "{}", errors);
}

#[test]
fn nested_fn_called_before_its_declaration_line() {
    let program = r#"
fn outer() {
    g()
    fn g() { return 1 }
}
outer()
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'g' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[3:"), "{}", errors);
}

#[test]
fn nested_fn_stored_in_val_before_its_declaration_line() {
    let program = r#"
fn outer() {
    val g = f
    fn f() { return 1 }
    return g
}
outer()
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'f' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[3:"), "{}", errors);
}

#[test]
fn sibling_fn_called_before_its_declaration_line() {
    let program = r#"
fn outer() {
    fn a() { return b() }
    print(a())
    fn b() { return 1 }
}
outer()
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'b' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[3:"), "{}", errors);
}

#[test]
fn get_global_uninitialized_slot_halts() {
    let mut chunk = Chunk::new("get_global_uninitialized");
    chunk.write_constant(Value::Uninitialized(Rc::new("x".to_string())), 1, 1);
    chunk.write_indexed(OpCode::GetGlobal, 0, 2, 5);
    chunk.write_op_code(OpCode::Return, 3, 1);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'x' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[2:5]"), "{}", errors);
}

#[test]
fn set_global_uninitialized_slot_halts() {
    let mut chunk = Chunk::new("set_global_uninitialized");
    chunk.write_constant(Value::Uninitialized(Rc::new("x".to_string())), 1, 1);
    chunk.write_constant(number!(1.0), 1, 1);
    chunk.write_indexed(OpCode::SetGlobal, 0, 2, 5);
    chunk.write_op_code(OpCode::Return, 3, 1);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'x' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[2:5]"), "{}", errors);
}

#[test]
fn check_initialized_on_uninitialized_value_halts() {
    let mut chunk = Chunk::new("check_initialized_uninitialized");
    chunk.write_constant(Value::Uninitialized(Rc::new("x".to_string())), 1, 1);
    chunk.write_op_code(OpCode::CheckInitialized, 2, 5);
    chunk.write_op_code(OpCode::Return, 3, 1);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("variable 'x' used before initialization"),
        "{}",
        errors
    );
    assert!(errors.contains("[2:5]"), "{}", errors);
}

#[test]
fn check_initialized_on_normal_value_passes_through() {
    let mut chunk = Chunk::new("check_initialized_normal");
    chunk.write_constant(number!(42.0), 0, 0);
    chunk.write_op_code(OpCode::CheckInitialized, 0, 0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!(42.0, as_number!(vm.pop()));
}

#[test]
fn nested_call_error_reports_frames_innermost_first() {
    let program = "fn outer() { return 1 + inner() }\nfn inner() { return 1 + true }\nouter()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        vec![
            TraceFrame {
                function: "inner".to_string(),
                line: Some(2),
                file: None,
            },
            TraceFrame {
                function: "outer".to_string(),
                line: Some(1),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(3),
                file: None,
            },
        ],
        error.frames
    );
    assert_eq!(
        "  at inner (line 2)\n  at outer (line 1)\n  at <script> (line 3)",
        error.trace()
    );
}

#[test]
fn error_after_a_nested_call_returns_reports_every_frame_correctly() {
    // inner() returns normally before middle()'s error, so this also
    // covers pop_frame restoring the caller's chunk correctly on return.
    let program = "fn inner() { return 1 }\nfn middle() {\n    val a = inner()\n    return a + true\n}\nfn outer() { return 1 + middle() }\nouter()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "[4:14] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(
        vec![
            TraceFrame {
                function: "middle".to_string(),
                line: Some(4),
                file: None,
            },
            TraceFrame {
                function: "outer".to_string(),
                line: Some(6),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(7),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn self_tail_recursive_function_appears_once_in_trace() {
    let program = r#"
        fn f(n) {
            if (n == 0) { return 1 + true }
            return f(n - 1)
        }
        f(5)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(
        vec![
            TraceFrame {
                function: "f".to_string(),
                line: Some(3),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(6),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn native_callback_error_trace_has_no_native_frame() {
    let program = r#"
        fn boom(x) { return x + true }
        print([1, 2, 3].map(boom))
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        vec![
            TraceFrame {
                function: "boom".to_string(),
                line: Some(2),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(3),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn unbounded_recursion_trace_is_capped() {
    let program = "fn f(n) { return 1 + f(n + 1) }\nf(0)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(20, error.frames.len());
    assert_eq!(999_980, error.omitted_frames);

    let trace = error.trace();
    let lines: Vec<&str> = trace.lines().collect();
    assert_eq!(21, lines.len());
    assert_eq!("  ... 999980 frames omitted", lines[10]);
    for line in &lines[..10] {
        assert_eq!("  at f (line 1)", *line);
    }
    for line in &lines[11..20] {
        assert_eq!("  at f (line 1)", *line);
    }
    assert_eq!("  at <script> (line 2)", lines[20]);
}

#[test]
fn trace_at_exactly_twenty_one_frames_is_not_collapsed() {
    let program = r#"
        fn f(n) {
            if (n == 0) { return 1 + true }
            return 1 + f(n - 1)
        }
        f(19)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(21, error.frames.len());
    assert_eq!(0, error.omitted_frames);
    let trace = error.trace();
    let lines: Vec<&str> = trace.lines().collect();
    assert_eq!(21, lines.len());
    assert!(!trace.contains("omitted"));
    assert_eq!("  at f (line 3)", lines[0]);
    for line in &lines[1..20] {
        assert_eq!("  at f (line 4)", *line);
    }
    assert_eq!("  at <script> (line 6)", lines[20]);
}

#[test]
fn trace_at_twenty_two_frames_is_collapsed() {
    let program = r#"
        fn f(n) {
            if (n == 0) { return 1 + true }
            return 1 + f(n - 1)
        }
        f(20)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(20, error.frames.len());
    assert_eq!(2, error.omitted_frames);
    let trace = error.trace();
    let lines: Vec<&str> = trace.lines().collect();
    assert_eq!(21, lines.len());
    assert_eq!("  ... 2 frames omitted", lines[10]);
}

#[test]
fn caller_frame_line_is_the_call_site_not_the_next_statement() {
    let program = "fn boom() { return 1 + true }\nfn outer() {\n  boom()\n  print(1)\n}\nouter()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(
        vec![
            TraceFrame {
                function: "boom".to_string(),
                line: Some(1),
                file: None,
            },
            TraceFrame {
                function: "outer".to_string(),
                line: Some(3),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(6),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn arity_mismatch_through_a_stored_function_reports_the_call_site() {
    let program = "fn g(a) { return a }\nval k = g\nfn h() {\n  k()\n  print(1)\n}\nh()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(Some((4, 4)), error.location);
    assert_eq!(
        vec![
            TraceFrame {
                function: "h".to_string(),
                line: Some(4),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(7),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn native_message_error_through_a_nested_call_reports_the_call_site() {
    let program = "use \"std/math\"\nfn h() {\n  math.sqrt(\"a\")\n  print(1)\n}\nh()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(3, error.location.unwrap().0);
    assert_eq!(
        vec![
            TraceFrame {
                function: "h".to_string(),
                line: Some(3),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(6),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn not_callable_error_through_a_nested_call_reports_the_call_site() {
    let program = "fn h() {\n  val x = 1\n  x()\n  print(1)\n}\nh()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(3, error.location.unwrap().0);
    assert_eq!(
        vec![
            TraceFrame {
                function: "h".to_string(),
                line: Some(3),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(6),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn struct_field_count_error_through_a_nested_call_reports_the_call_site() {
    // Calling through a stored value, since a literal `P(1)` is an arity
    // error the compiler catches before this runs.
    let program = "struct P { val x val y }\nval ctor = P\nfn h() {\n  ctor(1)\n  print(1)\n}\nh()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(4, error.location.unwrap().0);
    assert_eq!(
        vec![
            TraceFrame {
                function: "h".to_string(),
                line: Some(4),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(7),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn method_mismatch_error_through_a_nested_call_reports_the_call_site() {
    let program = "struct Point { val x val y }\nimpl Point {\n    fn origin() { return Point(0, 0) }\n}\nfn call_origin(p) {\n  p.origin()\n  print(1)\n}\ncall_origin(Point(1, 2))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!(6, error.location.unwrap().0);
    assert_eq!(
        vec![
            TraceFrame {
                function: "call_origin".to_string(),
                line: Some(6),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(9),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn native_method_arity_error_reports_native_message() {
    let program = "fn f(a) { return a.push() }\nf([1])";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("push() expects 1 argument (value), got 0"),
        "{}",
        errors
    );
}

#[test]
fn native_error_inside_builtin_type_user_method_reports_native_message() {
    let program = r#"
        impl Array {
            fn addNothing(self) { return self.push() }
        }
        val a = [1]
        a.addNothing()
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(
        errors.contains("push() expects 1 argument (value), got 0"),
        "{}",
        errors
    );
}

#[test]
fn range_index_out_of_bounds_halts() {
    let program = r#"
        print((1..10)[9])
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("Range index out of bounds"), "{}", errors);
}

#[test]
fn range_push_reports_immutable() {
    let program = r#"
        val r = 1..4
        r.push(5)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("immutable"), "{}", errors);
}

#[test]
fn range_pop_reports_immutable() {
    let program = r#"
        val r = 1..4
        r.pop()
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("immutable"), "{}", errors);
}

#[test]
fn range_sort_reports_immutable() {
    let program = r#"
        val r = 1..4
        r.sort()
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("immutable"), "{}", errors);
}

#[test]
fn range_reverse_reports_immutable() {
    let program = r#"
        val r = 1..4
        r.reverse()
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("immutable"), "{}", errors);
}

#[test]
fn range_index_assign_reports_immutable() {
    let program = r#"
        val r = 1..4
        r[0] = 9
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("immutable"), "{}", errors);
}

#[test]
fn range_non_integer_start_halts() {
    let program = r#"
        print(1.5..4)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("must be an integer"), "{}", errors);
}

#[test]
fn range_non_integer_end_halts() {
    let program = r#"
        print(1..4.5)
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("must be an integer"), "{}", errors);
}

#[test]
fn range_huge_start_halts() {
    let program = r#"
        print((-9000000000000000000..9000000000000000000)[0])
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("at most 2^53 elements"), "{}", errors);
}

#[test]
fn range_huge_end_halts() {
    let program = r#"
        print((0..=9223372036854775807)[-1])
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("at most 2^53 elements"), "{}", errors);
}

#[test]
fn range_longer_than_2_pow_53_halts() {
    let program = r#"
        print((0..=9007199254740992).size())
        "#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("at most 2^53 elements"), "{}", errors);
}

#[test]
fn negate_non_number_halts_with_message_and_line() {
    let program = r#"print(-"a")"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let errors = vm.get_runtime_errors();
    assert!(errors.contains("Operand must be a number"), "{}", errors);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("  at <script> (line 1)", error.trace());
}

#[test]
fn error_after_returning_from_a_call_reports_the_caller_location() {
    let program =
        "fn one() { return 1 }\nfn outer() {\n    val a = one()\n    return a + true\n}\nouter()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "[4:14] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!("  at outer (line 4)\n  at <script> (line 6)", error.trace());
}

#[test]
fn error_after_native_callback_returns_reports_the_caller_location() {
    let program =
        "fn id(x) { return x }\nfn run() {\n    val a = [1, 2].map(id)\n    return a + 1\n}\nrun()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "[4:14] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!("  at run (line 4)\n  at <script> (line 6)", error.trace());
}

#[test]
fn native_callback_error_from_a_nested_function_reports_every_frame() {
    let program = "fn boom(x) { return x + true }\nfn run() {\n    return [1].map(boom)\n}\nfn start() {\n    return 1 + run()\n}\nstart()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "[1:23] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(
        "  at boom (line 1)\n  at run (line 3)\n  at start (line 6)\n  at <script> (line 8)",
        error.trace()
    );
}

#[test]
fn get_local_field_unknown_field_location() {
    let program = "struct P { val x }\nfn get(p) {\n  return p.z\n}\nget(P(1))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Undefined field 'z'.", error.message);
    assert_eq!(Some((3, 11)), error.location);
}

#[test]
fn get_local_field_non_instance_location() {
    let program = "fn get(p) {\n  return p.z\n}\nget(1)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Only instances have fields.", error.message);
    assert_eq!(Some((2, 11)), error.location);
}

#[test]
fn store_local_field_unknown_field_location() {
    let program = "struct P { val x }\nfn set(p) {\n  p.z = 1\n}\nset(P(1))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Undefined field 'z'.", error.message);
    assert_eq!(Some((3, 4)), error.location);
}

#[test]
fn store_local_field_non_instance_location() {
    let program = "fn set(p) {\n  p.z = 1\n}\nset(1)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Only instances have fields.", error.message);
    assert_eq!(Some((2, 4)), error.location);
}

#[test]
fn compound_assignment_reports_operator_location_like_long_form() {
    let index_program = "var m = {}\nm[\"missing\"] += 1\n";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(index_program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(Some((2, 14)), error.location);

    let field_program = "struct O { var n }\nval o = O(nil)\no.n += 1\n";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(field_program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(Some((3, 5)), error.location);
}

#[test]
fn store_field_unknown_field_location() {
    let program = "struct P { val x }\nfn set(q) {\n  var p = q\n  p.z = 1\n}\nset(P(1))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Undefined field 'z'.", error.message);
    assert_eq!(Some((4, 4)), error.location);
}

#[test]
fn store_field_non_instance_location() {
    let program = "fn set(q) {\n  var p = q\n  p.z = 1\n}\nset(1)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();

    assert_eq!("Only instances have fields.", error.message);
    assert_eq!(Some((3, 4)), error.location);
}

#[test]
fn array_index_read_huge_int() {
    let mut chunk = Chunk::new("ZeChunk");
    let array = Value::new_array(vec![number!(1.0), number!(2.0), number!(3.0)]);
    chunk.write_constant(array, 0, 0);
    chunk.write_constant(Value::Int(4_294_967_296), 0, 0);
    chunk.write_op_code(OpCode::GetIndex, 0, 0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn array_index_write_huge_int() {
    let mut chunk = Chunk::new("ZeChunk");
    let array = Value::new_array(vec![number!(1.0), number!(2.0), number!(3.0)]);
    chunk.write_constant(array, 0, 0);
    chunk.write_constant(Value::Int(4_294_967_296), 0, 0);
    chunk.write_constant(number!(9.0), 0, 0);
    chunk.write_op_code(OpCode::SetIndex, 0, 0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn create_range_above_2_pow_53_indexes_exactly() {
    let start = 1i64 << 60;
    let mut chunk = Chunk::new("ZeChunk");
    chunk.write_constant(Value::Int(start), 0, 0);
    chunk.write_constant(Value::Int(start + 3), 0, 0);
    chunk.write_op_code(OpCode::CreateRange, 0, 0);
    chunk.write_u8(0);
    chunk.write_constant(Value::Int(2), 0, 0);
    chunk.write_op_code(OpCode::GetIndex, 0, 0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!(Value::Int(start + 2), vm.pop());
}

#[test]
fn create_range_extreme_bound_size() {
    let mut chunk = Chunk::new("ZeChunk");
    chunk.write_constant(Value::Int(i64::MIN), 0, 0);
    chunk.write_constant(Value::Int(i64::MIN.wrapping_add(3)), 0, 0);
    chunk.write_op_code(OpCode::CreateRange, 0, 0);
    chunk.write_u8(0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::Ok, result);
    let popped = vm.pop();
    let Value::Range(range) = &popped else {
        panic!("Expected Range value");
    };
    assert_eq!(3, range.len());
}

#[test]
fn create_range_nan_bound_halts() {
    let mut chunk = Chunk::new("ZeChunk");
    chunk.write_constant(number!(f64::NAN), 0, 0);
    chunk.write_constant(Value::Int(4), 0, 0);
    chunk.write_op_code(OpCode::CreateRange, 0, 0);
    chunk.write_u8(0);
    chunk.write_op_code(OpCode::Return, 0, 0);

    let mut vm = VirtualMachine::new();
    let result = vm.run_chunk(chunk);
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert!(
        error.message.contains("must be an integer"),
        "{}",
        error.message
    );
}

#[test]
fn fused_comparison_jump_reports_the_comparison_error() {
    for op in ["<", "<=", ">", ">="] {
        for right in ["1", "n"] {
            // Both comparisons start at the same column.
            let plain = format!("val s = \"a\"\nval n = 1\nval b = s {op} {right}");
            let fused = format!("val s = \"a\"\nval n = 1\nif      s {op} {right} {{ print(1) }}");

            let mut errors = Vec::new();
            for program in [plain, fused] {
                let mut vm = VirtualMachine::new();
                assert_eq!(
                    InterpretResult::RuntimeError,
                    vm.interpret(program.clone()),
                    "expected runtime error for: {}",
                    program
                );
                let error = vm.get_runtime_error().unwrap();
                errors.push((error.message.clone(), error.location));
            }

            assert_eq!(
                "Operands of a comparison must be two numbers, two strings or two arrays, got string and number",
                errors[0].0
            );
            assert_eq!(Some(3), errors[0].1.map(|(line, _)| line));
            assert_eq!(errors[0], errors[1], "`s {op} {right}`");
        }
    }
}

#[test]
fn fused_local_comparison_jump_reports_the_comparison_error() {
    for op in ["<", "<=", ">", ">="] {
        let plain = format!(
            "fn f(s) {{\n    val n = 3\n    if s {op} n {{ return 1 }}\n    return 0\n}}\nprint(f(\"a\"))"
        );
        let fused = format!(
            "fn f(s) {{\n    val n = 3\n    if s {op} 3 {{ return 1 }}\n    return 0\n}}\nprint(f(\"a\"))"
        );

        let mut errors = Vec::new();
        for program in [plain, fused] {
            let mut vm = VirtualMachine::new();
            assert_eq!(
                InterpretResult::RuntimeError,
                vm.interpret(program.clone()),
                "expected runtime error for: {}",
                program
            );
            let error = vm.get_runtime_error().unwrap();
            errors.push((error.message.clone(), error.location));
        }

        assert_eq!(
            "Operands of a comparison must be two numbers, two strings or two arrays, got string and number",
            errors[0].0
        );
        assert_eq!(Some(3), errors[0].1.map(|(line, _)| line));
        assert_eq!(errors[0], errors[1], "`s {op} 3`");
    }
}

#[test]
fn constant_operand_arithmetic_reports_the_unfused_error() {
    for op in ["%", "*"] {
        let plain = format!("val s = \"a\"\nval n = 2\nval r = s {op} n");
        let fused = format!("val s = \"a\"\nval n = 2\nval r = s {op} 2");

        let mut errors = Vec::new();
        for program in [plain, fused] {
            let mut vm = VirtualMachine::new();
            assert_eq!(
                InterpretResult::RuntimeError,
                vm.interpret(program.clone()),
                "expected runtime error for: {}",
                program
            );
            let error = vm.get_runtime_error().unwrap();
            errors.push((error.message.clone(), error.location));
        }

        assert_eq!(
            format!("Operands of '{op}' must be numbers, got string and number"),
            errors[0].0
        );
        assert_eq!(Some(3), errors[0].1.map(|(line, _)| line));
        assert_eq!(errors[0], errors[1], "`s {op} 2`");
    }
}

#[test]
fn error_in_fused_local_field_read_reports_the_get_field_location() {
    let program = "fn run() {\n    val a = 5\n    print(a\n        .value)\n}\nrun()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("[4:9] Only instances have fields.", error.to_string());
}

#[test]
fn error_in_field_store_statement_reports_the_set_field_location() {
    let program = "fn run() {\n    var a = 5\n    a\n        .value = 1\n}\nrun()";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("[4:9] Only instances have fields.", error.to_string());
}

#[test]
fn error_in_fused_local_field_operand_on_non_instance_reports_the_get_field_location() {
    let program = "fn run(a, p) {\n    return a *\n        p\n            .mass\n}\nrun(2, 3)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("[4:13] Only instances have fields.", error.to_string());
    assert_eq!(Some(4), error.frames[0].line);
}

#[test]
fn error_in_second_fused_local_field_operand_reports_its_own_get_field_location() {
    let program = "struct Body {\n    val mass\n}\nfn run(a, b, p, q) {\n    val x = a * p.mass\n    return b +\n        q\n            .mass\n}\nrun(1, 2, Body(3), 4)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("[8:13] Only instances have fields.", error.to_string());
}

#[test]
fn error_in_fused_local_field_operand_on_missing_field_reports_the_get_field_location() {
    let program = "struct Body {\n    val mass\n}\nfn run(a, p) {\n    return a *\n        p\n            .size\n}\nrun(2, Body(1))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("[7:13] Undefined field 'size'.", error.to_string());
}

#[test]
fn error_in_fused_local_field_operand_on_string_field_reports_the_operator_location() {
    let program = "struct Body {\n    val name\n}\nfn run(a, p) {\n    return a *\n        p\n            .name\n}\nrun(2, Body(\"x\"))";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "[5:14] Operands of '*' must be numbers, got number and string",
        error.to_string()
    );
}

fn runtime_error_message(program: &str) -> String {
    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    vm.get_runtime_error().unwrap().message.clone()
}

#[test]
fn length_on_collections_points_to_size() {
    for (value, type_name) in [
        ("[1]", "Array"),
        ("\"abc\"", "String"),
        ("{}", "Map"),
        ("#{1}", "Set"),
        ("(1..3)", "Range"),
    ] {
        let direct = format!("print({}.length)", value);
        let local = format!("fn f() {{\n  val a = {}\n  return a.length\n}}\nf()", value);
        let expected = format!("{} has no field 'length'. Call size().", type_name);
        assert_eq!(expected, runtime_error_message(&direct));
        assert_eq!(expected, runtime_error_message(&local));
    }
}

#[test]
fn optional_length_on_array_points_to_size() {
    let message = runtime_error_message("val a = [1]\nprint(a?.length)");
    assert_eq!("Array has no field 'length'. Call size().", message);
}

#[test]
fn other_field_on_array_is_not_an_instance_error() {
    assert_eq!(
        "Only instances have fields.",
        runtime_error_message("print([1].foo)")
    );
    assert_eq!(
        "Only instances have fields.",
        runtime_error_message("fn f() {\n  val a = [1]\n  return a.foo\n}\nf()")
    );
}

#[test]
fn length_on_number_is_not_an_instance_error() {
    assert_eq!(
        "Only instances have fields.",
        runtime_error_message("print((5).length)")
    );
}

fn frame(function: &str, line: u32) -> TraceFrame {
    TraceFrame {
        function: function.to_string(),
        line: Some(line),
        file: None,
    }
}

fn runtime_error_of(program: &str) -> crate::common::runtime_error::RuntimeError {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
    vm.get_runtime_error().unwrap().clone()
}

#[test]
fn map_callback_error_after_the_first_element_has_no_native_frame() {
    let program = "fn pick(x) {\n    if x == 2 { return x + true }\n    return x\n}\nprint([1, 2, 3].map(pick))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("pick", 2), frame("<script>", 5)], error.frames);
    assert_eq!(0, error.omitted_frames);
}

#[test]
fn range_map_callback_error_has_no_native_frame() {
    let program =
        "fn pick(x) {\n    if x == 2 { return x + true }\n    return x\n}\nprint((1..4).map(pick))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("pick", 2), frame("<script>", 5)], error.frames);
}

#[test]
fn nested_map_callback_error_has_no_native_frames() {
    let program = "fn pick(x) {\n    if x == 2 { return x + true }\n    return x\n}\nprint([[1, 2]].map(fn(row) {\n    return row.map(pick)\n}))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(
        vec![
            frame("pick", 2),
            frame("anonymous", 6),
            frame("<script>", 5)
        ],
        error.frames
    );
}

#[test]
fn map_with_a_non_callable_callback_reports_the_call_site() {
    let program = "fn f() {\n    return [1, 2].map(5)\n}\nf()";
    let error = runtime_error_of(program);
    assert_eq!("[2:22] Value is not callable", error.to_string());
    assert_eq!(vec![frame("f", 2), frame("<script>", 4)], error.frames);
}

#[test]
fn map_with_a_wrong_arity_callback_reports_the_call_site() {
    let program = "fn two(a, b) {\n    return a\n}\nfn f() {\n    return (1..3).map(two)\n}\nf()";
    let error = runtime_error_of(program);
    assert_eq!(
        "[5:22] Expected 2 arguments but got 1 for 'two'.",
        error.to_string()
    );
    assert_eq!(vec![frame("f", 5), frame("<script>", 7)], error.frames);
}

#[test]
fn deep_map_recursion_error_collapses_the_trace_like_closure_frames() {
    let program =
        "fn r(n) {\n    if n == 0 { return 1 + true }\n    return [n - 1].map(r)[0]\n}\nr(25)";
    let error = runtime_error_of(program);
    assert_eq!(20, error.frames.len());
    assert_eq!(7, error.omitted_frames);
    assert_eq!(frame("r", 2), error.frames[0]);
    assert_eq!(frame("r", 3), error.frames[1]);
    assert_eq!(frame("<script>", 5), error.frames[19]);
    assert_eq!(
        "  ... 7 frames omitted",
        error.trace().lines().nth(10).unwrap()
    );
}

#[test]
fn filter_callback_error_has_no_native_frame() {
    let program = "fn pick(x) {\n    if x == 2 { return x + true }\n    return x\n}\nprint([1, 2, 3].filter(pick))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("pick", 2), frame("<script>", 5)], error.frames);
    assert_eq!(0, error.omitted_frames);
}

#[test]
fn range_filter_callback_error_has_no_native_frame() {
    let program = "fn pick(x) {\n    if x == 2 { return x + true }\n    return x\n}\nprint((1..4).filter(pick))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("pick", 2), frame("<script>", 5)], error.frames);
}

#[test]
fn reduce_callback_error_has_no_native_frame() {
    let program = "fn add(a, x) {\n    if x == 2 { return x + true }\n    return a + x\n}\nprint([1, 2, 3].reduce(0, add))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("add", 2), frame("<script>", 5)], error.frames);
}

#[test]
fn range_reduce_callback_error_has_no_native_frame() {
    let program = "fn add(a, x) {\n    if x == 2 { return x + true }\n    return a + x\n}\nprint((1..4).reduce(0, add))";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("add", 2), frame("<script>", 5)], error.frames);
}

#[test]
fn for_each_callback_error_has_no_native_frame() {
    let program = "fn visit(x) {\n    if x == 2 { return x + true }\n}\n[1, 2, 3].forEach(visit)";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("visit", 2), frame("<script>", 4)], error.frames);
}

#[test]
fn range_for_each_callback_error_has_no_native_frame() {
    let program = "fn visit(x) {\n    if x == 2 { return x + true }\n}\n(1..4).forEach(visit)";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:26] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(vec![frame("visit", 2), frame("<script>", 4)], error.frames);
}

#[test]
fn nested_filter_reduce_for_each_error_has_no_native_frames() {
    let program = "fn boom(a, x) {\n    return x + true\n}\n[1].forEach(fn(x) {\n    [x].filter(fn(y) {\n        return [y].reduce(0, boom)\n    })\n})";
    let error = runtime_error_of(program);
    assert_eq!(
        "[2:14] Operands must be two numbers or two strings",
        error.to_string()
    );
    assert_eq!(
        vec![
            frame("boom", 2),
            frame("anonymous", 6),
            frame("anonymous", 5),
            frame("<script>", 4)
        ],
        error.frames
    );
}

#[test]
fn filter_with_a_wrong_arity_callback_reports_the_call_site() {
    let program = "fn two(a, b) {\n    return a\n}\nfn f() {\n    return [1].filter(two)\n}\nf()";
    let error = runtime_error_of(program);
    assert_eq!(
        "[5:22] Expected 2 arguments but got 1 for 'two'.",
        error.to_string()
    );
    assert_eq!(vec![frame("f", 5), frame("<script>", 7)], error.frames);
}

#[test]
fn reduce_with_a_non_callable_callback_reports_the_call_site() {
    let program = "fn f() {\n    return [1, 2].reduce(0, 5)\n}\nf()";
    let error = runtime_error_of(program);
    assert_eq!("[2:25] Value is not callable", error.to_string());
    assert_eq!(vec![frame("f", 2), frame("<script>", 4)], error.frames);
}

#[test]
fn struct_field_default_error_trace_has_no_native_frame() {
    let program = r#"struct Config {
    val host
    var retries = 1 + true
}
fn make() {
    val c = Config("h")
    return c
}
make()
"#;

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        vec![
            TraceFrame {
                function: "Config.retries".to_string(),
                line: Some(3),
                file: None,
            },
            TraceFrame {
                function: "make".to_string(),
                line: Some(6),
                file: None,
            },
            TraceFrame {
                function: "<script>".to_string(),
                line: Some(9),
                file: None,
            },
        ],
        error.frames
    );
}

#[test]
fn later_binary_link_of_a_chain_reports_its_operator_location() {
    let program = "val s = \"x\"\nprint(1 + 2 -\n    s)";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!(
        "Operands of '-' must be numbers, got number and string",
        error.message
    );
    assert_eq!(Some((2, 13)), error.location);
}

#[test]
fn later_call_link_of_a_chain_reports_its_call_location() {
    let program = "fn f() {\n    return fn() { return 1 }\n}\nprint(f()() ())";

    let mut vm = VirtualMachine::new();
    let result = vm.interpret(program.to_string());
    assert_eq!(InterpretResult::RuntimeError, result);
    let error = vm.get_runtime_error().unwrap();
    assert_eq!("Value is not callable", error.message);
    assert_eq!(Some((4, 13)), error.location);
}
