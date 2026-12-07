use crate::common::method_registry::NATIVE_METHODS;
use crate::common::opcodes::OpCode;
use crate::vm::VirtualMachine;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Natives no script can call, as `(type, method, reason)`.
const UNREACHABLE_NATIVES: &[(&str, &str, &str)] = &[
    (
        "File",
        "write",
        "fails once the file exists and every script runs twice; tests/file_io_test.rs covers it",
    ),
    (
        "File",
        "append",
        "would grow a file on every run; tests/file_io_test.rs covers it",
    ),
    (
        "std/stdin",
        "read",
        "the harness feeds no stdin; tests/cli.rs covers it",
    ),
    (
        "std/stdin",
        "readLines",
        "the harness feeds no stdin; tests/cli.rs covers it",
    ),
];

/// What a set of scripts executed: opcodes by byte, native calls by
/// registry index.
struct Coverage {
    opcodes: [bool; 256],
    native_calls: Vec<u64>,
}

impl Coverage {
    fn new() -> Self {
        Coverage {
            opcodes: [false; 256],
            native_calls: vec![0; NATIVE_METHODS.len()],
        }
    }

    /// Runs `source` and adds what it executed, whatever its result.
    fn run(&mut self, source: &str) {
        let mut vm = VirtualMachine::new();
        vm.interpret(source.to_string());
        self.add(&Coverage {
            opcodes: vm.executed_opcodes,
            native_calls: vm.native_call_counts,
        });
    }

    fn add(&mut self, other: &Coverage) {
        for (seen, &executed) in self.opcodes.iter_mut().zip(&other.opcodes) {
            *seen |= executed;
        }
        for (total, &count) in self.native_calls.iter_mut().zip(&other.native_calls) {
            *total += count;
        }
    }

    /// Runs every script in `paths`, spread over the available cores.
    fn of_scripts(paths: &[PathBuf]) -> Self {
        let threads = thread::available_parallelism().map_or(1, |n| n.get());
        let next = AtomicUsize::new(0);
        let mut total = Coverage::new();
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut coverage = Coverage::new();
                        while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                            coverage.run(&fs::read_to_string(path).unwrap());
                        }
                        coverage
                    })
                })
                .collect();
            for worker in workers {
                total.add(&worker.join().unwrap());
            }
        });
        total
    }

    /// One line per opcode that never ran and per native that was never
    /// called and is not in `UNREACHABLE_NATIVES`.
    fn missing(&self) -> Vec<String> {
        let opcodes = (0..=u8::MAX)
            .filter_map(OpCode::from_u8)
            .filter(|&op_code| !self.opcodes[op_code as usize])
            .map(|op_code| format!("opcode {op_code:?}"));
        let natives = NATIVE_METHODS
            .iter()
            .zip(&self.native_calls)
            .filter(|&((type_name, method, _), &calls)| {
                calls == 0
                    && !UNREACHABLE_NATIVES
                        .iter()
                        .any(|(t, m, _)| t == type_name && m == method)
            })
            .map(|((type_name, method, _), _)| native_name(type_name, method));
        opcodes.chain(natives).collect()
    }
}

fn native_name(type_name: &str, method: &str) -> String {
    if type_name.is_empty() {
        format!("native {method}")
    } else {
        format!("native {type_name}.{method}")
    }
}

/// The `.n` files directly in `directory`, relative to the repo root.
fn scripts_in(directory: &str) -> Vec<PathBuf> {
    fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(directory))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "n"))
        .collect()
}

fn missing_after(source: &str) -> Vec<String> {
    let mut coverage = Coverage::new();
    coverage.run(source);
    coverage.missing()
}

fn names(missing: &[String]) -> Vec<&str> {
    missing.iter().map(String::as_str).collect()
}

#[test]
fn scripts_cover_every_opcode_and_native() {
    let mut paths = scripts_in("tests/scripts");
    paths.extend(scripts_in("benches"));
    let missing = Coverage::of_scripts(&paths).missing();
    assert!(
        missing.is_empty(),
        "no script in tests/scripts or benches exercises:\n  {}\nAdd a script that does, or \
         list a native no script can call in UNREACHABLE_NATIVES.",
        missing.join("\n  ")
    );
}

#[test]
fn names_unexecuted_opcode() {
    let missing = missing_after("print(1)");
    let missing = names(&missing);
    assert!(missing.contains(&"opcode Yield"));
    assert!(!missing.contains(&"opcode Constant"));
    assert!(!missing.contains(&"opcode Return"));
}

#[test]
fn counts_opcodes_inside_fused_instruction() {
    let missing = missing_after("fn f(a) {\n    val b = a + 1\n    b\n}\nprint(f(1))");
    let missing = names(&missing);
    assert!(!missing.contains(&"opcode GetLocal"));
    assert!(!missing.contains(&"opcode Add"));
}

#[test]
fn names_uncalled_native() {
    let missing = missing_after("print(1)");
    let missing = names(&missing);
    assert!(missing.contains(&"native Array.size"));
    assert!(missing.contains(&"native sleep"));
    assert!(!missing.contains(&"native print"));
}

#[test]
fn counts_invoked_native_under_receiver_type() {
    let missing = missing_after("print((0..3).size())");
    let missing = names(&missing);
    assert!(!missing.contains(&"native Range.size"));
    assert!(missing.contains(&"native Array.size"));
}

#[test]
fn counts_static_constructor_and_generator_natives() {
    let missing = missing_after(
        "use \"std/math\"\nfn gen() {\n    yield 1\n}\nprint(math.abs(-1), Array(2, fn(i) { i }), \
         String.fromCharCode(65), gen().next())",
    );
    let missing = names(&missing);
    assert!(!missing.contains(&"native std/math.abs"));
    assert!(!missing.contains(&"native Array.new"));
    assert!(!missing.contains(&"native String.fromCharCode"));
    assert!(!missing.contains(&"native Generator.next"));
}

#[test]
fn skips_allowlisted_natives() {
    let missing = missing_after("print(1)");
    for (type_name, method, reason) in UNREACHABLE_NATIVES {
        assert!(!reason.is_empty());
        assert!(!missing.contains(&native_name(type_name, method)));
    }
}

#[test]
fn allowlist_names_registered_natives() {
    for (type_name, method, _) in UNREACHABLE_NATIVES {
        assert!(
            NATIVE_METHODS
                .iter()
                .any(|(t, m, _)| t == type_name && m == method),
            "{type_name}.{method} is not in NATIVE_METHODS"
        );
    }
}
