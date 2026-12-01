use super::helpers::{assert_compile_error, compile_errors, run};
use crate::common::errors::CompilationErrorKind;
use crate::compiler::ast::{BinaryOp, Expr, InterpolationPart, Stmt, UnaryOp};
use crate::compiler::parser::Parser;
use std::collections::HashSet;

#[test]
fn test_parse_number() {
    let mut parser = Parser::new("42");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
}

#[test]
fn test_parse_val_declaration() {
    let mut parser = Parser::new("val x = 5\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Val { pattern, .. } => assert_eq!(pattern.bindings()[0].name, "x"),
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_tuple_pattern_needs_at_least_two_names() {
    let errors = assert_compile_error("val (a) = [1]\n", "Tuple pattern needs at least two names");
    assert_eq!(1, errors.len());
}

#[test]
fn test_match_keyword_cannot_be_val_name() {
    let errors = compile_errors("val match = 1\n");
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_parse_binary_expression() {
    let mut parser = Parser::new("1 + 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_decimal_literal_past_i64_max_is_compile_error() {
    let errors = compile_errors("9223372036854775808\n");
    assert_eq!(1, errors.len());
    assert_eq!(CompilationErrorKind::NumberLiteralTooLarge, errors[0].kind);
}

#[test]
fn test_decimal_literal_at_i64_max() {
    let mut parser = Parser::new("9223372036854775807\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, i64::MAX),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_hex_number() {
    let mut parser = Parser::new("0xFF\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 255),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_binary_number() {
    let mut parser = Parser::new("0b1010\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 10),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_octal_number() {
    let mut parser = Parser::new("0o755\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 493),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_number_with_underscores() {
    let mut parser = Parser::new("1_000_000\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 1_000_000),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_hex_with_underscores() {
    let mut parser = Parser::new("0xFF_FF\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 65535),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_binary_with_underscores() {
    let mut parser = Parser::new("0b1111_0000\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Int { value, .. } => assert_eq!(*value, 240),
            _ => panic!("Expected Int expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_int_raw_spelling() {
    for (source, expected_value, expected_raw) in
        [("0xFF\n", 255i64, "0xFF"), ("1_000\n", 1000, "1_000")]
    {
        let mut parser = Parser::new(source);
        let result = parser.parse();
        assert!(result.is_ok());
        let stmts = result.unwrap();
        match &stmts[0] {
            Stmt::Expression { expr, .. } => match expr {
                Expr::Int { value, raw, .. } => {
                    assert_eq!(*value, expected_value);
                    assert_eq!(raw, expected_raw);
                }
                _ => panic!("Expected Int expression"),
            },
            _ => panic!("Expected Expression statement"),
        }
    }
}

#[test]
fn test_number_raw_spelling() {
    for (source, expected_value, expected_raw) in
        [("1e3\n", 1000.0, "1e3"), ("1.50\n", 1.5, "1.50")]
    {
        let mut parser = Parser::new(source);
        let result = parser.parse();
        assert!(result.is_ok());
        let stmts = result.unwrap();
        match &stmts[0] {
            Stmt::Expression { expr, .. } => match expr {
                Expr::Number { value, raw, .. } => {
                    assert_eq!(*value, expected_value);
                    assert_eq!(raw, expected_raw);
                }
                _ => panic!("Expected Number expression"),
            },
            _ => panic!("Expected Expression statement"),
        }
    }
}

#[test]
fn test_string_raw_spelling_with_escapes() {
    let mut parser = Parser::new("\"a\\tb\\u{41}\\\\\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::String { value, raw, .. } => {
                assert_eq!(value, "a\tbA\\");
                assert_eq!(raw, "a\\tb\\u{41}\\\\");
            }
            _ => panic!("Expected String expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_raw_spelling() {
    let mut parser = Parser::new("\"a\\n${x}\\u{41}\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 3);
                assert_eq!(
                    parts[0],
                    InterpolationPart::Literal {
                        value: "a\n".to_string(),
                        raw: "a\\n".to_string(),
                    }
                );
                match &parts[1] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "x"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
                assert_eq!(
                    parts[2],
                    InterpolationPart::Literal {
                        value: "A".to_string(),
                        raw: "\\u{41}".to_string(),
                    }
                );
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_raw_spelling_middle_segment() {
    let mut parser = Parser::new("\"${a}-\\t-${b}\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 3);
                match &parts[0] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "a"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
                assert_eq!(
                    parts[1],
                    InterpolationPart::Literal {
                        value: "-\t-".to_string(),
                        raw: "-\\t-".to_string(),
                    }
                );
                match &parts[2] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "b"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_string_raw_spelling_multiline() {
    let mut parser = Parser::new("\"a\nb\\tc\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::String { value, raw, .. } => {
                assert_eq!(value, "a\nb\tc");
                assert_eq!(raw, "a\nb\\tc");
            }
            _ => panic!("Expected String expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_raw_spelling_end_segment() {
    let mut parser = Parser::new("\"${x}b\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 2);
                match &parts[0] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "x"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
                assert_eq!(
                    parts[1],
                    InterpolationPart::Literal {
                        value: "b".to_string(),
                        raw: "b".to_string(),
                    }
                );
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_raw_spelling_nested() {
    let mut parser = Parser::new("\"a${\"x${y}\\t\"}b\"\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 3);
                assert_eq!(
                    parts[0],
                    InterpolationPart::Literal {
                        value: "a".to_string(),
                        raw: "a".to_string(),
                    }
                );
                match &parts[1] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::StringInterpolation { parts, .. } => {
                            assert_eq!(parts.len(), 3);
                            assert_eq!(
                                parts[0],
                                InterpolationPart::Literal {
                                    value: "x".to_string(),
                                    raw: "x".to_string(),
                                }
                            );
                            match &parts[1] {
                                InterpolationPart::Expression(expr) => match expr.as_ref() {
                                    Expr::Variable { name, .. } => assert_eq!(name, "y"),
                                    _ => panic!("Expected Variable expression"),
                                },
                                _ => panic!("Expected Expression part"),
                            }
                            assert_eq!(
                                parts[2],
                                InterpolationPart::Literal {
                                    value: "\t".to_string(),
                                    raw: "\\t".to_string(),
                                }
                            );
                        }
                        _ => panic!("Expected nested StringInterpolation expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
                assert_eq!(
                    parts[2],
                    InterpolationPart::Literal {
                        value: "b".to_string(),
                        raw: "b".to_string(),
                    }
                );
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_function() {
    let mut parser = Parser::new("fn foo(a, b) {\n  print(a)\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Fn { name, params, .. } => {
            assert_eq!(name, "foo");
            assert_eq!(params.len(), 2);
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_expression_bodied_fn_with_body_on_next_line() {
    let mut parser = Parser::new("fn f() =\n    1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Fn { name, body, .. } => {
            assert_eq!(name, "f");
            assert_eq!(body.len(), 1);
            assert!(matches!(body[0], Stmt::Expression { .. }));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_bare_return_at_eof_no_newline() {
    let mut parser = Parser::new("return");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    assert!(matches!(stmts[0], Stmt::Return { value: None, .. }));
}

#[test]
fn test_parse_single_line_function_body() {
    let mut parser = Parser::new("fn foo(n) { return n }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Fn { name, body, .. } => {
            assert_eq!(name, "foo");
            assert_eq!(body.len(), 1);
            assert!(matches!(body[0], Stmt::Return { .. }));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_expression_bodied_fn() {
    let mut parser = Parser::new("fn sq(x) = x * x\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Fn {
            name, params, body, ..
        } => {
            assert_eq!(name, "sq");
            assert_eq!(params.len(), 1);
            assert_eq!(body.len(), 1);
            match &body[0] {
                Stmt::Expression { expr, .. } => match expr {
                    Expr::Binary { operator, .. } => {
                        assert_eq!(*operator, BinaryOp::Multiply);
                    }
                    _ => panic!("Expected Binary expression"),
                },
                _ => panic!("Expected Expression statement"),
            }
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_nested_single_line_blocks() {
    let mut parser = Parser::new("fn foo(x) { if (x > 0) { return 1 } }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => {
            assert_eq!(body.len(), 1);
            assert!(matches!(body[0], Stmt::If { .. }));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_bare_return_before_brace() {
    let mut parser = Parser::new("fn f() {\n    return\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => {
            assert_eq!(body.len(), 1);
            assert!(matches!(body[0], Stmt::Return { value: None, .. }));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_bare_return_same_line_as_brace() {
    let mut parser = Parser::new("fn g() { return }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => {
            assert_eq!(body.len(), 1);
            assert!(matches!(body[0], Stmt::Return { value: None, .. }));
        }
        _ => panic!("Expected Fn statement"),
    }

    let mut parser = Parser::new("fn h(x) { if (x) { return } }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => match &body[0] {
            Stmt::If { then_branch, .. } => match then_branch.as_ref() {
                Stmt::Block { statements, .. } => {
                    assert_eq!(statements.len(), 1);
                    assert!(matches!(statements[0], Stmt::Return { value: None, .. }));
                }
                _ => panic!("Expected Block statement"),
            },
            _ => panic!("Expected If statement"),
        },
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_lambda_expression() {
    let mut parser = Parser::new("val double = fn(x) {\n  return x * 2\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Val { initializer, .. } => match initializer {
            Some(Expr::Function { params, body, .. }) => {
                assert_eq!(params.len(), 1);
                assert_eq!(body.len(), 1);
                assert!(matches!(body[0], Stmt::Return { .. }));
            }
            _ => panic!("Expected Function expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_lambda_as_call_argument() {
    let mut parser = Parser::new("apply(fn(x) { return x + 1 }, 3)\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => {
            assert_eq!(arguments.len(), 2);
            assert!(matches!(arguments[0], Expr::Function { .. }));
        }
        _ => panic!("Expected Expression statement wrapping a Call"),
    }
}

#[test]
fn test_parse_call_with_trailing_block_lambda() {
    let mut parser = Parser::new("f(1) { x -> x }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => {
            assert_eq!(arguments.len(), 2);
            match &arguments[1] {
                Expr::Function { params, .. } => {
                    assert_eq!(params.len(), 1);
                    assert_eq!(params[0].name, "x");
                }
                _ => panic!("Expected Function expression as last argument"),
            }
        }
        _ => panic!("Expected Expression statement wrapping a Call"),
    }
}

#[test]
fn test_only_one_trailing_block_per_call() {
    assert_compile_error("print(f { 1 } { 2 })\n", "trailing block");
}

#[test]
fn test_lambda_expression_statement() {
    let mut parser = Parser::new("fn(x) { return x }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Function { .. },
            ..
        } => {}
        _ => panic!("Expected Expression statement wrapping a Function expression"),
    }
}

#[test]
fn test_parse_stray_right_brace_after_statement() {
    let errors = compile_errors("print(1) }\n");
    assert!(!errors.is_empty());
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_complex_program() {
    let program = r#"
        val x = 10
        var y = 20
        
        fn add(a, b) {
            return a + b
        }
        
        fn factorial(n) {
            if (n <= 1) {
                return 1
            }
            return n * factorial(n - 1)
        }
        
        val result = add(x, y)
        print(result)
        print(factorial(5))
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 7); // val x, var y, fn add, fn factorial, val result, print(result, print factorial)
}

#[test]
fn test_parse_struct() {
    let program = r#"
        struct Point {
            var x
            var y
        }

        val p = Point()
        p.x = 10
        p.y = 20
        print(p.x)
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert!(!stmts.is_empty());
    match &stmts[0] {
        Stmt::Struct { name, fields, .. } => {
            assert_eq!(name, "Point");
            assert_eq!(fields.len(), 2);
        }
        _ => panic!("Expected Struct statement"),
    }
}

#[test]
fn test_parse_enum() {
    let program = r#"
        enum Color {
            Red
            Green
            Blue
        }

        print(Color.Red)
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert!(!stmts.is_empty());
    match &stmts[0] {
        Stmt::Enum { name, variants, .. } => {
            assert_eq!(name, "Color");
            let names: Vec<&str> = variants.iter().map(|v| v.name.as_str()).collect();
            assert_eq!(names, vec!["Red", "Green", "Blue"]);
        }
        _ => panic!("Expected Enum statement"),
    }
}

#[test]
fn test_parse_enum_duplicate_variant_is_kept_for_semantic_analysis() {
    let program = "enum Color {\n    Red\n    Red\n}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Enum { variants, .. } => {
            assert_eq!(variants.len(), 2);
        }
        _ => panic!("Expected Enum statement"),
    }
}

#[test]
fn test_parse_enum_multiline_variant_fields() {
    let program = "enum Shape {\n    Rect(\n        w,\n        h\n    )\n}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok(), "got {:?}", result.err());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Enum { variants, .. } => {
            assert_eq!(variants.len(), 1);
            assert_eq!(variants[0].fields.len(), 2);
        }
        _ => panic!("Expected Enum statement"),
    }
}

#[test]
fn test_parse_enum_variant_with_256_fields_is_error() {
    let fields: Vec<String> = (0..256).map(|i| format!("f{i}")).collect();
    let program = format!("enum E {{\n    V({})\n}}\n", fields.join(", "));
    assert_compile_error(&program, "Can't have more than 255 fields.");
}

#[test]
fn test_parse_enum_variant_empty_field_list_is_error() {
    assert_compile_error("enum E {\n    A()\n}\n", "Expect field name.");
}

#[test]
fn test_parse_impl_block() {
    let program = r#"
        impl Point {
            fn len(self) {
                return self.x
            }
            fn origin() {
                return Point(0, 0)
            }
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Impl {
            type_name, methods, ..
        } => {
            assert_eq!(type_name, "Point");
            assert_eq!(methods.len(), 2);
            for method in methods {
                assert!(matches!(method, Stmt::Fn { .. }));
            }
        }
        _ => panic!("Expected Impl statement"),
    }
}

#[test]
fn test_parse_impl_on_qualified_name() {
    let stmts = Parser::new("impl a.B {\n}\n").parse().unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Impl {
            module_name,
            type_name,
            ..
        } => {
            assert_eq!(module_name.as_deref(), Some("a"));
            assert_eq!(type_name, "B");
        }
        _ => panic!("Expected Impl statement"),
    }
}

#[test]
fn test_parse_impl_block_rejects_non_fn_item() {
    let program = r#"
        impl Point {
            val x = 1
        }
        "#;
    let errors = assert_compile_error(program, "method declaration");
    assert_eq!(errors.len(), 1, "Should report exactly one error");
}

#[test]
fn test_block_body_recovers_from_multiple_errors() {
    let program = "fn f() {\n    val x = \n    val y = \n    val z = 3 +\n}\nval w = \n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(
        lines,
        vec![2, 3, 4, 6],
        "Should report one error per bad statement, in order"
    );
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_impl_body_recovery_is_brace_depth_aware() {
    let program = "struct P { val x }\nimpl P {\n    val junk = { \"a\": 1 }\n    fn len(self) { return self.x }\n}\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1, "Should report exactly one error");
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_impl_body_recovery_is_brace_depth_aware_for_set_literals() {
    let program = "struct P { val x }\nimpl P {\n    val junk = #{ 1, 2 }\n    fn len(self) { return self.x }\n}\nprint(1)\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1, "Should report exactly one error");
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_synchronize_stops_at_enclosing_brace_after_same_line_error() {
    let program = "fn f() { val x = ) }\nval w = \n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(lines, vec![1, 2]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_missing_range_end_does_not_swallow_enclosing_brace() {
    let program = "fn f() {\n    val x = 1 ..\n}\nval w = \n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(lines, vec![2, 4]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_missing_ternary_branch_does_not_swallow_enclosing_brace() {
    let program = "fn f() {\n    val t = true ?\n}\nval w = \n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(lines, vec![2, 4]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_missing_assignment_value_does_not_swallow_enclosing_brace() {
    let program = "fn f() {\n    x =\n}\nval w = \n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(lines, vec![2, 4]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_if_branch_error_recovers_to_next_statement() {
    let program = "fn f() {\n    if (true) { val a = ) } else { val b = 2 }\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1, "Should report exactly one error");
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_while_body_reports_both_bad_statements() {
    let program = "fn f() {\n  while (true) {\n    val x = +\n  }\n  val y = +\n}\n";
    let errors = compile_errors(program);
    let lines: Vec<u32> = errors.iter().map(|e| e.location.line).collect();
    assert_eq!(lines, vec![3, 5]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_if_header_error_skips_body() {
    let program = "fn f() {\n    if ) { val a = ) } else { val b = + }\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 8)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_while_header_error_skips_body() {
    let program = "fn f() {\n  while ) {\n    val x = +\n  }\n  val y = +\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 9), (5, 11)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_stray_brace_as_operand_is_not_consumed() {
    let program = "fn f() { val x = }\nval w = )\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(1, 18), (2, 9)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_map_literal_close_brace_is_not_mistaken_for_block_end() {
    let program = "fn f() {\n    val m = { \"a\": 1 + }\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 24)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_nested_call_with_bad_map_value_does_not_swallow_block_end() {
    let program = "fn f() {\n    x = foo(1, {\n \"b\": ) })\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 7)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_multiline_array_element_does_not_swallow_block_end() {
    let program = "fn f() {\n    val x = [1,\n        2 +,\n        3]\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 12)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_multiline_call_argument_does_not_swallow_block_end() {
    let program = "fn f() {\n    print(1,\n        2 +,\n        3)\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 12)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_open_call_across_newline_in_block_reports_one_error() {
    let program = "fn f() {\n    print(1\n    x = )\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_call_argument_across_newline_in_block_reports_one_error() {
    let program = "fn f() {\n    print(1\n    print(2 +)\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_array_across_newline_in_block_reports_one_error() {
    let program = "fn f() {\n    [1, 2\n    x = )\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_set_across_newline_in_block_reports_one_error() {
    let program = "fn f() {\n    #{1\n    x = )\n    }\n    val y = 1\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(3, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_mismatched_closing_delimiter_does_not_swallow_later_statements() {
    let program = "fn f() {\n    val a = (1 + 2]\n    val b = +\n    val c = +\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 19), (3, 13), (4, 13)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_stray_paren_in_lambda_argument_does_not_swallow_later_statements() {
    let program = "fn f() {\n    foo(fn() { val a = )\n    val b = +\n}\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 24), (3, 13), (5, 1), (5, 1)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_while_loop() {
    let program = r#"
        var i = 0
        while (i < 10) {
            print(i)
            i = i + 1
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);
    match &stmts[1] {
        Stmt::While { .. } => {}
        _ => panic!("Expected While statement"),
    }
}

#[test]
fn test_parse_simple_else_if() {
    let program = r#"
        val x = 10
        if (x < 5) {
            print("less than 5")
        } else if (x < 15) {
            print("between 5 and 15")
        } else {
            print("15 or greater")
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);

    // Check that the second statement is an If statement with an else branch
    match &stmts[1] {
        Stmt::If { else_branch, .. } => {
            assert!(else_branch.is_some());
            // The else branch should contain another If statement (the else-if)
            match else_branch.as_ref().unwrap().as_ref() {
                Stmt::If {
                    else_branch: inner_else,
                    ..
                } => {
                    // The inner else-if should have a final else branch
                    assert!(inner_else.is_some());
                }
                _ => panic!("Expected nested If statement in else branch"),
            }
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_multiple_else_if_branches() {
    let program = r#"
        val score = 85
        if (score >= 90) {
            print("A")
        } else if (score >= 80) {
            print("B")
        } else if (score >= 70) {
            print("C")
        } else if (score >= 60) {
            print("D")
        } else {
            print("F")
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);

    // Verify the chain of else-if statements
    match &stmts[1] {
        Stmt::If { else_branch, .. } => {
            assert!(else_branch.is_some());
            // First else-if
            match else_branch.as_ref().unwrap().as_ref() {
                Stmt::If {
                    else_branch: else2, ..
                } => {
                    assert!(else2.is_some());
                    // Second else-if
                    match else2.as_ref().unwrap().as_ref() {
                        Stmt::If {
                            else_branch: else3, ..
                        } => {
                            assert!(else3.is_some());
                            // Third else-if
                            match else3.as_ref().unwrap().as_ref() {
                                Stmt::If {
                                    else_branch: else4, ..
                                } => {
                                    assert!(else4.is_some());
                                    // Final else (should be a Block, not another If)
                                    match else4.as_ref().unwrap().as_ref() {
                                        Stmt::Block { .. } => {}
                                        _ => panic!("Expected Block statement in final else"),
                                    }
                                }
                                _ => panic!("Expected nested If statement (3rd else-if)"),
                            }
                        }
                        _ => panic!("Expected nested If statement (2nd else-if)"),
                    }
                }
                _ => panic!("Expected nested If statement (1st else-if)"),
            }
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_else_if_without_final_else() {
    let program = r#"
        val x = 10
        if (x < 5) {
            print("less than 5")
        } else if (x < 15) {
            print("between 5 and 15")
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);

    // Check that the second statement is an If statement with an else branch
    match &stmts[1] {
        Stmt::If { else_branch, .. } => {
            assert!(else_branch.is_some());
            // The else branch should contain another If statement without a final else
            match else_branch.as_ref().unwrap().as_ref() {
                Stmt::If {
                    else_branch: inner_else,
                    ..
                } => {
                    // The inner else-if should NOT have a final else branch
                    assert!(inner_else.is_none());
                }
                _ => panic!("Expected nested If statement in else branch"),
            }
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_nested_if_within_else_if() {
    let program = r#"
        val x = 10
        val y = 20
        if (x < 5) {
            print("x less than 5")
        } else if (x < 15) {
            if (y > 15) {
                print("x between 5 and 15, y greater than 15")
            } else {
                print("x between 5 and 15, y not greater than 15")
            }
        } else {
            print("x is 15 or greater")
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 3); // val x, val y, if statement

    // Check the structure of nested if within else-if
    match &stmts[2] {
        Stmt::If { else_branch, .. } => {
            assert!(else_branch.is_some());
            // The else branch should be an else-if (If statement)
            match else_branch.as_ref().unwrap().as_ref() {
                Stmt::If {
                    then_branch,
                    else_branch: outer_else,
                    ..
                } => {
                    // The then_branch of the else-if should contain a nested if
                    match then_branch.as_ref() {
                        Stmt::Block { statements, .. } => {
                            assert_eq!(statements.len(), 1);
                            match &statements[0] {
                                Stmt::If { .. } => {}
                                _ => panic!("Expected nested If statement inside else-if block"),
                            }
                        }
                        _ => panic!("Expected Block in then_branch of else-if"),
                    }
                    // Verify the outer else exists
                    assert!(outer_else.is_some());
                }
                _ => panic!("Expected nested If statement in else branch"),
            }
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_method_call_no_args() {
    let program = r#"
        val result = str.size()
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::Call {
                    callee, arguments, ..
                } => {
                    // Should be Call { callee: GetField { object: Variable("str"), field: "size" }, arguments: [] }
                    assert_eq!(arguments.len(), 0);
                    match callee.as_ref() {
                        Expr::GetField { object, field, .. } => {
                            assert_eq!(field, "size");
                            match object.as_ref() {
                                Expr::Variable { name, .. } => assert_eq!(name, "str"),
                                _ => panic!("Expected Variable as object"),
                            }
                        }
                        _ => panic!("Expected GetField as callee"),
                    }
                }
                _ => panic!("Expected Call expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_method_call_one_arg() {
    let program = r#"
        val parts = str.split(",")
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::Call {
                    callee, arguments, ..
                } => {
                    // Should be Call { callee: GetField { object: Variable("str"), field: "split" }, arguments: [String(",")]}
                    assert_eq!(arguments.len(), 1);
                    match &arguments[0] {
                        Expr::String { value, .. } => assert_eq!(value, ","),
                        _ => panic!("Expected String argument"),
                    }
                    match callee.as_ref() {
                        Expr::GetField { object, field, .. } => {
                            assert_eq!(field, "split");
                            match object.as_ref() {
                                Expr::Variable { name, .. } => assert_eq!(name, "str"),
                                _ => panic!("Expected Variable as object"),
                            }
                        }
                        _ => panic!("Expected GetField as callee"),
                    }
                }
                _ => panic!("Expected Call expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_method_call_multiple_args() {
    let program = r#"
        val sub = str.substring(0, 5)
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::Call {
                    callee, arguments, ..
                } => {
                    // Should be Call { callee: GetField { object: Variable("str"), field: "substring" }, arguments: [Number(0), Number(5)]}
                    assert_eq!(arguments.len(), 2);
                    match &arguments[0] {
                        Expr::Int { value, .. } => assert_eq!(*value, 0),
                        _ => panic!("Expected Int argument"),
                    }
                    match &arguments[1] {
                        Expr::Int { value, .. } => assert_eq!(*value, 5),
                        _ => panic!("Expected Int argument"),
                    }
                    match callee.as_ref() {
                        Expr::GetField { object, field, .. } => {
                            assert_eq!(field, "substring");
                            match object.as_ref() {
                                Expr::Variable { name, .. } => assert_eq!(name, "str"),
                                _ => panic!("Expected Variable as object"),
                            }
                        }
                        _ => panic!("Expected GetField as callee"),
                    }
                }
                _ => panic!("Expected Call expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_chained_method_calls() {
    let program = r#"
        val result = str.substring(0, 5).size()
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            // Outer method call should be .size()
            match expr {
                Expr::Call {
                    callee, arguments, ..
                } => {
                    assert_eq!(arguments.len(), 0);

                    // Outer call should be GetField with field "size"
                    match callee.as_ref() {
                        Expr::GetField { object, field, .. } => {
                            assert_eq!(field, "size");

                            // Inner object should be a Call to .substring(0, 5)
                            match object.as_ref() {
                                Expr::Call {
                                    callee: inner_callee,
                                    arguments: inner_args,
                                    ..
                                } => {
                                    assert_eq!(inner_args.len(), 2);

                                    // Inner call should be GetField with field "substring"
                                    match inner_callee.as_ref() {
                                        Expr::GetField {
                                            object: inner_obj,
                                            field: inner_field,
                                            ..
                                        } => {
                                            assert_eq!(inner_field, "substring");

                                            // Innermost object should be the variable 'str'
                                            match inner_obj.as_ref() {
                                                Expr::Variable { name, .. } => {
                                                    assert_eq!(name, "str")
                                                }
                                                _ => {
                                                    panic!("Expected Variable as innermost object")
                                                }
                                            }
                                        }
                                        _ => panic!("Expected GetField as inner callee"),
                                    }
                                }
                                _ => panic!("Expected Call as inner object"),
                            }
                        }
                        _ => panic!("Expected GetField as outer callee"),
                    }
                }
                _ => panic!("Expected Call expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_method_call_vs_field_access() {
    let program = r#"
        val a = obj.field
        val b = obj.method()
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);

    // First should be field access
    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::GetField { field, .. } => assert_eq!(field, "field"),
            _ => panic!("Expected GetField expression"),
        },
        _ => panic!("Expected Val statement"),
    }

    // Second should be method call
    match &stmts[1] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::Call { callee, .. } => match callee.as_ref() {
                Expr::GetField { field, .. } => assert_eq!(field, "method"),
                _ => panic!("Expected GetField as callee"),
            },
            _ => panic!("Expected Call expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_logical_and() {
    let mut parser = Parser::new("true && false\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
}

#[test]
fn test_parse_logical_or() {
    let mut parser = Parser::new("true || false\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
}

#[test]
fn test_parse_logical_and_with_variables() {
    let mut parser = Parser::new("x && y\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_logical_or_with_variables() {
    let mut parser = Parser::new("x || y\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_logical_mixed() {
    let mut parser = Parser::new("a && b || c\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_logical_with_comparisons() {
    let mut parser = Parser::new("x > 5 && y < 10\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_logical_with_parentheses() {
    let mut parser = Parser::new("(x || y) && z\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_logical_in_if() {
    let program = r#"
        if (x > 0 && y > 0) {
            print("both positive")
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::If { .. } => {}
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_complex_logical_expression() {
    let program = r#"
        val result = (a && b) || (c && d) || (e && f)
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_bitwise_and_binds_tighter_than_equality() {
    let mut parser = Parser::new("x & 1 == 0\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::Equal,
                left,
                right,
                ..
            } => {
                match right.as_ref() {
                    Expr::Int { value, .. } => assert_eq!(*value, 0),
                    _ => panic!("Expected Int as right operand of =="),
                }
                match left.as_ref() {
                    Expr::Binary {
                        operator: BinaryOp::BitwiseAnd,
                        left,
                        right,
                        ..
                    } => {
                        match left.as_ref() {
                            Expr::Variable { name, .. } => assert_eq!(name, "x"),
                            _ => panic!("Expected Variable as left operand of &"),
                        }
                        match right.as_ref() {
                            Expr::Int { value, .. } => assert_eq!(*value, 1),
                            _ => panic!("Expected Int as right operand of &"),
                        }
                    }
                    _ => panic!("Expected (x & 1) as left operand of =="),
                }
            }
            _ => panic!("Expected Equal as top-level operator"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_logical_or_binds_looser_than_bitwise_and() {
    let mut parser = Parser::new("a || b & c\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::Or,
                left,
                right,
                ..
            } => {
                match left.as_ref() {
                    Expr::Variable { name, .. } => assert_eq!(name, "a"),
                    _ => panic!("Expected Variable as left operand of ||"),
                }
                match right.as_ref() {
                    Expr::Binary {
                        operator: BinaryOp::BitwiseAnd,
                        ..
                    } => {}
                    _ => panic!("Expected (b & c) as right operand of ||"),
                }
            }
            _ => panic!("Expected Or as top-level operator"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_unary_minus_binds_looser_than_exponent() {
    let mut parser = Parser::new("-2 ** 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Unary {
                operator: UnaryOp::Negate,
                operand,
                ..
            } => match operand.as_ref() {
                Expr::Binary {
                    operator: BinaryOp::Exponent,
                    ..
                } => {}
                _ => panic!("Expected (2 ** 2) as operand of unary minus"),
            },
            _ => panic!("Expected Unary negate at top level"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_exponent_right_operand_accepts_unary_minus() {
    let mut parser = Parser::new("2 ** -2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::Exponent,
                right,
                ..
            } => match right.as_ref() {
                Expr::Unary {
                    operator: UnaryOp::Negate,
                    ..
                } => {}
                _ => panic!("Expected unary negate as right operand of **"),
            },
            _ => panic!("Expected Exponent at top level"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_assignment_to_expression_is_invalid_target() {
    let errors = compile_errors("1 + x = 5\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 7);
}

#[test]
fn test_parse_assignment_to_field_of_expression_is_invalid_target() {
    let errors = compile_errors("1 + a.b = 5\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 9);
}

#[test]
fn test_parse_assignment_to_index_of_expression_is_invalid_target() {
    let errors = compile_errors("1 + a[0] = 5\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 10);
}

#[test]
fn test_parse_compound_assignment_to_field() {
    let mut parser = Parser::new("o.n += 1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::CompoundAssignField {
                field, operator, ..
            } => {
                assert_eq!(field, "n");
                assert_eq!(*operator, BinaryOp::Add);
            }
            _ => panic!("Expected CompoundAssignField expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_compound_assignment_to_index() {
    let mut parser = Parser::new("a[0] += 1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::CompoundAssignIndex { operator, .. } => {
                assert_eq!(*operator, BinaryOp::Add);
            }
            _ => panic!("Expected CompoundAssignIndex expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_compound_assignment_power_to_field() {
    let mut parser = Parser::new("o.n **= 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::CompoundAssignField {
                field, operator, ..
            } => {
                assert_eq!(field, "n");
                assert_eq!(*operator, BinaryOp::Exponent);
            }
            _ => panic!("Expected CompoundAssignField expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_compound_assignment_power_to_index() {
    let mut parser = Parser::new("a[0] **= 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::CompoundAssignIndex { operator, .. } => {
                assert_eq!(*operator, BinaryOp::Exponent);
            }
            _ => panic!("Expected CompoundAssignIndex expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_compound_assignment_to_grouping_is_invalid_target() {
    let errors = assert_compile_error("(x) += 1\n", "Invalid assignment target");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 5);
}

#[test]
fn test_parse_assignment_to_call_expression_is_invalid_target() {
    let errors = compile_errors("f() = 1\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
}

#[test]
fn test_parse_assignment_to_grouping_is_invalid_target() {
    let errors = compile_errors("(x) = 3\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
}

#[test]
fn test_parse_compound_assignment_to_optional_field_is_invalid_target() {
    let errors = compile_errors("a?.b += 1\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
}

#[test]
fn test_parse_ternary_then_branch_allows_assignment() {
    let mut parser = Parser::new("c ? x = 1 : x = 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Conditional {
                then_expr,
                else_expr,
                ..
            } => {
                match then_expr.as_ref() {
                    Expr::Assign { name, .. } => assert_eq!(name, "x"),
                    _ => panic!("Expected Assign as then branch"),
                }
                match else_expr.as_ref() {
                    Expr::Assign { name, .. } => assert_eq!(name, "x"),
                    _ => panic!("Expected Assign as else branch"),
                }
            }
            _ => panic!("Expected Conditional expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_ternary_else_branch_allows_assignment() {
    let mut parser = Parser::new("print(true ? 1 : x = 2)\n");
    let result = parser.parse();
    assert!(result.is_ok());
}

#[test]
fn test_parse_ternary_chain_stays_right_associative() {
    let mut parser = Parser::new("a ? 1 : b ? 2 : 3\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Conditional { else_expr, .. } => match else_expr.as_ref() {
                Expr::Conditional { .. } => {}
                _ => panic!("Expected nested Conditional as else branch"),
            },
            _ => panic!("Expected Conditional expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

// ===== Map Literal Tests =====

#[test]
fn test_parse_empty_map() {
    let program = "val m = {}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::MapLiteral { entries, .. } => {
                assert_eq!(entries.len(), 0);
            }
            _ => panic!("Expected MapLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_map_with_string_keys() {
    let program = r#"
        val m = {"name": "Alice", "age": 30}
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::MapLiteral { entries, .. } => {
                    assert_eq!(entries.len(), 2);

                    // First entry: "name": "Alice"
                    match &entries[0].0 {
                        Expr::String { value, .. } => assert_eq!(value, "name"),
                        _ => panic!("Expected String key"),
                    }
                    match &entries[0].1 {
                        Expr::String { value, .. } => assert_eq!(value, "Alice"),
                        _ => panic!("Expected String value"),
                    }

                    // Second entry: "age": 30
                    match &entries[1].0 {
                        Expr::String { value, .. } => assert_eq!(value, "age"),
                        _ => panic!("Expected String key"),
                    }
                    match &entries[1].1 {
                        Expr::Int { value, .. } => assert_eq!(*value, 30),
                        _ => panic!("Expected Int value"),
                    }
                }
                _ => panic!("Expected MapLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_map_with_variable_keys() {
    let program = r#"
        val m = {x: 10, y: 20}
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::MapLiteral { entries, .. } => {
                    assert_eq!(entries.len(), 2);

                    // First entry: x: 10
                    match &entries[0].0 {
                        Expr::Variable { name, .. } => assert_eq!(name, "x"),
                        _ => panic!("Expected Variable key"),
                    }
                    match &entries[0].1 {
                        Expr::Int { value, .. } => assert_eq!(*value, 10),
                        _ => panic!("Expected Int value"),
                    }
                }
                _ => panic!("Expected MapLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_nested_map() {
    let program = r#"
        val m = {"outer": {"inner": 42}}
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::MapLiteral { entries, .. } => {
                    assert_eq!(entries.len(), 1);

                    // Value should be another map
                    match &entries[0].1 {
                        Expr::MapLiteral {
                            entries: inner_entries,
                            ..
                        } => {
                            assert_eq!(inner_entries.len(), 1);
                            match &inner_entries[0].1 {
                                Expr::Int { value, .. } => assert_eq!(*value, 42),
                                _ => panic!("Expected Int value"),
                            }
                        }
                        _ => panic!("Expected nested MapLiteral"),
                    }
                }
                _ => panic!("Expected MapLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_map_with_trailing_comma() {
    let program = r#"
        val m = {"a": 1, "b": 2,}
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::MapLiteral { entries, .. } => {
                assert_eq!(entries.len(), 2);
            }
            _ => panic!("Expected MapLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_map_with_multiline() {
    let program = r#"
        val m = {
            "name": "Bob",
            "age": 25
        }
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
}

// ===== Set Literal Tests =====

#[test]
fn test_parse_empty_set() {
    let program = "val s = #{}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::SetLiteral { elements, .. } => {
                assert_eq!(elements.len(), 0);
            }
            _ => panic!("Expected SetLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_set_with_elements() {
    let program = r#"
        val s = #{1, 2}
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::SetLiteral { elements, .. } => {
                assert_eq!(elements.len(), 2);

                match &elements[0] {
                    Expr::Int { value, .. } => assert_eq!(*value, 1),
                    _ => panic!("Expected Int element"),
                }
                match &elements[1] {
                    Expr::Int { value, .. } => assert_eq!(*value, 2),
                    _ => panic!("Expected Int element"),
                }
            }
            _ => panic!("Expected SetLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_set_with_multiline_trailing_comma() {
    let program = "val s = #{\n    1,\n    2,\n}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::SetLiteral { elements, .. } => {
                assert_eq!(elements.len(), 2);

                match &elements[0] {
                    Expr::Int { value, .. } => assert_eq!(*value, 1),
                    _ => panic!("Expected Int element"),
                }
                match &elements[1] {
                    Expr::Int { value, .. } => assert_eq!(*value, 2),
                    _ => panic!("Expected Int element"),
                }
            }
            _ => panic!("Expected SetLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

// ===== Index Access Tests =====

#[test]
fn test_parse_index_access() {
    let program = r#"
        val x = m["key"]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::Index { object, index, .. } => {
                match object.as_ref() {
                    Expr::Variable { name, .. } => assert_eq!(name, "m"),
                    _ => panic!("Expected Variable as object"),
                }
                match index.as_ref() {
                    Expr::String { value, .. } => assert_eq!(value, "key"),
                    _ => panic!("Expected String as index"),
                }
            }
            _ => panic!("Expected Index expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_index_assignment() {
    let program = r#"
        m["key"] = 42
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::IndexAssign {
                object,
                index,
                value,
                ..
            } => {
                match object.as_ref() {
                    Expr::Variable { name, .. } => assert_eq!(name, "m"),
                    _ => panic!("Expected Variable as object"),
                }
                match index.as_ref() {
                    Expr::String { value, .. } => assert_eq!(value, "key"),
                    _ => panic!("Expected String as index"),
                }
                match value.as_ref() {
                    Expr::Int { value, .. } => assert_eq!(*value, 42),
                    _ => panic!("Expected Int as value"),
                }
            }
            _ => panic!("Expected IndexAssign expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_chained_index_access() {
    let program = r#"
        val x = m["outer"]["inner"]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            // Outer index should be ["inner"]
            match expr {
                Expr::Index { object, index, .. } => {
                    match index.as_ref() {
                        Expr::String { value, .. } => assert_eq!(value, "inner"),
                        _ => panic!("Expected String as outer index"),
                    }

                    // Inner object should be m["outer"]
                    match object.as_ref() {
                        Expr::Index {
                            object: inner_obj,
                            index: inner_idx,
                            ..
                        } => {
                            match inner_obj.as_ref() {
                                Expr::Variable { name, .. } => assert_eq!(name, "m"),
                                _ => panic!("Expected Variable as inner object"),
                            }
                            match inner_idx.as_ref() {
                                Expr::String { value, .. } => assert_eq!(value, "outer"),
                                _ => panic!("Expected String as inner index"),
                            }
                        }
                        _ => panic!("Expected Index as inner object"),
                    }
                }
                _ => panic!("Expected Index expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_index_with_variable_key() {
    let program = r#"
        val x = m[key]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::Index { index, .. } => match index.as_ref() {
                Expr::Variable { name, .. } => assert_eq!(name, "key"),
                _ => panic!("Expected Variable as index"),
            },
            _ => panic!("Expected Index expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_index_with_expression_key() {
    let program = r#"
        val x = m[1 + 2]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::Index { index, .. } => {
                    match index.as_ref() {
                        Expr::Binary { .. } => {} // Correct, it's a binary expression
                        _ => panic!("Expected Binary expression as index"),
                    }
                }
                _ => panic!("Expected Index expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

// ===== Postfix Increment/Decrement Tests =====

#[test]
fn test_parse_postfix_increment_is_compile_error() {
    let program = "var i = 0\ni++\n";
    let errors = compile_errors(program);
    assert_eq!(CompilationErrorKind::ForeignSyntax, errors[0].kind);
}

#[test]
fn test_parse_postfix_decrement_is_compile_error() {
    let program = "var i = 0\ni--\n";
    let errors = compile_errors(program);
    assert_eq!(CompilationErrorKind::ForeignSyntax, errors[0].kind);
}

#[test]
fn test_double_minus_before_operand_is_binary() {
    assert_eq!(run("val a = 5\nval b = 2\nprint(a --b)\n"), "7");
}

#[test]
fn test_increment_inside_call_is_not_foreign_hint() {
    let errors = compile_errors("var i = 0\nprint(i++)\n");
    assert!(
        errors
            .iter()
            .all(|e| e.kind != CompilationErrorKind::ForeignSyntax)
    );
}

// ===== Error Cases =====

#[test]
fn test_parse_map_missing_colon() {
    let program = r#"
        val m = {"key" 42}
        "#;
    let errors = assert_compile_error(program, "':'");
    assert_eq!(errors.len(), 1);
}

#[test]
fn test_parse_braces_without_colon_is_error() {
    let program = r#"
        val s = {1, 2}
        "#;
    let errors = assert_compile_error(program, "Expect ':' after map key.");
    assert_eq!(errors.len(), 1);
}

#[test]
fn test_parse_map_missing_value() {
    let program = r#"
        val m = {"key":}
        "#;
    let errors = compile_errors(program);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_map_missing_closing_brace() {
    let program = r#"
        val m = {"key": 42
        "#;
    assert_compile_error(program, "'}'");
}

#[test]
fn test_parse_index_missing_closing_bracket() {
    let program = r#"
        val x = m["key"
        "#;
    assert_compile_error(program, "']'");
}

// ===== Integration Tests =====

#[test]
fn test_parse_map_with_index_access() {
    let program = r#"
        val m = {"name": "Charlie", "age": 28}
        val name = m["name"]
        val age = m["age"]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 3);
}

#[test]
fn test_parse_complex_map_program() {
    let program = r#"
        val config = {
            "host": "localhost",
            "port": 8080,
            "settings": {
                "debug": true,
                "timeout": 30
            }
        }

        val host = config["host"]
        config["port"] = 9090
        val debug = config["settings"]["debug"]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 4);
}

// ===== Array Literal Tests =====

#[test]
fn test_parse_empty_array() {
    let program = "val arr = []\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => {
                assert_eq!(elements.len(), 0);
            }
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_with_numbers() {
    let program = "val arr = [1, 2, 3]\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => {
                assert_eq!(elements.len(), 3);
                match &elements[0] {
                    Expr::Int { value, .. } => assert_eq!(*value, 1),
                    _ => panic!("Expected Int element"),
                }
                match &elements[1] {
                    Expr::Int { value, .. } => assert_eq!(*value, 2),
                    _ => panic!("Expected Int element"),
                }
                match &elements[2] {
                    Expr::Int { value, .. } => assert_eq!(*value, 3),
                    _ => panic!("Expected Int element"),
                }
            }
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_with_mixed_types() {
    let program = r#"val arr = [1, "hello", true, nil]"#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => {
                assert_eq!(elements.len(), 4);
                assert!(matches!(elements[0], Expr::Int { .. }));
                assert!(matches!(elements[1], Expr::String { .. }));
                assert!(matches!(elements[2], Expr::Boolean { .. }));
                assert!(matches!(elements[3], Expr::Nil { .. }));
            }
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_with_trailing_comma() {
    let program = "val arr = [1, 2, 3,]\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => {
                assert_eq!(elements.len(), 3);
            }
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_nested_arrays() {
    let program = "val arr = [[1, 2], [3, 4]]\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::ArrayLiteral { elements, .. } => {
                    assert_eq!(elements.len(), 2);
                    // Check first nested array
                    match &elements[0] {
                        Expr::ArrayLiteral {
                            elements: inner, ..
                        } => {
                            assert_eq!(inner.len(), 2);
                            match &inner[0] {
                                Expr::Int { value, .. } => assert_eq!(*value, 1),
                                _ => panic!("Expected Int"),
                            }
                        }
                        _ => panic!("Expected nested ArrayLiteral"),
                    }
                    // Check second nested array
                    match &elements[1] {
                        Expr::ArrayLiteral {
                            elements: inner, ..
                        } => {
                            assert_eq!(inner.len(), 2);
                            match &inner[0] {
                                Expr::Int { value, .. } => assert_eq!(*value, 3),
                                _ => panic!("Expected Int"),
                            }
                        }
                        _ => panic!("Expected nested ArrayLiteral"),
                    }
                }
                _ => panic!("Expected ArrayLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_with_multiline() {
    let program = r#"
        val arr = [
            1,
            2,
            3
        ]
        "#;
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => {
                assert_eq!(elements.len(), 3);
            }
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_with_expressions() {
    let program = "val arr = [1 + 2, 3 * 4, 5 - 6]\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();

    if let Err(errors) = &result {
        for err in errors {
            eprintln!(
                "Parse error at {}:{}: {}",
                err.location.line, err.location.column, err.message
            );
        }
        panic!("Parse failed with {} errors", errors.len());
    }

    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => {
            match expr {
                Expr::ArrayLiteral { elements, .. } => {
                    assert_eq!(elements.len(), 3);
                    // All elements should be binary expressions
                    assert!(matches!(elements[0], Expr::Binary { .. }));
                    assert!(matches!(elements[1], Expr::Binary { .. }));
                    assert!(matches!(elements[2], Expr::Binary { .. }));
                }
                _ => panic!("Expected ArrayLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_array_missing_closing_bracket() {
    let program = "val arr = [1, 2, 3\n";
    let errors = assert_compile_error(program, "']'");
    assert!(!errors.is_empty());
}

#[test]
fn test_parse_val_with_fn_prefixed_identifier() {
    let mut parser = Parser::new("val fname = 1\n");
    let result = parser.parse();

    assert!(result.is_ok());
}

#[test]
fn test_parse_error_line_after_trailing_comment() {
    let source = "val a = 1 // c\n)\n";
    let errors = compile_errors(source);
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_error_position_after_comment_only_line() {
    let source = "val a = 1\n// c\nval b = )\n";
    let errors = compile_errors(source);
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].location.column, 9);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_error_position_after_whitespace_only_line() {
    let source = "val a = 1\n  \nval b = )\n";
    let errors = compile_errors(source);
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].location.column, 9);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_error_position_expect_expression() {
    let errors = assert_compile_error("val b = )\n", "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 9);
}

#[test]
fn test_parse_error_position_expect_expression_before_brace() {
    let errors = assert_compile_error("print(1) }\n", "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 10);
}

#[test]
fn test_parse_error_position_expect_expression_at_line_end() {
    let errors = assert_compile_error("val b =\n", "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 7);
}

#[test]
fn test_hex_overflow() {
    let errors = compile_errors("0xFFFFFFFFFFFFFFFFFFFF\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Integer literal is too large");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 1);
}

#[test]
fn test_binary_overflow() {
    let source = format!("0b{}\n", "1".repeat(70));
    let errors = compile_errors(&source);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Integer literal is too large");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 1);
}

#[test]
fn test_octal_overflow() {
    let source = format!("0o{}\n", "7".repeat(24));
    let errors = compile_errors(&source);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Integer literal is too large");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 1);
}

#[test]
fn test_val_overflow_initializer() {
    let errors = compile_errors("val a = 0xFFFFFFFFFFFFFFFFFFFF\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Integer literal is too large");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 9);
}

#[test]
fn test_interpolation_syntax_error() {
    let errors = compile_errors("print(\"a${)}b\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 11);
}

#[test]
fn test_interpolation_leftover_tokens() {
    let errors = compile_errors("print(\"x${a b c}y\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Expect '}' after interpolated expression."
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 13);
}

#[test]
fn test_interpolation_empty_expression() {
    let errors = compile_errors("print(\"a${}b\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 11);
}

#[test]
fn test_interpolation_unclosed_placeholder() {
    let errors = compile_errors("print(\"${a} ${b\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Expect '}' after interpolated expression."
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 13);
}

#[test]
fn test_interpolation_error_in_second_placeholder() {
    let errors = compile_errors("print(\"${1} x ${)}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 17);
}

#[test]
fn test_interpolation_non_ascii_prefix() {
    let errors = compile_errors("print(\"caf\u{e9}${)}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 14);
}

#[test]
fn test_interpolation_escapes() {
    let mut parser = Parser::new("\"a\\t${x}\\n\"\n");
    let result = parser.parse();

    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 3);
                assert_eq!(
                    parts[0],
                    InterpolationPart::Literal {
                        value: "a\t".to_string(),
                        raw: "a\\t".to_string(),
                    }
                );
                match &parts[1] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "x"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
                assert_eq!(
                    parts[2],
                    InterpolationPart::Literal {
                        value: "\n".to_string(),
                        raw: "\\n".to_string(),
                    }
                );
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_escaped_dollar() {
    let mut parser = Parser::new("\"\\${a} ${b}\"\n");
    let result = parser.parse();

    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 2);
                assert_eq!(
                    parts[0],
                    InterpolationPart::Literal {
                        value: "${a} ".to_string(),
                        raw: "\\${a} ".to_string(),
                    }
                );
                match &parts[1] {
                    InterpolationPart::Expression(expr) => match expr.as_ref() {
                        Expr::Variable { name, .. } => assert_eq!(name, "b"),
                        _ => panic!("Expected Variable expression"),
                    },
                    _ => panic!("Expected Expression part"),
                }
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_error_position_after_escape() {
    let errors = compile_errors("print(\"\\n${)}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 12);
}

#[test]
fn test_interpolation_unclosed_at_eof() {
    let errors = compile_errors("print(\"${\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Expect '}' after interpolated expression."
    );
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 8);
}

#[test]
fn test_interpolation_nested_quotes() {
    let mut parser = Parser::new("\"${m[\"k\"]}\"\n");
    let result = parser.parse();

    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::StringInterpolation { parts, .. } => {
                assert_eq!(parts.len(), 1);
                match &parts[0] {
                    InterpolationPart::Expression(expr) => {
                        assert!(matches!(expr.as_ref(), Expr::Index { .. }));
                    }
                    _ => panic!("Expected Expression part"),
                }
            }
            _ => panic!("Expected StringInterpolation expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_interpolation_error_line() {
    let errors = compile_errors("print(\"${\n)}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[0].location.column, 1);
}

#[test]
fn test_interpolation_error_recovery() {
    let errors = compile_errors("print(\"${)\n}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
}

#[test]
fn test_interpolation_error_recovery_in_block() {
    let errors = compile_errors("fn f() {\n  print(\"${)\n  }\")\n  print(1)\n}\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Expect expression");
}

#[test]
fn test_interpolation_error_recovery_lambda_block() {
    let errors = compile_errors("print(\"${ fn() {\n  return )\n}() }\")\nprint(2 +)\n");
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[1].location.line, 4);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_interpolation_error_recovery_lambda_block_multiple_statements() {
    let errors = compile_errors(
        "print(\"${ fn() {\n  val x = )\n  print(1 +)\n}() }\")\nprint(2 +)\nprint(3 +)\n",
    );
    assert_eq!(errors.len(), 3);
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[1].location.line, 5);
    assert_eq!(errors[2].location.line, 6);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_interpolation_error_recovery_invalid_escape() {
    let errors = compile_errors("print(\"\\q ${1\n} x\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::InvalidEscapeSequence);
}

#[test]
fn test_interpolation_error_recovery_two_interpolations() {
    let errors = compile_errors("print(\"${)\n1} and ${2\n}\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_interpolation_error_recovery_two_interpolations_in_block() {
    let errors = compile_errors("print(\"x ${ a b\n} y ${ a c } z\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_invalid_escape() {
    let errors = compile_errors("print(\"\\q\")\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Invalid escape sequence");
    assert_eq!(errors[0].location.line, 1);
    assert_eq!(errors[0].location.column, 8);
}

// ===== Line Break After Operator Tests =====

#[test]
fn test_parse_binary_operand_after_newline() {
    let mut parser = Parser::new("1 +\n2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::Add,
                ..
            } => {}
            _ => panic!("Expected Binary expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_logical_operand_after_newline() {
    let mut parser = Parser::new("true &&\nfalse\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::And,
                ..
            } => {}
            _ => panic!("Expected Binary expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_range_operand_after_newline() {
    let mut parser = Parser::new("1..\n5\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Range { .. } => {}
            _ => panic!("Expected Range expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_ternary_operands_after_newlines() {
    let mut parser = Parser::new("a ?\nb :\nc\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Conditional { .. } => {}
            _ => panic!("Expected Conditional expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_assignment_value_after_newline() {
    let mut parser = Parser::new("x =\n5\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Assign { name, .. } => assert_eq!(name, "x"),
            _ => panic!("Expected Assign expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_set_field_value_after_newline() {
    let mut parser = Parser::new("o.f =\n1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::SetField { field, .. } => assert_eq!(field, "f"),
            _ => panic!("Expected SetField expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_index_assign_value_after_newline() {
    let mut parser = Parser::new("a[0] =\n1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::IndexAssign { .. } => {}
            _ => panic!("Expected IndexAssign expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_val_initializer_after_newline() {
    let mut parser = Parser::new("val x =\n1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Val { pattern, .. } => assert_eq!(pattern.bindings()[0].name, "x"),
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_map_value_after_newline() {
    let mut parser = Parser::new("val m = {\"a\":\n1}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Val {
            pattern,
            initializer,
            ..
        } => {
            assert_eq!(pattern.bindings()[0].name, "m");
            match initializer {
                Some(Expr::MapLiteral { entries, .. }) => {
                    assert_eq!(entries.len(), 1);
                    match &entries[0] {
                        (Expr::String { value, .. }, Expr::Int { value: num, .. }) => {
                            assert_eq!(value, "a");
                            assert_eq!(*num, 1);
                        }
                        _ => panic!("Expected String key and Int value"),
                    }
                }
                _ => panic!("Expected MapLiteral expression"),
            }
        }
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_newline_before_operator_ends_statement() {
    let mut parser = Parser::new("val x = 1\n-2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 2);
    match &stmts[0] {
        Stmt::Val { pattern, .. } => assert_eq!(pattern.bindings()[0].name, "x"),
        _ => panic!("Expected Val statement"),
    }
    match &stmts[1] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Unary {
                operator: UnaryOp::Negate,
                ..
            } => {}
            _ => panic!("Expected Unary expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

fn collect_stmt_ids(stmt: &Stmt, ids: &mut Vec<u32>) {
    match stmt {
        Stmt::Val {
            pattern,
            initializer,
            ..
        }
        | Stmt::Var {
            pattern,
            initializer,
            ..
        } => {
            for binding in pattern.bindings() {
                ids.push(binding.id.0);
            }
            if let Some(expr) = initializer {
                collect_expr_ids(expr, ids);
            }
        }
        Stmt::Fn { id, body, .. } => {
            ids.push(id.0);
            body.iter().for_each(|stmt| collect_stmt_ids(stmt, ids));
        }
        Stmt::Struct { id, .. } => ids.push(id.0),
        Stmt::ForIn {
            pattern,
            collection,
            body,
            ..
        } => {
            for binding in pattern.bindings() {
                ids.push(binding.id.0);
            }
            collect_expr_ids(collection, ids);
            collect_stmt_ids(body, ids);
        }
        Stmt::Expression { expr, .. } => collect_expr_ids(expr, ids),
        Stmt::Block { statements, .. } => {
            statements
                .iter()
                .for_each(|stmt| collect_stmt_ids(stmt, ids));
        }
        Stmt::Return {
            value: Some(value), ..
        } => collect_expr_ids(value, ids),
        _ => {}
    }
}

fn collect_expr_ids(expr: &Expr, ids: &mut Vec<u32>) {
    match expr {
        Expr::Variable { id, .. } => ids.push(id.0),
        Expr::Assign { id, value, .. } => {
            ids.push(id.0);
            collect_expr_ids(value, ids);
        }
        Expr::Call {
            id,
            callee,
            arguments,
            ..
        } => {
            ids.push(id.0);
            collect_expr_ids(callee, ids);
            arguments.iter().for_each(|arg| collect_expr_ids(arg, ids));
        }
        Expr::Function { id, body, .. } => {
            ids.push(id.0);
            body.iter().for_each(|stmt| collect_stmt_ids(stmt, ids));
        }
        Expr::StringInterpolation { parts, .. } => {
            parts.iter().for_each(|part| {
                if let crate::compiler::ast::InterpolationPart::Expression(expr) = part {
                    collect_expr_ids(expr, ids);
                }
            });
        }
        _ => {}
    }
}

#[test]
fn test_node_ids_are_unique() {
    let source = "val f = fn(a) { return a }\n\
                  var y = 1\n\
                  fn foo(a) { return a }\n\
                  struct Point {\n\
                  \tval x\n\
                  \tval y\n\
                  }\n\
                  for z in [1, 2] {\n\
                  \ty = foo(z)\n\
                  }\n\
                  val s = \"${foo(y)}\"\n";
    let mut parser = Parser::new(source);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();

    let mut ids = Vec::new();
    stmts
        .iter()
        .for_each(|stmt| collect_stmt_ids(stmt, &mut ids));

    assert!(ids.len() >= 8);
    let unique: HashSet<u32> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "node ids must be unique: {ids:?}");
}

#[test]
fn test_open_call_across_newline_reports_missing_operand() {
    let program = "print(1\nx = )\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 1), (2, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_call_argument_across_newline_reports_missing_operand() {
    let program = "print(1\nprint(2 +)\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 1), (2, 10)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_array_across_newline_reports_missing_operand() {
    let program = "[1, 2\nx = )\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 1), (2, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_open_set_across_newline_reports_missing_operand() {
    let program = "#{1\nx = )\n";
    let errors = compile_errors(program);
    let locations: Vec<(u32, u32)> = errors
        .iter()
        .map(|e| (e.location.line, e.location.column))
        .collect();
    assert_eq!(locations, vec![(2, 1), (2, 5)]);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_missing_initializer_before_close_paren_terminates() {
    let program = "val x =\n)\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].location.line, 2);
    assert_eq!(errors[0].location.column, 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_grouping_missing_operand_after_newline_reports_one_error() {
    let program = "val x = (1 +\n)\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_nested_call_argument_missing_operand_after_newline_reports_one_error() {
    let program = "print(foo(1,\n  2 +\n))\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
    assert_eq!(errors[0].location.line, 3);
}

#[test]
fn test_array_missing_operand_after_newline_reports_one_error() {
    let program = "val x = [1,\n  2 *\n]\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_ternary_missing_then_branch_after_newline_reports_one_error() {
    let program = "val x = 1 ?\n: 2\n";
    let errors = compile_errors(program);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_parse_compound_assignment_is_own_node() {
    let mut parser = Parser::new("x += 1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::CompoundAssign { name, operator, .. } => {
                assert_eq!(name, "x");
                assert_eq!(*operator, BinaryOp::Add);
            }
            _ => panic!("Expected CompoundAssign expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_manual_desugared_assignment_is_assign_binary() {
    let mut parser = Parser::new("x = x + 1\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Assign { name, value, .. } => {
                assert_eq!(name, "x");
                match value.as_ref() {
                    Expr::Binary { operator, .. } => assert_eq!(*operator, BinaryOp::Add),
                    _ => panic!("Expected Binary value"),
                }
            }
            _ => panic!("Expected Assign expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_trivia_reachable_after_parse() {
    let mut parser = Parser::new("// hi\nval x = 1\n");
    assert!(parser.parse().is_ok());

    let trivia = parser.trivia();
    assert_eq!(trivia.comments.len(), 1);
    assert_eq!(trivia.comments[0].text, "// hi");
}

#[test]
fn test_parse_call_args_with_trailing_comma_one_line() {
    let mut parser = Parser::new("f(1, 2,)\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => assert_eq!(arguments.len(), 2),
        _ => panic!("Expected Expression statement wrapping a Call"),
    }
}

#[test]
fn test_parse_call_args_with_trailing_comma_multiline() {
    let mut parser = Parser::new("f(\n    1,\n    2,\n)\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => assert_eq!(arguments.len(), 2),
        _ => panic!("Expected Expression statement wrapping a Call"),
    }
}

#[test]
fn test_parse_array_with_multiline_trailing_comma() {
    let mut parser = Parser::new("val arr = [\n    1,\n    2,\n]\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Val {
            initializer: Some(expr),
            ..
        } => match expr {
            Expr::ArrayLiteral { elements, .. } => assert_eq!(elements.len(), 2),
            _ => panic!("Expected ArrayLiteral expression"),
        },
        _ => panic!("Expected Val statement"),
    }
}

#[test]
fn test_parse_one_line_if_else() {
    let mut parser = Parser::new("if (c) { a } else { b }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            match then_branch.as_ref() {
                Stmt::Block { statements, .. } => assert_eq!(statements.len(), 1),
                _ => panic!("Expected Block then branch"),
            }
            match else_branch.as_deref() {
                Some(Stmt::Block { statements, .. }) => assert_eq!(statements.len(), 1),
                _ => panic!("Expected Block else branch"),
            }
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_parse_one_line_while_with_break() {
    let mut parser = Parser::new("while (x) { break }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::While { body, .. } => match body.as_ref() {
            Stmt::Block { statements, .. } => {
                assert_eq!(statements.len(), 1);
                assert!(matches!(statements[0], Stmt::Break { .. }));
            }
            _ => panic!("Expected Block body"),
        },
        _ => panic!("Expected While statement"),
    }
}

#[test]
fn test_parse_one_line_for_in() {
    let mut parser = Parser::new("for x in xs { print(x) }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::ForIn { pattern, body, .. } => {
            assert_eq!(pattern.bindings()[0].name, "x");
            match body.as_ref() {
                Stmt::Block { statements, .. } => assert_eq!(statements.len(), 1),
                _ => panic!("Expected Block body"),
            }
        }
        _ => panic!("Expected ForIn statement"),
    }
}

#[test]
fn test_parse_one_line_lambda_call_argument() {
    let mut parser = Parser::new("f(fn(x) { return x }, 1)\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => {
            assert_eq!(arguments.len(), 2);
            match &arguments[0] {
                Expr::Function { body, .. } => assert_eq!(body.len(), 1),
                _ => panic!("Expected Function expression"),
            }
        }
        _ => panic!("Expected Expression statement wrapping a Call"),
    }
}

#[test]
fn test_parse_one_line_block_statement() {
    let mut parser = Parser::new("fn f() {\n    { a }\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => {
            assert_eq!(body.len(), 1);
            match &body[0] {
                Stmt::Block { statements, .. } => assert_eq!(statements.len(), 1),
                _ => panic!("Expected Block statement"),
            }
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_parse_one_line_struct_two_fields() {
    let mut parser = Parser::new("struct P { val x val y }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Struct { name, fields, .. } => {
            assert_eq!(name, "P");
            let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names, vec!["x", "y"]);
        }
        _ => panic!("Expected Struct statement"),
    }
}

#[test]
fn test_parse_fn_with_expression_then_return_on_next_line() {
    let mut parser = Parser::new("fn g() { a()\n    return 1 }\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Fn { body, .. } => {
            assert_eq!(body.len(), 2);
            assert!(matches!(body[0], Stmt::Expression { .. }));
            assert!(matches!(body[1], Stmt::Return { .. }));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_leading_dot_after_comment_line() {
    let program = "val r = [1, 2]\n    // note\n    .map(fn(x) { return x })\n";
    let errors = compile_errors(program);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].location.column, 5);
}

#[test]
fn test_leading_dot_after_blank_line() {
    let program = "val r = [1, 2]\n\n    .map(fn(x) { return x })\n";
    let errors = compile_errors(program);
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
    assert_eq!(errors[0].location.line, 3);
    assert_eq!(errors[0].location.column, 5);
}

#[test]
fn test_leading_range_dots() {
    let errors = compile_errors("val a = 1\n    ..5\n");
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);

    let errors = compile_errors("val a = 1\n    ..=5\n");
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedExpression);
}

#[test]
fn test_if_condition_with_empty_map_literal() {
    let program = "if x == {} {\n}\n";
    let mut parser = Parser::new(program);
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::If {
            condition,
            then_branch,
            ..
        } => {
            match condition {
                Expr::Binary {
                    operator, right, ..
                } => {
                    assert_eq!(*operator, BinaryOp::Equal);
                    assert!(matches!(**right, Expr::MapLiteral { .. }));
                }
                _ => panic!("Expected binary condition"),
            }
            assert!(matches!(**then_branch, Stmt::Block { .. }));
        }
        _ => panic!("Expected If statement"),
    }
}

#[test]
fn test_if_while_still_accept_parenthesized_condition() {
    let mut parser = Parser::new("if (x > 0) {\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    assert!(matches!(result.unwrap()[0], Stmt::If { .. }));

    let mut parser = Parser::new("while (i < n) {\n}\n");
    let result = parser.parse();
    assert!(result.is_ok());
    assert!(matches!(result.unwrap()[0], Stmt::While { .. }));
}

#[test]
fn test_braceless_body_is_compile_error() {
    let programs = [
        "if x print(x)\n",
        "if x { } else if y print(y)\n",
        "while x x = x - 1\n",
        "for x in xs print(x)\n",
    ];
    for program in programs {
        let errors = compile_errors(program);
        assert!(!errors.is_empty());
        assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
        assert_eq!(errors[0].message, "Expect '{' after condition");
    }
}

#[test]
fn test_braceless_else_is_compile_error() {
    let errors = compile_errors("if x { } else print(x)\n");
    assert!(!errors.is_empty());
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
    assert_eq!(errors[0].message, "Expect '{' or 'if' after 'else'");
}

#[test]
fn test_parenthesized_for_in_is_compile_error() {
    let errors = compile_errors("for (x in xs) {\n}\n");
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_c_style_for_is_compile_error() {
    let errors = compile_errors("for var i = 0; i < 3; i += 1 {\n}\n");
    assert_eq!(errors[0].kind, CompilationErrorKind::ExpectedToken);
}

#[test]
fn test_parse_nil_coalesce_binds_looser_than_or() {
    let mut parser = Parser::new("a ?? b || c\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Binary {
                operator: BinaryOp::NilCoalesce,
                left,
                right,
                ..
            } => {
                match left.as_ref() {
                    Expr::Variable { name, .. } => assert_eq!(name, "a"),
                    _ => panic!("Expected Variable as left operand of ??"),
                }
                match right.as_ref() {
                    Expr::Binary {
                        operator: BinaryOp::Or,
                        ..
                    } => {}
                    _ => panic!("Expected `b || c` as right operand of ??"),
                }
            }
            _ => panic!("Expected Binary NilCoalesce expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_nil_coalesce_binds_tighter_than_ternary() {
    let mut parser = Parser::new("a ?? b ? 1 : 2\n");
    let result = parser.parse();
    assert!(result.is_ok());
    let stmts = result.unwrap();
    match &stmts[0] {
        Stmt::Expression { expr, .. } => match expr {
            Expr::Conditional { condition, .. } => match condition.as_ref() {
                Expr::Binary {
                    operator: BinaryOp::NilCoalesce,
                    ..
                } => {}
                _ => panic!("Expected `a ?? b` as the ternary condition"),
            },
            _ => panic!("Expected Conditional expression"),
        },
        _ => panic!("Expected Expression statement"),
    }
}

#[test]
fn test_parse_assignment_to_optional_chained_field_is_invalid_target() {
    let errors = compile_errors("u?.name = 1\n");
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("Invalid assignment target"))
    );
}

#[test]
fn test_if_expression_without_else_is_a_compile_error() {
    let errors = compile_errors("val x = if c { 1 }\n");
    assert_eq!(errors.len(), 1, "Should report exactly one error");
    assert_eq!(errors[0].message, "if expression requires else");
}

#[test]
fn test_trailing_block_not_allowed_in_if_condition() {
    let errors = compile_errors("if [1, 2].filter { it > 1 } {\n  val x = 1\n}\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_not_allowed_in_while_condition() {
    let errors = compile_errors("while [1, 2].filter { it > 1 } {\n  val x = 1\n}\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_not_allowed_in_for_in_collection() {
    let errors = compile_errors("for x in [1, 2].map { it } {\n  val y = 1\n}\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_not_allowed_in_if_expression_condition() {
    let errors = compile_errors("val v = if xs.filter { it > 1 }.isEmpty() { 1 } else { 2 }\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_not_allowed_in_else_if_condition() {
    let errors = compile_errors(
        "if false {\n  val x = 1\n} else if [1].filter { it > 0 }.isEmpty() {\n  val y = 1\n}\n",
    );
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_allowed_in_call_args_within_condition() {
    let mut parser =
        Parser::new("fn id(x) = x\nif id([1].filter { it > 0 }.isEmpty()) {\n  val y = 1\n}\n");
    let result = parser.parse();
    assert!(result.is_ok(), "{:?}", result.unwrap_err());
}

#[test]
fn test_trailing_block_allowed_in_index_within_condition() {
    let mut parser = Parser::new("if [[1].filter { it > 0 }.isEmpty()][0] {\n  val y = 1\n}\n");
    let result = parser.parse();
    assert!(result.is_ok(), "{:?}", result.unwrap_err());
}

#[test]
fn test_trailing_block_not_allowed_in_condition_before_and_and() {
    let errors = compile_errors("if [1].filter { it > 0 }.isEmpty() && true {\n  val y = 1\n}\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_trailing_block_not_allowed_in_condition_before_equal_equal() {
    let errors = compile_errors("if [1].filter { it > 0 }.isEmpty() == true {\n  val y = 1\n}\n");
    assert_eq!(
        errors[0].message,
        "Trailing block is not allowed in a condition; wrap the call in parentheses"
    );
}

#[test]
fn test_parse_import_without_alias() {
    let mut parser = Parser::new("use \"utils\"\n");
    let stmts = parser.parse().unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Import { path, alias, .. } => {
            assert_eq!(path, "utils");
            assert_eq!(*alias, None);
        }
        _ => panic!("Expected Import statement"),
    }
}

#[test]
fn test_parse_import_with_alias() {
    let mut parser = Parser::new("use \"./lib/utils\" as u\n");
    let stmts = parser.parse().unwrap();
    assert_eq!(stmts.len(), 1);
    match &stmts[0] {
        Stmt::Import { path, alias, .. } => {
            assert_eq!(path, "./lib/utils");
            assert_eq!(alias.as_deref(), Some("u"));
        }
        _ => panic!("Expected Import statement"),
    }
}

#[test]
fn test_import_without_string_path_is_rejected() {
    let errors = compile_errors("use utils\n");
    assert_eq!(errors[0].message, "expected a string path after use");
}

#[test]
fn test_import_alias_without_name_is_rejected() {
    let errors = compile_errors("use \"a\" as\n");
    assert_eq!(errors[0].message, "expected a name after as");
}

#[test]
fn test_import_inside_function_is_rejected() {
    let errors = compile_errors("fn f() {\n  use \"a\"\n}\n");
    assert_eq!(errors[0].message, "use is only allowed at the top level");
}

#[test]
fn test_import_recovery_reports_one_error_per_bad_statement() {
    let errors = compile_errors("use utils\nuse 42\nuse \"a\" as\n");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        vec![
            "expected a string path after use",
            "expected a string path after use",
            "expected a name after as",
        ]
    );
}

#[test]
fn test_import_after_bad_statement_on_same_line_is_reported() {
    let errors = compile_errors("val 1 use 42\n");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[1], "expected a string path after use");
}

#[test]
fn test_export_after_bad_statement_on_same_line_is_reported() {
    let errors = compile_errors("val 1 pub print(1)\n");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(
        messages[1],
        "pub must precede a fn, val, var, struct or enum"
    );
}

#[test]
fn test_import_recovery_inside_block_reports_import_error() {
    let errors = compile_errors("fn f() {\n  var 1 use \"a\"\n}\n");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0], "Expecting variable name.");
    assert_eq!(messages[1], "use is only allowed at the top level");
}

#[test]
fn test_import_after_unclosed_group_inside_block_is_reported() {
    let errors = compile_errors("fn f() {\n  var x = (1 use \"a\"\n}\n");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert!(
        messages.contains(&"use is only allowed at the top level"),
        "{messages:?}"
    );
}

#[test]
fn test_import_after_dangling_operator_is_not_an_operand() {
    let errors = compile_errors("val x = 1 +\nuse \"a\"\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
}

#[test]
fn test_export_after_dangling_operator_is_not_an_operand() {
    let errors = compile_errors("val x = 1 +\npub val y = 2\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "Expect expression");
    assert_eq!(errors[0].location.line, 1);
}

fn parse_export(source: &str) -> Stmt {
    let mut parser = Parser::new(source);
    let mut stmts = parser.parse().unwrap();
    assert_eq!(stmts.len(), 1, "{source}");
    match stmts.remove(0) {
        Stmt::Export { declaration, .. } => *declaration,
        _ => panic!("Expected Export statement for {source}"),
    }
}

#[test]
fn test_parse_export_wraps_declaration() {
    assert!(matches!(parse_export("pub fn f() {}\n"), Stmt::Fn { .. }));
    assert!(matches!(parse_export("pub val x = 1\n"), Stmt::Val { .. }));
    assert!(matches!(parse_export("pub var y = 2\n"), Stmt::Var { .. }));
    assert!(matches!(
        parse_export("pub struct P { val x }\n"),
        Stmt::Struct { .. }
    ));
    assert!(matches!(
        parse_export("pub enum E { A }\n"),
        Stmt::Enum { .. }
    ));
}

#[test]
fn test_export_before_non_declaration_is_rejected() {
    let errors = compile_errors("pub print(1)\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "pub must precede a fn, val, var, struct or enum"
    );
}

#[test]
fn test_export_before_impl_is_rejected() {
    let errors = compile_errors("pub impl P {}\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "pub must precede a fn, val, var, struct or enum"
    );
}

#[test]
fn test_export_destructuring_is_rejected() {
    let errors = compile_errors("pub val (a, b) = pair\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "pub binds one name");
    let errors = compile_errors("pub var (a, b) = pair\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "pub binds one name");
}

#[test]
fn test_export_inside_block_is_rejected() {
    let errors = compile_errors("if true {\n  pub val x = 1\n}\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "pub is only allowed at the top level");
}

fn parse_one(source: &str) -> Stmt {
    let stmts = Parser::new(source).parse().unwrap();
    assert_eq!(stmts.len(), 1);
    stmts.into_iter().next().unwrap()
}

fn line_col(location: &crate::common::SourceLocation) -> (u32, u32) {
    (location.line, location.column)
}

#[test]
fn test_fn_param_locations() {
    match parse_one("fn add(a, bb) {\n}\n") {
        Stmt::Fn {
            params, location, ..
        } => {
            assert_eq!(line_col(&location), (1, 4));
            assert_eq!(line_col(&params[0].location), (1, 8));
            assert_eq!(line_col(&params[1].location), (1, 11));
        }
        _ => panic!("Expected Fn statement"),
    }
}

#[test]
fn test_trailing_block_param_locations() {
    match parse_one("f { x, y -> x }\n") {
        Stmt::Expression {
            expr: Expr::Call { arguments, .. },
            ..
        } => match &arguments[0] {
            Expr::Function { params, .. } => {
                assert_eq!(line_col(&params[0].location), (1, 5));
                assert_eq!(line_col(&params[1].location), (1, 8));
            }
            _ => panic!("Expected Function expression"),
        },
        _ => panic!("Expected Call expression"),
    }
}

#[test]
fn test_import_alias_location() {
    match parse_one("use \"std/math\" as m\n") {
        Stmt::Import {
            alias_location: Some(location),
            ..
        } => assert_eq!(line_col(&location), (1, 19)),
        _ => panic!("Expected aliased Import statement"),
    }
    match parse_one("use \"std/math\"\n") {
        Stmt::Import { alias_location, .. } => assert_eq!(alias_location, None),
        _ => panic!("Expected Import statement"),
    }
}

#[test]
fn test_field_locations() {
    match parse_one("f(\"\u{e9}\u{e9}\").get\n") {
        Stmt::Expression {
            expr: Expr::GetField { field_location, .. },
            ..
        } => assert_eq!(line_col(&field_location), (1, 9)),
        _ => panic!("Expected GetField expression"),
    }
    match parse_one("a.set = 1\n") {
        Stmt::Expression {
            expr: Expr::SetField { field_location, .. },
            ..
        } => assert_eq!(line_col(&field_location), (1, 3)),
        _ => panic!("Expected SetField expression"),
    }
    match parse_one("a.n += 1\n") {
        Stmt::Expression {
            expr: Expr::CompoundAssignField { field_location, .. },
            ..
        } => assert_eq!(line_col(&field_location), (1, 3)),
        _ => panic!("Expected CompoundAssignField expression"),
    }
    match parse_one("a.m()\n") {
        Stmt::Expression {
            expr: Expr::Call { callee, .. },
            ..
        } => match *callee {
            Expr::GetField { field_location, .. } => {
                assert_eq!(line_col(&field_location), (1, 3))
            }
            _ => panic!("Expected GetField callee"),
        },
        _ => panic!("Expected Call expression"),
    }
    match parse_one("a?.b\n") {
        Stmt::Expression {
            expr: Expr::GetField { field_location, .. },
            ..
        } => assert_eq!(line_col(&field_location), (1, 4)),
        _ => panic!("Expected GetField expression"),
    }
    match parse_one("match x {\n  Mod.A -> 1\n  Mod.B(y) -> 2\n}\n") {
        Stmt::Expression {
            expr: Expr::Match { arms, .. },
            ..
        } => {
            match &arms[0].patterns[0] {
                crate::compiler::ast::MatchPattern::Expr(Expr::GetField {
                    field_location, ..
                }) => {
                    assert_eq!(line_col(field_location), (2, 7))
                }
                _ => panic!("Expected Expr pattern"),
            }
            match &arms[1].patterns[0] {
                crate::compiler::ast::MatchPattern::Variant {
                    target: Expr::GetField { field_location, .. },
                    ..
                } => assert_eq!(line_col(field_location), (3, 7)),
                _ => panic!("Expected Variant pattern"),
            }
        }
        _ => panic!("Expected Match expression"),
    }
}

#[test]
fn test_struct_and_enum_locations() {
    match parse_one("struct Point {\n  val x\n}\n") {
        Stmt::Struct { location, .. } => assert_eq!(line_col(&location), (1, 8)),
        _ => panic!("Expected Struct statement"),
    }
    match parse_one("enum Color {\n  Red\n}\n") {
        Stmt::Enum { location, .. } => assert_eq!(line_col(&location), (1, 6)),
        _ => panic!("Expected Enum statement"),
    }
}
