use crate::vm::{InterpretResult, VirtualMachine};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct NeonVM {
    vm: VirtualMachine,
}

#[wasm_bindgen]
impl NeonVM {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        NeonVM {
            vm: VirtualMachine::new(),
        }
    }

    pub fn interpret(&mut self, source: String) -> JsValue {
        let result = self.vm.interpret(source);

        match result {
            InterpretResult::Ok => {
                let output = self.vm.get_output();
                self.vm.clear_output();
                to_js(WasmResult {
                    success: true,
                    output: Some(output),
                    error: None,
                })
            }
            InterpretResult::CompileError => {
                let errors = self.vm.get_formatted_errors("<input>");
                to_js(WasmResult {
                    success: false,
                    output: None,
                    error: Some(errors),
                })
            }
            InterpretResult::RuntimeError => {
                let errors = self
                    .vm
                    .get_runtime_error()
                    .map(|e| e.report())
                    .unwrap_or_default();
                to_js(WasmResult {
                    success: false,
                    output: None,
                    error: Some(errors),
                })
            }
            InterpretResult::Exit(code) => {
                let output = self.vm.get_output();
                self.vm.clear_output();
                exit_result(code, output)
            }
        }
    }
}

#[derive(serde::Serialize)]
struct WasmResult {
    success: bool,
    output: Option<String>,
    error: Option<String>,
}

/// Exit code 0 is a success; any other code is a failure that keeps the output.
fn exit_result(code: u8, output: String) -> JsValue {
    to_js(WasmResult {
        success: code == 0,
        output: Some(output),
        error: (code != 0).then(|| format!("exit code {}", code)),
    })
}

/// `WasmResult` holds only `bool`/`Option<String>` fields, which always
/// serialize, so the only failure mode here is unreachable.
#[allow(clippy::expect_used)]
fn to_js(result: WasmResult) -> JsValue {
    serde_wasm_bindgen::to_value(&result).expect("WasmResult always serializes")
}

#[wasm_bindgen]
pub fn format_source(source: String) -> JsValue {
    console_error_panic_hook::set_once();
    match crate::compiler::format(&source) {
        Ok(formatted) => to_js(WasmResult {
            success: true,
            output: Some(formatted),
            error: None,
        }),
        Err(errors) => {
            let rendered = crate::common::error_renderer::ErrorRenderer::default()
                .render_errors(&errors, &source, "<input>");
            to_js(WasmResult {
                success: false,
                output: None,
                error: Some(rendered),
            })
        }
    }
}

#[wasm_bindgen]
pub fn interpret_once(source: String) -> JsValue {
    console_error_panic_hook::set_once();
    let mut vm = VirtualMachine::new();
    let result = vm.interpret(source);

    match result {
        InterpretResult::Ok => {
            let output = vm.get_output();
            to_js(WasmResult {
                success: true,
                output: Some(output),
                error: None,
            })
        }
        InterpretResult::CompileError => {
            let errors = vm.get_formatted_errors("<input>");
            to_js(WasmResult {
                success: false,
                output: None,
                error: Some(errors),
            })
        }
        InterpretResult::RuntimeError => {
            let errors = vm
                .get_runtime_error()
                .map(|e| e.report())
                .unwrap_or_default();
            to_js(WasmResult {
                success: false,
                output: None,
                error: Some(errors),
            })
        }
        InterpretResult::Exit(code) => exit_result(code, vm.get_output()),
    }
}
