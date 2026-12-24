use super::helpers::{assert_compile_error, assert_golden, compile, disassemble, run};
use crate::common::chunk::Instr;
use crate::common::opcodes::OpCode;
use crate::common::{Chunk, Value};
use crate::compiler::codegen::CodeGenerator;
use crate::compiler::parser::Parser;
use crate::compiler::semantic::SemanticAnalyzer;
use std::rc::Rc;

#[test]
fn test_end_to_end_execution() {
    let program = r#"
    val x = 10
    val y = 20
    val sum = x + y
    print(sum)
    "#;
    assert_eq!(run(program), "30");
}

#[test]
fn test_end_to_end_function() {
    let program = r#"
    fn add(a, b) {
        return a + b
    }
    val result = add(15, 27)
    print(result)
    "#;
    assert_eq!(run(program), "42");
}

#[test]
fn test_end_to_end_forward_reference() {
    // This tests that forward function references work!
    let program = r#"
    fn foo() {
        return bar()
    }

    fn bar() {
        return 99
    }

    print(foo())
    "#;
    assert_eq!(run(program), "99");
}

#[test]
fn test_else_if_bytecode_simple() {
    // Test simple else-if chain bytecode generation
    let program = r#"
    val x = 5
    if (x == 1) {
        print(1)
    } else if (x == 2) {
        print(2)
    } else {
        print(3)
    }
    "#;
    let chunk = compile(program).unwrap();

    // Verify that bytecode contains the expected jump instructions
    // Pattern should be:
    // 1. First condition (x == 1)
    // 2. PopJumpIfFalse (skip first then-branch)
    // 3. First then-branch code
    // 4. Jump (skip else-if and else)
    // 5. Second condition (x == 2) - this is the else-if
    // 6. PopJumpIfFalse (skip second then-branch)
    // 7. Second then-branch code
    // 8. Jump (skip else)
    // 9. Else-branch code

    let ops = op_codes(&chunk);
    let pop_jump_if_false_count = ops
        .iter()
        .filter(|op| **op == OpCode::PopJumpIfFalse)
        .count();
    let jump_count = ops.iter().filter(|op| **op == OpCode::Jump).count();

    // We should have 2 PopJumpIfFalse (one for each condition)
    assert_eq!(
        pop_jump_if_false_count, 2,
        "Expected 2 PopJumpIfFalse instructions for if and else-if conditions"
    );

    // We should have 2 Jump instructions (one after each then-branch)
    assert_eq!(
        jump_count, 2,
        "Expected 2 Jump instructions to skip remaining branches"
    );
}

#[test]
fn test_else_if_bytecode_multiple_branches() {
    // Test multiple else-if branches
    let program = r#"
    val x = 10
    if (x < 5) {
        print(1)
    } else if (x < 10) {
        print(2)
    } else if (x < 15) {
        print(3)
    } else if (x < 20) {
        print(4)
    } else {
        print(5)
    }
    "#;
    let chunk = compile(program).unwrap();

    let ops = op_codes(&chunk);
    let less_count = ops.iter().filter(|op| **op == OpCode::Less).count();
    let jump_count = ops.iter().filter(|op| **op == OpCode::Jump).count();

    assert_eq!(
        less_count, 4,
        "Expected 4 Less instructions for all conditions"
    );

    // We should have 4 Jump instructions (one after each then-branch)
    assert_eq!(
        jump_count, 4,
        "Expected 4 Jump instructions to skip remaining branches"
    );
}

#[test]
fn test_else_if_bytecode_without_final_else() {
    // Test else-if chain without final else
    let program = r#"
    val x = 7
    if (x == 5) {
        print(5)
    } else if (x == 7) {
        print(7)
    }
    "#;
    let chunk = compile(program).unwrap();

    let ops = op_codes(&chunk);
    let pop_jump_if_false_count = ops
        .iter()
        .filter(|op| **op == OpCode::PopJumpIfFalse)
        .count();
    let jump_count = ops.iter().filter(|op| **op == OpCode::Jump).count();

    // We should have 2 PopJumpIfFalse (one for each condition)
    assert_eq!(
        pop_jump_if_false_count, 2,
        "Expected 2 PopJumpIfFalse instructions"
    );

    // Only the first then-branch needs a Jump: the else-if has no else to skip
    assert_eq!(jump_count, 1, "Expected 1 Jump instruction");
}

#[test]
fn test_else_if_bytecode_jump_offsets() {
    // Test that jump offsets are correctly calculated
    let program = r#"
    val x = 5
    if (x == 1) {
        print(1)
    } else if (x == 2) {
        print(2)
    } else {
        print(3)
    }
    "#;
    let chunk = compile(program).unwrap();

    let jumps: Vec<(usize, usize)> = instructions(&chunk)
        .into_iter()
        .filter(|(_, op)| matches!(op, OpCode::PopJumpIfFalse | OpCode::Jump))
        .map(|(pos, _)| (pos, pos + 5 + chunk.read_u32(pos + 1) as usize))
        .collect();
    assert_eq!(jumps.len(), 4);

    // Every jump must land on an instruction start or the end of the chunk
    let starts: Vec<usize> = instructions(&chunk)
        .into_iter()
        .map(|(pos, _)| pos)
        .collect();
    for (pos, target) in &jumps {
        assert!(
            starts.contains(target) || *target == chunk.instruction_count(),
            "Jump at position {} targets {}, not an instruction start",
            pos,
            target
        );
    }
}

