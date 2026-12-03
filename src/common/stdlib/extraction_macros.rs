//! Macros for extracting typed values from stdlib function arguments
//!
//! This module provides macros to eliminate boilerplate code when extracting
//! typed receivers and arguments from the `Value` enum in native stdlib functions.
//!
//! # Usage Examples
//!
//! ```ignore
//! // Extract a string receiver (args[0])
//! let string = extract_receiver!(args, String, "len")?;
//!
//! // Extract an array receiver
//! let array_ref = extract_receiver!(args, Array, "push")?;
//!
//! // Extract a number argument at index 1
//! let index = extract_arg!(args, 1, Number, "index", "substring")?;
//!
//! // Extract a string value (as &str)
//! let delimiter = extract_string_value!(args, 1, "delimiter", "split")?;
//! ```

/// Extract a typed receiver (args[0]) from the arguments slice.
///
/// Returns a `Result` with the extracted typed reference or an error message.
///
/// # Supported Types
///
/// - `String` → `&Rc<ObjString>`
/// - `Array` → `&Rc<RefCell<Vec<Value>>>`
/// - `Map` → `&Rc<RefCell<IndexMap<MapKey, Value>>>`
/// - `Set` → `&Rc<RefCell<IndexSet<SetKey>>>`
/// - `File` → `&Rc<String>`
/// - `Number` → `f64`
/// - `Boolean` → `bool`
/// - `Range` → `&Rc<ObjRange>`
///
/// # Examples
///
/// ```ignore
/// let string = extract_receiver!(args, String, "len")?;
/// let array_ref = extract_receiver!(args, Array, "push")?;
/// let num = extract_receiver!(args, Number, "abs")?;
/// ```
#[macro_export]
macro_rules! extract_receiver {
    // String extraction
    ($args:expr, String, $method:expr) => {
        match $args.get(0) {
            Some(Value::String(s)) => Ok(s),
            Some(_) => Err(format!("{}() can only be called on strings", $method)),
            None => Err(format!("{}() can only be called on strings", $method)),
        }
    };

    // Array extraction
    ($args:expr, Array, $method:expr) => {
        match $args.get(0) {
            Some(Value::Array(arr)) => Ok(arr),
            Some(_) => Err(format!("{}() can only be called on arrays", $method)),
            None => Err(format!("{}() can only be called on arrays", $method)),
        }
    };

    // Map extraction
    ($args:expr, Map, $method:expr) => {
        match $args.get(0) {
            Some(Value::Map(m)) => Ok(m),
            Some(_) => Err(format!("{}() can only be called on maps", $method)),
            None => Err(format!("{}() can only be called on maps", $method)),
        }
    };

    // Set extraction
    ($args:expr, Set, $method:expr) => {
        match $args.get(0) {
            Some(Value::Set(s)) => Ok(s),
            Some(_) => Err(format!("{}() can only be called on sets", $method)),
            None => Err(format!("{}() can only be called on sets", $method)),
        }
    };

    // File extraction
    ($args:expr, File, $method:expr) => {
        match $args.get(0) {
            Some(Value::File(f)) => Ok(f),
            Some(_) => Err(format!("{}() can only be called on File objects", $method)),
            None => Err(format!("{}() can only be called on File objects", $method)),
        }
    };

    // Error extraction
    ($args:expr, Error, $method:expr) => {
        match $args.get(0) {
            Some(Value::Error(e)) => Ok(e),
            Some(_) => Err(format!("{}() can only be called on errors", $method)),
            None => Err(format!("{}() can only be called on errors", $method)),
        }
    };

    // Generator extraction
    ($args:expr, Generator, $method:expr) => {
        match $args.get(0) {
            Some(Value::Generator(g)) => Ok(g),
            Some(_) => Err(format!("{}() can only be called on generators", $method)),
            None => Err(format!("{}() can only be called on generators", $method)),
        }
    };

    // Number extraction (direct from Value)
    ($args:expr, Number, $method:expr) => {
        match $args.get(0) {
            Some(Value::Number(n)) => Ok(*n),
            Some(Value::Int(i)) => Ok(*i as f64),
            Some(_) => Err(format!("{}() can only be called on numbers", $method)),
            None => Err(format!("{}() can only be called on numbers", $method)),
        }
    };

    // Boolean extraction (direct from Value)
    ($args:expr, Boolean, $method:expr) => {
        match $args.get(0) {
            Some(Value::Boolean(b)) => Ok(*b),
            Some(_) => Err(format!("{}() can only be called on booleans", $method)),
            None => Err(format!("{}() can only be called on booleans", $method)),
        }
    };

    // Range extraction
    ($args:expr, Range, $method:expr) => {
        match $args.get(0) {
            Some(Value::Range(r)) => Ok(r),
            Some(_) => Err(format!("{}() can only be called on ranges", $method)),
            None => Err(format!("{}() can only be called on ranges", $method)),
        }
    };

    // Deque extraction
    ($args:expr, Deque, $method:expr) => {
        match $args.get(0) {
            Some(Value::Deque(deque)) => Ok(deque),
            Some(_) => Err(format!("{}() can only be called on deques", $method)),
            None => Err(format!("{}() can only be called on deques", $method)),
        }
    };

    // PriorityQueue extraction
    ($args:expr, PriorityQueue, $method:expr) => {
        match $args.get(0) {
            Some(Value::PriorityQueue(pq)) => Ok(pq),
            Some(_) => Err(format!(
                "{}() can only be called on priority queues",
                $method
            )),
            None => Err(format!(
                "{}() can only be called on priority queues",
                $method
            )),
        }
    };
}

