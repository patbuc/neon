use crate::common::NativeContext;
use crate::common::stdlib::array_functions;
use crate::common::stdlib::extraction_macros::extract_integer_arg;
use crate::common::{NativeCallError, Value, f64_fits_i64};
use crate::extract_receiver;

/// Rebuilds `args` as `[array, rest...]`, so a materializing method can
/// delegate to the existing Array implementation instead of duplicating it.
fn materialize(args: &[Value], method: &str) -> Result<Vec<Value>, String> {
    let range = extract_receiver!(args, Range, method)?;
    let mut new_args = Vec::with_capacity(args.len());
    new_args.push(Value::new_array(range.elements_upto(usize::MAX)));
    new_args.extend_from_slice(&args[1..]);
    Ok(new_args)
}

/// Native implementation of Range.size()
/// Returns the number of integers the range covers
pub fn native_range_size(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "size() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "size")?;
    Ok(Value::Int(range.len()))
}

/// Native implementation of Range.isEmpty()
/// Returns true if the range covers no integers
pub fn native_range_is_empty(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "isEmpty() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "isEmpty")?;
    Ok(Value::Boolean(range.len() == 0))
}

/// Native implementation of Range.contains(element)
/// True iff element is a Number that is an integer within the range
pub fn native_range_contains(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "contains() expects 1 argument (element), got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "contains")?;
    let contains = match args[1] {
        Value::Int(n) => range.contains(n),
        Value::Number(n) if n.fract() == 0.0 && f64_fits_i64(n) => range.contains(n as i64),
        _ => false,
    };

    Ok(Value::Boolean(contains))
}

/// Native implementation of Range.toArray()
/// Returns a new array of the range's elements
pub fn native_range_to_array(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "toArray() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "toArray")?;
    Ok(Value::new_array(range.elements_upto(usize::MAX)))
}

/// Native implementation of Range.step(k)
/// Returns an array of the range's values, starting at its start and
/// advancing by k each time, honoring the inclusive/exclusive end. A
/// negative k walks down from the start toward the end.
pub fn native_range_step(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "step() expects 1 argument (k), got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "step")?;
    let k = extract_integer_arg(args, 1, "k", "step")?;
    if k == 0 {
        return Err("step() k must not be 0".to_string());
    }

    if k < 0 {
        let end = i128::from(range.end);
        let mut values = Vec::new();
        let mut current = i128::from(range.start);
        while current > end || (range.inclusive && current == end) {
            values.push(Value::Int(current as i64));
            current += i128::from(k);
        }
        return Ok(Value::new_array(values));
    }

    let len = range.len();
    let values = (0..len)
        .step_by(usize::try_from(k).unwrap_or(usize::MAX))
        .map(|i| Value::Int(range.get(i)))
        .collect();
    Ok(Value::new_array(values))
}

/// Native implementation of Range.slice(start, end)
pub fn native_range_slice(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_slice(&materialize(args, "slice")?)
}

/// Native implementation of Range.join(delimiter)
pub fn native_range_join(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_join(&materialize(args, "join")?)
}

/// Native implementation of Range.indexOf(element)
pub fn native_range_index_of(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_index_of(&materialize(args, "indexOf")?)
}

/// Native implementation of Range.sum()
pub fn native_range_sum(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_sum(&materialize(args, "sum")?)
}

/// Native implementation of Range.min()
pub fn native_range_min(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_min(&materialize(args, "min")?)
}

/// Native implementation of Range.max()
pub fn native_range_max(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_max(&materialize(args, "max")?)
}

/// Native implementation of Range.map(fn)
pub fn native_range_map(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_map(vm, &materialize(args, "map")?)
}

/// Native implementation of Range.filter(fn)
pub fn native_range_filter(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_filter(vm, &materialize(args, "filter")?)
}

/// Native implementation of Range.forEach(fn)
pub fn native_range_for_each(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_for_each(vm, &materialize(args, "forEach")?)
}

/// Native implementation of Range.flatMap(fn)
pub fn native_range_flat_map(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_flat_map(vm, &materialize(args, "flatMap")?)
}

/// Native implementation of Range.take(n)
/// Returns a new array of the first n elements, without materializing the
/// whole range first.
pub fn native_range_take(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "take() expects 1 argument (n), got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "take")?;
    let n = extract_integer_arg(args, 1, "n", "take")?;
    if n < 0 {
        return Err(format!("take() n must be non-negative, got {}", n));
    }

    let len = usize::try_from(n).unwrap_or(usize::MAX);
    Ok(Value::new_array(range.elements_upto(len)))
}

