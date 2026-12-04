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

/// Native implementation of json.stringify(value) / json.stringify(value, indent)
/// Writes nil, Boolean, Int, Number, String, Array and string-keyed Map values as JSON text
pub fn native_json_stringify(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() || args.len() > 2 {
        return Err(format!(
            "stringify() expects 1 or 2 arguments, got {}",
            args.len()
        ));
    }

    let indent = match args.get(1) {
        None => None,
        Some(Value::Int(n)) if (1..=16).contains(n) => Some(*n as usize),
        Some(Value::Int(n)) => {
            return Err(format!(
                "json.stringify: indent must be from 1 to 16, got {}",
                n
            ));
        }
        Some(other) => {
            return Err(format!(
                "json.stringify: indent must be an integer, got {}",
                other.type_name()
            ));
        }
    };

    let json = to_json(&args[0], &mut Vec::new())?;
    let text = match indent {
        None => serde_json::to_string(&json),
        Some(width) => {
            let spaces = " ".repeat(width);
            let formatter = serde_json::ser::PrettyFormatter::with_indent(spaces.as_bytes());
            let mut out = Vec::new();
            let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
            serde::Serialize::serialize(&json, &mut serializer)
                .map(|_| String::from_utf8_lossy(&out).into_owned())
        }
    }
    .map_err(|e| format!("json.stringify: {}", e))?;
    Ok(Value::String(Rc::new(ObjString::new(text))))
}

fn to_json(value: &Value, path: &mut Vec<*const ()>) -> Result<serde_json::Value, String> {
    Ok(match value {
        Value::Nil => serde_json::Value::Null,
        Value::Boolean(b) => serde_json::Value::Bool(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Number(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .ok_or_else(|| format!("json.stringify: cannot write number {}", f))?,
        Value::String(s) => serde_json::Value::String(s.to_string()),
        Value::Array(items) => {
            let id = Rc::as_ptr(items) as *const ();
            enter(path, id)?;
            let out = items
                .borrow()
                .iter()
                .map(|item| to_json(item, path))
                .collect::<Result<_, _>>()?;
            path.pop();
            serde_json::Value::Array(out)
        }
        Value::Map(entries) => {
            let id = Rc::as_ptr(entries) as *const ();
            enter(path, id)?;
            let mut out = serde_json::Map::new();
            for (key, item) in entries.borrow().iter() {
                let MapKey::String(key) = key else {
                    return Err(format!(
                        "json.stringify: map key must be a string, got {}",
                        key_type_name(key)
                    ));
                };
                out.insert(key.to_string(), to_json(item, path)?);
            }
            path.pop();
            serde_json::Value::Object(out)
        }
        other => {
            return Err(format!(
                "json.stringify: cannot write {}",
                other.type_name()
            ));
        }
    })
}

fn enter(path: &mut Vec<*const ()>, id: *const ()) -> Result<(), String> {
    if path.contains(&id) {
        return Err("json.stringify: value contains itself".to_string());
    }
    path.push(id);
    Ok(())
}

fn key_type_name(key: &MapKey) -> &'static str {
    match key {
        MapKey::String(_) => "string",
        MapKey::Int(_) | MapKey::Number(_) => "number",
        MapKey::Boolean(_) => "boolean",
        MapKey::Array(_) => "array",
        MapKey::EnumVariant(_) => "enum",
    }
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

    #[test]
    fn stringify_writes_number_forms() {
        let text = |v| match native_json_stringify(&[v]).unwrap() {
            Value::String(s) => s.to_string(),
            _ => unreachable!(),
        };
        assert_eq!(text(Value::Number(1.0)), "1.0");
        assert_eq!(text(Value::Int(1)), "1");
        assert_eq!(text(Value::Number(0.5)), "0.5");
    }
}
