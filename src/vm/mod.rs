use crate::common::method_registry::{BUILTIN_TYPE_NAMES, NativeMethodTable};
use crate::common::runtime_error::RuntimeError;
use crate::common::stdlib::native_loops::NativeLoop;
use crate::common::{CallFrame, Chunk, MethodEntry, ObjClosure, ObjStruct, Upvalue, Value};
use crate::compiler::global_env::GlobalEnv;
use std::cell::RefCell;
#[cfg(feature = "opcode-stats")]
use std::collections::HashMap;
use std::fmt::Debug;
use std::rc::Rc;

mod functions;
mod r#impl;
#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq)]
pub enum InterpretResult {
    Ok,
    CompileError,
    RuntimeError,
    /// `exit(code)` ended the program; not an error.
    Exit(u8),
}

/// The state of a native running in a native frame.
struct NativeFrame {
    /// Length of `call_frames` with this native frame on top.
    depth: usize,
    /// The stack index of the receiver, where the native's result goes.
    result_slot: usize,
    state: NativeLoop,
}

/// An exception handler set up by `BeginTry`.
#[derive(Clone, Copy)]
struct Handler {
    catch_ip: usize,
    /// Length of `call_frames` when the handler was pushed.
    frame_depth: usize,
    stack_height: usize,
}

pub struct VirtualMachine {
    #[cfg(test)]
    pub(crate) call_frames: Vec<CallFrame>,
    #[cfg(not(test))]
    call_frames: Vec<CallFrame>,
    #[cfg(test)]
    pub(crate) stack: Vec<Value>,
    #[cfg(not(test))]
    stack: Vec<Value>,
    /// The running (top) frame's instruction pointer and chunk; its
    /// `CallFrame.ip` is only kept current for the frames below it.
    ip: usize,
    /// The tests `load_tests` found, by name, and the stack height each one
    /// runs at: just above the entry's globals.
    tests: Vec<(String, Rc<ObjClosure>)>,
    test_base: usize,
    /// What `print` and `write` produced while `run_test` ran a test.
    test_output: String,
    /// True only while `run_test` runs; `print` and `write` then write
    /// nothing to stdout.
    holding_test_output: bool,
    /// Absolute stack index of the running frame's local 0.
    frame_base: usize,
    chunk: Rc<Chunk>,
    /// Runtime builtin values (e.g. `args`), stored separately from the
    /// call stack.
    builtin: Vec<Value>,
    #[cfg(any(test, debug_assertions, target_arch = "wasm32"))]
    string_buffer: String,
    structured_errors: Vec<crate::common::errors::CompilationError>,
    runtime_error: Option<RuntimeError>,
    source: String,
    module_sources: std::collections::HashMap<std::path::PathBuf, String>,
    /// Upvalues still pointing at a live stack slot, so closures created
    /// from the same slot share one cell instead of each getting their own.
    /// Ordered by stack slot, lowest first, and holding only open cells.
    open_upvalues: Vec<Rc<RefCell<Upvalue>>>,
    /// Active `try` blocks, innermost last.
    handlers: Vec<Handler>,
    /// The generators resumed by `next()` and not yet suspended or finished,
    /// innermost last, each with the call frame depth it runs at and, when a
    /// for-in loop resumed it, the stack slot stashing its yielded value.
    running_generators: Vec<(usize, Rc<crate::common::ObjGenerator>, Option<usize>)>,
    /// The native frames on the call stack, innermost last. Each has an
    /// entry in `call_frames` running `native_closure`, whose chunk is a lone
    /// `NativeStep`, so a callback returning into it steps the native.
    native_frames: Vec<NativeFrame>,
    native_closure: Rc<ObjClosure>,
    /// How many `call_value` calls are currently nested on the Rust stack.
    native_call_depth: usize,
    /// User methods from `impl` blocks on builtin types, indexed by builtin
    /// type symbol. Struct methods live on the `ObjStruct` instead.
    builtin_methods: [Vec<MethodEntry>; BUILTIN_TYPE_NAMES.len()],
    /// The structs `DefineMethod` appended a method to since the current
    /// REPL line started, so a runtime error can take those methods back.
    /// `None` outside a REPL line.
    method_journal: Option<Vec<Rc<ObjStruct>>>,
    /// Native methods of the builtin types, built from the running
    /// compile's symbol table.
    native_methods: NativeMethodTable,
    /// The `std/random` generator state; it lasts as long as the VM.
    random_state: Option<u64>,
    /// Set by `exit()`; the error it raises is then never handed to a `catch`.
    exit_code: Option<u8>,
    /// Globals, symbols and slot layout the REPL has accumulated so far.
    repl_env: GlobalEnv,
    /// Execution count per instruction name, for the `opcode-stats` histogram.
    #[cfg(feature = "opcode-stats")]
    opcode_counts: HashMap<&'static str, u64>,
    /// Execution count per consecutive instruction-name pair.
    #[cfg(feature = "opcode-stats")]
    opcode_pair_counts: HashMap<(&'static str, &'static str), u64>,
    /// The previously executed instruction's name, for pairing with the next one.
    #[cfg(feature = "opcode-stats")]
    last_opcode: Option<&'static str>,
    /// Whether each opcode, by its byte, has executed, alone or inside a
    /// fused instruction.
    #[cfg(feature = "opcode-stats")]
    executed_opcodes: [bool; 256],
    /// Call count per native, by registry index.
    #[cfg(feature = "opcode-stats")]
    native_call_counts: Vec<u64>,
}

// Test-only methods
#[cfg(test)]
impl VirtualMachine {
    pub(crate) fn run_chunk(&mut self, mut chunk: Chunk) -> InterpretResult {
        chunk.decode();
        use crate::common::method_registry::native_method_table;
        use crate::common::{ObjClosure, ObjFunction};
        use std::rc::Rc;

        self.native_methods = native_method_table(&chunk.symbols);

        // Create a synthetic function for the test chunk
        let test_function = Rc::new(ObjFunction {
            name: "<test>".to_string(),
            arity: 0,
            chunk: Rc::new(chunk),
            is_generator: false,
            ignores_extra_args: false,
        });
        let test_closure = Rc::new(ObjClosure {
            function: test_function,
            upvalues: Vec::new(),
        });

        // Like the script frame: no function object on the stack
        self.push_frame(test_closure, -1);

        self.run_script(0)
    }
}
