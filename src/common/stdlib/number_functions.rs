use crate::common::{Value, f64_fits_i64};
use crate::{extract_receiver, string};

#[allow(clippy::expect_used)]
fn int_to_radix(n: i64, radix: u64) -> String {
    let mut magnitude = n.unsigned_abs();
    let mut digits = Vec::new();
    loop {
        let digit = (magnitude % radix) as u32;
        digits.push(char::from_digit(digit, radix as u32).expect("digit is below the radix"));
        magnitude /= radix;
        if magnitude == 0 {
            break;
        }
    }
    if n < 0 {
        digits.push('-');
    }
    digits.iter().rev().collect()
}

/// Native implementation of Number.toString()
/// Converts a number to its string representation
/// Removes the trailing ".0" for integer values; an int receiver with a
/// radix argument (2 to 36) is written in that base
pub fn native_number_to_string(args: &[Value]) -> Result<Value, String> {
    if args.len() > 2 {
        return Err(format!(
            "toString() expects 0 or 1 arguments (radix), got {}",
            args.len() - 1
        ));
    }
    if let Some(radix) = args.get(1) {
        let radix = match radix {
            Value::Int(r) if (2..=36).contains(r) => *r as u64,
            _ => return Err("toString() radix must be an integer from 2 to 36".to_string()),
        };
        let Some(Value::Int(n)) = args.first() else {
            return Err("toString() with a radix requires an integer receiver".to_string());
        };
        return Ok(string!(int_to_radix(*n, radix)));
    }
    if let Some(Value::Int(n)) = args.first() {
        return Ok(string!(n.to_string()));
    }
    let num = extract_receiver!(args, Number, "toString")?;
    let num_str = if num.fract() == 0.0 && num.is_finite() {
        // Integer value: format without decimal point
        format!("{:.0}", num)
    } else {
        // Decimal value: use standard formatting
        num.to_string()
    };
    Ok(string!(num_str))
}

/// Native implementation of Number.toInt()
/// An int receiver is returned as is; a float truncates toward zero and
/// errors if the result doesn't fit in `i64` or is NaN/infinite.
pub fn native_number_to_int(args: &[Value]) -> Result<Value, String> {
    match args.first() {
        Some(Value::Int(n)) => Ok(Value::Int(*n)),
        Some(Value::Number(n)) => {
            if !f64_fits_i64(n.trunc()) {
                return Err("toInt() result is out of range".to_string());
            }
            Ok(Value::Int(n.trunc() as i64))
        }
        _ => Err("toInt() can only be called on numbers".to_string()),
    }
}

/// Native implementation of Number.toFloat()
/// Returns the value as a float, converting an int exactly where possible.
pub fn native_number_to_float(args: &[Value]) -> Result<Value, String> {
    match args.first() {
        Some(Value::Int(n)) => Ok(Value::Number(*n as f64)),
        Some(Value::Number(n)) => Ok(Value::Number(*n)),
        _ => Err("toFloat() can only be called on numbers".to_string()),
    }
}
