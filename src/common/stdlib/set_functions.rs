use crate::common::NativeContext;
use crate::common::{MapKey, NativeCallError, SetKey, Value};
use crate::{extract_arg, extract_receiver, is_false_like};
use indexmap::IndexSet;

/// Native implementation of Set.add(element)
/// Adds an element to the set, returns true if added (was not present), false otherwise
pub fn native_set_add(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "add() expects 1 argument (element), got {}",
            args.len() - 1
        ));
    }

    let set_ref = extract_receiver!(args, Set, "add")?;

    let key = MapKey::from_value(&args[1], "set element")?;

    // Add element to set
    let mut set = set_ref.borrow_mut();
    let was_added = set.insert(key);
    Ok(Value::Boolean(was_added))
}

/// Native implementation of Set.remove(element)
/// Removes an element from the set, returns true if removed (was present), false otherwise
pub fn native_set_remove(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "remove() expects 1 argument (element), got {}",
            args.len() - 1
        ));
    }

    let set_ref = extract_receiver!(args, Set, "remove")?;

    let key = MapKey::from_value(&args[1], "set element")?;

    // Remove element from set
    let mut set = set_ref.borrow_mut();
    let was_removed = set.swap_remove(&key);
    Ok(Value::Boolean(was_removed))
}

/// Native implementation of Set.has(element)
/// Returns true if the set contains the element, false otherwise
pub fn native_set_contains(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "contains() expects 1 argument (element), got {}",
            args.len() - 1
        ));
    }

    let set_ref = extract_receiver!(args, Set, "contains")?;

    let key = MapKey::from_value(&args[1], "set element")?;

    // Check if element exists
    let set = set_ref.borrow();
    Ok(Value::Boolean(set.contains(&key)))
}

/// Native implementation of Set.size()
/// Returns the number of elements in the set as a number
pub fn native_set_size(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("size() expects no arguments".to_string());
    }

    let set_ref = extract_receiver!(args, Set, "size")?;
    let set = set_ref.borrow();
    Ok(Value::Int(set.len() as i64))
}

/// Native implementation of Set.isEmpty()
/// Returns true if the set has no elements
pub fn native_set_is_empty(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("isEmpty() expects no arguments".to_string());
    }

    let set_ref = extract_receiver!(args, Set, "isEmpty")?;
    let set = set_ref.borrow();
    Ok(Value::Boolean(set.is_empty()))
}

/// Native implementation of Set.copy()
/// Returns a new set with the same elements in the same order
pub fn native_set_copy(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "copy() expects no arguments, got {}",
            args.len() - 1
        ));
    }

    let set_ref = extract_receiver!(args, Set, "copy")?;
    let elements = set_ref.borrow().clone();
    Ok(Value::new_set(elements))
}

/// Native implementation of Set.clear()
/// Removes all elements from the set, returns nil
pub fn native_set_clear(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("clear() expects no arguments".to_string());
    }

    let set_ref = extract_receiver!(args, Set, "clear")?;
    let mut set = set_ref.borrow_mut();
    set.clear();
    Ok(Value::Nil)
}

/// Native implementation of Set.union(other)
/// Returns a new set with all elements from both sets
pub fn native_set_union(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "union() expects 1 argument (other set), got {}",
            args.len() - 1
        ));
    }

    let set1_ref = extract_receiver!(args, Set, "union")?;
    let set2_ref = extract_arg!(args, 1, Set, "other set", "union")?;

    let set1 = set1_ref.borrow();
    let set2 = set2_ref.borrow();
    let union_set: IndexSet<SetKey> = set1.union(&*set2).cloned().collect();

    Ok(Value::new_set(union_set))
}

/// Native implementation of Set.intersection(other)
/// Returns a new set with only elements common to both sets
pub fn native_set_intersection(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "intersection() expects 1 argument (other set), got {}",
            args.len() - 1
        ));
    }

    let set1_ref = extract_receiver!(args, Set, "intersection")?;
    let set2_ref = extract_arg!(args, 1, Set, "other set", "intersection")?;

    let set1 = set1_ref.borrow();
    let set2 = set2_ref.borrow();
    let intersection_set: IndexSet<SetKey> = set1.intersection(&*set2).cloned().collect();

    Ok(Value::new_set(intersection_set))
}

