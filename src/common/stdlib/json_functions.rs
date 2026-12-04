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
    from_json(parsed)
}

fn from_json(value: serde_json::Value) -> Result<Value, String> {
    Ok(match value {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Boolean(b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => match n.as_f64() {
                Some(f) if f.is_finite() => Value::Number(f),
                _ => return Err(format!("json.parse: number out of range: {}", n)),
            },
        },
        serde_json::Value::String(s) => Value::String(Rc::new(ObjString::new(s))),
        serde_json::Value::Array(items) => {
            Value::new_array(items.into_iter().map(from_json).collect::<Result<_, _>>()?)
        }
        serde_json::Value::Object(entries) => {
            let map: IndexMap<MapKey, Value> = entries
                .into_iter()
                .map(|(k, v)| Ok((MapKey::String(Rc::new(ObjString::new(k))), from_json(v)?)))
                .collect::<Result<_, String>>()?;
            Value::new_map(map)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_string() {
        let err = native_json_parse(&[Value::Int(1)]).unwrap_err();
        assert!(err.starts_with("json.parse: expected a string"), "{err}");
    }
}
