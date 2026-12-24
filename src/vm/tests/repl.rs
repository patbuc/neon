use crate::vm::{InterpretResult, VirtualMachine};
use std::fs;
use std::path::PathBuf;

struct ModuleDir(PathBuf);

impl ModuleDir {
    fn new(name: &str, utils: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("neon_vm_repl_{}_{}", name, std::process::id()));
        fs::create_dir_all(&dir).expect("Failed to create temp dir");
        fs::write(dir.join("utils.n"), utils).expect("Failed to write module");
        ModuleDir(dir)
    }
}

impl Drop for ModuleDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn var_then_print() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );
    assert_eq!("1", vm.get_output());
}

#[test]
fn for_loop_slots() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("for i in 0..3 {\n    print(i)\n}".to_string())
    );
    assert_eq!("0\n1\n2", vm.get_output());
}

#[test]
fn fn_then_call() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("fn double(n) { return n * 2 }".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(double(21))".to_string())
    );
    assert_eq!("42", vm.get_output());
}

#[test]
fn compile_error_rollback() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("var y = ".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("print(y)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );
    assert_eq!("1", vm.get_output());
}

#[test]
fn runtime_error_rollback() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("val y = 1\n1 + true".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("print(y)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val y = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(y)".to_string())
    );
    assert_eq!("1", vm.get_output());
}

#[test]
fn statements_run_after_a_runtime_error_line() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1\nval a = [1, 2]".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("x = 5\nval c = [x, 7]\nprint(a.size() + true)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("x += 1\nval b = x + a.size()\nprint(b)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val c = [x, 8]\nval d = c[1] + b\nprint(d)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("for i in 0..3 {\n    x += i\n}\nprint(x + c[0] + d)".to_string())
    );
    assert_eq!("8\n16\n31", vm.get_output());
}

#[test]
fn earlier_assignment_kept() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("x = 2\n1 + true".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );
    assert_eq!("2", vm.get_output());
}

#[test]
fn impl_blocks_accumulate_across_lines() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct Point {\n    val x\n    val y\n}".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("impl Point {\n    fn getX(self) { return self.x }\n}".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("impl Point {\n    fn getY(self) { return self.y }\n}".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val p = Point(1, 2)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(p.getX())\nprint(p.getY())".to_string())
    );
    assert_eq!("1\n2", vm.get_output());
}

#[test]
fn failed_impl_line_adds_no_methods() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct Point {\n    val x\n    val y\n}".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line(
            "impl Point {\n    fn describe(self) { return self.x }\n}\n1 + true".to_string()
        )
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("val p = Point(1, 2)\nprint(p.describe())".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line(
            "impl Point {\n    fn describe(self) { return self.x + self.y }\n}".to_string()
        )
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val p = Point(1, 2)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(p.describe())".to_string())
    );
    assert_eq!("3", vm.get_output());
}

#[test]
fn struct_defined_then_used_later() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct Point {\n    val x\n    val y\n}".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val p = Point(3, 4)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(p.x + p.y)".to_string())
    );
    assert_eq!("7", vm.get_output());
}

#[test]
fn poisoned_slot() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var g = nil".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("val newvar = 5\ng = fn() { return newvar }\n1 + true".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("print(g())".to_string())
    );
    assert_eq!(
        "variable 'newvar' used before initialization",
        vm.get_runtime_error().unwrap().message
    );
}

#[test]
fn interpret_resets_repl() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );

    let program = "print(42)".to_string();
    assert_eq!(InterpretResult::Ok, vm.interpret(program.clone()));

    let mut fresh_vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, fresh_vm.interpret(program));
    assert_eq!(fresh_vm.stack.len(), vm.stack.len());

    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("print(x)".to_string())
    );
}

#[test]
fn redeclared_val_keeps_earlier_fn_binding() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("fn f() { return x }".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 2".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)\nprint(f())".to_string())
    );
    assert_eq!("2\n1", vm.get_output());
}

#[test]
fn redeclared_fn_is_called() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("fn f() { return 1 }".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("fn f() { return 2 }".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(f())".to_string())
    );
    assert_eq!("2", vm.get_output());
}

#[test]
fn redeclared_val_rejects_earlier_var_assignment() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 2".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("x = 3".to_string())
    );
}

#[test]
fn same_line_redeclaration_still_errors() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("val x = 2\nval x = 3".to_string())
    );
}

#[test]
fn redeclaring_struct_name_errors() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct Point {\n    val x\n    val y\n}".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("val Point = 1".to_string())
    );
}

#[test]
fn redeclaring_val_as_struct_errors() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("struct x {\n    val a\n}".to_string())
    );
}

#[test]
fn failed_redeclaration_keeps_old_value() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("val x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("val x = 3\n1 + true".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );
    assert_eq!("1", vm.get_output());
}