/// Native implementation of Set.difference(other)
/// Returns a new set with elements in the first set but not in the second
pub fn native_set_difference(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "difference() expects 1 argument (other set), got {}",
            args.len() - 1
        ));
    }

    let set1_ref = extract_receiver!(args, Set, "difference")?;
    let set2_ref = extract_arg!(args, 1, Set, "other set", "difference")?;

    let set1 = set1_ref.borrow();
    let set2 = set2_ref.borrow();
    let difference_set: IndexSet<SetKey> = set1.difference(&*set2).cloned().collect();

    Ok(Value::new_set(difference_set))
}

/// Native implementation of Set.isSubset(other)
/// Returns true if all elements of the first set are in the second set
pub fn native_set_is_subset(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "isSubset() expects 1 argument (other set), got {}",
            args.len() - 1
        ));
    }

    let set1_ref = extract_receiver!(args, Set, "isSubset")?;
    let set2_ref = extract_arg!(args, 1, Set, "other set", "isSubset")?;

    let set1 = set1_ref.borrow();
    let set2 = set2_ref.borrow();
    let is_subset = set1.is_subset(&*set2);

    Ok(Value::Boolean(is_subset))
}

/// Native implementation of Set.toArray()
/// Returns a new array containing all elements from the set
pub fn native_set_to_array(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err("toArray() expects no arguments".to_string());
    }

    let set_ref = extract_receiver!(args, Set, "toArray")?;
    let set = set_ref.borrow();
    let array_elements: Vec<Value> = set.iter().map(MapKey::to_value).collect();

    Ok(Value::new_array(array_elements))
}

/// Snapshots the set's elements in iteration order, so a callback that
/// mutates the receiver doesn't change what is iterated.
fn snapshot_elements(args: &[Value], name: &str) -> Result<(Vec<SetKey>, Value), NativeCallError> {
    if args.len() != 2 {
        return Err(format!(
            "{}() expects 1 argument (function), got {}",
            name,
            args.len() - 1
        )
        .into());
    }

    let set_ref = extract_receiver!(args, Set, name)?;
    let elements: Vec<SetKey> = set_ref.borrow().iter().cloned().collect();
    Ok((elements, args[1].clone()))
}

/// Native implementation of Set.map(fn)
/// Returns a new set of fn(element) for each element; duplicates collapse.
pub fn native_set_map(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "map")?;
    let mut mapped = IndexSet::new();
    for element in elements {
        let result = vm.call_value(callback.clone(), &[element.to_value()])?;
        mapped.insert(MapKey::from_value(&result, "set element")?);
    }
    Ok(Value::new_set(mapped))
}

/// Native implementation of Set.filter(fn)
/// Returns a new set of the elements for which fn is truthy.
pub fn native_set_filter(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "filter")?;
    let mut kept = IndexSet::new();
    for element in elements {
        let result = vm.call_value(callback.clone(), &[element.to_value()])?;
        if !is_false_like!(result) {
            kept.insert(element);
        }
    }
    Ok(Value::new_set(kept))
}

/// Native implementation of Set.forEach(fn)
/// Calls fn with each element in iteration order. Returns nil.
pub fn native_set_for_each(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "forEach")?;
    for element in elements {
        vm.call_value(callback.clone(), &[element.to_value()])?;
    }
    Ok(Value::Nil)
}

/// Native implementation of Set.some(fn)
/// True if fn is truthy for any element, stopping at the first. False on an
/// empty set.
pub fn native_set_some(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "some")?;
    for element in elements {
        let result = vm.call_value(callback.clone(), &[element.to_value()])?;
        if !is_false_like!(result) {
            return Ok(Value::Boolean(true));
        }
    }
    Ok(Value::Boolean(false))
}

/// Native implementation of Set.every(fn)
/// True if fn is truthy for every element, stopping at the first that isn't.
/// True on an empty set.
pub fn native_set_every(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "every")?;
    for element in elements {
        let result = vm.call_value(callback.clone(), &[element.to_value()])?;
        if is_false_like!(result) {
            return Ok(Value::Boolean(false));
        }
    }
    Ok(Value::Boolean(true))
}

/// Native implementation of Set.count(fn)
/// Returns how many elements fn is truthy for.
pub fn native_set_count(
    vm: &mut dyn NativeContext,
    args: &[Value],
) -> Result<Value, NativeCallError> {
    let (elements, callback) = snapshot_elements(args, "count")?;
    let mut count = 0;
    for element in elements {
        let result = vm.call_value(callback.clone(), &[element.to_value()])?;
        if !is_false_like!(result) {
            count += 1;
        }
    }
    Ok(Value::Int(count))
}
