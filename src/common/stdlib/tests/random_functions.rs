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
            "random.int(1.5, 3)",
            "random.int: lo must be an integer, got number",
        ),
        (
            "random.int(1, \"9\")",
            "random.int: hi must be an integer, got string",
        ),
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

#[cfg(not(target_arch = "wasm32"))]
fn unseeded_draws() -> String {
    let mut vm = VirtualMachine::new();
    let result = vm.interpret(
        "use \"std/random\"\nval x = random.int(0, 1 << 62)\nprint(x >= 0 && x < 1 << 62)\nprint(x)\nprint(random.int(0, 1 << 62))"
            .to_string(),
    );
    assert_eq!(InterpretResult::Ok, result);
    vm.get_output()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn unseeded_int_uses_the_clock() {
    let first = unseeded_draws();
    let finished = std::time::SystemTime::now();
    while std::time::SystemTime::now() <= finished {}
    let second = unseeded_draws();

    assert!(first.starts_with("true\n"), "{}", first);
    assert!(second.starts_with("true\n"), "{}", second);
    assert_ne!(first, second);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn seed_is_per_vm() {
    let draw = "use \"std/random\"\nprint(random.int(0, 1 << 62))";
    let seed = "use \"std/random\"\nrandom.seed(7)";

    let mut expected = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, expected.interpret(seed.to_string()));
    assert_eq!(InterpretResult::Ok, expected.interpret(draw.to_string()));
    assert_eq!(InterpretResult::Ok, expected.interpret(draw.to_string()));
    let sequence: Vec<String> = expected.get_output().lines().map(String::from).collect();

    let mut a = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, a.interpret(seed.to_string()));
    assert_eq!(InterpretResult::Ok, a.interpret(draw.to_string()));
    let mut b = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, b.interpret(draw.to_string()));
    assert_eq!(InterpretResult::Ok, a.interpret(draw.to_string()));

    assert!(!sequence.contains(&b.get_output().trim().to_string()));
    assert_eq!(sequence, a.get_output().lines().collect::<Vec<_>>());
}
