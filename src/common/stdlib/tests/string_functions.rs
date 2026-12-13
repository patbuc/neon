use crate::common::Value;
use crate::common::stdlib::string_functions::{
    native_string_char_code_at, native_string_from_char_code, native_string_last_index_of,
    native_string_pad_start, native_string_repeat,
};
use crate::string;
use crate::vm::{InterpretResult, VirtualMachine};

// ============================================================================
// String.chars() - Success Cases
// ============================================================================

#[test]
fn test_string_chars() {
    let program = r#"
        print("abc".chars())
        print("".chars())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("[a, b, c]\n[]", vm.get_output());
}

// ============================================================================
// String.trim() - Success Cases
// ============================================================================

#[test]
fn test_string_trim() {
    let program = r#"
        print("  hello  ".trim())
        print("hello".trim())
        print("  ".trim())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("hello\nhello", vm.get_output());
}

// ============================================================================
// String.startsWith() and String.endsWith() - Success Cases
// ============================================================================

#[test]
fn test_string_starts_with() {
    let program = r#"
        print("hello world".startsWith("hello"))
        print("hello world".startsWith("world"))
        print("hello".startsWith(""))
        print("test".startsWith("testing"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\nfalse\ntrue\nfalse", vm.get_output());
}

#[test]
fn test_string_ends_with() {
    let program = r#"
        print("hello world".endsWith("world"))
        print("hello world".endsWith("hello"))
        print("hello".endsWith(""))
        print("test".endsWith("testing"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("true\nfalse\ntrue\nfalse", vm.get_output());
}

// ============================================================================
// String.indexOf() - Success Cases
// ============================================================================

#[test]
fn test_string_index_of() {
    let program = r#"
        print("hello world".indexOf("world"))
        print("hello world".indexOf("o"))
        print("hello".indexOf("x"))
        print("hello".indexOf(""))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("6\n4\n-1\n0", vm.get_output());
}

// ============================================================================
// String.charCodeAt() - Success Cases
// ============================================================================

#[test]
fn test_string_char_code_at_returns_int() {
    let result = native_string_char_code_at(&[string!("abc".to_string()), Value::Int(0)]).unwrap();
    assert!(matches!(result, Value::Int(97)));

    let result = native_string_char_code_at(&[string!("é".to_string()), Value::Int(0)]).unwrap();
    assert!(matches!(result, Value::Int(233)));
}

#[test]
fn test_string_char_code_at_negative_in_range() {
    let result = native_string_char_code_at(&[string!("abc".to_string()), Value::Int(-1)]).unwrap();
    assert!(matches!(result, Value::Int(99)));
}

// ============================================================================
// String.fromCharCode() - Success Cases
// ============================================================================

#[test]
fn test_string_from_char_code_returns_string() {
    let result = native_string_from_char_code(&[Value::Int(97)]).unwrap();
    assert!(matches!(&result, Value::String(s) if s.as_str() == "a"));
}

// ============================================================================
// String.toUpperCase() and String.toLowerCase() - Success Cases
// ============================================================================

#[test]
fn test_string_to_upper_case() {
    let program = r#"
        print("hello".toUpperCase())
        print("WORLD".toUpperCase())
        print("Hello World".toUpperCase())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("HELLO\nWORLD\nHELLO WORLD", vm.get_output());
}

#[test]
fn test_string_to_lower_case() {
    let program = r#"
        print("HELLO".toLowerCase())
        print("world".toLowerCase())
        print("Hello World".toLowerCase())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("hello\nworld\nhello world", vm.get_output());
}

// ============================================================================
// String Functions - Error Cases
// ============================================================================

#[test]
fn test_string_to_int_invalid() {
    let program = r#"
        "not a number".toInt()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_to_int_invalid_message() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret("\"12abc\".toInt()".to_string())
    );
    assert!(
        vm.get_runtime_errors()
            .contains("toInt() failed: '12abc' is not a valid integer")
    );
}

#[test]
fn test_string_to_float_invalid() {
    let program = r#"
        "not a number".toFloat()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_to_bool_invalid() {
    let program = r#"
        "not a bool".toBool()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_substring_wrong_arg_count() {
    let program = r#"
        "hello".substring(0)
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_replace_wrong_arg_count() {
    let program = r#"
        "hello".replace("h")
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_split_wrong_arg_count() {
    let program = r#"
        "hello".split(",", "extra")
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_starts_with_wrong_arg_count() {
    let program = r#"
        "hello".startsWith()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_ends_with_wrong_arg_count() {
    let program = r#"
        "hello".endsWith()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_index_of_wrong_arg_count() {
    let program = r#"
        "hello".indexOf()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

// ============================================================================
// String.repeat() - Success Cases
// ============================================================================

#[test]
fn test_string_repeat_too_large() {
    let program = r#"
        "x".repeat(999999999999)
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

#[test]
fn test_string_repeat_cap_message() {
    let err =
        native_string_repeat(&[string!("x".to_string()), Value::Int(200_000_000)]).unwrap_err();
    assert_eq!("repeat() result exceeds 100000000 chars", err);
}

#[test]
fn test_string_repeat_empty_string_huge_count() {
    let program = r#"
        print("".repeat(999999999999))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("", vm.get_output());
}

#[test]
fn test_string_repeat_huge_float_out_of_range() {
    let err = native_string_repeat(&[string!("x".to_string()), Value::Number(1e300)]).unwrap_err();
    assert!(err.contains("out of range"), "got: {}", err);
}

#[test]
fn test_string_repeat_wrong_arg_count() {
    let program = r#"
        "ab".repeat()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

// ============================================================================
// String.padStart() / String.padEnd() - Success Cases
// ============================================================================

#[test]
fn test_string_pad_start_negative_length() {
    let program = r#"
        print("ab".padStart(-5, "0"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("ab", vm.get_output());
}

#[test]
fn test_string_pad_start_multibyte_fill() {
    let program = r#"
        print("é".padStart(4, "äö"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("äöäé", vm.get_output());
}

#[test]
fn test_string_pad_end_multibyte_fill() {
    let program = r#"
        print("é".padEnd(4, "äö"))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("éäöä", vm.get_output());
}

#[test]
fn test_string_pad_start_cap_message() {
    let err = native_string_pad_start(&[
        string!("x".to_string()),
        Value::Int(200_000_000),
        string!("0".to_string()),
    ])
    .unwrap_err();
    assert_eq!("padStart() result exceeds 100000000 chars", err);
}

#[test]
fn test_string_pad_start_wrong_arg_count() {
    let program = r#"
        "ab".padStart(5)
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

// ============================================================================
// String.lastIndexOf() - Success Cases
// ============================================================================

#[test]
fn test_string_last_index_of_multibyte_prefix() {
    let result =
        native_string_last_index_of(&[string!("é-a-b".to_string()), string!("a".to_string())])
            .unwrap();
    assert!(matches!(result, Value::Int(2)));
}

#[test]
fn test_string_last_index_of_overlapping_match() {
    let result =
        native_string_last_index_of(&[string!("aaa".to_string()), string!("aa".to_string())])
            .unwrap();
    assert!(matches!(result, Value::Int(1)));
}

#[test]
fn test_string_last_index_of_multibyte_substring() {
    let result =
        native_string_last_index_of(&[string!("xéé-éé".to_string()), string!("éé".to_string())])
            .unwrap();
    assert!(matches!(result, Value::Int(4)));
}

#[test]
fn test_string_last_index_of_empty_substring() {
    let program = r#"
        print("hello".lastIndexOf(""))
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("5", vm.get_output());
}

#[test]
fn test_string_last_index_of_wrong_arg_count() {
    let program = r#"
        "hello".lastIndexOf()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

// ============================================================================
// String.contains() - Error Cases
// ============================================================================

#[test]
fn test_string_contains_wrong_arg_count() {
    let program = r#"
        "hello".contains()
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(program.to_string())
    );
}

// ============================================================================
// String.lines(), ints(), isDigit(), reverse()
// ============================================================================

fn run_output(program: &str) -> String {
    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    vm.get_output()
}

#[test]
fn test_string_lines_crlf() {
    let program = r#"
        print("a\r\nb\nc".lines())
    "#;
    assert_eq!("[a, b, c]", run_output(program));
}

#[test]
fn test_string_lines_strips_one_cr() {
    let program = r#"
        print("a\r\r\n".lines())
    "#;
    assert_eq!("[a\r]", run_output(program));
}

#[test]
fn test_string_lines_empty_lines() {
    let program = r#"
        print("a\n\nb\n".lines().size())
        print("\n".lines().size())
    "#;
    assert_eq!("3\n1", run_output(program));
}

#[test]
fn test_string_lines_lone_trailing_cr() {
    assert_eq!("[a\r]", run_output(r#"print("a\r".lines())"#));
}

#[test]
fn test_string_lines_empty_string() {
    assert_eq!("[]", run_output(r#"print("".lines())"#));
}

#[test]
fn test_string_ints_in_order() {
    assert_eq!("[3, -14]", run_output(r#"print("x=3, y=-14".ints())"#));
}

#[test]
fn test_string_ints_minus_before_digit() {
    assert_eq!("[-3, 5]", run_output(r#"print("x=-3, y=5".ints())"#));
    assert_eq!("[3, -5]", run_output(r#"print("3 -5".ints())"#));
    assert_eq!("[-7]", run_output(r#"print("-7".ints())"#));
    assert_eq!("[-7, -8]", run_output(r#"print("a-7 --8".ints())"#));
}

#[test]
fn test_string_ints_dash_after_digit() {
    assert_eq!("[1, 2]", run_output(r#"print("1-2".ints())"#));
    assert_eq!("[2, 4, 6, 8]", run_output(r#"print("2-4,6-8".ints())"#));
    assert_eq!("[10, 20, 30]", run_output(r#"print("10-20-30".ints())"#));
}

#[test]
fn test_string_ints_none() {
    assert_eq!("[]", run_output(r#"print("a - b".ints())"#));
}

#[test]
fn test_string_ints_overflow() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(r#""99999999999999999999".ints()"#.to_string())
    );
    assert_eq!(
        "ints() number '99999999999999999999' does not fit in an integer",
        vm.get_runtime_error().unwrap().message
    );
}

#[test]
fn test_string_ints_i64_min() {
    assert_eq!(
        "[-9223372036854775808]",
        run_output(r#"print("-9223372036854775808".ints())"#)
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(r#""-9223372036854775809".ints()"#.to_string())
    );
    assert_eq!(
        "ints() number '-9223372036854775809' does not fit in an integer",
        vm.get_runtime_error().unwrap().message
    );
}

#[test]
fn test_string_is_digit() {
    assert_eq!(
        "true\ntrue",
        run_output(
            r#"print("0123".isDigit())
print("7".isDigit())"#
        )
    );
}

#[test]
fn test_string_is_digit_false() {
    let program = r#"
        print("".isDigit())
        print("-1".isDigit())
        print("1a".isDigit())
        print("٣".isDigit())
        print("½".isDigit())
    "#;
    assert_eq!("false\nfalse\nfalse\nfalse\nfalse", run_output(program));
}

#[test]
fn test_string_is_upper() {
    let program = r#"
        print("AB".isUpper())
        print("Ab".isUpper())
        print("A1".isUpper())
        print("".isUpper())
        print("É".isUpper())
    "#;
    assert_eq!("true\nfalse\nfalse\nfalse\ntrue", run_output(program));
}

#[test]
fn test_string_is_lower() {
    let program = r#"
        print("ab".isLower())
        print("aB".isLower())
        print("a1".isLower())
        print("".isLower())
        print("é".isLower())
    "#;
    assert_eq!("true\nfalse\nfalse\nfalse\ntrue", run_output(program));
}

#[test]
fn test_string_case_check_arity_error() {
    for (source, message) in [
        ("\"AB\".isUpper(1)", "isUpper() expects no arguments, got 1"),
        ("\"ab\".isLower(1)", "isLower() expects no arguments, got 1"),
    ] {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::RuntimeError,
            vm.interpret(source.to_string())
        );
        assert!(vm.get_runtime_errors().contains(message));
    }
}

#[test]
fn test_string_reverse() {
    let program = r#"
        print("abc".reverse())
        print("".reverse())
        print("héllo".reverse())
    "#;
    assert_eq!("cba\n\nolléh", run_output(program));
}

#[test]
fn test_string_to_int_radix() {
    let program = r#"
        print("1011".toInt(2))
        print("ff".toInt(16))
        print("-z".toInt(36))
        print("42".toInt())
    "#;

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.to_string()));
    assert_eq!("11\n255\n-35\n42", vm.get_output());
}

#[test]
fn test_string_to_int_radix_errors() {
    let cases = [
        (
            "\"10\".toInt(1)",
            "toInt() radix must be an integer from 2 to 36",
        ),
        (
            "\"10\".toInt(37)",
            "toInt() radix must be an integer from 2 to 36",
        ),
        (
            "\"10\".toInt(\"2\")",
            "toInt() radix must be an integer from 2 to 36",
        ),
        (
            "\"12\".toInt(2)",
            "toInt() failed: '12' is not a valid base-2 integer",
        ),
        (
            "\"xyz\".toInt(16)",
            "toInt() failed: 'xyz' is not a valid base-16 integer",
        ),
    ];
    for (program, message) in cases {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::RuntimeError,
            vm.interpret(program.to_string())
        );
        let errors = vm.get_runtime_errors();
        assert!(errors.contains(message), "{}: {}", program, errors);
    }
}

#[test]
fn test_string_to_int_or_nil() {
    let program = r#"
        print("42".toIntOrNil())
        print("-7".toIntOrNil())
        print("12abc".toIntOrNil())
        print("".toIntOrNil())
        print("ff".toIntOrNil(16))
        print("zz".toIntOrNil(16))
    "#;
    assert_eq!("42\n-7\nnil\nnil\n255\nnil", run_output(program));
}

#[test]
fn test_string_to_int_or_nil_radix_error() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret("\"10\".toIntOrNil(1)".to_string())
    );
    assert!(
        vm.get_runtime_errors()
            .contains("toIntOrNil() radix must be an integer from 2 to 36")
    );
}

#[test]
fn test_string_to_int_or_nil_arity_error() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret("\"1\".toIntOrNil(10, 2)".to_string())
    );
    assert!(
        vm.get_runtime_errors()
            .contains("toIntOrNil() expects 0 or 1 arguments (radix), got 2")
    );
}

#[test]
fn test_string_index_of_from() {
    let program = r#"
        print("abcabc".indexOf("b", 2))
        print("abc".indexOf("a", 1))
        print("abc".indexOf("a", 9))
        print("abcabc".indexOf("b", -3))
        print("abc".indexOf("a", -9))
        print("abc".indexOf("", 3))
        print("abc".indexOf("a", 3))
        print("abc".indexOf("", 4))
        print("éaéa".indexOf("a", 2))
        print("abc".indexOf("b", 0))
        print("éaé".indexOf("é", 3))
        print("éaé".indexOf("", 3))
    "#;
    assert_eq!(
        "4\n-1\n-1\n4\n0\n3\n-1\n-1\n3\n1\n-1\n3",
        run_output(program)
    );
}

#[test]
fn test_string_starts_with_from() {
    let program = r#"
        print("oneight".startsWith("eight", 2))
        print("abc".startsWith("c", -1))
        print("abc".startsWith("a", 9))
        print("abc".startsWith("a", -9))
        print("abc".startsWith("", 3))
        print("abc".startsWith("c", 3))
        print("abc".startsWith("", 4))
        print("éaé".startsWith("aé", 1))
        print("éaé".startsWith("a", 0))
        print("éaé".startsWith("é", -1))
        print("abc".startsWith("ab", 0))
        print("éaé".startsWith("é", 3))
        print("éaé".startsWith("", 3))
    "#;
    assert_eq!(
        "true\ntrue\nfalse\ntrue\ntrue\nfalse\nfalse\ntrue\nfalse\ntrue\ntrue\nfalse\ntrue",
        run_output(program)
    );
}

#[test]
fn test_string_from_integral_float() {
    let program = r#"
        print("abcabc".indexOf("b", 2.0))
        print("abcabc".indexOf("b", 6 / 2))
        print("oneight".startsWith("eight", 2.0))
        print("abc".startsWith("c", -1.0))
    "#;
    assert_eq!("4\n4\ntrue\ntrue", run_output(program));
}

#[test]
fn test_string_from_not_int_error() {
    for (source, message) in [
        (
            "\"abc\".indexOf(\"a\", \"1\")",
            "indexOf() from must be an integer",
        ),
        (
            "\"abc\".indexOf(\"a\", 1.5)",
            "indexOf() from must be an integer, got 1.5",
        ),
        (
            "\"abc\".startsWith(\"a\", nil)",
            "startsWith() from must be an integer",
        ),
    ] {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::RuntimeError,
            vm.interpret(source.to_string())
        );
        assert!(vm.get_runtime_errors().contains(message));
    }
}

#[test]
fn test_string_from_out_of_range_error() {
    for (source, message) in [
        (
            "\"abc\".indexOf(\"a\", 1e19)",
            "indexOf() from out of range: 10000000000000000000",
        ),
        (
            "\"abc\".startsWith(\"a\", -1e19)",
            "startsWith() from out of range: -10000000000000000000",
        ),
    ] {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::RuntimeError,
            vm.interpret(source.to_string())
        );
        assert!(vm.get_runtime_errors().contains(message));
    }
}

#[test]
fn test_string_from_i64_limits() {
    let program = r#"
        print("abc".indexOf("a", 9223372036854775807))
        print("abc".startsWith("a", -9223372036854775807))
    "#;
    assert_eq!("-1\ntrue", run_output(program));
}

#[test]
fn test_string_from_arity_error() {
    for (source, message) in [
        (
            "\"abc\".indexOf(\"a\", 1, 2)",
            "indexOf() expects 1 or 2 arguments (substring, from), got 3",
        ),
        (
            "\"abc\".startsWith()",
            "startsWith() expects 1 or 2 arguments (prefix, from), got 0",
        ),
    ] {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::RuntimeError,
            vm.interpret(source.to_string())
        );
        assert!(vm.get_runtime_errors().contains(message));
    }
}
