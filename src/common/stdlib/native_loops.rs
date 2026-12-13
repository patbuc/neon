use crate::common::{ObjInstance, ObjStruct, Value};
use crate::is_false_like;
use std::rc::Rc;

/// The state of a native frame: a native that runs its callbacks, or a
/// struct construction that runs its field defaults.
#[derive(Debug)]
pub(crate) enum NativeLoop {
    Map(MapLoop),
    Filter(FilterLoop),
    Reduce(ReduceLoop),
    ForEach(ForEachLoop),
    Instantiate(InstantiateLoop),
}

/// `map`'s state: a snapshot of the elements taken at the start, so a
/// callback that mutates the receiver doesn't change what is iterated, and
/// the results so far. `next` is the index of the element to call back with.
#[derive(Debug)]
pub(crate) struct MapLoop {
    elements: Vec<Value>,
    mapped: Vec<Value>,
    next: usize,
    callback: Value,
}

/// `filter`'s state: a snapshot of the elements and the ones kept so far.
/// `next` is the index of the element to call back with.
#[derive(Debug)]
pub(crate) struct FilterLoop {
    elements: Vec<Value>,
    kept: Vec<Value>,
    next: usize,
    callback: Value,
}

/// `reduce`'s state: a snapshot of the elements and the accumulator, which
/// is `Nil` while a callback call holds it.
#[derive(Debug)]
pub(crate) struct ReduceLoop {
    elements: Vec<Value>,
    next: usize,
    accumulator: Value,
    callback: Value,
}

/// `forEach`'s state: a snapshot of the elements.
#[derive(Debug)]
pub(crate) struct ForEachLoop {
    elements: Vec<Value>,
    next: usize,
    callback: Value,
}

/// A struct construction's state: the fields filled so far, the positional
/// arguments first. The next field to fill is `fields.len()`.
#[derive(Debug)]
pub(crate) struct InstantiateLoop {
    r#struct: Rc<ObjStruct>,
    fields: Vec<Value>,
}

/// What a native frame does next.
pub(crate) enum LoopStep {
    /// Call `callee` with the first `argc` of `args`, then step again with
    /// its result.
    Call {
        callee: Value,
        args: [Value; 2],
        argc: usize,
    },
    /// The native's result.
    Done(Value),
}

impl NativeLoop {
    pub(crate) fn map(elements: Vec<Value>, callback: Value) -> Self {
        NativeLoop::Map(MapLoop {
            mapped: Vec::with_capacity(elements.len()),
            elements,
            next: 0,
            callback,
        })
    }

    pub(crate) fn filter(elements: Vec<Value>, callback: Value) -> Self {
        NativeLoop::Filter(FilterLoop {
            kept: Vec::new(),
            elements,
            next: 0,
            callback,
        })
    }

    pub(crate) fn reduce(elements: Vec<Value>, initial: Value, callback: Value) -> Self {
        NativeLoop::Reduce(ReduceLoop {
            elements,
            next: 0,
            accumulator: initial,
            callback,
        })
    }

    pub(crate) fn for_each(elements: Vec<Value>, callback: Value) -> Self {
        NativeLoop::ForEach(ForEachLoop {
            elements,
            next: 0,
            callback,
        })
    }

    pub(crate) fn instantiate(r#struct: Rc<ObjStruct>, fields: Vec<Value>) -> Self {
        NativeLoop::Instantiate(InstantiateLoop { r#struct, fields })
    }

    /// Folds the last callback's result (none on the first step) into the
    /// state and returns the next action.
    pub(crate) fn step(&mut self, returned: Option<Value>) -> LoopStep {
        match self {
            NativeLoop::Map(state) => {
                state.mapped.extend(returned);
                match state.elements.get_mut(state.next) {
                    Some(element) => {
                        state.next += 1;
                        LoopStep::Call {
                            callee: state.callback.clone(),
                            args: [std::mem::replace(element, Value::Nil), Value::Nil],
                            argc: 1,
                        }
                    }
                    None => LoopStep::Done(Value::new_array(std::mem::take(&mut state.mapped))),
                }
            }
            NativeLoop::Filter(state) => {
                if let Some(result) = returned
                    && !is_false_like!(result)
                {
                    state.kept.push(state.elements[state.next - 1].clone());
                }
                match state.elements.get(state.next) {
                    Some(element) => {
                        state.next += 1;
                        LoopStep::Call {
                            callee: state.callback.clone(),
                            args: [element.clone(), Value::Nil],
                            argc: 1,
                        }
                    }
                    None => LoopStep::Done(Value::new_array(std::mem::take(&mut state.kept))),
                }
            }
            NativeLoop::Reduce(state) => {
                if let Some(result) = returned {
                    state.accumulator = result;
                }
                match state.elements.get_mut(state.next) {
                    Some(element) => {
                        state.next += 1;
                        LoopStep::Call {
                            callee: state.callback.clone(),
                            args: [
                                std::mem::replace(&mut state.accumulator, Value::Nil),
                                std::mem::replace(element, Value::Nil),
                            ],
                            argc: 2,
                        }
                    }
                    None => LoopStep::Done(std::mem::replace(&mut state.accumulator, Value::Nil)),
                }
            }
            NativeLoop::ForEach(state) => match state.elements.get_mut(state.next) {
                Some(element) => {
                    state.next += 1;
                    LoopStep::Call {
                        callee: state.callback.clone(),
                        args: [std::mem::replace(element, Value::Nil), Value::Nil],
                        argc: 1,
                    }
                }
                None => LoopStep::Done(Value::Nil),
            },
            NativeLoop::Instantiate(state) => {
                state.fields.extend(returned);
                let index = state.fields.len();
                if index == state.r#struct.fields.len() {
                    return LoopStep::Done(Value::new_instance(ObjInstance {
                        r#struct: Rc::clone(&state.r#struct),
                        fields: std::mem::take(&mut state.fields),
                    }));
                }
                let Some(default) = state.r#struct.default(index) else {
                    unreachable!("positional_minimum covers every field without a default")
                };
                LoopStep::Call {
                    callee: Value::Closure(default),
                    args: [Value::Nil, Value::Nil],
                    argc: 0,
                }
            }
        }
    }
}