#[test]
fn test_else_if_end_to_end_execution() {
    // Test that else-if chains execute correctly
    let program = r#"
    val x = 15
    if (x < 10) {
        print(10)
    } else if (x < 20) {
        print(20)
    } else {
        print(30)
    }
    "#;
    assert_eq!(run(program), "20");
}

// =============================================================================
// Array Literal Tests
// =============================================================================

#[test]
fn test_array_literal_too_large() {
    // Generate an array literal with more than 65535 elements
    let mut elements = Vec::new();
    for i in 0..70000 {
        elements.push(i.to_string());
    }
    let array_literal = format!("[{}]", elements.join(", "));
    let program = format!("val arr = {}", array_literal);

    let errors = assert_compile_error(&program, "array literal too large");
    assert!(errors[0].message.contains("70000"));
    assert!(errors[0].message.contains("65535"));
}

#[test]
fn test_function_constant_pool_too_large() {
    // 65,536 distinct number-literal statements in one function overflow the
    // u16 constant-pool index.
    let mut body = String::new();
    for i in 0..65536 {
        body.push_str(&i.to_string());
        body.push('\n');
    }
    let program = format!("fn f() {{\n{}\n}}\nf()\n", body);

    let errors = assert_compile_error(&program, "constants");
    assert!(errors[0].message.contains("65535"));
}

#[test]
fn test_function_constant_pool_at_limit_compiles() {
    // 65,535 distinct constants is exactly the u16 index limit.
    let mut body = String::new();
    for i in 0..65535 {
        body.push_str(&i.to_string());
        body.push('\n');
    }
    let program = format!("fn f() {{\n{}\n}}\nf()\n", body);

    assert!(compile(&program).is_ok());
}

#[test]
fn test_function_constant_pool_overflow_reports_once() {
    // Overflowing further than the minimum still reports a single error.
    let mut body = String::new();
    for i in 0..65540 {
        body.push_str(&i.to_string());
        body.push('\n');
    }
    let program = format!("fn f() {{\n{}\n}}\nf()\n", body);

    let errors = compile(&program).unwrap_err();
    let count = errors
        .iter()
        .filter(|e| e.message.contains("too many constants"))
        .count();
    assert_eq!(count, 1, "{:#?}", errors);
}

#[test]
fn test_nested_functions_each_report_their_own_constant_overflow() {
    // Overflowing constant pools in two different functions are two
    // independent errors, not deduplicated across functions.
    let mut body = String::new();
    for i in 0..65536 {
        body.push_str(&i.to_string());
        body.push('\n');
    }
    let program = format!(
        "fn outer() {{\n{body}\n    fn inner() {{\n{body}\n    }}\n    inner()\n}}\nouter()\n"
    );

    let errors = compile(&program).unwrap_err();
    let count = errors
        .iter()
        .filter(|e| e.message.contains("too many constants"))
        .count();
    assert_eq!(count, 2, "{:#?}", errors);
}

#[test]
fn test_function_too_many_locals() {
    // 65,536 distinct val declarations in one function overflow the u16
    // local-slot index.
    let mut body = String::new();
    for i in 0..65536 {
        body.push_str(&format!("val v{i} = 0\n"));
    }
    let program = format!("fn f() {{\n{}\n}}\nf()\n", body);

    let errors = assert_compile_error(&program, "too many locals");
    assert!(errors[0].message.contains("65535"));
}

#[test]
fn test_function_locals_at_limit_compiles() {
    // 65,535 distinct locals is exactly the u16 slot limit.
    let mut body = String::new();
    for i in 0..65535 {
        body.push_str(&format!("val v{i} = 0\n"));
    }
    let program = format!("fn f() {{\n{}\n}}\nf()\n", body);

    assert!(compile(&program).is_ok());
}

// =============================================================================
// Constant pool deduplication tests
// =============================================================================

fn count_strings(chunk: &Chunk, s: &str) -> usize {
    use crate::common::Value;
    chunk
        .constants
        .values
        .iter()
        .filter(|value| matches!(value, Value::String(v) if v.as_str() == s))
        .count()
}

fn count_ints(chunk: &Chunk, n: i64) -> usize {
    use crate::common::Value;
    chunk
        .constants
        .values
        .iter()
        .filter(|value| matches!(value, Value::Int(v) if *v == n))
        .count()
}

#[test]
fn test_repeated_string_literal_dedups() {
    let program = "print(\"hi\")\n".repeat(10);
    let chunk = compile(&program).unwrap();
    assert_eq!(count_strings(&chunk, "hi"), 1);
}

