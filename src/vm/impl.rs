use crate::common::chunk::Instr;
#[cfg(feature = "opcode-stats")]
use crate::common::method_registry::NATIVE_METHODS;
use crate::common::method_registry::native_method_table;
use crate::common::runtime_error::{RuntimeError, TRACE_EDGE_FRAMES, TraceFrame};
use crate::common::{
    CallFrame, Chunk, GeneratorState, ObjClosure, ObjError, ObjFunction, ObjGenerator, Value,
};
use crate::compiler::Compiler;
use crate::compiler::compiler_impl::Compiled;
use crate::compiler::global_env::GlobalEnv;
use crate::compiler::module_graph::EntryLocation;
use crate::vm::functions::{Comparison, OpResult};
use crate::vm::{Handler, InterpretResult, VirtualMachine};
use crate::{boolean, common, is_false_like, nil};
#[cfg(not(target_arch = "wasm32"))]
use log::info;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

impl Default for VirtualMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualMachine {
    pub fn with_args(args: Vec<String>) -> Self {
        VirtualMachine {
            call_frames: Vec::new(),
            ip: 0,
            tests: Vec::new(),
            test_base: 0,
            frame_base: 0,
            chunk: Rc::new(Chunk::new("")),
            stack: Vec::new(),
            builtin: common::stdlib::create_builtin_objects(args),
            test_output: String::new(),
            holding_test_output: false,
            #[cfg(any(test, debug_assertions, target_arch = "wasm32"))]
            string_buffer: String::new(),
            structured_errors: Vec::new(),
            runtime_error: None,
            source: String::new(),
            module_sources: HashMap::new(),
            open_upvalues: Vec::new(),
            handlers: Vec::new(),
            running_generators: Vec::new(),
            native_frames: Vec::new(),
            native_closure: ObjClosure::new(Rc::new(ObjFunction {
                name: "<native>".to_string(),
                arity: 0,
                chunk: Rc::new(Chunk::native_step()),
                is_generator: false,
                ignores_extra_args: false,
            })),
            native_call_depth: 0,
            builtin_methods: std::array::from_fn(|_| Vec::new()),
            method_journal: None,
            native_methods: Vec::new(),
            random_state: None,
            exit_code: None,
            repl_env: GlobalEnv::default(),
            #[cfg(feature = "opcode-stats")]
            opcode_counts: HashMap::new(),
            #[cfg(feature = "opcode-stats")]
            opcode_pair_counts: HashMap::new(),
            #[cfg(feature = "opcode-stats")]
            last_opcode: None,
            #[cfg(feature = "opcode-stats")]
            executed_opcodes: [false; 256],
            #[cfg(feature = "opcode-stats")]
            native_call_counts: vec![0; NATIVE_METHODS.len()],
        }
    }

    pub fn new() -> Self {
        Self::with_args(vec![])
    }

    fn compile(&mut self, source: String, entry: EntryLocation) -> Option<Compiled> {
        self.reset();

        self.source = source.clone();

        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();

        let mut compiler = Compiler::new();
        let compiled = compiler.compile_entry(&source, entry, &GlobalEnv::default());

        #[cfg(not(target_arch = "wasm32"))]
        info!("Compile time: {}ms", start.elapsed().as_millis());

        if compiled.is_none() {
            self.structured_errors = compiler.get_structured_errors();
            self.module_sources = compiler.module_sources().clone();
        }
        compiled
    }

    pub fn check(&mut self, entry: EntryLocation, source: String) -> InterpretResult {
        match self.compile(source, entry) {
            Some(_) => InterpretResult::Ok,
            None => InterpretResult::CompileError,
        }
    }

    pub fn interpret(&mut self, source: String) -> InterpretResult {
        self.interpret_entry(source, EntryLocation::None)
    }

    pub fn interpret_file(&mut self, path: &Path, source: String) -> InterpretResult {
        self.interpret_entry(source, EntryLocation::File(path.to_path_buf()))
    }

    fn interpret_entry(&mut self, source: String, entry: EntryLocation) -> InterpretResult {
        let compiled = self.compile(source, entry);

        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();
        let Some(compiled) = compiled else {
            return InterpretResult::CompileError;
        };

        let result = self.run_program(
            compiled.modules,
            compiled.module_slot_counts,
            compiled.entry,
        );

        #[cfg(not(target_arch = "wasm32"))]
        info!("Run time: {}ms", start.elapsed().as_millis());

        result
    }

