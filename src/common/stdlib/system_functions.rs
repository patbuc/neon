use crate::common::constants::VARIADIC_ARITY;
use crate::common::{NativeCallError, NativeContext, Value};
use crate::{extract_arg, is_false_like};

/// Joins print() arguments with spaces, the shared formatting used for stdout
/// and stderr output and for the in-VM output buffer (used in tests and on wasm).
pub fn format_print_args(args: &[Value]) -> String {
    args.iter()
        .map(|v: &Value| v.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(not(target_arch = "wasm32"))]
fn write_stream(mut stream: impl std::io::Write, text: &str) -> Result<(), String> {
    match stream
        .write_all(text.as_bytes())
        .and_then(|()| stream.flush())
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
    write_stream(std::io::stdout(), &format!("{}\n", format_print_args(args)))?;

    Ok(Value::Nil)
}

/// Native implementation of write(): like print(), without the trailing newline.
pub fn native_system_write(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("write() expects at least 1 argument".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    write_stream(std::io::stdout(), &format_print_args(args))?;

    Ok(Value::Nil)
}

/// Native implementation of eprint(): like print(), but to stderr.
pub fn native_system_eprint(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() {
        return Err("eprint() expects at least 1 argument".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    write_stream(std::io::stderr(), &format!("{}\n", format_print_args(args)))?;

    Ok(Value::Nil)
}

/// Native implementation of exit(code): asks the VM to end the program with
/// `code` (default 0, an Int from 0 to 255). The error it returns only
/// unwinds the run; the VM never reports it.
pub fn native_system_exit(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    if args.len() > 1 {
        return Err(format!("exit() expects 0 or 1 arguments, got {}", args.len()).into());
    }
    let code = match args.first() {
        None => 0,
        Some(Value::Int(n)) if (0..=255).contains(n) => *n as u8,
        Some(Value::Int(n)) => {
            return Err(format!("exit() code must be from 0 to 255, got {}", n).into());
        }
        Some(other) => {
            return Err(
                format!("exit() expects an integer code, got {}", other.type_name()).into(),
            );
        }
    };
    vm.request_exit(code);
    Err("exit".to_string().into())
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

/// Native implementation of assertThrows(f): calls the zero-argument function
/// `f` and returns what it threw, or errors if it returned.
pub fn native_system_assert_throws(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let [f] = args else {
        return Err(format!("assertThrows() expects 1 argument, got {}", args.len()).into());
    };
    let arity = match f {
        Value::Closure(closure) => closure.function.arity,
        Value::NativeFunction(native) if native.arity == VARIADIC_ARITY => 0,
        Value::NativeFunction(native) => native.arity,
        other => {
            return Err(format!(
                "assertThrows() expects a function, got {}",
                other.type_name()
            )
            .into());
        }
    };
    if arity > 0 {
        return Err(format!(
            "assertThrows() expects a function with no parameters, got one with {}",
            arity
        )
        .into());
    }
    match vm.call_value_catching(f.clone())? {
        Some(caught) => Ok(caught),
        None => Err("assertion failed: expected an error".to_string().into()),
    }
}

/// Native behind a comparison `assert`. Called as `(left, right, cond, message)`; a
/// failure appends both operand values to the message.
pub fn native_system_assert_compare(args: &[Value]) -> Result<Value, String> {
    let [left, right, cond, _] = args else {
        return Err(format!(
            "assert() expects 4 arguments here, got {}",
            args.len()
        ));
    };
    let message = extract_arg!(args, 3, String, "message", "assert")?;
    if is_false_like!(cond) {
        return Err(format!("{message} (left: {left}, right: {right})"));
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
    fn test_assert_comparison_operands() {
        let args = [number!(3.0), number!(4.0), boolean!(false), string!("boom")];
        assert_eq!(
            native_system_assert_compare(&args).unwrap_err(),
            "boom (left: 3, right: 4)"
        );
        let args = [number!(3.0), number!(3.0), boolean!(true), string!("boom")];
        assert_eq!(native_system_assert_compare(&args).unwrap(), Value::Nil);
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
