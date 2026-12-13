use crate::common::Value;
use crate::common::stdlib::json_functions::{native_json_parse, native_json_stringify};

#[test]
fn rejects_non_string() {
    let err = native_json_parse(&[Value::Int(1)]).unwrap_err();
    assert!(err.starts_with("json.parse: expected a string"), "{err}");
}

#[test]
fn stringify_writes_number_forms() {
    let text = |v| match &native_json_stringify(&[v]).unwrap() {
        Value::String(s) => s.to_string(),
        _ => unreachable!(),
    };
    assert_eq!(text(Value::Number(1.0)), "1.0");
    assert_eq!(text(Value::Int(1)), "1");
    assert_eq!(text(Value::Number(0.5)), "0.5");
}