    /// Runs the file's imports and top level once, like `interpret_file`,
    /// and returns the names of its `test` declarations in order, ready for
    /// `run_test`. A compile error, runtime error or `exit` in the top
    /// level comes back as `Err`, and no test is loaded. With a `filter`,
    /// only the tests whose name contains it are loaded, and a file with
    /// none is compiled but not run.
    pub fn load_tests(
        &mut self,
        path: &Path,
        source: String,
        filter: Option<&str>,
    ) -> Result<Vec<String>, InterpretResult> {
        let Some(mut compiled) = self.compile(source, EntryLocation::File(path.to_path_buf()))
        else {
            return Err(InterpretResult::CompileError);
        };
        let mut tests = std::mem::take(&mut compiled.entry.tests);
        if let Some(filter) = filter {
            tests.retain(|(name, _)| name.contains(filter));
            if tests.is_empty() {
                return Ok(Vec::new());
            }
        }
        let global_count = compiled.env.slot_count as usize;
        let result = self.run_program(
            compiled.modules,
            compiled.module_slot_counts,
            compiled.entry,
        );
        if result != InterpretResult::Ok {
            return Err(result);
        }
        self.stack.truncate(global_count);
        self.test_base = global_count;
        let mut names = Vec::new();
        for (name, function) in tests {
            names.push(name.clone());
            self.tests.push((name, ObjClosure::new(function)));
        }
        Ok(names)
    }

    /// Runs test `index` from `load_tests` over the globals the top level
    /// and earlier tests left. A failure leaves the VM ready for the next
    /// test; its error is in `get_runtime_error`, or is `Exit(code)`. An
    /// `index` with no loaded test is a runtime error.
    pub fn run_test(&mut self, index: usize) -> InterpretResult {
        self.runtime_error = None;
        let Some((_, closure)) = self.tests.get(index) else {
            let message = format!("No test at index {}", index);
            self.runtime_error = Some(self.runtime_error(message));
            return InterpretResult::RuntimeError;
        };
        let closure = Rc::clone(closure);

        // Globals are read relative to the bottom frame, so the test runs
        // above an empty script frame whose trace entry is dropped below.
        let script_closure = Rc::new(ObjClosure {
            function: Rc::new(ObjFunction {
                name: "<script>".to_string(),
                arity: 0,
                chunk: Rc::new(Chunk::new("")),
                is_generator: false,
                ignores_extra_args: false,
            }),
            upvalues: Vec::new(),
        });
        self.push_frame(script_closure, -1);
        self.push(Value::Closure(Rc::clone(&closure)));
        self.push_frame(closure, self.test_base as isize);

        self.test_output.clear();
        self.holding_test_output = true;
        let result = self.run_script(1);
        if let Some(error) = &mut self.runtime_error {
            error.frames.pop();
        }
        self.close_upvalues_above(self.test_base);
        self.discard_frames();
        self.handlers.clear();
        self.stack.truncate(self.test_base);
        self.holding_test_output = false;
        result
    }

    /// Returns what the last `run_test` printed.
    pub fn take_test_output(&mut self) -> String {
        std::mem::take(&mut self.test_output)
    }

    /// Runs each module chunk, then `entry`, as the script frame over the
    /// same globals. The entry's symbols are a superset of every module's,
    /// so one native method table serves them all.
    fn run_program(
        &mut self,
        modules: Vec<Chunk>,
        module_slot_counts: Vec<u32>,
        entry: Chunk,
    ) -> InterpretResult {
        self.native_methods = native_method_table(&entry.symbols);
        for (module, slot_count) in modules.into_iter().zip(module_slot_counts) {
            let result = self.run_script_chunk(module);
            if result != InterpretResult::Ok {
                return result;
            }
            self.stack.truncate(slot_count as usize);
        }
        self.run_script_chunk(entry)
    }

    /// Makes `chunk` the running script frame and runs it to completion.
    fn run_script_chunk(&mut self, mut chunk: Chunk) -> InterpretResult {
        chunk.decode();
        let script_function = Rc::new(ObjFunction {
            name: "<script>".to_string(),
            arity: 0,
            chunk: Rc::new(chunk),
            is_generator: false,
            ignores_extra_args: false,
        });
        let script_closure = Rc::new(ObjClosure {
            function: script_function,
            upvalues: Vec::new(),
        });

        // Use -1 for slot_start since the script has no function object on the stack
        self.push_frame(script_closure, -1);

        self.run_script(0)
    }