/// Native implementation of Range.drop(n)
pub fn native_range_drop(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_drop(&materialize(args, "drop")?)
}

/// Native implementation of Range.first()
/// Returns the range's first value, or nil if it's empty.
pub fn native_range_first(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "first() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "first")?;
    if range.len() == 0 {
        return Ok(Value::Nil);
    }
    Ok(Value::Int(range.get(0)))
}

/// Native implementation of Range.last()
/// Returns the range's last value, or nil if it's empty.
pub fn native_range_last(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "last() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "last")?;
    let len = range.len();
    if len == 0 {
        return Ok(Value::Nil);
    }
    Ok(Value::Int(range.get(len - 1)))
}

/// Native implementation of Range.chunked(n)
pub fn native_range_chunked(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_chunked(&materialize(args, "chunked")?)
}

/// Native implementation of Range.zip(other)
/// Only materializes as many receiver elements as `other` can supply, so a
/// huge range zipped with a short array or range doesn't get built in full.
pub fn native_range_zip(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "zip() expects 1 argument (other), got {}",
            args.len() - 1
        ));
    }

    let range = extract_receiver!(args, Range, "zip")?;
    let other_len = match &args[1] {
        Value::Array(arr) => arr.borrow().len(),
        Value::Range(other) => usize::try_from(other.len()).unwrap_or(usize::MAX),
        other => {
            return Err(format!(
                "zip() other must be an array or range, got {}",
                other.type_name()
            ));
        }
    };

    let limit = other_len.min(usize::try_from(range.len()).unwrap_or(usize::MAX));
    let receiver = Value::new_array(range.elements_upto(limit));
    array_functions::native_array_zip(&[receiver, args[1].clone()])
}

/// Native implementation of Range.withIndex()
pub fn native_range_with_index(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_with_index(&materialize(args, "withIndex")?)
}

/// Native implementation of Range.reduce(initial, fn)
pub fn native_range_reduce(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_reduce(vm, &materialize(args, "reduce")?)
}

/// Native implementation of Range.sortBy(fn)
pub fn native_range_sort_by(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_sort_by(vm, &materialize(args, "sortBy")?)
}

/// Native implementation of Range.minBy(fn)
pub fn native_range_min_by(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_min_by(vm, &materialize(args, "minBy")?)
}

/// Native implementation of Range.maxBy(fn)
pub fn native_range_max_by(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_max_by(vm, &materialize(args, "maxBy")?)
}

/// Native implementation of Range.groupBy(fn)
pub fn native_range_group_by(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_group_by(vm, &materialize(args, "groupBy")?)
}

/// Native implementation of Range.takeWhile(fn)
pub fn native_range_take_while(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_take_while(vm, &materialize(args, "takeWhile")?)
}

/// Native implementation of Range.dropWhile(fn)
pub fn native_range_drop_while(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_drop_while(vm, &materialize(args, "dropWhile")?)
}

/// Native implementation of Range.partition(fn)
pub fn native_range_partition(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_partition(vm, &materialize(args, "partition")?)
}

/// Native implementation of Range.tally()
pub fn native_range_tally(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_tally(&materialize(args, "tally")?)
}

/// Native implementation of Range.distinct()
pub fn native_range_distinct(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_distinct(&materialize(args, "distinct")?)
}

/// Native implementation of Range.scan(initial, fn)
pub fn native_range_scan(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    array_functions::native_array_scan(vm, &materialize(args, "scan")?)
}

/// Native implementation of Range.windowed(n)
pub fn native_range_windowed(args: &[Value]) -> Result<Value, String> {
    array_functions::native_array_windowed(&materialize(args, "windowed")?)
}

fn immutable_error(method: &str) -> String {
    format!(
        "{}() cannot be called on a range: ranges are immutable",
        method
    )
}

/// Native implementation of Range.push(value) - always errors
pub fn native_range_push(_args: &[Value]) -> Result<Value, String> {
    Err(immutable_error("push"))
}

/// Native implementation of Range.pop() - always errors
pub fn native_range_pop(_args: &[Value]) -> Result<Value, String> {
    Err(immutable_error("pop"))
}

/// Native implementation of Range.sort() - always errors
pub fn native_range_sort(_args: &[Value]) -> Result<Value, String> {
    Err(immutable_error("sort"))
}

/// Native implementation of Range.reverse() - always errors
pub fn native_range_reverse(_args: &[Value]) -> Result<Value, String> {
    Err(immutable_error("reverse"))
}
