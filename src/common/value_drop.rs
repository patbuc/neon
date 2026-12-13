//! Bounds the Rust recursion of freeing nested values, so a deep chain does
//! not overflow the stack when its last reference goes.

use super::Value;
use std::cell::{Cell, RefCell};
use std::mem;
use std::rc::Rc;

/// Nested container frees allowed before the next one is deferred.
const MAX_DEPTH: u32 = 100;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static DEFERRED: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

impl Drop for Value {
    #[inline(always)]
    fn drop(&mut self) {
        if matches!(
            self,
            Value::Number(_) | Value::Int(_) | Value::Boolean(_) | Value::Nil
        ) {
            return;
        }
        if solely_owned_container(self) {
            free_container(self);
        }
    }
}

#[inline(always)]
fn solely_owned_container(value: &Value) -> bool {
    match value {
        Value::Instance(rc) => Rc::strong_count(rc) == 1,
        Value::EnumVariant(rc) => Rc::strong_count(rc) == 1,
        Value::Array(rc) => Rc::strong_count(rc) == 1,
        Value::Map(rc) => Rc::strong_count(rc) == 1,
        Value::Set(rc) => Rc::strong_count(rc) == 1,
        Value::PriorityQueue(rc) => Rc::strong_count(rc) == 1,
        Value::Deque(rc) => Rc::strong_count(rc) == 1,
        Value::Closure(rc) => Rc::strong_count(rc) == 1 && !rc.upvalues.is_empty(),
        Value::Generator(rc) => Rc::strong_count(rc) == 1,
        _ => false,
    }
}

#[inline(never)]
fn free_container(value: &mut Value) {
    let depth = DEPTH.get();
    if depth >= MAX_DEPTH {
        let deferred = mem::replace(value, Value::Nil);
        DEFERRED.with_borrow_mut(|list| list.push(deferred));
        return;
    }
    DEPTH.set(depth + 1);
    free_children(value);
    DEPTH.set(depth);
    if depth == 0 {
        drain_deferred();
    }
}

fn free_children(value: &mut Value) {
    match value {
        Value::Instance(rc) => rc.borrow_mut().fields.clear(),
        Value::EnumVariant(rc) => {
            if let Some(variant) = Rc::get_mut(rc) {
                variant.fields.clear();
            }
        }
        Value::Array(rc) => rc.borrow_mut().clear(),
        Value::Deque(rc) => rc.borrow_mut().clear(),
        Value::Map(rc) => rc.borrow_mut().clear(),
        Value::Set(rc) => rc.borrow_mut().clear(),
        Value::PriorityQueue(rc) => rc.borrow_mut().heap.clear(),
        Value::Closure(rc) => {
            if let Some(closure) = Rc::get_mut(rc) {
                closure.upvalues.clear();
            }
        }
        Value::Generator(rc) => {
            if let Some(generator) = Rc::get_mut(rc) {
                generator.segment.borrow_mut().clear();
                generator.upvalues.borrow_mut().clear();
                if let Some(closure) = Rc::get_mut(&mut generator.closure) {
                    closure.upvalues.clear();
                }
            }
        }
        _ => {}
    }
}

/// Runs at depth 1 so the frees it starts never drain; each pop releases
/// the list before the value drops, since that drop can push to it. The
/// emptied list gives back its buffer, which a wide container can grow large.
fn drain_deferred() {
    let Some(first) = DEFERRED.with_borrow_mut(Vec::pop) else {
        return;
    };
    DEPTH.set(1);
    drop(first);
    while let Some(value) = DEFERRED.with_borrow_mut(Vec::pop) {
        drop(value);
    }
    DEFERRED.set(Vec::new());
    DEPTH.set(0);
}