    /// Interprets one REPL line, keeping globals and methods earlier lines
    /// defined. A compile error leaves the VM untouched; a runtime error
    /// rolls back everything the line declared.
    pub fn interpret_line(&mut self, source: String) -> InterpretResult {
        self.interpret_line_at(source, EntryLocation::None)
    }

    /// Like `interpret_line`, resolving the line's imports relative to `dir`.
    pub fn interpret_line_in(&mut self, source: String, dir: &Path) -> InterpretResult {
        self.interpret_line_at(source, EntryLocation::Directory(dir.to_path_buf()))
    }

    fn interpret_line_at(&mut self, source: String, entry: EntryLocation) -> InterpretResult {
        self.source = source.clone();

        let previous_env = self.repl_env.clone();
        let previous_builtin_methods = self.builtin_methods.clone();
        let previous_slot_count = previous_env.slot_count as usize;

        let mut compiler = Compiler::new();
        let Some(compiled) = compiler.compile_entry(&source, entry, &previous_env) else {
            self.structured_errors = compiler.get_structured_errors();
            self.module_sources = compiler.module_sources().clone();
            return InterpretResult::CompileError;
        };
        let new_env = compiled.env;

        self.call_frames.clear();
        self.native_frames.clear();
        self.open_upvalues.clear();
        self.handlers.clear();
        self.native_call_depth = 0;
        self.runtime_error = None;
        self.method_journal = Some(Vec::new());

        let result = self.run_program(
            compiled.modules,
            compiled.module_slot_counts,
            compiled.entry,
        );
        let method_journal = self.method_journal.take().unwrap_or_default();

        match result {
            InterpretResult::Ok => {
                self.stack.truncate(new_env.slot_count as usize);
                self.repl_env = new_env;
            }
            InterpretResult::RuntimeError | InterpretResult::Exit(_) => {
                let new_slot_count = new_env.slot_count as usize;
                self.close_upvalues_above(new_slot_count);
                self.stack.truncate(new_slot_count);
                self.stack.resize_with(new_slot_count, || {
                    Value::Uninitialized(Rc::new(String::new()))
                });
                for (name, symbol) in &new_env.globals {
                    let Some(&slot) = new_env.decl_slots.get(&symbol.decl_id) else {
                        continue;
                    };
                    if slot as usize >= previous_slot_count {
                        self.stack[slot as usize] = Value::Uninitialized(Rc::new(name.clone()));
                    }
                }
                self.discard_frames();
                self.native_call_depth = 0;
                for r#struct in method_journal.into_iter().rev() {
                    r#struct.methods.borrow_mut().pop();
                }
                self.builtin_methods = previous_builtin_methods;
                self.repl_env = previous_env.after_runtime_error(&new_env);
            }
            InterpretResult::CompileError => unreachable!("compile already handled"),
        }

