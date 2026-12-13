use crate::vm::{InterpretResult, VirtualMachine};
use std::fs;
use std::path::PathBuf;

struct Case(PathBuf);

impl Case {
    fn new(name: &str, main: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("neon_vm_tests_{}_{}", name, std::process::id()));
        fs::create_dir_all(&dir).expect("Failed to create temp dir");
        fs::write(dir.join("main.n"), main).expect("Failed to write main");
        Case(dir)
    }

    fn with_file(self, name: &str, source: &str) -> Self {
        fs::write(self.0.join(name), source).expect("Failed to write file");
        self
    }

    fn load(&self, vm: &mut VirtualMachine) -> Result<Vec<String>, InterpretResult> {
        let path = self.0.join("main.n");
        let source = fs::read_to_string(&path).expect("Failed to read main");
        vm.load_tests(&path, source, None)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_all(case: &Case) -> (VirtualMachine, Vec<(String, InterpretResult)>) {
    let mut vm = VirtualMachine::new();
    let names = case.load(&mut vm).expect("load failed");
    let results = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, vm.run_test(index)))
        .collect();
    (vm, results)
}

#[test]
fn runs_every_test_in_a_file() {
    let case = Case::new(
        "every",
        r#"
test "one" { print("one") }
test "two" { print("two") }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(
        vec![
            ("one".to_string(), InterpretResult::Ok),
            ("two".to_string(), InterpretResult::Ok)
        ],
        results
    );
    assert_eq!("one\ntwo", vm.get_output());
}

#[test]
fn fails_a_test_with_a_failed_assert() {
    let case = Case::new(
        "assert",
        r#"
test "bad" {
    assert(1 == 2, "one is not two")
}
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::RuntimeError, results[0].1);
    let error = vm.get_runtime_error().expect("error");
    assert_eq!("one is not two (left: 1, right: 2)", error.message);
    assert_eq!(Some((3, 11)), error.location);
}

#[test]
fn runs_the_tests_after_a_failing_test() {
    let case = Case::new(
        "after_fail",
        r#"
test "bad" { assert(false) }
test "good" { print("good") }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::RuntimeError, results[0].1);
    assert_eq!(InterpretResult::Ok, results[1].1);
    assert_eq!("good", vm.get_output());
    assert!(vm.get_runtime_error().is_none());
}

#[test]
fn fails_a_test_that_throws_a_value_nothing_catches() {
    let case = Case::new(
        "throw",
        r#"
fn boom() { throw "boom" }
test "bad" { boom() }
test "good" { print("good") }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::RuntimeError, results[0].1);
    assert_eq!(InterpretResult::Ok, results[1].1);
    assert_eq!("good", vm.get_output());
}

#[test]
fn fails_a_test_that_calls_exit_and_runs_the_tests_after_it() {
    let case = Case::new(
        "exit",
        r#"
test "quits" { exit(3) }
test "good" { print("good") }
test "quits again" { exit(4) }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::Exit(3), results[0].1);
    assert_eq!(InterpretResult::Ok, results[1].1);
    assert_eq!(InterpretResult::Exit(4), results[2].1);
    assert_eq!("good", vm.get_output());
}

#[test]
fn passes_a_test_that_returns_early() {
    let case = Case::new(
        "return",
        r#"
test "early" {
    return
    assert(false)
}
"#,
    );
    let (_, results) = run_all(&case);
    assert_eq!(InterpretResult::Ok, results[0].1);
}

#[test]
fn runs_the_files_top_level_once_before_its_tests() {
    let case = Case::new(
        "top_level",
        r#"
print("top")
test "a" { print("a") }
test "b" { print("b") }
"#,
    );
    let (vm, _) = run_all(&case);
    assert_eq!("top\na\nb", vm.get_output());
}

#[test]
fn shows_a_global_changed_by_one_test_as_changed_in_the_next() {
    let case = Case::new(
        "globals",
        r#"
var count = 0
test "a" { count = count + 1 }
test "b" { assert(count == 1, "count is wrong") }
"#,
    );
    let (_, results) = run_all(&case);
    assert_eq!(InterpretResult::Ok, results[0].1);
    assert_eq!(InterpretResult::Ok, results[1].1);
}

#[test]
fn does_not_run_the_tests_of_an_imported_module() {
    let case = Case::new(
        "import",
        r#"
use "utils" as utils
test "own" { print(utils.value) }
"#,
    )
    .with_file(
        "utils.n",
        r#"
pub val value = 1
test "imported" { print("imported") }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(1, results.len());
    assert_eq!("1", vm.get_output());
}

#[test]
fn names_the_test_in_the_trace() {
    let case = Case::new("trace", "test \"my test\" { assert(false) }\n");
    let (vm, _) = run_all(&case);
    let trace = vm.get_runtime_error().expect("error").trace();
    assert!(trace.contains("at test my test ("), "{}", trace);
    assert!(!trace.contains("<script>"), "{}", trace);
}

#[test]
fn names_the_test_in_the_trace_when_its_body_ends_in_a_call() {
    let case = Case::new(
        "trace_tail",
        "fn check(x) { assert(x == 2) }\ntest \"tail\" { check(1) }\n",
    );
    let (vm, _) = run_all(&case);
    let trace = vm.get_runtime_error().expect("error").trace();
    assert!(trace.contains("at check ("), "{}", trace);
    assert!(trace.contains("at test tail ("), "{}", trace);
}

#[test]
fn names_the_test_in_the_trace_when_its_body_ends_in_a_method_call() {
    let case = Case::new(
        "trace_tail_method",
        "struct Box { val n }\nimpl Box { fn check(self) { assert(self.n == 2) } }\ntest \"tail\" { Box(1).check() }\n",
    );
    let (vm, _) = run_all(&case);
    let trace = vm.get_runtime_error().expect("error").trace();
    assert!(trace.contains("at test tail ("), "{}", trace);
}

#[test]
fn skips_the_files_tests_when_its_top_level_ends_in_a_runtime_error() {
    let case = Case::new(
        "top_fails",
        r#"
assert(false, "top failed")
test "a" { print("a") }
"#,
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(Err(InterpretResult::RuntimeError), case.load(&mut vm));
    assert_eq!("", vm.get_output());
}

#[test]
fn keeps_a_closure_over_a_failed_tests_local_working() {
    let case = Case::new(
        "closed_upvalue",
        r#"
var f = nil
test "a" {
    val x = 41
    f = fn() { return x + 1 }
    assert(false)
}
test "b" {
    val y = "other"
    print(f())
}
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::Ok, results[1].1);
    assert_eq!("42", vm.get_output());
}

#[test]
fn drops_the_handlers_of_a_test_that_exits() {
    let case = Case::new(
        "handlers",
        r#"
test "a" {
    try { exit(1) } catch (e) { print("caught a") }
}
test "b" { throw "boom" }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::Exit(1), results[0].1);
    assert_eq!(InterpretResult::RuntimeError, results[1].1);
    assert_eq!("", vm.get_output());
    assert!(vm.get_runtime_error().is_some());
}

#[test]
fn fails_to_load_a_file_with_a_compile_error() {
    let case = Case::new("compile_error", "test \"a\" { print(missing) }\n");
    let mut vm = VirtualMachine::new();
    assert_eq!(Err(InterpretResult::CompileError), case.load(&mut vm));
}

#[test]
fn fails_to_load_a_file_whose_top_level_exits() {
    let case = Case::new("top_exit", "exit(2)\ntest \"a\" { print(\"a\") }\n");
    let mut vm = VirtualMachine::new();
    assert_eq!(Err(InterpretResult::Exit(2)), case.load(&mut vm));
}

#[test]
fn reports_an_error_for_a_test_index_out_of_range() {
    let case = Case::new("bad_index", "test \"t\" {\n}\n");
    let mut vm = VirtualMachine::new();
    case.load(&mut vm).expect("load failed");
    assert_eq!(InterpretResult::RuntimeError, vm.run_test(1));
    let error = vm.get_runtime_error().expect("error");
    assert_eq!("No test at index 1", error.message);
    assert_eq!(InterpretResult::Ok, vm.run_test(0));
}

#[test]
fn stops_holding_output_back_when_a_test_returns() {
    let case = Case::new(
        "hold_back",
        "test \"ok\" { print(\"a\") }\ntest \"bad\" { print(\"b\")\n assert(false) }\n",
    );
    let mut vm = VirtualMachine::new();
    case.load(&mut vm).expect("load failed");
    for (index, text) in [(0, "a\n"), (1, "b\n")] {
        vm.run_test(index);
        assert!(!vm.holding_test_output);
        assert_eq!(text, vm.take_test_output());
    }
    vm.run_test(2);
    assert!(!vm.holding_test_output);
}

#[test]
fn drops_the_native_frames_of_a_test_that_fails_inside_map() {
    let case = Case::new(
        "native_frames",
        r#"
test "a" {
    [1].map(fn(x) { [x].map(fn(y) { [y].map(fn(z) { z + true }) }) })
}
test "b" {
    val v = 1 + true
}
test "c" { print([1].map(fn(x) { x }).size()) }
"#,
    );
    let (vm, results) = run_all(&case);
    assert_eq!(InterpretResult::RuntimeError, results[0].1);
    assert_eq!(InterpretResult::RuntimeError, results[1].1);
    assert_eq!(InterpretResult::Ok, results[2].1);
    assert_eq!("1", vm.get_output());
}
