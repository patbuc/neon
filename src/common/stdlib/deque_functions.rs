use crate::common::Value;
use crate::common::stdlib::extraction_macros::extract_integer_arg;
use crate::extract_receiver;

/// Native implementation of `deque.new()`.
pub fn native_deque_constructor(args: &[Value]) -> Result<Value, String> {
    if !args.is_empty() {
        return Err(format!(
            "deque.new() expects 0 arguments, got {}",
            args.len()
        ));
    }

    Ok(Value::new_deque())
}

/// Native implementation of Deque.pushBack(value). Returns nil.
pub fn native_deque_push_back(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "pushBack() expects 1 argument (value), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "pushBack")?;
    deque.borrow_mut().push_back(args[1].clone());
    Ok(Value::Nil)
}

/// Native implementation of Deque.pushFront(value). Returns nil.
pub fn native_deque_push_front(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "pushFront() expects 1 argument (value), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "pushFront")?;
    deque.borrow_mut().push_front(args[1].clone());
    Ok(Value::Nil)
}

/// Native implementation of Deque.popFront(). Returns nil if empty.
pub fn native_deque_pop_front(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "popFront() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "popFront")?;
    Ok(deque.borrow_mut().pop_front().unwrap_or(Value::Nil))
}

/// Native implementation of Deque.popBack(). Returns nil if empty.
pub fn native_deque_pop_back(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "popBack() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "popBack")?;
    Ok(deque.borrow_mut().pop_back().unwrap_or(Value::Nil))
}

/// Native implementation of Deque.peekFront(). Returns nil if empty.
pub fn native_deque_peek_front(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "peekFront() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "peekFront")?;
    Ok(deque.borrow().front().cloned().unwrap_or(Value::Nil))
}

/// Native implementation of Deque.peekBack(). Returns nil if empty.
pub fn native_deque_peek_back(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "peekBack() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "peekBack")?;
    Ok(deque.borrow().back().cloned().unwrap_or(Value::Nil))
}

/// Native implementation of Deque.size().
pub fn native_deque_size(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "size() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "size")?;
    Ok(Value::Int(deque.borrow().len() as i64))
}

/// Native implementation of Deque.isEmpty().
pub fn native_deque_is_empty(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "isEmpty() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "isEmpty")?;
    Ok(Value::Boolean(deque.borrow().is_empty()))
}

/// Native implementation of Deque.rotate(n). Moves n elements from the back to
/// the front (from the front to the back if n is negative). Returns nil.
pub fn native_deque_rotate(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "rotate() expects 1 argument (n), got {}",
            args.len() - 1
        ));
    }

    let deque = extract_receiver!(args, Deque, "rotate")?;
    let n = extract_integer_arg(args, 1, "n", "rotate")?;
    let mut deque = deque.borrow_mut();
    if !deque.is_empty() {
        let steps = n.rem_euclid(deque.len() as i64);
        deque.rotate_right(steps as usize);
    }
    Ok(Value::Nil)
}
