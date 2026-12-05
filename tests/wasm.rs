#![cfg(target_arch = "wasm32")]

use neon::wasm::{NeonVM, format_source, interpret_once};
use wasm_bindgen_test::wasm_bindgen_test;

#[derive(serde::Deserialize)]
struct WasmResult {
    success: bool,
    output: Option<String>,
    error: Option<String>,
}

#[wasm_bindgen_test]
fn format_source_formats_valid_code() {
    let result: WasmResult =
        serde_wasm_bindgen::from_value(format_source("val x=1".to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap(), "val x = 1\n");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn format_source_reports_syntax_error() {
    let result: WasmResult =
        serde_wasm_bindgen::from_value(format_source("val x =".to_string())).unwrap();

    assert!(!result.success);
    assert!(result.output.is_none());
    assert!(result.error.unwrap().contains("E0006"));
}

#[wasm_bindgen_test]
fn interpret_once_rejects_file_import() {
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once("use \"b\"\n".to_string())).unwrap();

    assert!(!result.success);
    let error = result.error.unwrap();
    assert!(error.contains("file imports are not available in the browser build"));
    assert!(error.contains("<input>:1:"), "{error}");
}

#[wasm_bindgen_test]
fn interpret_once_runs_std_import() {
    let source = "use \"std/math\"\nprint(math.max(3, 7, 2))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "7");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn interpret_once_reads_math_pi() {
    let source = "use \"std/math\"\nprint(math.PI)\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "3.141592653589793");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn interpret_once_round_trips_json() {
    let source = "use \"std/json\"\nprint(json.stringify(json.parse(\"{\\\"a\\\": 1, \\\"b\\\": [true, null]}\")))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "{\"a\":1,\"b\":[true,null]}");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn interpret_once_random_needs_a_seed() {
    let unseeded = "use \"std/random\"\nprint(random.int(0, 10))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(unseeded.to_string())).unwrap();

    assert!(!result.success);
    assert!(result.error.unwrap().contains("call random.seed(n) first"));

    for call in [
        "random.choice([])",
        "random.int(1.5, 3)",
        "random.shuffle([])",
    ] {
        let unseeded = format!("use \"std/random\"\n{call}\n");
        let result: WasmResult = serde_wasm_bindgen::from_value(interpret_once(unseeded)).unwrap();

        assert!(!result.success, "{call}");
        assert!(
            result.error.unwrap().contains("call random.seed(n) first"),
            "{call}"
        );
    }

    let seeded = "use \"std/random\"\nrandom.seed(42)\nprint(random.int(0, 100))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(seeded.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "13");
    assert!(result.error.is_none());

    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(unseeded.to_string())).unwrap();

    assert!(!result.success);
    assert!(result.error.unwrap().contains("call random.seed(n) first"));
}

#[wasm_bindgen_test]
fn neon_vm_keeps_its_seed() {
    let mut vm = NeonVM::new();
    let seed = "use \"std/random\"\nrandom.seed(42)\n";
    let draw = "use \"std/random\"\nprint(random.int(0, 100))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(vm.interpret(seed.to_string())).unwrap();
    assert!(result.success);

    let result: WasmResult =
        serde_wasm_bindgen::from_value(vm.interpret(draw.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "13");
}

#[wasm_bindgen_test]
fn interpret_once_time_millis_is_unsupported() {
    let source = "use \"std/time\"\nprint(time.millis())\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("time.millis() is not supported in the browser")
    );
}

#[wasm_bindgen_test]
fn interpret_once_env_get_is_unsupported() {
    let source = "use \"std/env\"\nprint(env.get(\"HOME\"))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("env.get() is not supported in the browser")
    );
}

#[wasm_bindgen_test]
fn interpret_once_file_exists_is_unsupported() {
    let source = "use \"std/file\"\nprint(file.exists(\"a\"))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("file.exists() is not supported in the browser")
    );
}

#[wasm_bindgen_test]
fn interpret_once_file_remove_is_unsupported() {
    let source = "use \"std/file\"\nprint(file.remove(\"a\"))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("file.remove() is not supported in the browser")
    );
}

#[wasm_bindgen_test]
fn interpret_once_file_list_is_unsupported() {
    let source = "use \"std/file\"\nprint(file.list(\".\"))\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("file.list() is not supported in the browser")
    );
}

#[wasm_bindgen_test]
fn interpret_once_exit_reports_the_code() {
    let source = "print(\"before\")\nexit(3)\nprint(\"after\")\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert_eq!(result.output.unwrap().trim(), "before");
    assert_eq!(result.error.unwrap(), "exit code 3");
}

#[wasm_bindgen_test]
fn interpret_once_exit_zero_is_success() {
    let source = "print(\"before\")\nexit()\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "before");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn neon_vm_exit_reports_the_code() {
    let mut vm = NeonVM::new();
    let result: WasmResult =
        serde_wasm_bindgen::from_value(vm.interpret("print(\"before\")\nexit(3)\n".to_string()))
            .unwrap();

    assert!(!result.success);
    assert_eq!(result.output.unwrap().trim(), "before");
    assert_eq!(result.error.unwrap(), "exit code 3");
}

#[wasm_bindgen_test]
fn interpret_once_imports_std_log() {
    let source = "use \"std/log\"\nlog.info(\"x\")\nprint(log.level())\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(result.success);
    assert_eq!(result.output.unwrap().trim(), "info");
    assert!(result.error.is_none());
}

#[wasm_bindgen_test]
fn interpret_once_file_append_is_unsupported() {
    let source = "use \"std/file\"\nfile.open(\"a\").append(\"x\")\n";
    let result: WasmResult =
        serde_wasm_bindgen::from_value(interpret_once(source.to_string())).unwrap();

    assert!(!result.success);
    assert!(
        result
            .error
            .unwrap()
            .contains("File.append() is not supported in the browser")
    );
}
