use crate::common::errors::CompilationError;
use crate::common::{Chunk, SourceLocation, Value};
use crate::compiler::Compiler;
use crate::vm::{InterpretResult, VirtualMachine};

pub fn dummy_location() -> SourceLocation {
    SourceLocation {
        offset: 0,
        line: 1,
        column: 1,
    }
}

pub fn compile(source: &str) -> Result<Chunk, Vec<CompilationError>> {
    let mut compiler = Compiler::new();
    compiler
        .compile(source)
        .ok_or_else(|| compiler.get_structured_errors())
}

/// Disassembles `chunk` and every function nested in its constant pool, so
/// an assertion can look for an opcode anywhere in the compiled program.
pub fn disassemble(chunk: &Chunk) -> String {
    let mut out = chunk.disassemble();
    for constant in &chunk.constants.values {
        if let Value::Function(function) = constant {
            out.push_str(&disassemble(&function.chunk));
        }
    }
    out
}

pub fn compile_errors(source: &str) -> Vec<CompilationError> {
    match compile(source) {
        Ok(_) => panic!("expected a compile error, but this compiled:\n{source}"),
        Err(errors) => errors,
    }
}

pub fn assert_compile_error(source: &str, expected: &str) -> Vec<CompilationError> {
    let errors = compile_errors(source);
    assert!(
        errors
            .first()
            .is_some_and(|error| error.message.contains(expected)),
        "expected the first error to contain {expected:?} for:\n{source}\ngot errors: {errors:#?}"
    );
    errors
}

pub fn run(source: &str) -> String {
    let chunk = match compile(source) {
        Ok(chunk) => chunk,
        Err(errors) => panic!("expected this to compile:\n{source}\ngot errors: {errors:#?}"),
    };
    let mut vm = VirtualMachine::new();
    assert_eq!(vm.run_chunk(chunk), InterpretResult::Ok, "for:\n{source}");
    vm.get_output()
}

#[allow(dead_code)]
pub fn assert_golden(name: &str, actual: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/compiler/tests/golden")
        .join(format!("{name}.disasm"));
    check_golden(
        &path,
        actual,
        std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1"),
    );
}

pub fn check_golden(path: &std::path::Path, actual: &str, update: bool) {
    if update {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).expect("create golden dir");
        }
        std::fs::write(path, actual).expect("write golden file");
        return;
    }
    let expected = std::fs::read_to_string(path).unwrap_or_else(|_| {
        panic!(
            "missing golden file {}; run with UPDATE_GOLDEN=1 to create it",
            path.display()
        )
    });
    assert!(
        expected == actual,
        "golden mismatch for {}\n--- expected ---\n{expected}\n--- actual ---\n{actual}",
        path.display()
    );
}