fn assert_no_string_constant_anywhere(chunk: &Chunk, s: &str) {
    assert_eq!(
        count_strings(chunk, s),
        0,
        "expected no {:?} string constant in {:?}",
        s,
        chunk.name
    );
    for constant in &chunk.constants.values {
        if let Value::Function(function) = constant {
            assert_no_string_constant_anywhere(&function.chunk, s);
        }
    }
}

#[test]
fn test_field_and_method_access_do_not_use_the_constant_pool() {
    let program = r#"
    struct P { var value }
    impl P {
        fn m(self) { return self.value }
    }
    fn make() {
        val p = P(1)
        p.value = 2
        p.m()
        return p.value
    }
    make()
    "#;
    let chunk = compile(program).unwrap();
    assert_no_string_constant_anywhere(&chunk, "value");
    assert_no_string_constant_anywhere(&chunk, "m");
    assert_no_string_constant_anywhere(&chunk, "P");
}

#[test]
fn test_local_field_read_compiles_to_get_local_then_get_field() {
    let program = r#"
    struct P { val value }
    fn get(p) {
        return p.value
    }
    get(P(1))
    "#;
    let chunk = compile(program).unwrap();
    let disassembly = disassemble(&chunk);
    let ops: Vec<&str> = disassembly
        .lines()
        .filter_map(|line| line.split_whitespace().find(|w| w.starts_with("Get")))
        .collect();
    assert!(ops.windows(2).any(|w| w == ["GetLocal", "GetField"]));
}

#[test]
fn test_checked_local_field_read_still_emits_get_field() {
    // `a` is read before its declaration runs, so it needs CheckInitialized.
    let program = r#"
    fn get() {
        print(a.value)
        fn a() { return 1 }
    }
    get()
    "#;
    let chunk = compile(program).unwrap();
    let disassembly = disassemble(&chunk);
    assert!(disassembly.contains("CheckInitialized"));
    assert!(disassembly.contains("GetField"));
}

#[test]
fn test_local_assignment_statement_emits_set_local_then_pop() {
    let program = "var x = 1\nx = 2\nprint(x)\n";
    let chunk = compile(program).unwrap();
    let disassembly = disassemble(&chunk);
    let lines: Vec<&str> = disassembly.lines().collect();
    let constant = lines
        .iter()
        .position(|line| line.contains("Constant") && line.contains("'2'"))
        .expect("expected the Constant 2");
    assert!(lines[constant + 1].contains("SetLocal 00"), "{disassembly}");
    assert!(lines[constant + 2].ends_with(" Pop"), "{disassembly}");
}

#[test]
fn test_val_local_field_store_emits_store_local_field() {
    let program = r#"
    struct P { var value }
    fn set() {
        val p = P(1)
        p.value = 2
        return p.value
    }
    set()
    "#;
    let chunk = compile(program).unwrap();
    let disassembly = disassemble(&chunk);
    assert!(disassembly.contains("StoreLocalField"));
}

fn opcode_names(disassembly: &str) -> Vec<&str> {
    disassembly
        .lines()
        .filter_map(|line| {
            line.split_whitespace()
                .find(|w| w.chars().all(char::is_alphabetic))
        })
        .collect()
}

#[test]
fn test_var_local_field_store_statement_emits_set_field_then_pop() {
    let program = r#"
    struct P { var value }
    fn set() {
        var p = P(1)
        p.value = 2
        return p.value
    }
    set()
    "#;
    let chunk = compile(program).unwrap();
    let ops = opcode_names(&disassemble(&chunk)).join(" ");
    assert!(ops.contains("SetField Pop"), "{ops}");
    assert!(!ops.contains("StoreLocalField"), "{ops}");
}

#[test]
fn test_checked_local_field_store_statement_emits_set_field_then_pop() {
    // `a` is written before its declaration runs, so it needs CheckInitialized
    // and can't be fused into StoreLocalField.
    let program = r#"
    fn get() {
        a.value = 1
        fn a() { return 1 }
    }
    get()
    "#;
    let chunk = compile(program).unwrap();
    let ops = opcode_names(&disassemble(&chunk)).join(" ");
    assert!(ops.contains("CheckInitialized"), "{ops}");
    assert!(ops.contains("SetField Pop"), "{ops}");
    assert!(!ops.contains("StoreLocalField"), "{ops}");
}

#[test]
fn test_field_assignment_expression_still_emits_set_field() {
    let program = r#"
    struct P { var value }
    fn set() {
        val p = P(1)
        print(p.value = 2)
    }
    set()
    "#;
    let chunk = compile(program).unwrap();
    let disassembly = disassemble(&chunk);
    assert!(disassembly.contains("SetField"));
    assert!(!disassembly.contains("StoreLocalField"));
}

#[test]
fn test_repeated_number_literal_dedups() {
    let program = "1\n".repeat(10);
    let chunk = compile(&program).unwrap();
    assert_eq!(count_ints(&chunk, 1), 1);
}

