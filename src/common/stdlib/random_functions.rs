use crate::common::{NativeCallError, NativeContext, Value};

/// Native build: seed from the system clock on first use.
#[cfg(not(target_arch = "wasm32"))]
fn initial_state() -> Result<u64, String> {
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("random: cannot read the system clock: {}", e))?
        .as_nanos();
    Ok(nanos as u64)
}

/// The browser build has no clock, so the user must seed.
#[cfg(target_arch = "wasm32")]
fn initial_state() -> Result<u64, String> {
    Err(
        "random: call random.seed(n) first: the browser build has no clock to seed from"
            .to_string(),
    )
}

/// Returns the generator state, seeding it on first use.
fn ensure_seeded(state: &mut Option<u64>) -> Result<u64, String> {
    match *state {
        Some(current) => Ok(current),
        None => {
            let initial = initial_state()?;
            *state = Some(initial);
            Ok(initial)
        }
    }
}

/// splitmix64: the next 64 random bits.
fn next_u64(state: &mut Option<u64>) -> Result<u64, String> {
    let next = ensure_seeded(state)?.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *state = Some(next);

    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    Ok(z ^ (z >> 31))
}

/// Uniform in 0..span (span > 0), rejecting the biased low end of the u64 range.
fn below(state: &mut Option<u64>, span: u64) -> Result<u64, String> {
    let threshold = span.wrapping_neg() % span;
    loop {
        let r = next_u64(state)?;
        if r >= threshold {
            return Ok(r % span);
        }
    }
}

fn expect_args(name: &str, args: &[Value], count: usize) -> Result<(), String> {
    if args.len() != count {
        return Err(format!(
            "random.{}: expects {} argument{}, got {}",
            name,
            count,
            if count == 1 { "" } else { "s" },
            args.len()
        ));
    }
    Ok(())
}

/// Native implementation of random.seed(n)
/// Restarts the sequence from an Int seed
pub fn native_random_seed(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    expect_args("seed", args, 1)?;
    match &args[0] {
        Value::Int(n) => {
            *vm.random_state() = Some(*n as u64);
            Ok(Value::Nil)
        }
        other => Err(format!(
            "random.seed: expected an integer, got {}",
            other.type_name()
        )
        .into()),
    }
}

/// Native implementation of random.int(lo, hi)
/// Returns an Int with lo <= x < hi
pub fn native_random_int(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    ensure_seeded(vm.random_state())?;
    expect_args("int", args, 2)?;
    let (Value::Int(lo), Value::Int(hi)) = (&args[0], &args[1]) else {
        let (name, bad) = match &args[0] {
            Value::Int(_) => ("hi", &args[1]),
            bad => ("lo", bad),
        };
        return Err(format!(
            "random.int: {} must be an integer, got {}",
            name,
            bad.type_name()
        )
        .into());
    };
    if lo >= hi {
        return Err(format!("random.int: lo must be less than hi, got {} and {}", lo, hi).into());
    }

    let span = (*hi as i128 - *lo as i128) as u64;
    let offset = below(vm.random_state(), span)?;
    Ok(Value::Int((*lo as i128 + offset as i128) as i64))
}

/// Native implementation of random.float()
/// Returns a Number with 0 <= x < 1
pub fn native_random_float(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    ensure_seeded(vm.random_state())?;
    expect_args("float", args, 0)?;
    let bits = next_u64(vm.random_state())? >> 11;
    Ok(Value::Number(bits as f64 / (1u64 << 53) as f64))
}

/// Native implementation of random.choice(xs)
/// Returns a random element of a non-empty Array
pub fn native_random_choice(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    ensure_seeded(vm.random_state())?;
    expect_args("choice", args, 1)?;
    let Value::Array(array) = &args[0] else {
        return Err(format!(
            "random.choice: expected an array, got {}",
            args[0].type_name()
        )
        .into());
    };
    let array = array.borrow();
    if array.is_empty() {
        return Err("random.choice: cannot choose from an empty array"
            .to_string()
            .into());
    }
    Ok(array[below(vm.random_state(), array.len() as u64)? as usize].clone())
}

/// Native implementation of random.shuffle(xs)
/// Shuffles an Array in place (Fisher-Yates) and returns it
pub fn native_random_shuffle(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    ensure_seeded(vm.random_state())?;
    expect_args("shuffle", args, 1)?;
    let Value::Array(array) = &args[0] else {
        return Err(format!(
            "random.shuffle: expected an array, got {}",
            args[0].type_name()
        )
        .into());
    };
    let mut array = array.borrow_mut();
    for i in (1..array.len()).rev() {
        let j = below(vm.random_state(), i as u64 + 1)? as usize;
        array.swap(i, j);
    }
    Ok(args[0].clone())
}