/// Extract a typed argument at a specific index.
///
/// Returns a `Result` with the extracted typed reference or an error message.
///
/// # Supported Types
///
/// - `String` → `&Rc<ObjString>`
/// - `Number` → `f64`
/// - `Set` → `&Rc<RefCell<IndexSet<SetKey>>>`
/// - `Array` → `&Rc<RefCell<Vec<Value>>>`
///
/// # Examples
///
/// ```ignore
/// let delimiter = extract_arg!(args, 1, String, "delimiter", "split")?;
/// let index = extract_arg!(args, 1, Number, "index", "substring")?;
/// let other_set = extract_arg!(args, 1, Set, "other set", "union")?;
/// ```
///
/// # New calling convention
/// With unified calling [receiver, args...], indices are direct (no +1 offset)
#[macro_export]
macro_rules! extract_arg {
    // String argument
    ($args:expr, $idx:expr, String, $arg_name:expr, $method:expr) => {
        match $args.get($idx) {
            Some(Value::String(s)) => Ok(s),
            Some(_) => Err(format!("{}() {} must be a string", $method, $arg_name)),
            None => Err(format!(
                "{}() missing required argument: {}",
                $method, $arg_name
            )),
        }
    };

    // Number argument
    ($args:expr, $idx:expr, Number, $arg_name:expr, $method:expr) => {
        match $args.get($idx) {
            Some(Value::Number(n)) => Ok(*n),
            Some(Value::Int(i)) => Ok(*i as f64),
            Some(_) => Err(format!("{}() {} must be a number", $method, $arg_name)),
            None => Err(format!(
                "{}() missing required argument: {}",
                $method, $arg_name
            )),
        }
    };

    // Set argument
    ($args:expr, $idx:expr, Set, $arg_name:expr, $method:expr) => {
        match $args.get($idx) {
            Some(Value::Set(s)) => Ok(s),
            Some(_) => Err(format!("{}() {} must be a set", $method, $arg_name)),
            None => Err(format!(
                "{}() missing required argument: {}",
                $method, $arg_name
            )),
        }
    };

    // Array argument
    ($args:expr, $idx:expr, Array, $arg_name:expr, $method:expr) => {
        match $args.get($idx) {
            Some(Value::Array(arr)) => Ok(arr),
            Some(_) => Err(format!("{}() {} must be an array", $method, $arg_name)),
            None => Err(format!(
                "{}() missing required argument: {}",
                $method, $arg_name
            )),
        }
    };
}

/// Extract the &str value from a String argument.
///
/// This is a convenience macro that combines `extract_arg!` with unwrapping
/// the inner string value, which is a common pattern in string operations.
///
/// # Example
///
/// ```ignore
/// // Instead of:
/// let string = extract_arg!(args, 1, String, "delimiter", "split")?;
/// let delimiter = string.as_str();
///
/// // Use:
/// let delimiter = extract_string_value!(args, 1, "delimiter", "split");
/// ```
#[macro_export]
macro_rules! extract_string_value {
    ($args:expr, $idx:expr, $arg_name:expr, $method:expr) => {{ extract_arg!($args, $idx, String, $arg_name, $method)?.as_str() }};
}

/// Extract an integer argument (an `Int`, or a `Number` with no fractional
/// part), shared by any native that needs a whole-number argument.
pub(crate) fn extract_integer_arg(
    args: &[crate::common::Value],
    idx: usize,
    arg_name: &str,
    method: &str,
) -> Result<i64, String> {
    use crate::common::{Value, f64_fits_i64};
    match args.get(idx) {
        Some(Value::Int(i)) => Ok(*i),
        Some(Value::Number(n)) if n.fract() == 0.0 && f64_fits_i64(*n) => Ok(*n as i64),
        Some(Value::Number(n)) if n.fract() == 0.0 => {
            Err(format!("{}() {} out of range: {}", method, arg_name, n))
        }
        Some(Value::Number(n)) => Err(format!(
            "{}() {} must be an integer, got {}",
            method, arg_name, n
        )),
        Some(_) => Err(format!("{}() {} must be an integer", method, arg_name)),
        None => Err(format!(
            "{}() missing required argument: {}",
            method, arg_name
        )),
    }
}
