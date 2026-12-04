use crate::common::{MapKey, ObjString, Value};
use indexmap::IndexMap;
use std::rc::Rc;

/// Native implementation of json.parse(text)
/// Parses JSON text into nil, Boolean, Int, Number, String, Array and Map values
pub fn native_json_parse(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!("parse() expects 1 argument, got {}", args.len()));
    }

    let text = match &args[0] {
        Value::String(s) => s,
        other => {
            return Err(format!(
                "json.parse: expected a string, got {}",
                other.type_name()
            ));
        }
    };

    let parsed: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("json.parse: {}", e))?;
    Ok(from_json(parsed))
}

fn from_json(value: serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Boolean(b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => Value::Number(n.as_f64().unwrap_or(f64::NAN)),
        },
        serde_json::Value::String(s) => Value::String(Rc::new(ObjString::new(s))),
        serde_json::Value::Array(items) => {
            Value::new_array(items.into_iter().map(from_json).collect())
        }
        serde_json::Value::Object(entries) => {
            let map: IndexMap<MapKey, Value> = entries
                .into_iter()
                .map(|(k, v)| (MapKey::String(Rc::new(ObjString::new(k))), from_json(v)))
                .collect();
            Value::new_map(map)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::string;

    fn parse(text: &str) -> Result<Value, String> {
        native_json_parse(&[string!(text)])
    }

    #[test]
    fn integers_and_floats() {
        assert!(matches!(parse("1"), Ok(Value::Int(1))));
        assert!(matches!(parse("1.0"), Ok(Value::Number(n)) if n == 1.0));
        assert!(matches!(parse("1e2"), Ok(Value::Number(n)) if n == 100.0));
        assert!(matches!(parse("9223372036854775808"), Ok(Value::Number(_))));
    }

    #[test]
    fn rejects_non_string() {
        let err = native_json_parse(&[Value::Int(1)]).unwrap_err();
        assert!(err.starts_with("json.parse: expected a string"), "{err}");
    }

    #[test]
    fn parse_error_has_position() {
        let err = parse("{\"a\": }").unwrap_err();
        assert!(err.starts_with("json.parse: "), "{err}");
        assert!(err.contains("line 1 column 7"), "{err}");
    }
}
