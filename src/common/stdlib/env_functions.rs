use crate::common::Value;

/// Native implementation of env.get(name): the variable as a String, or nil when unset.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_env_get(args: &[Value]) -> Result<Value, String> {
    use crate::string;
    use std::env::VarError;

    if args.len() != 1 {
        return Err(format!("env.get: expects 1 argument, got {}", args.len()));
    }
    let Value::String(name) = &args[0] else {
        return Err(format!(
            "env.get: expected a string, got {}",
            args[0].type_name()
        ));
    };
    // std::env::var panics on an empty name or one containing '=' or NUL.
    if name.is_empty() || name.contains(['=', '\0']) {
        return Ok(Value::Nil);
    }

    match std::env::var(name.as_str()) {
        Ok(value) => Ok(string!(value)),
        Err(VarError::NotPresent) => Ok(Value::Nil),
        Err(VarError::NotUnicode(_)) => {
            Err(format!("env.get: variable '{}' is not valid Unicode", name))
        }
    }
}

/// Native implementation of env.vars(): a Map of every variable that is valid Unicode.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_env_vars(args: &[Value]) -> Result<Value, String> {
    use crate::common::{MapKey, ObjString};
    use crate::string;
    use indexmap::IndexMap;
    use std::rc::Rc;

    if !args.is_empty() {
        return Err(format!("env.vars: expects 0 arguments, got {}", args.len()));
    }

    let map: IndexMap<MapKey, Value> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .map(|(k, v)| (MapKey::String(Rc::new(ObjString::new(k))), string!(v)))
        .collect();
    Ok(Value::new_map(map))
}

/// Native implementation of env.get() on wasm32: there is no environment, so this always errors.
#[cfg(target_arch = "wasm32")]
pub fn native_env_get(_args: &[Value]) -> Result<Value, String> {
    Err("env.get() is not supported in the browser".to_string())
}

/// Native implementation of env.vars() on wasm32: there is no environment, so this always errors.
#[cfg(target_arch = "wasm32")]
pub fn native_env_vars(_args: &[Value]) -> Result<Value, String> {
    Err("env.vars() is not supported in the browser".to_string())
}