        result
    }

    /// Runs until `target_depth`, converting a runtime error into the VM's
    /// stored error and the public `InterpretResult` enum.
    pub(in crate::vm) fn run_script(&mut self, target_depth: usize) -> InterpretResult {
        match self.run_until(target_depth) {
            Ok(()) => InterpretResult::Ok,
            Err(mut e) => {
                if let Some(code) = self.exit_code.take() {
                    return InterpretResult::Exit(code);
                }
                if let Some(thrown) = e.thrown.take() {
                    match &thrown {
                        Value::Error(obj) => {
                            if let Some(origin) = obj.thrown_at.get() {
                                e = origin.clone();
                            }
                            e.message = obj.message.clone();
                        }
                        _ => e.message = format!("Uncaught: {}", thrown),
                    }
                }
                self.runtime_error = Some(e);
                InterpretResult::RuntimeError
            }
        }
    }

    #[inline(always)]
    pub(in crate::vm) fn run_until(&mut self, target_depth: usize) -> OpResult {
        #[cfg(feature = "disassemble")]
        self.disassemble_script(target_depth);
        loop {
            match self.run_loop(target_depth) {
                Err(error) => self.catch_error(error, target_depth)?,
                Ok(()) => return Ok(()),
            }
        }
    }

    fn discard_frames(&mut self) {
        for (_, generator, _) in self.running_generators.drain(..) {
            generator.state.set(GeneratorState::Done);
        }
        self.call_frames.clear();
        self.native_frames.clear();
    }

    /// Unwinds to the innermost handler that belongs to this loop (one set
    /// up in a frame deeper than `target_depth`) and resumes at its catch
    /// target with the caught value on the stack. Without one, the error
    /// goes on to the caller.
    fn catch_error(&mut self, error: RuntimeError, target_depth: usize) -> OpResult {
        if self.exit_code.is_some() {
            return Err(error);
        }
        let Some(handler) = self
            .handlers
            .last()
            .copied()
            .filter(|handler| handler.frame_depth > target_depth)
        else {
            return Err(error);
        };
        self.handlers.pop();
        self.close_upvalues_above(handler.stack_height);
        while self.call_frames.len() > handler.frame_depth {
            self.finish_running_generator();
            self.pop_frame();
        }
        while self
            .native_frames
            .pop_if(|native| native.depth > handler.frame_depth)
            .is_some()
        {}
        self.stack.truncate(handler.stack_height);
        let caught = match error.thrown {
            Some(thrown) => thrown,
            None => Value::Error(Rc::new(ObjError {
                message: error.message.clone(),
                thrown_at: OnceCell::from(error),
            })),
        };
        self.push(caught);
        self.ip = handler.catch_ip;
        Ok(())
    }

    #[cfg(feature = "disassemble")]
    #[allow(clippy::expect_used)]
    fn disassemble_script(&self, target_depth: usize) {
        if target_depth == 0 {
            let frame = self
                .call_frames
                .last()
                .expect("run_until(0) runs the script frame, which is always on the stack");
            frame.closure.function.chunk.disassemble_chunk();
        }
    }

    #[cfg(feature = "opcode-stats")]
    fn record_opcode_stats(&mut self, instr: Instr) {
        if let Some(name) = instr.name() {
            *self.opcode_counts.entry(name).or_insert(0) += 1;
            if let Some(prev) = self.last_opcode {
                *self.opcode_pair_counts.entry((prev, name)).or_insert(0) += 1;
            }
            self.last_opcode = Some(name);
        }
        for &op_code in self.chunk.instr_opcodes.get(self.ip).into_iter().flatten() {
            self.executed_opcodes[op_code as usize] = true;
        }
    }

    #[inline(always)]
    fn run_loop(&mut self, target_depth: usize) -> OpResult {
        loop {
            let instr = self.chunk.code[self.ip];

            #[cfg(debug_assertions)]
            if let Some(expected) = self.chunk.expected_stack_height(self.ip) {
                let actual = self.stack.len() as isize - self.frame_base as isize;
                assert!(
                    actual == expected as isize,
                    "stack height mismatch in chunk '{}' at instruction {}: expected {}, found {}",
                    self.chunk.name,
                    self.ip,
                    expected,
                    actual
                );
            }

            #[cfg(feature = "opcode-stats")]
            self.record_opcode_stats(instr);

            match instr {
                Instr::Invalid(byte) => {
                    return Err(self.runtime_error(format!("Unknown opcode {:#04x}", byte)));
                }
                Instr::NativeStep => {
                    let returned = self.pop();
                    self.run_native_step(Some(returned))?;
                    if self.call_frames.len() == target_depth {
                        return Ok(());
                    }
                    continue;
                }
                Instr::Return => {
                    self.op_return();
                    if self.call_frames.len() == target_depth {
                        return Ok(());
                    }
                    continue;
                }
                Instr::Constant(index) => self.op_constant(index),
                Instr::Negate => self.op_negate()?,
                Instr::Add => self.op_add()?,
                Instr::Subtract => self.op_subtract()?,
                Instr::Multiply => self.op_multiply()?,
                Instr::Divide => self.op_divide()?,
                Instr::Modulo => self.op_modulo()?,
                Instr::Exponent => self.op_exponent()?,
                Instr::Nil => self.push(nil!()),
                Instr::True => self.push(boolean!(true)),
                Instr::False => self.push(boolean!(false)),
                Instr::Equal => self.op_equal(),
                Instr::Greater => self.op_compare(Comparison::Greater)?,
                Instr::GreaterEqual => self.op_compare(Comparison::GreaterEqual)?,
                Instr::Less => self.op_compare(Comparison::Less)?,
                Instr::LessEqual => self.op_compare(Comparison::LessEqual)?,
                Instr::Not => self.op_not(),
                Instr::Pop => self.pop().discard(),
                Instr::GetLocal(slot) => self.op_get_local(slot)?,
                Instr::SetLocal(slot) => self.op_set_local(slot)?,
                Instr::GetBuiltin(index) => self.op_get_builtin(index)?,
                Instr::GetGlobal(index) => self.op_get_global(index)?,
                Instr::SetGlobal(index) => self.op_set_global(index)?,
                Instr::JumpIfFalse(target) => {
                    if is_false_like!(self.peek(0)) {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::PopJumpIfFalse(target) => {
                    let condition = self.pop();
                    let is_false = is_false_like!(condition);
                    condition.discard();
                    if is_false {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::GreaterJumpIfFalse(target) => {
                    if !self.op_compare_and_pop(Comparison::Greater)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::GreaterEqualJumpIfFalse(target) => {
                    if !self.op_compare_and_pop(Comparison::GreaterEqual)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LessJumpIfFalse(target) => {
                    if !self.op_compare_and_pop(Comparison::Less)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LessEqualJumpIfFalse(target) => {
                    if !self.op_compare_and_pop(Comparison::LessEqual)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::GreaterConstantJumpIfFalse { constant, target } => {
                    if !self.op_compare_constant_and_pop(constant, Comparison::Greater)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::GreaterEqualConstantJumpIfFalse { constant, target } => {
                    if !self.op_compare_constant_and_pop(constant, Comparison::GreaterEqual)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LessConstantJumpIfFalse { constant, target } => {
                    if !self.op_compare_constant_and_pop(constant, Comparison::Less)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LessEqualConstantJumpIfFalse { constant, target } => {
                    if !self.op_compare_constant_and_pop(constant, Comparison::LessEqual)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LocalGreaterConstantJumpIfFalse {
                    slot,
                    constant,
                    target,
                } => {
                    if !self.op_local_compare_constant_and_pop(
                        slot,
                        constant,
                        Comparison::Greater,
                    )? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LocalGreaterEqualConstantJumpIfFalse {
                    slot,
                    constant,
                    target,
                } => {
                    if !self.op_local_compare_constant_and_pop(
                        slot,
                        constant,
                        Comparison::GreaterEqual,
                    )? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LocalLessConstantJumpIfFalse {
                    slot,
                    constant,
                    target,
                } => {
                    if !self.op_local_compare_constant_and_pop(slot, constant, Comparison::Less)? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::LocalLessEqualConstantJumpIfFalse {
                    slot,
                    constant,
                    target,
                } => {
                    if !self.op_local_compare_constant_and_pop(
                        slot,
                        constant,
                        Comparison::LessEqual,
                    )? {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::JumpIfNotNil(target) => {
                    if !matches!(self.peek(0), Value::Nil) {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::JumpIfNil(target) => {
                    if matches!(self.peek(0), Value::Nil) {
                        self.ip = target as usize;
                        continue;
                    }
                }
                Instr::Jump(target) | Instr::Loop(target) => {
                    self.ip = target as usize;
                    continue;
                }
                Instr::NoMatchArm => self.op_no_match_arm()?,
                Instr::IsArrayOfLen { length, at_least } => {
                    self.op_is_array_of_len(length, at_least)
                }
                Instr::IsNumber => self.op_is_number(),
                Instr::IsVariant(index) => self.op_is_variant(index)?,
                Instr::EnumConstruct(index) => self.op_enum_construct(index)?,
                Instr::Call(arg_count) => {
                    self.op_call(arg_count)?;
                    continue;
                }
                Instr::Invoke {
                    method_symbol,
                    arg_count,
                } => {
                    self.op_invoke(method_symbol, arg_count)?;
                    continue;
                }
                Instr::TailCall(arg_count) => {
                    if !self.op_tail_call(arg_count)? {
                        self.op_return();
                        if self.call_frames.len() == target_depth {
                            return Ok(());
                        }
                    }
                    continue;
                }
                Instr::TailInvoke {
                    method_symbol,
                    arg_count,
                } => {
                    if !self.op_tail_invoke(method_symbol, arg_count)? {
                        self.op_return();
                        if self.call_frames.len() == target_depth {
                            return Ok(());
                        }
                    }
                    continue;
                }
                Instr::GetField(symbol) => self.op_get_field(symbol)?,
                Instr::SetField(symbol) => self.op_set_field(symbol)?,
                Instr::GetLocalField { slot, symbol } => self.op_get_local_field(slot, symbol)?,

                Instr::CreateMap(count) => self.op_create_map(count)?,
                Instr::CreateArray(count) => self.op_create_array(count),
                Instr::CreateSet(count) => self.op_create_set(count)?,
                Instr::GetIndex => self.op_get_index()?,
                Instr::SetIndex => self.op_set_index()?,
                Instr::GetIterator { pairs } => self.op_get_iterator(pairs)?,
                Instr::IteratorNext(slot) => self.op_iterator_next(slot)?,
                Instr::IteratorDone(slot) => {
                    self.op_iterator_done(slot)?;
                    continue;
                }
                Instr::CreateRange { inclusive } => self.op_create_range(inclusive)?,
                Instr::ToString => self.op_to_string(),
                Instr::BitwiseAnd => self.op_bitwise_and()?,
                Instr::BitwiseOr => self.op_bitwise_or()?,
                Instr::BitwiseXor => self.op_bitwise_xor()?,
                Instr::BitwiseNot => self.op_bitwise_not()?,
                Instr::LeftShift => self.op_left_shift()?,
                Instr::RightShift => self.op_right_shift()?,
                Instr::Closure {
                    const_index,
                    upvalue_count,
                    upvalues,
                } => self.op_closure(const_index, upvalue_count, upvalues)?,
                Instr::GetUpvalue(index) => self.op_get_upvalue(index)?,
                Instr::SetUpvalue(index) => self.op_set_upvalue(index)?,
                Instr::CloseUpvalue => self.op_close_upvalue(),
                Instr::DefineMethod {
                    method_symbol,
                    takes_self,
                    ..
                } => self.op_define_method(method_symbol, takes_self),
                Instr::DefineBuiltinMethod {
                    type_symbol,
                    method_symbol,
                    takes_self,
                } => self.op_define_builtin_method(type_symbol, method_symbol, takes_self),
                Instr::CheckInitialized => self.op_check_initialized()?,
                Instr::CheckTuple(n) => self.op_check_tuple(n)?,
                Instr::StoreLocal(slot) => self.op_store_local(slot)?,
                Instr::StoreField(symbol) => self.op_store_field(symbol)?,
                Instr::StoreLocalField { slot, symbol } => {
                    self.op_store_local_field(slot, symbol)?
                }
                Instr::AddConstant(index) => self.op_add_constant(index)?,
                Instr::SubtractConstant(index) => self.op_subtract_constant(index)?,
                Instr::ModuloConstant(index) => self.op_modulo_constant(index)?,
                Instr::MultiplyConstant(index) => self.op_multiply_constant(index)?,
                Instr::GetLocalAddConstant { slot, constant } => {
                    self.op_get_local_add_constant(slot, constant)?
                }
                Instr::GetLocalSubtractConstant { slot, constant } => {
                    self.op_get_local_subtract_constant(slot, constant)?
                }
                Instr::GetLocalMultiplyConstant { slot, constant } => {
                    self.op_get_local_multiply_constant(slot, constant)?
                }
                Instr::GetLocalModuloConstant { slot, constant } => {
                    self.op_get_local_modulo_constant(slot, constant)?
                }
                Instr::IncrementLocal { slot, constant } => {
                    self.op_increment_local(slot, constant)?
                }
                Instr::AddLocal(slot) => self.op_add_local(slot)?,
                Instr::SubtractLocal(slot) => self.op_subtract_local(slot)?,
                Instr::MultiplyLocal(slot) => self.op_multiply_local(slot)?,
                Instr::DivideLocal(slot) => self.op_divide_local(slot)?,
                Instr::AddLocalField { slot, symbol } => self.op_add_local_field(slot, symbol)?,
                Instr::SubtractLocalField { slot, symbol } => {
                    self.op_subtract_local_field(slot, symbol)?
                }
                Instr::MultiplyLocalField { slot, symbol } => {
                    self.op_multiply_local_field(slot, symbol)?
                }
                Instr::DivideLocalField { slot, symbol } => {
                    self.op_divide_local_field(slot, symbol)?
                }
                Instr::GreaterConstant(index) => {
                    self.op_compare_constant(index, Comparison::Greater)?
                }
                Instr::GreaterEqualConstant(index) => {
                    self.op_compare_constant(index, Comparison::GreaterEqual)?
                }
                Instr::LessConstant(index) => self.op_compare_constant(index, Comparison::Less)?,
                Instr::LessEqualConstant(index) => {
                    self.op_compare_constant(index, Comparison::LessEqual)?
                }
                Instr::BeginTry(catch_ip) => self.handlers.push(Handler {
                    catch_ip: catch_ip as usize,
                    frame_depth: self.call_frames.len(),
                    stack_height: self.stack.len(),
                }),
                Instr::EndTry => {
                    self.handlers.pop();
                }
                Instr::Yield => {
                    self.op_yield()?;
                    continue;
                }
                Instr::Throw => {
                    let thrown = self.pop();
                    let mut error = self.runtime_error(String::new());
                    if let Value::Error(obj) = &thrown {
                        let _ = obj.thrown_at.set(error.clone());
                    }
                    error.thrown = Some(thrown);
                    return Err(error);
                }
                Instr::CheckUpdateBase => self.op_check_update_base()?,
                Instr::GetFieldDefault(index) => self.op_get_field_default(index)?,
                Instr::GetSelfClosure => {
                    let closure = Rc::clone(&self.current_frame().closure);
                    self.push(Value::Closure(closure));
                }
                Instr::Dup => self.push(self.peek(0).copy_or_clone()),
                Instr::Dup2 => {
                    let second = self.peek(1).copy_or_clone();
                    let top = self.peek(0).copy_or_clone();
                    self.push(second);
                    self.push(top);
                }
            }
            self.ip += 1;
        }
    }

    /// Makes `closure` the running frame. The caller's `ip` is saved on its
    /// frame, since `self.ip` and `self.chunk` only track the top frame.
    #[inline(always)]
    pub(in crate::vm) fn push_frame(&mut self, closure: Rc<ObjClosure>, slot_start: isize) {
        if let Some(caller) = self.call_frames.last_mut() {
            caller.ip = self.ip;
        }
        self.ip = 0;
        self.frame_base = (slot_start + 1) as usize;
        self.chunk = Rc::clone(&closure.function.chunk);
        self.call_frames.push(CallFrame {
            closure,
            ip: 0,
            slot_start,
        });
    }

    /// Makes `generator`'s closure the running frame at the generator's
    /// saved instruction.
    pub(in crate::vm) fn push_generator_frame(
        &mut self,
        generator: &Rc<ObjGenerator>,
        slot_start: isize,
    ) {
        self.push_frame(Rc::clone(&generator.closure), slot_start);
        self.ip = generator.ip.get();
        self.running_generators
            .push((self.call_frames.len(), Rc::clone(generator), None));
    }

    /// Marks the generator running in the top frame, if any, as done and
    /// stops tracking it. Returns whether a for-in loop resumed it.
    #[cold]
    #[inline(never)]
    pub(in crate::vm) fn finish_running_generator(&mut self) -> bool {
        let depth = self.call_frames.len();
        match self
            .running_generators
            .pop_if(|(frame_depth, _, _)| *frame_depth == depth)
        {
            Some((_, generator, for_in_stash)) => {
                generator.state.set(GeneratorState::Done);
                for_in_stash.is_some()
            }
            None => false,
        }
    }

    /// Drops the running frame and resumes its caller, if any.
    pub(in crate::vm) fn pop_frame(&mut self) {
        self.call_frames.pop();
        if let Some(caller) = self.call_frames.last() {
            self.ip = caller.ip;
            self.frame_base = (caller.slot_start + 1) as usize;
            self.chunk = Rc::clone(&caller.closure.function.chunk);
        }
    }

    #[inline(always)]
    #[allow(clippy::expect_used)]
    pub(crate) fn current_frame(&self) -> &CallFrame {
        self.call_frames
            .last()
            .expect("current_frame is only called while a call frame is running")
    }

    #[inline(always)]
    pub(in crate::vm) fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    #[inline(always)]
    #[allow(clippy::expect_used)]
    pub(in crate::vm) fn pop(&mut self) -> Value {
        self.stack
            .pop()
            .expect("pop is only called when the compiler has proven a value is on the stack")
    }

    #[inline(always)]
    pub(in crate::vm) fn peek(&self, distance: usize) -> &Value {
        &self.stack[self.stack.len() - 1 - distance]
    }

    pub(in crate::vm) fn runtime_error(&self, message: impl Into<String>) -> RuntimeError {
        self.build_runtime_error(message, 0)
    }

    /// Moves `error`, raised by the field read of a fused `*LocalField`
    /// arithmetic instruction, to that field read's location.
    pub(in crate::vm) fn at_fused_field(&self, mut error: RuntimeError) -> RuntimeError {
        let info = self.chunk.fused_field_line_info(self.ip);
        error.location = info.map(|i| (i.line, i.column));
        if let Some(frame) = error.frames.first_mut() {
            frame.line = info.map(|i| i.line);
        }
        error
    }

    /// Like `runtime_error`, but for a failure raised while dispatching a
    /// call, whose `ip` has already moved past the CALL the same way a
    /// caller frame's has.
    pub(in crate::vm) fn call_error(&self, message: impl Into<String>) -> RuntimeError {
        self.build_runtime_error(message, 1)
    }

    fn build_runtime_error(
        &self,
        message: impl Into<String>,
        innermost_offset: usize,
    ) -> RuntimeError {
        let total_frames = self.call_frames.len();
        let walk = self
            .call_frames
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, frame)| !Rc::ptr_eq(&frame.closure, &self.native_closure))
            .enumerate();
        let total = walk.clone().count();
        let omitted_frames = if total > TRACE_EDGE_FRAMES * 2 + 1 {
            total - TRACE_EDGE_FRAMES * 2
        } else {
            0
        };

        let innermost_kept = if omitted_frames == 0 {
            total
        } else {
            TRACE_EDGE_FRAMES
        };
        let kept = walk
            .clone()
            .take(innermost_kept)
            .chain(walk.skip(innermost_kept + omitted_frames));

        let mut frames = Vec::with_capacity(total - omitted_frames);
        let mut location = None;
        let mut file = None;

        for (depth, (index, frame)) in kept {
            let ip = if index + 1 == total_frames {
                self.ip.saturating_sub(innermost_offset)
            } else {
                frame.ip.saturating_sub(1)
            };
            let chunk = &frame.closure.function.chunk;
            let info = chunk.instr_line_info(ip);
            if depth == 0 {
                location = info.as_ref().map(|i| (i.line, i.column));
                file = chunk.file.clone();
            }
            frames.push(TraceFrame {
                function: frame.closure.function.name.clone(),
                line: info.map(|i| i.line),
                file: chunk.file.clone(),
            });
        }

        RuntimeError {
            message: message.into(),
            location,
            file,
            frames,
            omitted_frames,
            thrown: None,
        }
    }

    #[cfg(any(test, debug_assertions, target_arch = "wasm32"))]
    pub fn get_output(&self) -> String {
        self.string_buffer.trim().to_string()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn clear_output(&mut self) {
        self.string_buffer.clear();
    }

    #[cfg(test)]
    pub(in crate::vm) fn get_compiler_error(&self) -> String {
        self.structured_errors
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn get_formatted_errors(&self, filename: &str) -> String {
        use crate::common::error_renderer::ErrorRenderer;

        let renderer = ErrorRenderer::default().with_module_sources(self.module_sources.clone());
        renderer.render_errors(&self.structured_errors, &self.source, filename)
    }

    pub fn get_compile_errors(&self) -> &[crate::common::errors::CompilationError] {
        &self.structured_errors
    }

    pub fn get_runtime_error(&self) -> Option<&RuntimeError> {
        self.runtime_error.as_ref()
    }

    pub fn get_runtime_errors(&self) -> String {
        self.runtime_error
            .as_ref()
            .map(|e| e.to_string())
            .unwrap_or_default()
    }

    #[cfg(feature = "opcode-stats")]
    fn pad_and_join(entries: &[(String, u64)]) -> String {
        let name_width = entries
            .iter()
            .map(|(name, _)| name.len())
            .max()
            .unwrap_or(0);
        entries
            .iter()
            .map(|(name, count)| format!("{:<width$} {}", name, count, width = name_width))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Executed-instruction histogram, one `<name> <count>` line per
    /// instruction that ran (named by its `Instr` variant, so a fused
    /// instruction appears under its fused name), followed (after a blank
    /// line, when any pair ran) by one `Prev->Next <count>` line per
    /// executed instruction pair, named the same way.
    #[cfg(feature = "opcode-stats")]
    pub fn opcode_stats_report(&self) -> String {
        let mut counts: Vec<(String, u64)> = self
            .opcode_counts
            .iter()
            .map(|(name, &count)| (name.to_string(), count))
            .collect();
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut report = Self::pad_and_join(&counts);

        let mut pairs: Vec<(String, u64)> = self
            .opcode_pair_counts
            .iter()
            .map(|((prev, next), &count)| (format!("{}->{}", prev, next), count))
            .collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

        if !pairs.is_empty() {
            report.push_str("\n\n");
            report.push_str(&Self::pad_and_join(&pairs));
        }

        report
    }

    fn reset(&mut self) {
        self.discard_frames();
        self.stack.clear();
        self.tests.clear();
        self.test_base = 0;
        self.runtime_error = None;
        self.exit_code = None;
        self.open_upvalues.clear();
        self.handlers.clear();
        self.native_call_depth = 0;
        self.builtin_methods.iter_mut().for_each(Vec::clear);
        self.method_journal = None;
        self.repl_env = GlobalEnv::default();
        #[cfg(feature = "opcode-stats")]
        {
            self.opcode_counts.clear();
            self.opcode_pair_counts.clear();
            self.last_opcode = None;
            self.executed_opcodes = [false; 256];
            self.native_call_counts.fill(0);
        }
    }
}
