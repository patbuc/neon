use crate::common::Value;
use crate::{extract_arg, is_false_like};

/// Joins print() arguments with spaces, the shared formatting used for both
/// stdout output and the in-VM output buffer (used in tests and on wasm).
pub fn format_print_args(args: &[Value]) -> String {
    args.iter()
        .map(|v: &Value| v.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(not(target_arch = "wasm32"))]
fn write_stdout(text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut stdout = std::io::stdout();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(0),
        Err(e) => Err(e.to_string()),
    }
}

/// Native implementation of print(): writes its arguments, space-joined, to stdout.
pub fn native_system_print(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("print() expects at least 1 argument".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    write_stdout(&format!("{}\n", format_print_args(args)))?;

    Ok(Value::Nil)
}

/// Native implementation of write(): like print(), without the trailing newline.
pub fn native_system_write(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("write() expects at least 1 argument".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    write_stdout(&format_print_args(args))?;

    Ok(Value::Nil)
}

/// Native implementation of eprint(): like print(), but to stderr.
pub fn native_system_eprint(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("eprint() expects at least 1 argument".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Write;
        let mut stderr = std::io::stderr();
        stderr
            .write_all(format!("{}\n", format_print_args(args)).as_bytes())
            .and_then(|()| stderr.flush())
            .map_err(|e| e.to_string())?;
    }

    Ok(Value::Nil)
}

/// Native implementation of assert(cond, message): errors unless `cond` is truthy.
pub fn native_system_assert(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() || args.len() > 2 {
        return Err(format!(
            "assert() expects 1 or 2 arguments, got {}",
            args.len()
        ));
    }

    let message = match args.get(1) {
        Some(_) => Some(extract_arg!(args, 1, String, "message", "assert")?),
        None => None,
    };
    if is_false_like!(args[0]) {
        return Err(message.map_or_else(|| "assertion failed".to_string(), |m| m.to_string()));
    }

    Ok(Value::Nil)
}

/// Converts a `sleep()` millisecond argument into a `Duration`.
#[cfg(not(target_arch = "wasm32"))]
fn sleep_duration(ms: f64) -> Result<std::time::Duration, String> {
    if ms.is_nan() || ms < 0.0 {
        return Err("sleep() requires a non-negative number of milliseconds".to_string());
    }
    std::time::Duration::try_from_secs_f64(ms / 1000.0)
        .map_err(|_| "sleep() ms is too large".to_string())
}

/// Native implementation of sleep(ms): blocks the current thread for `ms`
/// milliseconds (fractional values honoured).
#[cfg(not(target_arch = "wasm32"))]
pub fn native_system_sleep(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!("sleep() expects 1 argument, got {}", args.len()));
    }

    let ms = extract_arg!(args, 0, Number, "ms", "sleep")?;
    let duration = sleep_duration(ms)?;
    std::thread::sleep(duration);
    Ok(Value::Nil)
}

/// Native implementation of sleep(ms) on wasm32: `std::thread::sleep` panics
/// there, so this always errors instead.
#[cfg(target_arch = "wasm32")]
pub fn native_system_sleep(_args: &[Value]) -> Result<Value, String> {
    Err("sleep() is not supported in the browser".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{boolean, number, string};

    #[test]
    fn test_print_single_argument() {
        let args = vec![number!(42.0)];
        let result = native_system_print(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
    }

    #[test]
    fn test_print_multiple_arguments() {
        let args = vec![number!(1.0), number!(2.0), number!(3.0)];
        let result = native_system_print(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
    }

    #[test]
    fn test_write_no_arguments() {
        let result = native_system_write(&[]);

        assert_eq!(result.unwrap_err(), "write() expects at least 1 argument");
    }

    #[test]
    fn test_assert_truthy_returns_nil() {
        for cond in [boolean!(true), number!(0.0), string!("")] {
            assert_eq!(native_system_assert(&[cond]).unwrap(), Value::Nil);
        }
    }

    #[test]
    fn test_assert_falsy_fails() {
        for cond in [boolean!(false), Value::Nil] {
            assert_eq!(
                native_system_assert(&[cond]).unwrap_err(),
                "assertion failed"
            );
        }
    }

    #[test]
    fn test_assert_message() {
        let args = [boolean!(false), string!("boom")];
        assert_eq!(native_system_assert(&args).unwrap_err(), "boom");
    }

    #[test]
    fn test_assert_bad_arguments() {
        assert_eq!(
            native_system_assert(&[]).unwrap_err(),
            "assert() expects 1 or 2 arguments, got 0"
        );
        let args = [boolean!(true), number!(1.0)];
        assert_eq!(
            native_system_assert(&args).unwrap_err(),
            "assert() message must be a string"
        );
        let args = [boolean!(true), string!("a"), string!("b")];
        assert_eq!(
            native_system_assert(&args).unwrap_err(),
            "assert() expects 1 or 2 arguments, got 3"
        );
    }

    #[test]
    fn test_print_mixed_types() {
        let args = vec![string!("Hello"), number!(42.0), boolean!(true)];
        let result = native_system_print(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
    }

    #[test]
    fn test_eprint_no_arguments() {
        let result = native_system_eprint(&[]);
        assert_eq!(result.unwrap_err(), "eprint() expects at least 1 argument");
    }

    #[test]
    fn test_print_no_arguments() {
        let args = vec![];
        let result = native_system_print(&args);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "print() expects at least 1 argument");
    }

    #[test]
    fn test_print_string_argument() {
        let args = vec![string!("Hello World")];
        let result = native_system_print(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
    }

    #[test]
    fn test_sleep_blocks_for_at_least_the_given_duration() {
        let args = vec![number!(50.0)];
        let start = std::time::Instant::now();
        let result = native_system_sleep(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
        assert!(start.elapsed() >= std::time::Duration::from_millis(50));
    }

    #[test]
    fn test_sleep_zero_returns_immediately() {
        let args = vec![number!(0.0)];
        let result = native_system_sleep(&args);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Nil);
    }

    #[test]
    fn test_sleep_wrong_argument_count() {
        let result = native_system_sleep(&[]);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "sleep() expects 1 argument, got 0");
    }

    #[test]
    fn test_sleep_non_number_argument() {
        let args = vec![string!("x")];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "sleep() ms must be a number");
    }

    #[test]
    fn test_sleep_negative_argument() {
        let args = vec![number!(-1.0)];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "sleep() requires a non-negative number of milliseconds"
        );
    }

    #[test]
    fn test_sleep_nan_argument() {
        let args = vec![number!(f64::NAN)];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "sleep() requires a non-negative number of milliseconds"
        );
    }

    #[test]
    fn test_sleep_infinite_argument() {
        let args = vec![number!(f64::INFINITY)];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "sleep() ms is too large");
    }

    #[test]
    fn test_sleep_too_large_argument() {
        let args = vec![number!(1e300)];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "sleep() ms is too large");
    }

    #[test]
    fn test_sleep_too_many_arguments() {
        let args = vec![number!(1.0), number!(2.0)];
        let result = native_system_sleep(&args);

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "sleep() expects 1 argument, got 2");
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn test_sleep_duration_keeps_fractional_milliseconds() {
        assert_eq!(
            sleep_duration(1.5),
            Ok(std::time::Duration::from_micros(1500))
        );
    }
}