#[test]
fn test_zero_and_negative_zero_stay_distinct() {
    use crate::common::Value;

    let mut parser = Parser::new("");
    let ast = parser.parse().unwrap();
    let mut analyzer = SemanticAnalyzer::new();
    let resolutions = analyzer.analyze(&ast).unwrap();
    let mut codegen = CodeGenerator::new(
        &resolutions,
        parser.end_locations(),
        parser.assert_sources(),
    );

    let positive_zero = codegen.add_constant(Value::Number(0.0));
    let negative_zero = codegen.add_constant(Value::Number(-0.0));

    assert_ne!(positive_zero, negative_zero);
}

#[test]
fn test_map_literal_too_large() {
    // Generate a map literal with more than 65535 entries
    let entries: Vec<String> = (0..70000).map(|i| format!("{}: {}", i, i)).collect();
    let program = format!("val m = {{{}}}", entries.join(", "));

    let errors = assert_compile_error(&program, "map literal too large");
    assert!(errors[0].message.contains("70000"));
    assert!(errors[0].message.contains("65535"));
}

#[test]
fn test_set_literal_too_large() {
    // Generate a set literal with more than 65535 elements
    let elements: Vec<String> = (0..70000).map(|i| i.to_string()).collect();
    let program = format!("val s = #{{{}}}", elements.join(", "));

    let errors = assert_compile_error(&program, "set literal too large");
    assert!(errors[0].message.contains("70000"));
    assert!(errors[0].message.contains("65535"));
}

/// Walks a chunk's bytecode, stepping over each instruction's operand bytes,
/// and returns each instruction's offset and opcode in order. Panics by name
/// on an opcode whose operand width it does not know rather than guessing.
fn instructions(chunk: &Chunk) -> Vec<(usize, OpCode)> {
    let mut ops = Vec::new();
    let mut offset = 0;
    while offset < chunk.instruction_count() {
        let op = OpCode::from_u8(chunk.read_u8(offset)).unwrap();
        let operand_bytes = match op {
            OpCode::Return
            | OpCode::Nil
            | OpCode::Equal
            | OpCode::Greater
            | OpCode::GreaterEqual
            | OpCode::LessEqual
            | OpCode::Pop
            | OpCode::Add
            | OpCode::Subtract
            | OpCode::Multiply
            | OpCode::Modulo
            | OpCode::Less
            | OpCode::CloseUpvalue
            | OpCode::Dup
            | OpCode::Dup2
            | OpCode::GetIndex
            | OpCode::SetIndex => 0,
            OpCode::Call => 1,
            OpCode::Invoke => 3,
            OpCode::CreateArray => 2,
            OpCode::Constant
            | OpCode::SetLocal
            | OpCode::GetLocal
            | OpCode::GetGlobal
            | OpCode::SetGlobal
            | OpCode::GetBuiltin
            | OpCode::GetField
            | OpCode::GetFieldDefault
            | OpCode::SetField
            | OpCode::GetUpvalue
            | OpCode::SetUpvalue => 2,
            OpCode::JumpIfFalse
            | OpCode::PopJumpIfFalse
            | OpCode::JumpIfNotNil
            | OpCode::JumpIfNil
            | OpCode::Jump
            | OpCode::Loop => 4,
            OpCode::StoreLocalField => 4,
            OpCode::Closure => {
                // 2-byte constant index, then a 1-byte upvalue count and
                // that many (source, index) pairs (1 + 2 bytes each).
                let upvalue_count = chunk.read_u8(offset + 3) as usize;
                3 + upvalue_count * 3
            }
            _ => panic!("instructions: unhandled opcode {op:?}, add its operand width"),
        };
        ops.push((offset, op));
        offset += 1 + operand_bytes;
    }
    ops
}

fn op_codes(chunk: &Chunk) -> Vec<OpCode> {
    instructions(chunk).into_iter().map(|(_, op)| op).collect()
}

#[test]
fn and_or_keep_jump_if_false() {
    let program = "val a = 1\nval b = 2\nval c = a && b\nval d = a || b\n";
    let ops = op_codes(&compile(program).unwrap());

    assert_eq!(
        2,
        ops.iter().filter(|op| **op == OpCode::JumpIfFalse).count()
    );
    assert!(!ops.contains(&OpCode::PopJumpIfFalse), "{ops:?}");
}

#[test]
fn test_two_operand_condition_bytecode() {
    let program = "val a = 1\nval b = 2\nif a < b { print(1) }\n";
    let chunk = compile(program).unwrap();

    assert_golden("two_operand_condition_bytecode", &disassemble(&chunk));
}

#[test]
fn test_if_comparison_compiles_to_comparison_then_pop_jump_if_false() {
    let literal = compile("val n = 1\nif n < 10 { print(1) }\n").unwrap();

    let literal_ops = opcode_names(&disassemble(&literal)).join(" ");

    assert!(
        literal_ops.contains("GetLocal Constant Less PopJumpIfFalse"),
        "{literal_ops}"
    );
}

