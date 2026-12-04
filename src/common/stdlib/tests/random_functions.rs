use crate::vm::InterpretResult;
use crate::vm::VirtualMachine;

#[test]
fn random_errors() {
    let cases: &[(&str, &str)] = &[
        ("random.seed(1.5)", "random.seed: expected an integer"),
        (r#"random.seed("a")"#, "random.seed: expected an integer"),
        ("random.choice(3)", "random.choice: expected an array"),
        ("random.shuffle(nil)", "random.shuffle: expected an array"),
        (
            "val f = random.int\nf(1)",
            "random.int: expects 2 arguments, got 1",
        ),
        (
            "val f = random.float\nf(1)",
            "random.float: expects 0 arguments, got 1",
        ),
    ];

    for (program, expected_message) in cases {
        let mut vm = VirtualMachine::new();
        let result = vm.interpret(format!("use \"std/random\"\n{program}"));
        assert_eq!(
            InterpretResult::RuntimeError,
            result,
            "expected runtime error for: {}",
            program
        );
        let errors = vm.get_runtime_errors();
        assert!(
            errors.contains(expected_message),
            "program {:?}: expected {:?} in {:?}",
            program,
            expected_message,
            errors
        );
    }
}
