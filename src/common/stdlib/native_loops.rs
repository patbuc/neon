use crate::common::Value;

/// The loop state of a native that runs its callbacks in a native frame.
#[derive(Debug)]
pub(crate) enum NativeLoop {
    Map(MapLoop),
}

/// `map`'s state: a snapshot of the elements taken at the start, so a
/// callback that mutates the receiver doesn't change what is iterated, and
/// the results so far. The next element's index is `mapped.len()`.
#[derive(Debug)]
pub(crate) struct MapLoop {
    elements: Vec<Value>,
    mapped: Vec<Value>,
    callback: Value,
}

/// What a native frame does next.
pub(crate) enum LoopStep {
    /// Call `callee` with `arg`, then step again with its result.
    Call { callee: Value, arg: Value },
    /// The native's result.
    Done(Value),
}

impl NativeLoop {
    pub(crate) fn map(elements: Vec<Value>, callback: Value) -> Self {
        NativeLoop::Map(MapLoop {
            mapped: Vec::with_capacity(elements.len()),
            elements,
            callback,
        })
    }

    /// Folds the last callback's result (none on the first step) into the
    /// state and returns the next action.
    pub(crate) fn step(&mut self, returned: Option<Value>) -> LoopStep {
        match self {
            NativeLoop::Map(state) => {
                state.mapped.extend(returned);
                match state.elements.get_mut(state.mapped.len()) {
                    Some(element) => LoopStep::Call {
                        callee: state.callback.clone(),
                        arg: std::mem::replace(element, Value::Nil),
                    },
                    None => LoopStep::Done(Value::new_array(std::mem::take(&mut state.mapped))),
                }
            }
        }
    }
}