#[test]
fn test_greater_equal_less_equal_opcodes() {
    let program = "val a = 1\nval b = 2\nprint(a >= b)\nprint(a <= b)\n";
    let chunk = compile(program).unwrap();

    let ops = op_codes(&chunk);

    assert_eq!(
        ops,
        vec![
            OpCode::Constant,
            OpCode::Constant,
            OpCode::Constant,
            OpCode::SetLocal,
            OpCode::Pop,
            OpCode::Constant,
            OpCode::SetLocal,
            OpCode::Pop,
            OpCode::Constant,
            OpCode::GetLocal,
            OpCode::GetLocal,
            OpCode::GreaterEqual,
            OpCode::Call,
            OpCode::Pop,
            OpCode::Constant,
            OpCode::GetLocal,
            OpCode::GetLocal,
            OpCode::LessEqual,
            OpCode::Call,
            OpCode::Pop,
            OpCode::Nil,
            OpCode::Return,
        ]
    );
}

#[test]
fn test_number_literal_right_operand_emits_constant_then_operator() {
    let program = "val a = 1\nval b = a - 1\nval c = a <= 1\nval d = a >= 1\nval e = a < 1\nval f = a > 1\nval g = a + 1\n";
    let ops = op_codes(&compile(program).unwrap());

    for op in [
        OpCode::Subtract,
        OpCode::LessEqual,
        OpCode::GreaterEqual,
        OpCode::Less,
        OpCode::Greater,
        OpCode::Add,
    ] {
        let at = ops.iter().position(|o| *o == op).unwrap();
        assert_eq!(OpCode::Constant, ops[at - 1], "{op:?} in {ops:?}");
    }
}

#[test]
fn test_x_plus_1_compiles_to_constant_then_add() {
    let program = r#"
    fn f(x) {
        return x + 1
    }
    f(1)
    "#;
    let disassembly = disassemble(&compile(program).unwrap());
    let ops = opcode_names(&disassembly);

    assert!(
        ops.windows(2).any(|w| w == ["Constant", "Add"]),
        "{disassembly}"
    );
}

// =============================================================================
// Per-Function Loop State Tests
// =============================================================================

#[test]
fn test_top_level_fn_named_print_shadows_native() {
    let program = r#"
    fn print(x) {}
    print("native")
    "#;
    assert_eq!(run(program), "");
}

#[test]
fn test_native_call_labels() {
    use crate::common::Value;

    let program = r#"
    use "std/file"
    use "std/math"
    print(1)
    file.open("x")
    math.abs(1)
    "#;
    let chunk = compile(program).unwrap();

    let labels: Vec<String> = chunk
        .constants
        .values
        .iter()
        .filter_map(|value| match value {
            Value::NativeFunction(native) => Some(native.name.clone()),
            _ => None,
        })
        .collect();

    assert_eq!(labels, vec!["print", "open", "abs"]);
}

#[test]
fn test_method_call_loads_receiver_then_invoke() {
    let program = "val a = [1]\na.size()\n";
    let chunk = compile(program).unwrap();

    let ops = op_codes(&chunk);

    let invoke_index = ops
        .iter()
        .position(|op| *op == OpCode::Invoke)
        .expect("expected an Invoke instruction");
    assert_eq!(OpCode::GetLocal, ops[invoke_index - 1]);
}

