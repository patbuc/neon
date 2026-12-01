use crate::common::Value;

/// Native implementation of time.millis(): milliseconds on a monotonic clock,
/// counted from the first call in the process.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_time_millis(args: &[Value]) -> Result<Value, String> {
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();

    if !args.is_empty() {
        return Err(format!("millis() expects 0 arguments, got {}", args.len()));
    }

    let elapsed = START.get_or_init(Instant::now).elapsed();
    let millis = i64::try_from(elapsed.as_millis())
        .map_err(|_| "millis() elapsed time is too large".to_string())?;
    Ok(Value::Int(millis))
}

/// Native implementation of time.millis() on wasm32: `Instant` panics there,
/// so this always errors instead.
#[cfg(target_arch = "wasm32")]
pub fn native_time_millis(_args: &[Value]) -> Result<Value, String> {
    Err("time.millis() is not supported in the browser".to_string())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn millis_does_not_decrease() {
        let Ok(Value::Int(a)) = native_time_millis(&[]) else {
            panic!("expected an Int");
        };
        let Ok(Value::Int(b)) = native_time_millis(&[]) else {
            panic!("expected an Int");
        };

        assert!(a >= 0);
        assert!(b >= a);
    }

    #[test]
    fn millis_rejects_arguments() {
        let result = native_time_millis(&[Value::Nil]);

        assert_eq!(result.unwrap_err(), "millis() expects 0 arguments, got 1");
    }
}