#[test]
fn failed_line_forgets_an_assigned_global_type() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var x = 1".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("print([x = \"ab\", [1][5]])".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(x.size())".to_string())
    );
    assert_eq!("ab\n2", vm.get_output());
}

#[test]
fn keeps_a_repl_import_across_lines() {
    let dir = ModuleDir::new(
        "keeps_import",
        "print(\"loaded\")\npub fn double(x) { return x * 2 }\n",
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("use \"utils\"".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("print(utils.double(21))".to_string(), &dir.0)
    );
    assert_eq!("loaded\n42", vm.get_output());
}

#[test]
fn rolls_back_a_repl_import_after_a_runtime_error_on_the_line() {
    let dir = ModuleDir::new(
        "rollback_import",
        "print(\"loaded\")\npub fn double(x) { return x * 2 }\n",
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line_in("use \"utils\"\nprint([1][5])".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line_in("utils.double(1)".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("use \"utils\"\nprint(utils.double(2))".to_string(), &dir.0)
    );
    assert_eq!("loaded\nloaded\n4", vm.get_output());
}

#[test]
fn keeps_the_stack_after_a_runtime_error_inside_an_imported_module() {
    let dir = ModuleDir::new(
        "rollback_module_error",
        "pub fn double(x) { return x * 2 }\n[1][5]\n",
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line_in("use \"utils\"".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("val y = 1\nprint(y)".to_string(), &dir.0)
    );
    assert_eq!("1", vm.get_output());
}

#[test]
fn keeps_earlier_globals_after_a_module_error_on_a_line_declaring_globals() {
    let dir = ModuleDir::new(
        "rollback_module_error_globals",
        "pub fn double(x) { return x * 2 }\n[1][5]\n",
    );
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("val a = 7".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line_in("use \"utils\"\nval z = 1\nval w = 2".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("val y = 3\nprint(y)".to_string(), &dir.0)
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line_in("print(a)".to_string(), &dir.0)
    );
    assert_eq!("3\n7", vm.get_output());
}

#[test]
fn runtime_error_in_impl_line_rolls_back_methods() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct Point {\n    val x\n}".to_string())
    );
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("impl Point {\n    fn one(self) { return 1 }\n}\n1 + true".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("print(Point(1).one())".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("impl Point {\n    fn one(self) { return 11 }\n}".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(Point(1).one())".to_string())
    );
    assert_eq!("11", vm.get_output());
}

#[test]
fn keeps_a_std_import_across_lines() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("use \"std/math\"".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(math.max(1, 5))".to_string())
    );
    assert_eq!("5", vm.get_output());
}

#[test]
fn generator_unwound_by_a_runtime_error_is_done() {
    let mut vm = VirtualMachine::new();
    for line in [
        "fn gen() { yield 1\n throw Error(\"boom\") }",
        "val g = gen()",
        "g.next()",
    ] {
        assert_eq!(InterpretResult::Ok, vm.interpret_line(line.to_string()));
    }
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("g.next()".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(g.isDone())".to_string())
    );
    assert_eq!("true", vm.get_output());
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret_line("g.next()".to_string())
    );
    assert_eq!(
        "Generator is finished.",
        vm.get_runtime_error()
            .map(|e| e.message.as_str())
            .unwrap_or("")
    );
}

#[test]
fn print_instance() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("struct P { val x\nval y }".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(P(1, 2))".to_string())
    );
    assert_eq!("P(1, 2)", vm.get_output());
}

#[test]
fn eprint_stays_out_of_output_buffer() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("print(1)\neprint(2)\nwrite(3)".to_string())
    );
    assert_eq!("1\n3", vm.get_output());
}

#[test]
fn exit_rolls_back_the_line() {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var a = 1".to_string())
    );
    assert_eq!(
        InterpretResult::Exit(3),
        vm.interpret_line("var b = 2\nfn f(x) { var q = 99\nexit(3) }\nf(1)".to_string())
    );
    assert_eq!(
        InterpretResult::Ok,
        vm.interpret_line("var c = 5\nprint(a, c)".to_string())
    );
    assert_eq!("1 5", vm.get_output());
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("print(b)".to_string())
    );
    assert_eq!(
        InterpretResult::CompileError,
        vm.interpret_line("f(1)".to_string())
    );
}

#[test]
fn enum_variant_equal_across_lines() {
    let mut vm = VirtualMachine::new();
    for line in [
        "enum Color {\n    Red\n    Green\n}",
        "val c = Color.Green",
        "print(c == Color.Green)",
        "print(c == Color.Red)",
    ] {
        assert_eq!(InterpretResult::Ok, vm.interpret_line(line.to_string()));
    }
    assert_eq!("true\nfalse", vm.get_output());
}