#[test]
fn test_while_break_continue_bytecode() {
    let program = r#"
    var i = 0
    while (i < 10) {
        i = i + 1
        if (i == 2) { continue }
        if (i == 5) { break }
        print(i)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("while_break_continue_bytecode", &disassemble(&chunk));

    assert_eq!(run(program), "1\n3\n4");
}

#[test]
fn test_for_in_bytecode() {
    let program = r#"
    for x in [10, 20, 30] {
        print(x)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("for_in_bytecode", &disassemble(&chunk));

    assert_eq!(run(program), "10\n20\n30");
}

#[test]
fn test_closure_capturing_block_local_with_break_bytecode() {
    let program = r#"
    var captured = nil
    var i = 0
    while (i < 3) {
        i = i + 1
        {
            val local = i * 10
            captured = fn() { return local }
            break
        }
    }
    print(captured())
    "#;
    let chunk = compile(program).unwrap();

    assert_golden(
        "closure_capturing_block_local_with_break_bytecode",
        &disassemble(&chunk),
    );

    assert_eq!(run(program), "10");
}

#[test]
fn test_local_fn_self_closure_bytecode() {
    let program = r#"
    fn outer() {
        fn rec(k) {
            if (k == 0) {
                return rec
            }
            val step = fn() { return rec(k - 1) }
            return step()
        }
        return rec(2)
    }
    print(outer() != nil)
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("local_fn_self_closure_bytecode", &disassemble(&chunk));

    assert_eq!(run(program), "true");
}

#[test]
fn implicit_return_uses_closing_brace_line() {
    use crate::common::Value;

    let program = "fn f(x) {\n    print(x)\n}\n";
    let chunk = compile(program).unwrap();

    let function_chunk = chunk
        .constants
        .values
        .iter()
        .find_map(|value| match value {
            Value::Function(function) => Some(&function.chunk),
            _ => None,
        })
        .expect("expected the function constant compiled from `fn f`");

    // The trailing Return has no operand, so it sits at the last offset.
    let return_offset = function_chunk.instruction_count() - 1;
    let line = function_chunk.get_line_info(return_offset).unwrap().line;

    assert_eq!(line, 3);
}

#[test]
fn test_if_break_skips_jump() {
    let program = r#"
    while (true) {
        if (true) { break }
        print(1)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_break_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_continue_skips_jump() {
    let program = r#"
    while (true) {
        if (true) { continue }
        print(1)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_continue_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_return_skips_jump() {
    let program = r#"
    fn f() {
        if (true) { return 1 }
        print(1)
        val y = 1
    }
    f()
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_return_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_without_else_skips_jump() {
    let program = r#"
    if (true) {
        print(1)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_without_else_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_else_fallthrough_emits_jump() {
    let program = r#"
    if (true) {
        print(1)
    } else {
        print(2)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_else_fallthrough_emits_jump", &disassemble(&chunk));
}

#[test]
fn test_if_block_ending_in_break_skips_jump() {
    let program = r#"
    while (true) {
        if (true) {
            print(1)
            break
        }
        print(2)
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_block_ending_in_break_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_break_with_else_skips_jump() {
    let program = r#"
    while (true) {
        if (true) { break } else { print(2) }
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_break_with_else_skips_jump", &disassemble(&chunk));
}

#[test]
fn test_if_nested_exit_emits_jump() {
    let program = r#"
    while (true) {
        if (true) { if (true) { break } } else { print(2) }
    }
    "#;
    let chunk = compile(program).unwrap();

    assert_golden("if_nested_exit_emits_jump", &disassemble(&chunk));
}

#[test]
fn nested_function_chunk_shares_symbol_table_with_script() {
    let chunk = compile("fn f() { return 1 }\nf()\n").unwrap();
    let function_chunk = chunk
        .constants
        .values
        .iter()
        .find_map(|v| match v {
            Value::Function(function) => Some(function.chunk.clone()),
            _ => None,
        })
        .expect("expected f's Function constant");

    assert!(Rc::ptr_eq(&chunk.symbols, &function_chunk.symbols));
}

#[test]
fn test_val_and_var_locals_skip_self_copy_setlocal() {
    let program = "fn f() {\n    val a = 1\n    var b = 2\n    return a + b\n}\nf()\n";
    let chunk = compile(program).unwrap();

    assert_golden(
        "val_and_var_locals_skip_self_copy_setlocal",
        &disassemble(&chunk),
    );
}

#[test]
fn test_compound_assignment_matches_hand_desugared_bytecode() {
    let compound = r#"
fn f() {
    var a = 10
    a += 2
    var b = 10
    b -= 2
    var c = 10
    c *= 2
    var d = 10
    d /= 2
    var e = 10
    e %= 2
    var g = 10
    g **= 2
    print(a += 2)
}
f()
var x = 10
x += 2
var y = 10
y -= 2
var z = 10
z *= 2
var w = 10
w /= 2
var v = 10
v %= 2
var u = 10
u **= 2
print(x += 2)

fn make_counter() {
    var n = 0
    fn increment() {
        n += 1
    }
    increment()
    increment()
    return n
}
print(make_counter())

var gcount = 0
fn bump() {
    gcount += 3
}
bump()
print(gcount)

var p = 10
var q = 3
p += q
print(p)
"#;

    let desugared = r#"
fn f() {
    var a = 10
    a = a + 2
    var b = 10
    b = b - 2
    var c = 10
    c = c * 2
    var d = 10
    d = d / 2
    var e = 10
    e = e % 2
    var g = 10
    g = g ** 2
    print(a = a + 2)
}
f()
var x = 10
x = x + 2
var y = 10
y = y - 2
var z = 10
z = z * 2
var w = 10
w = w / 2
var v = 10
v = v % 2
var u = 10
u = u ** 2
print(x = x + 2)

fn make_counter() {
    var n = 0
    fn increment() {
        n = n + 1
    }
    increment()
    increment()
    return n
}
print(make_counter())

var gcount = 0
fn bump() {
    gcount = gcount + 3
}
bump()
print(gcount)

var p = 10
var q = 3
p = p + q
print(p)
"#;

    let compound_chunk = compile(compound).unwrap();
    let desugared_chunk = compile(desugared).unwrap();

    assert_eq!(disassemble(&compound_chunk), disassemble(&desugared_chunk));
}

#[test]
fn test_tail_expression_returns_directly() {
    let program = "fn sq(x) {\n    x * x\n}\nprint(sq(3))\n";
    let chunk = compile(program).unwrap();

    let Value::Function(function) = &chunk.constants.values[0] else {
        panic!("expected sq's chunk to be the first constant");
    };
    let ops = op_codes(&function.chunk);

    assert_eq!(&ops[ops.len() - 2..], &[OpCode::Multiply, OpCode::Return]);
}

#[test]
fn test_field_compound_assign_emits_dup() {
    let program = r#"
    struct Box {
        var n
    }
    fn f() {
        val o = Box(0)
        o.n += 1
    }
    f()
    "#;
    let chunk = compile(program).unwrap();
    let function_chunk = chunk
        .constants
        .values
        .iter()
        .find_map(|v| match v {
            Value::Function(function) => Some(function.chunk.clone()),
            _ => None,
        })
        .expect("expected f's Function constant");
    let ops = op_codes(&function_chunk);

    assert!(ops.contains(&OpCode::Dup));
}

#[test]
fn test_index_compound_assign_emits_dup2() {
    let program = r#"
    fn f() {
        val a = [0]
        a[0] += 1
    }
    f()
    "#;
    let chunk = compile(program).unwrap();
    let function_chunk = chunk
        .constants
        .values
        .iter()
        .find_map(|v| match v {
            Value::Function(function) => Some(function.chunk.clone()),
            _ => None,
        })
        .expect("expected f's Function constant");
    let ops = op_codes(&function_chunk);

    assert!(ops.contains(&OpCode::Dup2));
}

#[test]
fn test_nil_coalesce_emits_jump_if_not_nil() {
    let program = r#"
    val a = nil
    val b = 1
    a ?? b
    "#;
    let chunk = compile(program).unwrap();
    let ops = op_codes(&chunk);

    let jump_index = ops
        .iter()
        .position(|op| *op == OpCode::JumpIfNotNil)
        .expect("expected a JumpIfNotNil instruction");
    assert_eq!(
        &[OpCode::JumpIfNotNil, OpCode::Pop, OpCode::GetLocal],
        &ops[jump_index..jump_index + 3]
    );
}

#[test]
fn exported_declarations_are_usable_after_declaration() {
    let program = r#"
pub val x = 1
pub var y = 2
y = y + 5
pub fn double(n) {
    return n * 2
}
pub struct Point { val a }
pub enum Color { Red }
print(x)
print(y)
print(double(4))
print(Point(3).a)
print(Color.Red)
"#;
    assert_eq!(run(program), "1\n7\n8\n3\nColor.Red");
}

#[test]
fn an_exported_fn_is_callable_before_its_declaration() {
    let program = r#"
print(f())
pub fn f() {
    return 5
}
"#;
    assert_eq!(run(program), "5");
}

#[test]
fn modulo_by_literal_compiles_to_constant_then_modulo() {
    let program = "val a = 1\nval b = a % 7\n";
    let ops = op_codes(&compile(program).unwrap());

    let at = ops.iter().position(|o| *o == OpCode::Modulo).unwrap();
    assert_eq!(OpCode::Constant, ops[at - 1], "{ops:?}");
}

#[test]
fn multiply_by_literal_compiles_to_constant_then_multiply() {
    let program = "val a = 1\nval b = a * 7\n";
    let ops = op_codes(&compile(program).unwrap());

    let at = ops.iter().position(|o| *o == OpCode::Multiply).unwrap();
    assert_eq!(OpCode::Constant, ops[at - 1], "{ops:?}");
}

fn function_has_increment_local(chunk: &Chunk) -> bool {
    chunk
        .constants
        .values
        .iter()
        .any(|constant| match constant {
            Value::Function(function) => function
                .chunk
                .code
                .iter()
                .any(|instr| matches!(instr, Instr::IncrementLocal { .. })),
            _ => false,
        })
}

#[test]
fn i_plus_equals_one_as_a_statement_decodes_to_increment_local() {
    for statement in ["i += 1", "i = i + 1"] {
        let program =
            format!("fn count() {{\n    var i = 0\n    {statement}\n    return i\n}}\ncount()\n");
        let chunk = compile(&program).unwrap();
        assert!(function_has_increment_local(&chunk), "{statement}");
    }
}

fn function_has_local_less_constant_jump_if_false(chunk: &Chunk) -> bool {
    chunk
        .constants
        .values
        .iter()
        .any(|constant| match constant {
            Value::Function(function) => function
                .chunk
                .code
                .iter()
                .any(|instr| matches!(instr, Instr::LocalLessConstantJumpIfFalse { .. })),
            _ => false,
        })
}

#[test]
fn a_while_i_less_than_ten_condition_fuses() {
    let program = "fn count() {\n    var i = 0\n    while i < 10 {\n        i += 1\n    }\n    return i\n}\ncount()\n";
    let chunk = compile(program).unwrap();
    assert!(function_has_local_less_constant_jump_if_false(&chunk));
}

#[cfg(debug_assertions)]
#[test]
fn records_statement_stack_heights() {
    let mut chunk = compile("val x = 1\nprint(x)\n").unwrap();
    chunk.decode();

    let at = |instr: Instr, nth: usize| {
        chunk
            .code
            .iter()
            .enumerate()
            .filter(|&(_, &candidate)| candidate == instr)
            .nth(nth)
            .map(|(i, _)| chunk.expected_stack_height(i))
    };
    assert_eq!(Some(Some(1)), at(Instr::Constant(1), 0));
    assert_eq!(Some(Some(1)), at(Instr::Constant(2), 0));
    assert_eq!(Some(Some(1)), at(Instr::Nil, 0));
    assert_eq!(Some(None), at(Instr::GetLocal(0), 0));
}

#[cfg(debug_assertions)]
#[test]
fn records_stack_heights_above_the_baseline() {
    let program = "val x = 1\nprint(2 + if true { print(3)\n 4 } else { 5 })\nfn f(a, b) {\n    print(a)\n    return b\n}\nf(1, 2)\n";
    let mut chunk = compile(program).unwrap();
    chunk.decode();
    let height = |chunk: &Chunk, instr: Instr| {
        let index = chunk.code.iter().position(|&candidate| candidate == instr);
        index.map(|i| chunk.expected_stack_height(i))
    };

    // The branch's `print(3)` starts with the callee and `2` on the stack above
    // the two global slots.
    assert_eq!(Some(Some(5)), height(&chunk, Instr::Constant(5)));

    let Some(Value::Function(f)) = chunk
        .constants
        .values
        .iter()
        .find(|constant| matches!(constant, Value::Function(_)))
    else {
        panic!("expected f's chunk among the constants");
    };
    assert_eq!(Some(Some(2)), height(&f.chunk, Instr::Constant(0)));
    assert_eq!(Some(Some(2)), height(&f.chunk, Instr::GetLocal(1)));
}

mod long_chains {
    use super::run;

    const TERMS: usize = 100_000;

    #[test]
    fn adds_a_long_chain() {
        let program = format!("print(1{})\n", "+1".repeat(TERMS - 1));
        assert_eq!(run(&program), "100000");
    }

    #[test]
    fn runs_every_link_of_a_long_call_chain() {
        let program = format!(
            "var count = 0\nfn f() {{\n    count = count + 1\n    return f\n}}\nf(){}\nprint(count)\n",
            "()".repeat(TERMS - 1)
        );
        assert_eq!(run(&program), "100000");
    }

    #[test]
    fn compiles_a_long_struct_field_default() {
        let program = format!(
            "struct S {{\n    val x = 1{}\n}}\nprint(S().x)\n",
            "+1".repeat(TERMS - 1)
        );
        assert_eq!(run(&program), "100000");
    }

    #[test]
    fn long_and_chain_gives_the_last_operand() {
        let program = format!("print(true{} && false)\n", " && true".repeat(TERMS));
        assert_eq!(run(&program), "false");
    }

    #[test]
    fn long_or_chain_gives_the_last_operand() {
        let program = format!("print(false{} || 7)\n", " || false".repeat(TERMS));
        assert_eq!(run(&program), "7");
    }

    #[test]
    fn long_nil_coalesce_chain_gives_the_last_operand() {
        let program = format!("print(nil{} ?? 9)\n", " ?? nil".repeat(TERMS));
        assert_eq!(run(&program), "9");
    }

    #[test]
    fn runs_a_long_call_chain_in_return_position() {
        let program = format!(
            "var count = 0\nfn f() {{\n    count = count + 1\n    return f\n}}\nfn g() {{\n    return f(){}\n}}\ng()\nprint(count)\n",
            "()".repeat(TERMS - 1)
        );
        assert_eq!(run(&program), "100000");
    }

    #[test]
    fn adds_after_a_call_chain() {
        let program = format!(
            "fn f() {{\n    return fn() {{ return 1 }}\n}}\nprint(f()() + 1{})\n",
            "+1".repeat(TERMS)
        );
        assert_eq!(run(&program), "100002");
    }

    #[test]
    fn passes_arguments_in_each_call_link() {
        let program = "fn a(x) {\n    return fn(y) {\n        return fn(z) {\n            return x * 100 + y * 10 + z\n        }\n    }\n}\nprint(a(1)(2)(3))\n";
        assert_eq!(run(program), "123");
    }

    #[test]
    fn keeps_operand_order_in_a_chain() {
        assert_eq!(run("print(10 - 3 - 2)\nprint(100 / 5 / 2)\n"), "5\n10");
        assert_eq!(run("print(\"a\" + \"b\" + \"c\")\n"), "abc");
    }

    #[test]
    fn mixes_operators_and_calls_in_a_chain() {
        let program = "fn f(x) {\n    return fn(y) {\n        return x - y\n    }\n}\nprint(f(10)(3) - f(5)(1) * 2 + 1)\n";
        assert_eq!(run(program), "0");
    }
}
