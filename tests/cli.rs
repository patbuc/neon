use std::fs;
use std::io::Write;
use std::process::Command;
#[cfg(not(feature = "disassemble"))]
use std::process::Stdio;

#[cfg(feature = "opcode-stats")]
fn assert_has_add_line_after(stderr: &str, expected: &str) {
    let remainder = &stderr[expected.len()..];
    assert!(
        remainder
            .lines()
            .any(|line| line.split_whitespace().next() == Some("Add")),
        "expected an Add line in the opcode report after the error trace:\n{}",
        remainder
    );
}

fn assert_program_stderr(expected: &str, stderr: &str) {
    #[cfg(feature = "opcode-stats")]
    {
        assert!(stderr.starts_with(expected), "{stderr}");
        let report = &stderr[expected.len()..];
        assert!(
            report.lines().all(|line| line.is_empty()
                || line
                    .split_whitespace()
                    .last()
                    .is_some_and(|count| count.parse::<u64>().is_ok())),
            "expected only the opcode report after the program's stderr:\n{report}"
        );
    }
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

// The disassemble feature writes chunk traces and log output to stdout by
// design, so it cannot satisfy this test's "only program output" assertion.
#[cfg(not(feature = "disassemble"))]
#[test]
fn run_file_prints_only_program_output() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_run_file_prints_only_program_output.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"print(\"hello\")\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert!(output.status.success());
    assert_eq!("hello\n", String::from_utf8_lossy(&output.stdout));
}

fn run_long_chain_file(name: &str, source: &str) -> std::process::Output {
    let script_path = std::env::temp_dir().join(name);
    fs::write(&script_path, source).expect("Failed to write test script");
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_file(&script_path).ok();
    output
}

#[test]
fn run_file_adds_a_100000_term_chain() {
    let source = format!("print(1{})\n", "+1".repeat(99_999));
    let output = run_long_chain_file("neon_cli_test_long_addition_chain.n", &source);

    assert!(output.status.success(), "{:?}", output.status);
    assert_eq!("100000\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn run_file_runs_a_100000_link_call_chain() {
    let source = format!(
        "var count = 0\nfn f() {{\n    count = count + 1\n    return f\n}}\nf(){}\nprint(count)\n",
        "()".repeat(99_999)
    );
    let output = run_long_chain_file("neon_cli_test_long_call_chain.n", &source);

    assert!(output.status.success(), "{:?}", output.status);
    assert_eq!("100000\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn run_file_reports_missing_file_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("/nonexistent_path_neon_cli_test.n")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(66, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("/nonexistent_path_neon_cli_test.n"));
    assert!(!stderr.contains("panic"));
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
#[cfg(unix)]
fn run_file_reports_unreadable_file_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(std::env::temp_dir())
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(74, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panic"));
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn run_file_reports_runtime_error_on_stderr() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_run_file_reports_runtime_error_on_stderr.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"val a = 1\nval b = a + \"x\"\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert_eq!(70, output.status.code().unwrap());
    let path = script_path.display();
    let expected = format!(
        "[{path}:2:11] Operands must be two numbers or two strings\n  at <script> ({path}:2)\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    #[cfg(feature = "opcode-stats")]
    {
        assert!(stderr.starts_with(&expected));
        assert_has_add_line_after(&stderr, &expected);
    }
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

#[test]
fn run_file_reports_call_trace_on_stderr() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_run_file_reports_call_trace_on_stderr.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"fn boom(x) {\n  return x + true\n}\nboom(1)\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert_eq!(70, output.status.code().unwrap());
    let path = script_path.display();
    let expected = format!(
        "[{path}:2:12] Operands must be two numbers or two strings\n  at boom ({path}:2)\n  at <script> ({path}:4)\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    #[cfg(feature = "opcode-stats")]
    {
        assert!(stderr.starts_with(&expected));
        assert_has_add_line_after(&stderr, &expected);
    }
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

#[test]
fn check_mode_prints_nothing_and_exits_zero_on_success() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_check_mode_prints_nothing.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"print(\"hi\")\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn check_mode_accepts_try_catch_throw() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_check_mode_try_catch_throw.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"try {\n    throw 1\n} catch (e) {\n    print(e)\n}\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn check_mode_reports_same_compile_error_as_running() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_check_mode_reports_compile_error.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"val x = 1;\n")
        .expect("Failed to write test script");
    drop(file);

    let check_output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    let run_output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert_eq!(65, check_output.status.code().unwrap());
    assert_eq!("", String::from_utf8_lossy(&check_output.stdout));

    let check_stderr = String::from_utf8_lossy(&check_output.stderr);
    let run_stderr = String::from_utf8_lossy(&run_output.stderr);
    assert!(!check_stderr.is_empty());
    assert_eq!(check_stderr, run_stderr);
}

#[test]
fn check_mode_reports_missing_import_with_path_tried() {
    let dir = std::env::temp_dir().join("neon_cli_test_check_missing_import");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    let main_path = dir.join("main.n");
    fs::write(&main_path, "use \"missing\"\n").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("cannot find module 'missing'"), "{stderr}");
    assert!(
        stderr.contains(&dir.join("missing.n").display().to_string()),
        "{stderr}"
    );
}

#[test]
fn check_mode_renders_imported_file_error_against_that_file() {
    let dir = std::env::temp_dir().join("neon_cli_test_check_imported_file_error");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    let main_path = dir.join("main.n");
    let module_path = dir.join("b.n");
    fs::write(&main_path, "use \"b\"\n").expect("Failed to write test script");
    fs::write(&module_path, "val x = 1\nval = 1\n").expect("Failed to write test module");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!("{}:2:", module_path.display())),
        "{stderr}"
    );
    assert!(stderr.contains("val = 1"), "{stderr}");
}

#[test]
fn run_file_reports_a_runtime_error_inside_a_module_body_with_that_module_file_name_and_line() {
    let dir = unique_temp_dir("neon_cli_test_run_module_body_runtime_error");
    let main_path = dir.join("main.n");
    fs::write(&main_path, "use \"utils\"\n").expect("Failed to write test script");
    fs::write(dir.join("utils.n"), "val a = 1\nval x = [1][5]\n")
        .expect("Failed to write test module");
    let utils = dir.canonicalize().unwrap().join("utils.n");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(70, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let utils = utils.display();
    assert!(stderr.starts_with(&format!("[{utils}:2:")), "{stderr}");
    assert!(
        stderr.contains(&format!("\n  at <script> ({utils}:2)\n")),
        "{stderr}"
    );
}

#[test]
fn run_file_names_both_files_in_the_call_trace_when_the_entry_file_calls_into_a_module_that_errors()
{
    let dir = unique_temp_dir("neon_cli_test_run_module_call_trace");
    let main_path = dir.join("main.n");
    fs::write(&main_path, "use \"utils\"\nutils.boom()\n").expect("Failed to write test script");
    fs::write(dir.join("utils.n"), "pub fn boom() {\n  return [1][5]\n}\n")
        .expect("Failed to write test module");
    let utils = dir.canonicalize().unwrap().join("utils.n");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(70, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let utils = utils.display();
    let main = main_path.display();
    assert!(stderr.starts_with(&format!("[{utils}:2:")), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "\n  at boom ({utils}:2)\n  at <script> ({main}:2)\n"
        )),
        "{stderr}"
    );
}

#[test]
fn run_file_reports_a_compile_error_in_an_imported_module_with_that_module_file_name() {
    let dir = unique_temp_dir("neon_cli_test_run_module_compile_error");
    let main_path = dir.join("main.n");
    fs::write(&main_path, "use \"b\"\n").expect("Failed to write test script");
    fs::write(dir.join("b.n"), "val x = 1\nval = 1\n").expect("Failed to write test module");
    let module = dir.canonicalize().unwrap().join("b.n");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!("--> {}:2:", module.display())),
        "{stderr}"
    );
}

#[test]
fn check_mode_accepts_a_program_with_imports() {
    let dir = std::env::temp_dir().join("neon_cli_test_check_accepts_imports");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    let main_path = dir.join("main.n");
    fs::write(&main_path, "use \"utils\"\nprint(utils.double(21))\n")
        .expect("Failed to write test script");
    fs::write(dir.join("utils.n"), "pub fn double(x) { return x * 2 }\n")
        .expect("Failed to write test module");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg(&main_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn check_mode_without_file_prints_usage_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(64, output.status.code().unwrap());
    assert_eq!(
        "Usage: neon --check [--json] <file>\n",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn check_mode_reports_missing_file_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg("/nonexistent_path_neon_cli_test.n")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(66, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("/nonexistent_path_neon_cli_test.n"));
    assert!(!stderr.contains("panic"));
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn help_lists_check_flag() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--check"));
}

#[test]
fn help_shows_merge_count_version() {
    let merges = Command::new("git")
        .args(["rev-list", "--count", "--merges", "--first-parent", "HEAD"])
        .output()
        .expect("Failed to run git");
    let merges = String::from_utf8_lossy(&merges.stdout).trim().to_string();

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let expected = format!(
        "Neon {}.{}.{merges} ",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR")
    );
    assert!(stdout.starts_with(&expected), "{stdout}");
}

#[cfg(feature = "opcode-stats")]
#[test]
fn run_file_prints_opcode_stats_to_stderr_only() {
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join("neon_cli_test_run_file_prints_opcode_stats.n");

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(b"print(\"hello\")\n")
        .expect("Failed to write test script");
    drop(file);

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert!(output.status.success());
    assert_eq!("hello\n", String::from_utf8_lossy(&output.stdout));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut constant_count = None;
    let mut saw_pair_key = false;
    for line in stderr.lines().filter(|line| !line.is_empty()) {
        let mut parts = line.split_whitespace();
        let name = parts.next().expect("line has an opcode name");
        let count: u64 = parts
            .next()
            .expect("line has a count")
            .parse()
            .expect("count is a number");
        assert!(parts.next().is_none(), "line has extra fields: {}", line);
        if name == "Constant" {
            constant_count = Some(count);
        }
        if name.contains("->") {
            saw_pair_key = true;
        }
    }
    assert_eq!(Some(2), constant_count);
    assert!(saw_pair_key, "expected a pair key in report:\n{}", stderr);
}

#[cfg(not(feature = "disassemble"))]
#[allow(clippy::expect_used)]
fn spawn_neon_with_stdin(
    configure: impl FnOnce(&mut Command),
    stdin_input: &[u8],
) -> std::process::Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_neon"));
    configure(&mut command);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn neon binary");

    child
        .stdin
        .take()
        .expect("child stdin")
        .write_all(stdin_input)
        .expect("Failed to write stdin");

    child
}

// Guards against a regression reintroducing an infinite REPL loop: a hung
// child is killed after the deadline instead of letting the test suite hang.
#[cfg(not(feature = "disassemble"))]
#[allow(clippy::expect_used)]
fn wait_with_timeout(
    mut child: std::process::Child,
    timeout: std::time::Duration,
) -> std::process::Output {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if child
            .try_wait()
            .expect("Failed to poll neon binary")
            .is_some()
        {
            break;
        }
        if std::time::Instant::now() >= deadline {
            child.kill().ok();
            child.wait().ok();
            panic!("neon process did not exit within {:?}", timeout);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().expect("Failed to run neon binary")
}

#[cfg(not(feature = "disassemble"))]
#[allow(clippy::expect_used)]
fn run_script_with_stdin(script: &str, stdin_input: &[u8]) -> std::process::Output {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join(format!(
        "neon_cli_test_stdin_{}_{}.n",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let mut file = fs::File::create(&script_path).expect("Failed to create test script");
    file.write_all(script.as_bytes())
        .expect("Failed to write test script");
    drop(file);

    let child = spawn_neon_with_stdin(
        |command| {
            command.arg(&script_path);
        },
        stdin_input,
    );
    let output = child.wait_with_output().expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    output
}

#[cfg(not(feature = "disassemble"))]
fn run_repl_with_stdin(stdin_input: &[u8]) -> std::process::Output {
    let child = spawn_neon_with_stdin(|_| {}, stdin_input);
    wait_with_timeout(child, std::time::Duration::from_secs(5))
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn stdin_read_lines_splits_like_file() {
    let output = run_script_with_stdin("use \"std/stdin\"\nprint(stdin.readLines())\n", b"a\nb\n");

    assert!(output.status.success());
    assert_eq!("[a, b]\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn std_stdin_read_returns_full_piped_text() {
    let output = run_script_with_stdin("use \"std/stdin\"\nprint(stdin.read())\n", b"a\nb\n");

    assert!(output.status.success());
    assert_eq!("a\nb\n\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn stdin_read_on_empty_input_returns_empty_string() {
    let output = run_script_with_stdin(
        "use \"std/stdin\"\nprint(\"[\" + stdin.read() + \"]\")\n",
        b"",
    );

    assert!(output.status.success());
    assert_eq!("[]\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn stdin_second_read_after_eof_returns_empty_string() {
    let script =
        "use \"std/stdin\"\nval first = stdin.read()\nprint(\"[\" + stdin.read() + \"]\")\n";
    let output = run_script_with_stdin(script, b"hi");

    assert!(output.status.success());
    assert_eq!("[]\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[allow(clippy::expect_used)]
fn run_with_stdout_closed_after_one_line(call: &str) -> std::process::Output {
    use std::io::{BufRead, BufReader};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    let script_path = std::env::temp_dir().join(format!(
        "neon_cli_test_closed_stdout_{}_{}.n",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(
        &script_path,
        format!("for i in 0..100000 {{\n  {call}(\"line\\n\")\n}}\n"),
    )
    .expect("Failed to write test script");

    let mut child = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn neon binary");

    let mut reader = BufReader::new(child.stdout.take().expect("child stdout"));
    let mut first = String::new();
    reader.read_line(&mut first).expect("Failed to read line");
    drop(reader);

    let output = wait_with_timeout(child, std::time::Duration::from_secs(10));
    fs::remove_file(&script_path).ok();
    output
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn print_into_closed_pipe_exits_zero() {
    let output = run_with_stdout_closed_after_one_line("print");

    assert!(output.status.success(), "{:?}", output.status);
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn print_into_closed_pipe_writes_nothing_to_stderr() {
    let output = run_with_stdout_closed_after_one_line("print");

    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn write_into_closed_pipe_exits_quietly() {
    let output = run_with_stdout_closed_after_one_line("write");

    assert!(output.status.success(), "{:?}", output.status);
    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[cfg(all(target_os = "linux", not(feature = "disassemble")))]
#[allow(clippy::expect_used)]
fn run_with_stdout_full(call: &str) -> std::process::Output {
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("Failed to open /dev/full");
    Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", &format!("{call}(\"x\\n\")")])
        .stdout(Stdio::from(full))
        .stderr(Stdio::piped())
        .output()
        .expect("Failed to run neon binary")
}

#[cfg(all(target_os = "linux", not(feature = "disassemble")))]
#[test]
fn print_to_full_disk_is_a_runtime_error() {
    let output = run_with_stdout_full("print");

    assert_eq!(Some(70), output.status.code());
    assert!(!output.stderr.is_empty());
}

#[cfg(all(target_os = "linux", not(feature = "disassemble")))]
#[test]
fn write_to_full_disk_is_a_runtime_error() {
    let output = run_with_stdout_full("write");

    assert_eq!(Some(70), output.status.code());
    assert!(!output.stderr.is_empty());
}

#[allow(clippy::expect_used)]
fn unique_temp_dir(name: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    let dir = std::env::temp_dir().join(format!(
        "neon_cli_fmt_test_{}_{}_{}",
        name,
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("Failed to create temp dir");
    dir
}

#[test]
fn fmt_rewrites_file_in_place_and_exits_zero() {
    let dir = unique_temp_dir("rewrite");
    let path = dir.join("a.n");
    fs::write(&path, "val x = 1").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&path)
        .output()
        .expect("Failed to run neon binary");

    let contents = fs::read_to_string(&path).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_eq!("val x = 1\n", contents);
}

#[test]
fn fmt_leaves_already_formatted_file_mtime_unchanged() {
    let dir = unique_temp_dir("mtime");
    let path = dir.join("a.n");
    fs::write(&path, "val x = 1\n").expect("Failed to write test script");

    let mtime_before = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
    fs::File::options()
        .write(true)
        .open(&path)
        .expect("Failed to open test script")
        .set_modified(mtime_before)
        .expect("Failed to set mtime");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&path)
        .output()
        .expect("Failed to run neon binary");

    let mtime_after = fs::metadata(&path).unwrap().modified().unwrap();
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_eq!(mtime_before, mtime_after);
}

#[cfg(unix)]
#[test]
fn fmt_check_directory_skips_symlinks_and_does_not_loop() {
    let dir = unique_temp_dir("symlink_loop");
    let a = dir.join("a.n");
    fs::write(&a, "val x = 1").expect("Failed to write test script");
    std::os::unix::fs::symlink(&dir, dir.join("loop")).expect("Failed to create symlink");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .arg(&dir)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(1, output.status.code().unwrap());
    assert_eq!(
        format!("{}\n", a.display()),
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn fmt_directory_walks_recursively_and_ignores_other_files() {
    let dir = unique_temp_dir("walk");
    let sub = dir.join("sub");
    fs::create_dir_all(&sub).expect("Failed to create nested dir");

    let top = dir.join("a.n");
    let nested = sub.join("b.n");
    let other = dir.join("note.txt");
    fs::write(&top, "val x = 1").expect("Failed to write test script");
    fs::write(&nested, "val y = 2").expect("Failed to write test script");
    fs::write(&other, "val x = 1").expect("Failed to write test file");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&dir)
        .output()
        .expect("Failed to run neon binary");

    let top_contents = fs::read_to_string(&top).unwrap_or_default();
    let nested_contents = fs::read_to_string(&nested).unwrap_or_default();
    let other_contents = fs::read_to_string(&other).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_eq!("val x = 1\n", top_contents);
    assert_eq!("val y = 2\n", nested_contents);
    assert_eq!("val x = 1", other_contents);
}

#[test]
fn fmt_check_directory_lists_files_in_sorted_order() {
    let dir = unique_temp_dir("walk_order");

    let b = dir.join("b.n");
    fs::write(&b, "val y = 2").expect("Failed to write test script");
    let a = dir.join("a.n");
    fs::write(&a, "val x = 1").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .arg(&dir)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(1, output.status.code().unwrap());
    assert_eq!(
        format!("{}\n{}\n", a.display(), b.display()),
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn fmt_check_prints_changed_paths_exits_one_and_writes_nothing() {
    let dir = unique_temp_dir("check_dirty");
    let path = dir.join("a.n");
    fs::write(&path, "val x = 1").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .arg(&path)
        .output()
        .expect("Failed to run neon binary");

    let contents = fs::read_to_string(&path).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(1, output.status.code().unwrap());
    assert_eq!(
        format!("{}\n", path.display()),
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!("val x = 1", contents);
}

#[test]
fn fmt_check_exits_zero_when_clean() {
    let dir = unique_temp_dir("check_clean");
    let path = dir.join("a.n");
    fs::write(&path, "val x = 1\n").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .arg(&path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn fmt_dash_reads_stdin_and_writes_stdout() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn neon binary");

    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"val x = 1")
        .expect("Failed to write stdin");

    let output = child.wait_with_output().expect("Failed to wait on child");

    assert!(output.status.success());
    assert_eq!("val x = 1\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn fmt_check_dash_prints_dash_when_stdin_would_change() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn neon binary");

    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"val x = 1")
        .expect("Failed to write stdin");

    let output = child.wait_with_output().expect("Failed to wait on child");

    assert_eq!(1, output.status.code().unwrap());
    assert_eq!("-\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn fmt_syntax_error_leaves_file_unchanged_formats_rest_and_exits_65() {
    let dir = unique_temp_dir("syntax_error");
    let bad = dir.join("bad.n");
    let good = dir.join("good.n");
    fs::write(&bad, "val = 1\n").expect("Failed to write test script");
    fs::write(&good, "val x = 1").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&bad)
        .arg(&good)
        .output()
        .expect("Failed to run neon binary");

    let bad_contents = fs::read_to_string(&bad).unwrap_or_default();
    let good_contents = fs::read_to_string(&good).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!("val = 1\n", bad_contents);
    assert_eq!("val x = 1\n", good_contents);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&bad.display().to_string()));
    assert!(stderr.contains("expecting variable name"));
    assert!(stderr.contains(":1:5"));
}

#[test]
fn fmt_unreadable_file_is_skipped_rest_still_format_and_exits_74() {
    let dir = unique_temp_dir("unreadable");
    let a = dir.join("a.n");
    let b = dir.join("b.n");
    let c = dir.join("c.n");
    fs::write(&a, "val x = 1").expect("Failed to write test script");
    fs::write(&b, [0xff, 0xfe]).expect("Failed to write test script");
    fs::write(&c, "val y = 2").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&a)
        .arg(&b)
        .arg(&c)
        .output()
        .expect("Failed to run neon binary");

    let a_contents = fs::read_to_string(&a).unwrap_or_default();
    let b_contents = fs::read(&b).unwrap_or_default();
    let c_contents = fs::read_to_string(&c).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(74, output.status.code().unwrap());
    assert_eq!("val x = 1\n", a_contents);
    assert_eq!(vec![0xff, 0xfe], b_contents);
    assert_eq!("val y = 2\n", c_contents);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&b.display().to_string()));
}

#[test]
fn fmt_io_error_takes_precedence_over_syntax_error_exits_74() {
    let dir = unique_temp_dir("io_over_syntax");
    let bad = dir.join("bad.n");
    let unreadable = dir.join("unreadable.n");
    fs::write(&bad, "val = 1\n").expect("Failed to write test script");
    fs::write(&unreadable, [0xff, 0xfe]).expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&dir)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    assert_eq!(74, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&bad.display().to_string()));
    assert!(stderr.contains(&unreadable.display().to_string()));
}

#[cfg(unix)]
#[test]
fn fmt_write_failure_is_skipped_rest_still_format_and_exits_74() {
    use std::os::unix::fs::PermissionsExt;

    let dir = unique_temp_dir("write_failure");
    let readonly = dir.join("a.n");
    let writable = dir.join("b.n");
    fs::write(&readonly, "val x = 1").expect("Failed to write test script");
    fs::write(&writable, "val y = 2").expect("Failed to write test script");

    let mut perms = fs::metadata(&readonly).unwrap().permissions();
    perms.set_mode(0o444);
    fs::set_permissions(&readonly, perms).expect("Failed to set permissions");

    // Root ignores the read-only bit, which would turn this into a false negative.
    if fs::write(&readonly, "val x = 1").is_ok() {
        fs::remove_dir_all(&dir).ok();
        eprintln!("skipping: running as a user that bypasses file permissions");
        return;
    }

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&readonly)
        .arg(&writable)
        .output()
        .expect("Failed to run neon binary");

    let mut perms = fs::metadata(&readonly).unwrap().permissions();
    perms.set_mode(0o644);
    fs::set_permissions(&readonly, perms).ok();

    let writable_contents = fs::read_to_string(&writable).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(74, output.status.code().unwrap());
    assert_eq!("val y = 2\n", writable_contents);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&readonly.display().to_string()));
}

#[cfg(unix)]
#[test]
fn fmt_unreadable_directory_is_skipped_rest_still_format_and_exits_74() {
    use std::os::unix::fs::PermissionsExt;

    let dir = unique_temp_dir("unreadable_dir");
    let a = dir.join("a.n");
    let locked = dir.join("locked");
    fs::write(&a, "val x = 1").expect("Failed to write test script");
    fs::create_dir(&locked).expect("Failed to create locked dir");

    let mut perms = fs::metadata(&locked).unwrap().permissions();
    perms.set_mode(0o000);
    fs::set_permissions(&locked, perms).expect("Failed to set permissions");

    // Root ignores directory permissions, which would turn this into a false negative.
    if fs::read_dir(&locked).is_ok() {
        let mut perms = fs::metadata(&locked).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&locked, perms).ok();
        fs::remove_dir_all(&dir).ok();
        eprintln!("skipping: running as a user that bypasses directory permissions");
        return;
    }

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&dir)
        .output()
        .expect("Failed to run neon binary");

    let mut perms = fs::metadata(&locked).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&locked, perms).ok();

    let a_contents = fs::read_to_string(&a).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(74, output.status.code().unwrap());
    assert_eq!("val x = 1\n", a_contents);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&locked.display().to_string()));
}

#[test]
fn fmt_without_paths_prints_usage_and_exits_64() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(64, output.status.code().unwrap());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert!(!String::from_utf8_lossy(&output.stderr).is_empty());
}

#[test]
fn test_command_reports_top_level_exit_and_runs_no_tests() {
    let body = "exit(3)\ntest \"t\" {\n}\n";
    let output = neon_test(&[("a.n", body)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("a.n\n  exit(3) called\n"), "{stdout}");
    assert!(!stdout.contains("ok"), "{stdout}");
    assert_eq!(Some(1), output.status.code());
}

#[test]
fn fmt_check_without_paths_prints_usage_and_exits_64() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg("--check")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(64, output.status.code().unwrap());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert!(!String::from_utf8_lossy(&output.stderr).is_empty());
}

#[test]
fn fmt_missing_path_exits_66_and_modifies_nothing() {
    let dir = unique_temp_dir("missing");
    let existing = dir.join("a.n");
    let missing = dir.join("does_not_exist.n");
    fs::write(&existing, "val x = 1").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("fmt")
        .arg(&existing)
        .arg(&missing)
        .output()
        .expect("Failed to run neon binary");

    let existing_contents = fs::read_to_string(&existing).unwrap_or_default();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(66, output.status.code().unwrap());
    assert_eq!("val x = 1", existing_contents);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&missing.display().to_string()));
}

#[test]
fn help_lists_fmt_command() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("help")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("fmt"));
    assert!(stdout.contains("--check"));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_starts_with_the_logo_banner() {
    let output = run_repl_with_stdin(b"exit\n");

    assert!(output.status.success());
    let banner = format!(
        "╭────────────╮\n\
         │ █▄  █ ▄▀▀▄ │   neon {}\n\
         │ █ ▀▄█ █▀▀▀ │   a toy language you didn't wait for\n\
         ╰────────────╯   Type 'exit' or Ctrl+D to quit\n",
        env!("NEON_VERSION")
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with(&banner),
        "expected stdout to start with the uncolored banner:\n{}",
        stdout
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_ends_at_eof_without_exit() {
    let output = run_repl_with_stdin(b"print(1)\n");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(">> 1"),
        "expected stdout to contain the printed 1:\n{}",
        stdout
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_exit_stops_before_eof() {
    let output = run_repl_with_stdin(b"print(2)\nexit\nprint(3)\n");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(">> 2"),
        "expected stdout to contain the printed 2:\n{}",
        stdout
    );
    assert!(
        !stdout.contains(">> 3"),
        "expected stdout not to contain the printed 3:\n{}",
        stdout
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_banner_border_is_pink_when_colour_is_forced() {
    let child = spawn_neon_with_stdin(
        |command| {
            command
                .env_remove("NO_COLOR")
                .env("CLICOLOR_FORCE", "1")
                .env("COLORTERM", "truecolor");
        },
        b"exit\n",
    );
    let output = wait_with_timeout(child, std::time::Duration::from_secs(5));

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("38;2;236;89;124"),
        "expected a #ec597c border on the logo:\n{}",
        stdout
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_keeps_state_across_lines() {
    let output = run_repl_with_stdin(b"var x = 1\nprint(x)\nfn f() { return x + 1 }\nprint(f())\n");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(">> 1"),
        "expected stdout to contain the printed 1:\n{}",
        stdout
    );
    assert!(
        stdout.contains(">> 2"),
        "expected stdout to contain the printed 2:\n{}",
        stdout
    );
}

#[cfg(not(feature = "disassemble"))]
#[allow(clippy::expect_used)]
fn run_repl_in_dir_with_stdin(dir: &std::path::Path, stdin_input: &[u8]) -> std::process::Output {
    let child = spawn_neon_with_stdin(
        |command| {
            command.current_dir(dir);
        },
        stdin_input,
    );
    wait_with_timeout(child, std::time::Duration::from_secs(5))
}

#[cfg(not(feature = "disassemble"))]
#[test]
#[allow(clippy::expect_used)]
fn repl_resolves_an_import_relative_to_the_current_directory() {
    let dir = std::env::temp_dir().join("neon_cli_test_repl_import_relative_to_cwd");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    fs::write(dir.join("b.n"), "print(\"loaded b\")\n").expect("Failed to write test module");

    let output = run_repl_in_dir_with_stdin(&dir, b"use \"b\"\n");

    fs::remove_dir_all(&dir).ok();

    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(combined.contains("loaded b"), "{combined}");
    assert!(
        !combined.contains("file imports are not available"),
        "{combined}"
    );
    assert!(!combined.contains("cannot find module"), "{combined}");
}

#[cfg(not(feature = "disassemble"))]
#[test]
#[allow(clippy::expect_used)]
fn repl_reports_missing_import_with_path_tried_in_the_current_directory() {
    let dir = std::env::temp_dir().join("neon_cli_test_repl_missing_import_in_cwd");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    let dir = dir.canonicalize().expect("Failed to canonicalize test dir");

    let output = run_repl_in_dir_with_stdin(&dir, b"use \"missing\"\n");

    fs::remove_dir_all(&dir).ok();

    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("cannot find module 'missing'"),
        "{combined}"
    );
    assert!(
        combined.contains(&dir.join("missing.n").display().to_string()),
        "{combined}"
    );
    assert!(combined.contains("--> <repl>:1:"), "{combined}");
    assert!(combined.contains("| use \"missing\""), "{combined}");
}

#[test]
fn run_renders_an_entry_parse_error_with_the_relative_path_typed() {
    let dir = std::env::temp_dir().join("neon_cli_test_entry_parse_error_relative");
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    fs::write(dir.join("syn.n"), "val x = 1\nval = 1\n").expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .current_dir(&dir)
        .arg("syn.n")
        .output()
        .expect("Failed to run neon binary");

    fs::remove_dir_all(&dir).ok();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--> syn.n:2:"), "{stderr}");
}

#[test]
fn version_flag_prints_neon_version_and_exits_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--version")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!(
        format!("neon {}\n", env!("NEON_VERSION")),
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn short_version_flag_matches_long_flag() {
    let long = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--version")
        .output()
        .expect("Failed to run neon binary");
    let short = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("-V")
        .output()
        .expect("Failed to run neon binary");

    assert!(short.status.success());
    assert_eq!(long.status.code(), short.status.code());
    assert_eq!(long.stdout, short.stdout);
}

#[test]
fn version_flag_ignores_further_arguments() {
    let plain = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--version")
        .output()
        .expect("Failed to run neon binary");
    let extra = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["--version", "foo.n", "bar"])
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(plain.status.code(), extra.status.code());
    assert_eq!(plain.stdout, extra.stdout);
    assert!(extra.stderr.is_empty());
}

#[test]
fn help_lists_version_flag() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("help")
        .output()
        .expect("Failed to run neon binary");

    assert!(String::from_utf8_lossy(&output.stdout).contains("--version"));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_flag_runs_snippet() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "print(1 + 2)"])
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("3\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_reports_compile_error_with_exit_65() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "print(missing)"])
        .output()
        .expect("Failed to run neon binary");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(Some(65), output.status.code());
    assert!(stderr.contains("<eval>"), "stderr was: {}", stderr);
    assert!(
        stderr.contains("undefined variable 'missing'"),
        "stderr was: {}",
        stderr
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_reports_runtime_error_with_exit_70() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "print([1][5])"])
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(Some(70), output.status.code());
    assert!(!output.stderr.is_empty());
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_passes_trailing_arguments_as_args() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "print(args)", "a", "b"])
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("[a, b]\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_rejects_file_module_import() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "use \"utils\" as u\nprint(u.double(1))"])
        .output()
        .expect("Failed to run neon binary");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(Some(65), output.status.code());
    assert!(stderr.contains("E0056"), "stderr was: {}", stderr);
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn long_eval_flag_matches_short_flag() {
    let short = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "print(1 + 2)"])
        .output()
        .expect("Failed to run neon binary");
    let long = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["--eval", "print(1 + 2)"])
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(short.status.code(), long.status.code());
    assert_eq!(short.stdout, long.stdout);
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_without_snippet_prints_usage_and_exits_64() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("-e")
        .output()
        .expect("Failed to run neon binary");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(Some(64), output.status.code());
    assert!(stderr.contains("Usage: neon -e"), "stderr was: {}", stderr);
    assert!(!stderr.contains("panicked"), "stderr was: {}", stderr);
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn help_lists_eval_flag() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("help")
        .output()
        .expect("Failed to run neon binary");

    assert!(String::from_utf8_lossy(&output.stdout).contains("neon -e"));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_runs_program_from_stdin() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-"]);
        },
        b"print(1 + 2)\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    assert!(output.status.success());
    assert_eq!("3\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_passes_trailing_arguments_as_args() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-", "a", "b"]);
        },
        b"print(args)\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    assert!(output.status.success());
    assert_eq!("[a, b]\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_reports_compile_error_with_exit_65() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-"]);
        },
        b"print(missing)\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(Some(65), output.status.code());
    assert!(stderr.contains("<stdin>"), "stderr was: {}", stderr);
    assert!(
        stderr.contains("undefined variable 'missing'"),
        "stderr was: {}",
        stderr
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_reports_runtime_error_with_exit_70() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-"]);
        },
        b"print([1][5])\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    assert_eq!(Some(70), output.status.code());
    assert!(!output.stderr.is_empty());
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_rejects_file_module_import() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-"]);
        },
        b"use \"utils\" as u\nprint(u.double(1))\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(Some(65), output.status.code());
    assert!(stderr.contains("E0056"), "stderr was: {}", stderr);
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn help_lists_stdin_dash() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("help")
        .output()
        .expect("Failed to run neon binary");

    assert!(String::from_utf8_lossy(&output.stdout).contains("neon - [args...]"));
}

#[allow(clippy::expect_used)]
fn run_script_file(name: &str, source: &str) -> (std::process::Output, std::path::PathBuf) {
    let script_path = std::env::temp_dir().join(name);
    fs::write(&script_path, source).expect("Failed to write test script");
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_file(&script_path).ok();
    (output, script_path)
}

#[test]
fn run_file_reports_uncaught_throw_error_with_message_and_throw_site_trace() {
    let (output, script_path) = run_script_file(
        "neon_cli_test_uncaught_throw_error.n",
        "fn inner() {\n  throw Error(\"x\")\n}\nfn outer() {\n  inner()\n  print(\"unreachable\")\n}\nouter()\n",
    );

    assert_eq!(70, output.status.code().unwrap());
    let path = script_path.display();
    let expected = format!(
        "[{path}:2:3] x\n  at inner ({path}:2)\n  at outer ({path}:5)\n  at <script> ({path}:8)\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    #[cfg(feature = "opcode-stats")]
    assert!(stderr.starts_with(&expected), "{stderr}");
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

#[test]
fn run_file_reports_uncaught_throw_string_as_uncaught() {
    let (output, script_path) = run_script_file(
        "neon_cli_test_uncaught_throw_string.n",
        "val a = 1\nthrow \"boom\"\n",
    );

    assert_eq!(70, output.status.code().unwrap());
    let path = script_path.display();
    let expected = format!("[{path}:2:1] Uncaught: boom\n  at <script> ({path}:2)\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    #[cfg(feature = "opcode-stats")]
    assert!(stderr.starts_with(&expected), "{stderr}");
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

#[test]
fn run_file_reports_uncaught_throw_string_from_a_map_callback() {
    let (output, script_path) = run_script_file(
        "neon_cli_test_uncaught_throw_string_map_callback.n",
        "val xs = [1].map(fn(x) {\n  throw \"boom\"\n})\n",
    );

    assert_eq!(70, output.status.code().unwrap());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let path = script_path.display();
    assert!(
        stderr.starts_with(&format!("[{path}:2:3] Uncaught: boom\n")),
        "{stderr}"
    );
}

#[test]
fn run_file_reports_a_rethrown_error_at_its_original_throw_site() {
    let (output, script_path) = run_script_file(
        "neon_cli_test_uncaught_rethrow_error.n",
        "fn f() {\n  throw Error(\"x\")\n}\nfn g() {\n  try {\n    f()\n  } catch (e) {\n    throw e\n  }\n}\ng()\n",
    );

    assert_eq!(70, output.status.code().unwrap());
    let path = script_path.display();
    let expected = format!(
        "[{path}:2:3] x\n  at f ({path}:2)\n  at g ({path}:6)\n  at <script> ({path}:11)\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    #[cfg(feature = "opcode-stats")]
    assert!(stderr.starts_with(&expected), "{stderr}");
    #[cfg(not(feature = "opcode-stats"))]
    assert_eq!(expected, stderr);
}

#[allow(clippy::expect_used)]
fn json_check_dir(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("neon_cli_test_check_json_{}", name));
    fs::remove_dir_all(&dir).ok();
    fs::create_dir_all(&dir).expect("Failed to create test dir");
    for (file, source) in files {
        fs::write(dir.join(file), source).expect("Failed to write test file");
    }
    dir
}

#[allow(clippy::expect_used)]
fn run_check_json(dir: &std::path::Path, file: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--check")
        .arg("--json")
        .arg(dir.join(file))
        .output()
        .expect("Failed to run neon binary")
}

#[test]
fn check_json_prints_empty_array_for_clean_file() {
    let dir = json_check_dir("clean", &[("main.n", "print(1)\n")]);
    let output = run_check_json(&dir, "main.n");
    fs::remove_dir_all(&dir).ok();

    assert_eq!(0, output.status.code().unwrap());
    assert_eq!("[]\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn check_json_prints_compile_error_fields() {
    let dir = json_check_dir("fields", &[("main.n", "print(y)\n")]);
    let output = run_check_json(&dir, "main.n");
    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!(
        "[{\"file\":null,\"line\":1,\"column\":7,\"code\":\"E0013\",\"message\":\"Undefined variable 'y'\"}]\n",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn check_json_gives_entry_error_null_file() {
    let dir = json_check_dir("null_file", &[("main.n", "print(y)\n")]);
    let output = run_check_json(&dir, "main.n");
    fs::remove_dir_all(&dir).ok();

    assert!(String::from_utf8_lossy(&output.stdout).starts_with("[{\"file\":null,"));
}

#[test]
fn check_json_names_imported_module_file() {
    let dir = json_check_dir(
        "imported",
        &[
            ("main.n", "use \"bad\" as b\nprint(1)\n"),
            ("bad.n", "print(q)\n"),
        ],
    );
    let output = run_check_json(&dir, "main.n");
    let expected = format!(
        "[{{\"file\":\"{}\",\"line\":1,\"column\":7,\"code\":\"E0013\",\"message\":\"Undefined variable 'q'\"}}]\n",
        dir.canonicalize().unwrap().join("bad.n").display()
    );
    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!(expected, String::from_utf8_lossy(&output.stdout));
}

#[test]
fn check_json_keeps_reported_order() {
    let dir = json_check_dir("order", &[("main.n", "print(y)\nprint(z)\n")]);
    let output = run_check_json(&dir, "main.n");
    fs::remove_dir_all(&dir).ok();

    assert_eq!(
        "[{\"file\":null,\"line\":1,\"column\":7,\"code\":\"E0013\",\"message\":\"Undefined variable 'y'\"},{\"file\":null,\"line\":2,\"column\":7,\"code\":\"E0013\",\"message\":\"Undefined variable 'z'\"}]\n",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn check_json_reads_stdin_and_resolves_imports_from_current_dir() {
    let dir = json_check_dir("stdin", &[("ok.n", "pub val a = 1\n")]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["--check", "--json", "-"])
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to run neon binary");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(b"use \"ok\" as o\nprint(o.a)\nprint(y)\n")
        .expect("Failed to write stdin");
    let output = child.wait_with_output().expect("Failed to wait for neon");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    fs::remove_dir_all(&dir).ok();

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!(
        "[{\"file\":null,\"line\":3,\"column\":7,\"code\":\"E0013\",\"message\":\"Undefined variable 'y'\"}]\n",
        stdout
    );
    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn check_json_prints_nothing_to_stderr() {
    let dir = json_check_dir("stderr", &[("main.n", "print(y)\n")]);
    let output = run_check_json(&dir, "main.n");
    fs::remove_dir_all(&dir).ok();

    assert_eq!("", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn help_lists_check_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");

    assert!(String::from_utf8_lossy(&output.stdout).contains("neon --check --json <file.n|->"));
}

#[test]
fn check_rejects_extra_arguments() {
    for args in [
        &["--check", "foo.n", "--json"][..],
        &["--check", "--json", "foo.n", "extra"][..],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_neon"))
            .args(args)
            .output()
            .expect("Failed to run neon binary");

        assert_eq!(64, output.status.code().unwrap());
        assert_eq!(
            "Usage: neon --check [--json] <file>\n",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!("", String::from_utf8_lossy(&output.stdout));
    }
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn write_prints_without_trailing_newline() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "write(\"a\", 1)\nwrite(\"b\")"])
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("a 1b", String::from_utf8_lossy(&output.stdout));
}

#[allow(clippy::expect_used)]
fn run_semantic_tokens(name: &str, source: &str) -> std::process::Output {
    let dir = json_check_dir(name, &[("main.n", source)]);
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--semantic-tokens")
        .arg(dir.join("main.n"))
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();
    output
}

#[test]
fn semantic_tokens_prints_tokens_despite_undefined_variable() {
    let output = run_semantic_tokens("undefined", "val a = 1\nprint(a)\nprint(y)\n");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            r#"{"line":1,"column":5,"length":1,"type":"variable","modifiers":["declaration","readonly"]}"#
        ),
        "{stdout}"
    );
    assert!(stdout.starts_with('['), "{stdout}");
}

#[test]
fn semantic_tokens_prints_nothing_and_exits_65_when_file_does_not_parse() {
    let output = run_semantic_tokens("parse_error", "val = ;\n");

    assert_eq!(65, output.status.code().unwrap());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn semantic_tokens_resolves_sibling_module_export() {
    let dir = json_check_dir(
        "semantic_sibling",
        &[
            ("ok.n", "pub val a = 1\n"),
            ("main.n", "use \"ok\" as o\nprint(o.a)\n"),
        ],
    );
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--semantic-tokens")
        .arg(dir.join("main.n"))
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            r#"{"line":2,"column":9,"length":1,"type":"variable","modifiers":["readonly"]}"#
        ),
        "{stdout}"
    );
}

#[test]
fn semantic_tokens_reads_stdin_when_path_is_dash() {
    let dir = json_check_dir("semantic_stdin", &[("ok.n", "pub val a = 1\n")]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["--semantic-tokens", "-"])
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to run neon binary");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(b"use \"ok\" as o\nprint(o.a)\n")
        .expect("Failed to write stdin");
    let output = child.wait_with_output().expect("Failed to wait for neon");
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with('['), "{stdout}");
    assert!(
        stdout.contains(
            r#"{"line":2,"column":9,"length":1,"type":"variable","modifiers":["readonly"]}"#
        ),
        "{stdout}"
    );
}

#[test]
fn semantic_tokens_without_file_prints_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--semantic-tokens")
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(64, output.status.code().unwrap());
    assert_eq!(
        "Usage: neon --semantic-tokens <file>\n",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn semantic_tokens_rejects_extra_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["--semantic-tokens", "foo.n", "extra"])
        .output()
        .expect("Failed to run neon binary");

    assert_eq!(64, output.status.code().unwrap());
    assert_eq!(
        "Usage: neon --semantic-tokens <file>\n",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn help_lists_semantic_tokens() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");

    assert!(String::from_utf8_lossy(&output.stdout).contains("neon --semantic-tokens <file.n|->"));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn eval_flag_reads_math_pi() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "use \"std/math\"\nprint(math.PI)"])
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!(
        "3.141592653589793\n",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn dash_reads_math_pi() {
    let output = spawn_neon_with_stdin(
        |command| {
            command.args(["-"]);
        },
        b"use \"std/math\"\nprint(math.PI)\n",
    )
    .wait_with_output()
    .expect("Failed to wait on child");

    assert!(output.status.success());
    assert_eq!(
        "3.141592653589793\n",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn repl_reads_math_pi_on_a_later_line() {
    let output = run_repl_with_stdin(b"use \"std/math\"\nprint(math.PI)\n");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(">> 3.141592653589793"),
        "expected stdout to contain pi:\n{}",
        stdout
    );
}

#[test]
fn env_get_reads_a_set_variable() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "use \"std/env\"\nprint(env.get(\"NEON_TEST_VAR\"))\n"])
        .env("NEON_TEST_VAR", "hello")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("hello\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn env_vars_contains_a_set_variable() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args([
            "-e",
            "use \"std/env\"\nprint(env.vars()[\"NEON_TEST_VAR\"])\n",
        ])
        .env("NEON_TEST_VAR", "hello")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("hello\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(unix)]
#[test]
fn env_get_errors_on_non_unicode_variable() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "use \"std/env\"\nprint(env.get(\"NEON_TEST_BAD\"))\n"])
        .env("NEON_TEST_BAD", OsStr::from_bytes(b"\xff\xfe"))
        .output()
        .expect("Failed to run neon binary");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("env.get: variable 'NEON_TEST_BAD' is not valid Unicode")
    );
}

#[cfg(unix)]
#[test]
fn env_vars_skips_non_unicode_variable() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args([
            "-e",
            "use \"std/env\"\nprint(env.vars().contains(\"NEON_TEST_BAD\"))\nprint(env.vars()[\"NEON_TEST_VAR\"])\n",
        ])
        .env("NEON_TEST_BAD", OsStr::from_bytes(b"\xff\xfe"))
        .env("NEON_TEST_VAR", "hello")
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("false\nhello\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn eprint_writes_to_stderr_only() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "eprint(\"a\", 1)"])
        .output()
        .expect("Failed to run neon binary");

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_program_stderr("a 1\n", &String::from_utf8_lossy(&output.stderr));
}

#[test]
fn eprint_without_arguments_is_an_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", "eprint()"])
        .output()
        .expect("Failed to run neon binary");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("eprint() expects at least 1 argument")
    );
}

#[allow(clippy::expect_used)]
fn run_neon_snippet(code: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_neon"))
        .args(["-e", code])
        .output()
        .expect("Failed to run neon binary")
}

#[test]
fn exit_ends_the_cli_with_the_code() {
    let output = run_neon_snippet("exit(3)");

    assert_eq!(Some(3), output.status.code());
    assert_program_stderr("", &String::from_utf8_lossy(&output.stderr));
}

#[test]
fn exit_accepts_255() {
    let output = run_neon_snippet("exit(255)");

    assert_eq!(Some(255), output.status.code());
}

#[test]
fn exit_defaults_to_code_0() {
    let output = run_neon_snippet("exit()");

    assert_eq!(Some(0), output.status.code());
}

#[test]
fn exit_keeps_earlier_output_and_stops_the_script() {
    let output = run_neon_snippet("print(\"before\")\nexit(3)\nprint(\"after\")");

    assert_eq!(Some(3), output.status.code());
    assert_eq!("before\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn exit_skips_catch_from_inside_a_try() {
    let output = run_neon_snippet(
        "fn quit() {\n    exit(4)\n}\ntry {\n    quit()\n} catch (e) {\n    print(\"caught\")\n}\nprint(\"after\")",
    );

    assert_eq!(Some(4), output.status.code());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_program_stderr("", &String::from_utf8_lossy(&output.stderr));
}

#[test]
fn exit_inside_a_map_callback_ends_the_program() {
    let output = run_neon_snippet("[1, 2].map { exit(5) }\nprint(\"after\")");

    assert_eq!(Some(5), output.status.code());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
}

#[test]
#[allow(clippy::expect_used)]
fn exit_in_an_imported_module_skips_the_entry() {
    let dir = unique_temp_dir("exit_module");
    fs::write(dir.join("quit.n"), "print(\"module\")\nexit(6)\n").expect("Failed to write module");
    let main = dir.join("main.n");
    fs::write(&main, "use \"quit\"\nprint(\"entry\")\n").expect("Failed to write entry");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&main)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();

    assert_eq!(Some(6), output.status.code());
    assert_eq!("module\n", String::from_utf8_lossy(&output.stdout));
}

#[cfg(not(feature = "disassemble"))]
#[test]
fn exit_ends_the_repl_with_the_code() {
    let output = run_repl_with_stdin(b"exit(2)\nprint(1)\n");

    assert_eq!(Some(2), output.status.code());
    assert!(!String::from_utf8_lossy(&output.stdout).contains(">> 1\n"));
}

fn run_log_snippet(code: &str) -> std::process::Output {
    run_neon_snippet(&format!("use \"std/log\"\n{code}"))
}

fn assert_log_stderr(code: &str, expected_stderr: &str) {
    let output = run_log_snippet(code);

    assert!(output.status.success());
    assert_eq!("", String::from_utf8_lossy(&output.stdout));
    assert_program_stderr(expected_stderr, &String::from_utf8_lossy(&output.stderr));
}

#[test]
fn log_info_writes_to_stderr_only() {
    assert_log_stderr("log.info(\"started\")", "[info] started\n");
}

#[test]
fn log_warn_and_error_are_tagged() {
    assert_log_stderr("log.warn(\"w\")\nlog.error(\"e\")", "[warn] w\n[error] e\n");
}

#[test]
fn log_debug_is_dropped_by_default() {
    assert_log_stderr("log.debug(\"x\")", "");
}

#[test]
fn log_debug_after_set_level_debug() {
    assert_log_stderr("log.setLevel(\"debug\")\nlog.debug(\"x\")", "[debug] x\n");
}

#[test]
fn log_error_level_keeps_only_errors() {
    assert_log_stderr(
        "log.setLevel(\"error\")\nlog.info(\"i\")\nlog.warn(\"w\")\nlog.error(\"e\")",
        "[error] e\n",
    );
}

#[test]
fn log_off_drops_everything() {
    assert_log_stderr(
        "log.setLevel(\"off\")\nlog.error(\"e\")\nlog.debug(\"d\")",
        "",
    );
}

#[test]
fn log_level_defaults_to_info() {
    let output = run_log_snippet("print(log.level())");

    assert!(output.status.success());
    assert_eq!("info\n", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn log_set_level_rejects_unknown_name_catchably() {
    let output = run_log_snippet("try { log.setLevel(\"loud\") } catch (e) { print(e.message) }");

    assert!(output.status.success());
    assert_eq!(
        "unknown log level 'loud', expected debug, info, warn, error or off\n",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn log_set_level_error_trace_names_std_log() {
    let output = run_log_snippet("log.setLevel(\"loud\")");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("at setLevel (std/log:"), "{stderr}");
}

#[test]
fn log_prints_any_value_like_print() {
    assert_log_stderr("log.info([1, 2])", "[info] [1, 2]\n");
}

#[test]
#[allow(clippy::expect_used)]
fn log_level_set_in_an_imported_module_applies_to_the_entry() {
    let dir = unique_temp_dir("log_level_module");
    fs::write(
        dir.join("quiet.n"),
        "use \"std/log\"\n\nlog.setLevel(\"off\")\n",
    )
    .expect("Failed to write module");
    let main = dir.join("main.n");
    fs::write(
        &main,
        "use \"std/log\"\nuse \"quiet\"\n\nlog.info(\"dropped\")\n",
    )
    .expect("Failed to write entry");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&main)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();

    assert!(output.status.success());
    assert_program_stderr("", &String::from_utf8_lossy(&output.stderr));
}

#[allow(clippy::expect_used)]
fn neon_test(files: &[(&str, &str)], args: &[&str]) -> std::process::Output {
    let dir = unique_temp_dir("test_cmd");
    for (name, body) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().expect("file has a parent")).expect("Failed to mkdir");
        fs::write(path, body).expect("Failed to write file");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .current_dir(&dir)
        .arg("test")
        .args(args)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();
    output
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const PASS_AND_FAIL: &str =
    "test \"adds\" {\n  assert(1 + 1 == 2)\n}\n\ntest \"breaks\" {\n  assert(false)\n}\n";

#[test]
fn test_command_prints_ok_line_per_passing_test() {
    let output = neon_test(
        &[("a.n", "test \"one\" {\n}\ntest \"two\" {\n}\n")],
        &["a.n"],
    );
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("a.n\n  ok    one ("), "{stdout}");
    assert!(stdout.contains("\n  ok    two ("), "{stdout}");
}

#[test]
fn test_command_prints_fail_with_error_and_location() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  FAIL  breaks ("), "{stdout}");
    assert!(
        stdout.contains("\n        [a.n:6:9] assertion failed: false\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\n          at test breaks (a.n:6)"),
        "{stdout}"
    );
}

#[test]
fn test_command_starts_each_file_with_fresh_globals() {
    let a = "use \"std/random\"\nrandom.seed(7)\ntest \"t\" {\n}\n";
    let b = "use \"std/random\"\nvar x = random.int(0, 1099511627776)\ntest \"u\" {\n  assert(x != 980748996055)\n}\n";
    let output = neon_test(&[("a.n", a), ("b.n", b)], &["a.n", "b.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("b.n\n  ok    u ("), "{stdout}");
    assert_eq!(Some(0), output.status.code(), "{stdout}");
}

#[test]
fn test_command_runs_every_file_in_a_directory_in_name_order() {
    let output = neon_test(
        &[
            ("d/b.n", "test \"tb\" {\n}\n"),
            ("d/a.n", "test \"ta\" {\n}\n"),
        ],
        &["d"],
    );
    let stdout = stdout_of(&output);
    let a = stdout.find("d/a.n\n  ok    ta").expect(&stdout);
    let b = stdout.find("d/b.n\n  ok    tb").expect(&stdout);
    assert!(a < b, "{stdout}");
}

#[test]
fn test_command_prints_nothing_for_a_file_without_tests() {
    let output = neon_test(
        &[("a.n", "print(1)\n"), ("b.n", "test \"t\" {\n}\n")],
        &["a.n", "b.n"],
    );
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("1\nb.n\n"), "{stdout}");
    assert!(!stdout.contains("a.n"), "{stdout}");
}

#[test]
fn test_command_prints_summary_counts() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("\n\n2 tests: 1 passed, 1 failed ("),
        "{stdout}"
    );
}

#[test]
fn test_command_prints_durations_in_milliseconds() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["a.n"]);
    let stdout = stdout_of(&output);
    let durations = stdout
        .lines()
        .filter(|line| {
            let digits = line.rsplit_once('(').map(|(_, rest)| rest);
            digits.is_some_and(|rest| {
                rest.strip_suffix(" ms)")
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            })
        })
        .count();
    assert_eq!(3, durations, "{stdout}");
}

#[test]
fn test_command_exits_zero_when_all_pass() {
    let output = neon_test(&[("a.n", "test \"t\" {\n}\n")], &["a.n"]);
    assert_eq!(Some(0), output.status.code());
}

#[test]
fn test_command_exits_zero_with_no_tests() {
    let output = neon_test(&[("a.n", "print(1)\n")], &["a.n"]);
    assert_eq!(Some(0), output.status.code());
    assert!(stdout_of(&output).contains("0 tests"));
}

#[test]
fn test_command_exits_one_when_a_test_fails() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["a.n"]);
    assert_eq!(Some(1), output.status.code());
}

#[test]
fn test_command_reports_exit_call_as_failure_and_runs_the_rest() {
    let body = "test \"quits\" {\n  exit(3)\n}\ntest \"after\" {\n}\n";
    let output = neon_test(&[("a.n", body)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  FAIL  quits ("), "{stdout}");
    assert!(stdout.contains("\n        exit(3) called\n"), "{stdout}");
    assert!(stdout.contains("  ok    after ("), "{stdout}");
    assert_eq!(Some(1), output.status.code());
}

#[test]
fn test_command_skips_tests_when_the_top_level_fails() {
    let body = "var a = [1][5]\ntest \"t\" {\n}\n";
    let output = neon_test(&[("a.n", body)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("a.n\n  "), "{stdout}");
    assert!(!stdout.contains("ok"), "{stdout}");
    assert!(
        stdout.contains("\n  [a.n:1:12] Array index out of bounds: index 5"),
        "{stdout}"
    );
    assert!(stdout.contains("0 tests"), "{stdout}");
    assert_eq!(Some(1), output.status.code());
}

#[test]
fn test_command_exits_65_on_compile_error_and_runs_other_files() {
    let output = neon_test(
        &[("a.n", "var = \n"), ("b.n", "test \"t\" {\n}\n")],
        &["a.n", "b.n"],
    );
    assert_eq!(Some(65), output.status.code());
    assert!(stdout_of(&output).contains("  ok    t ("));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error[E0005]: expecting variable name."),
        "{stderr}"
    );
    assert!(stderr.contains("--> a.n:1:5"), "{stderr}");
}

#[test]
fn test_command_compile_error_wins_over_failed_test() {
    let output = neon_test(
        &[("a.n", "var = \n"), ("b.n", PASS_AND_FAIL)],
        &["a.n", "b.n"],
    );
    assert_eq!(Some(65), output.status.code());
}

#[test]
fn test_command_exits_66_and_runs_nothing_for_a_missing_path() {
    let output = neon_test(
        &[("a.n", "var = \n"), ("b.n", "test \"t\" {\n}\n")],
        &["b.n", "a.n", "nope.n"],
    );
    assert_eq!(Some(66), output.status.code());
    assert_eq!("", stdout_of(&output));
}

#[test]
fn test_command_without_paths_prints_usage_and_exits_64() {
    let output = neon_test(&[], &[]);
    assert_eq!(Some(64), output.status.code());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage: neon test"));
}

const FILTER_FILE: &str = "test \"adds one\" {\n}\ntest \"adds two\" {\n}\ntest \"Other\" {\n}\n";

#[test]
fn test_command_filter_runs_only_matching_tests() {
    let output = neon_test(&[("a.n", FILTER_FILE)], &["--filter", "adds", "a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  ok    adds one ("), "{stdout}");
    assert!(stdout.contains("  ok    adds two ("), "{stdout}");
    assert!(!stdout.contains("Other"), "{stdout}");
}

#[test]
fn test_command_filter_runs_the_matched_body_over_top_level_state() {
    let source =
        "var x = 1\ntest \"first\" {\n  assert(false)\n}\ntest \"second\" {\n  assert(x == 1)\n}\n";
    let output = neon_test(&[("a.n", source)], &["--filter", "second", "a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  ok    second ("), "{stdout}");
    assert!(!stdout.contains("first"), "{stdout}");
    assert!(stdout.contains("1 tests: 1 passed, 0 failed"), "{stdout}");
    assert_eq!(Some(0), output.status.code(), "{stdout}");
}

#[test]
fn test_command_filter_is_case_sensitive() {
    let output = neon_test(&[("a.n", FILTER_FILE)], &["--filter", "other", "a.n"]);
    let stdout = stdout_of(&output);
    assert!(!stdout.contains("Other"), "{stdout}");
    assert!(stdout.contains("0 tests"), "{stdout}");
}

#[test]
fn test_command_filter_leaves_unmatched_tests_out_of_the_counts() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["--filter", "adds", "a.n"]);
    let stdout = stdout_of(&output);
    assert!(!stdout.contains("breaks"), "{stdout}");
    assert!(stdout.contains("1 tests: 1 passed, 0 failed"), "{stdout}");
    assert_eq!(Some(0), output.status.code(), "{stdout}");
}

#[test]
fn test_command_filter_skips_a_file_without_a_match() {
    let skipped = "print(\"top level ran\")\nassert(false)\ntest \"nope\" {\n}\n";
    let output = neon_test(
        &[("a.n", skipped), ("b.n", FILTER_FILE)],
        &["--filter", "Other", "a.n", "b.n"],
    );
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("b.n\n  ok    Other ("), "{stdout}");
    assert!(!stdout.contains("a.n"), "{stdout}");
    assert!(!stdout.contains("top level ran"), "{stdout}");
    assert_eq!(Some(0), output.status.code(), "{stdout}");
}

#[test]
fn test_command_filter_still_reports_compile_errors() {
    let output = neon_test(
        &[("a.n", "var x = \ntest \"t\" {\n}\n")],
        &["--filter", "zzz", "a.n"],
    );
    assert_eq!(Some(65), output.status.code());
}

#[test]
fn test_command_filter_may_follow_the_paths() {
    let output = neon_test(&[("a.n", FILTER_FILE)], &["a.n", "--filter", "two"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  ok    adds two ("), "{stdout}");
    assert!(!stdout.contains("adds one"), "{stdout}");
}

#[test]
fn test_command_filter_exits_zero_when_nothing_matches() {
    let output = neon_test(&[("a.n", FILTER_FILE)], &["--filter", "zzz", "a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("0 tests"), "{stdout}");
    assert_eq!(Some(0), output.status.code(), "{stdout}");
}

#[test]
fn test_command_filter_without_a_value_prints_usage_and_exits_64() {
    let output = neon_test(&[("a.n", FILTER_FILE)], &["a.n", "--filter"]);
    assert_eq!(Some(64), output.status.code());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("Usage: neon test [--filter <text>] <paths...>")
    );
}

#[test]
fn test_command_filter_without_paths_prints_usage_and_exits_64() {
    let output = neon_test(&[], &["--filter", "x"]);
    assert_eq!(Some(64), output.status.code());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Usage: neon test [--filter"));
}

#[test]
fn test_command_filter_given_twice_uses_the_last() {
    let output = neon_test(
        &[("a.n", FILTER_FILE)],
        &["--filter", "one", "--filter", "two", "a.n"],
    );
    let stdout = stdout_of(&output);
    assert!(stdout.contains("adds two"), "{stdout}");
    assert!(!stdout.contains("adds one"), "{stdout}");
}

#[allow(clippy::expect_used)]
fn neon_test_with_unreadable(name: &str, files: &[(&str, &str)]) -> std::process::Output {
    let dir = unique_temp_dir(name);
    fs::write(dir.join("bad.n"), [0xff, 0xfe]).expect("Failed to write file");
    let mut args = vec!["bad.n"];
    for (file, body) in files {
        fs::write(dir.join(file), body).expect("Failed to write file");
        args.push(file);
    }
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .current_dir(&dir)
        .arg("test")
        .args(args)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();
    output
}

#[test]
fn test_command_exits_74_for_an_unreadable_file_and_runs_the_rest() {
    let output = neon_test_with_unreadable("test_cmd_io", &[("a.n", "test \"t\" {\n}\n")]);
    assert_eq!(Some(74), output.status.code());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bad.n"));
    assert!(stdout_of(&output).contains("  ok    t ("));
}

#[test]
fn test_command_io_error_wins_over_compile_error() {
    let output = neon_test_with_unreadable("test_cmd_io_65", &[("a.n", "var = \n")]);
    assert_eq!(Some(74), output.status.code());
}

#[test]
fn test_command_io_error_wins_over_failed_test() {
    let output = neon_test_with_unreadable("test_cmd_io_1", &[("a.n", PASS_AND_FAIL)]);
    assert_eq!(Some(74), output.status.code());
}

const FAIL_WITH_OUTPUT: &str =
    "test \"loud\" {\n  print(\"hello\")\n  print(1, 2)\n  assert(false)\n}\n";

#[test]
fn test_command_drops_the_output_of_a_passing_test() {
    let output = neon_test(
        &[("a.n", "test \"quiet\" {\n  print(\"hidden\")\n}\n")],
        &["a.n"],
    );
    let stdout = stdout_of(&output);
    assert!(stdout.contains("  ok    quiet ("), "{stdout}");
    assert!(!stdout.contains("hidden"), "{stdout}");
}

#[test]
fn test_command_shows_a_failing_tests_output_after_its_error() {
    let output = neon_test(&[("a.n", FAIL_WITH_OUTPUT)], &["a.n"]);
    let stdout = stdout_of(&output);
    let error = stdout.find("assertion failed").expect(&stdout);
    let marker = stdout
        .find("\n        --- output ---\n        hello\n        1 2\n")
        .expect(&stdout);
    assert!(error < marker, "{stdout}");
}

#[test]
fn test_command_omits_the_output_line_for_a_failing_test_that_printed_nothing() {
    let output = neon_test(&[("a.n", PASS_AND_FAIL)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.contains("FAIL  breaks ("), "{stdout}");
    assert!(!stdout.contains("--- output ---"), "{stdout}");
}

#[test]
fn test_command_shows_the_output_of_a_test_that_exits() {
    let source = "test \"leave\" {\n  print(\"before\")\n  exit(3)\n}\n";
    let output = neon_test(&[("a.n", source)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("exit(3) called\n        --- output ---\n        before\n"),
        "{stdout}"
    );
}

#[test]
fn test_command_keeps_write_output_without_a_newline() {
    let source = "test \"w\" {\n  write(\"a\")\n  write(\"b\")\n  assert(false)\n}\n";
    let output = neon_test(&[("a.n", source)], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("--- output ---\n        ab\n\n1 tests"),
        "{stdout}"
    );
}

#[test]
fn test_command_prints_top_level_output_as_it_happens() {
    let output = neon_test(&[("a.n", "print(\"top\")\ntest \"t\" {\n}\n")], &["a.n"]);
    let stdout = stdout_of(&output);
    assert!(stdout.starts_with("top\na.n\n"), "{stdout}");
}

#[test]
fn test_command_sends_eprint_output_to_stderr_as_it_happens() {
    let output = neon_test(
        &[(
            "a.n",
            "test \"t\" {\n  eprint(\"warn\")\n  assert(false)\n}\n",
        )],
        &["a.n"],
    );
    let stdout = stdout_of(&output);
    assert!(!stdout.contains("warn"), "{stdout}");
    assert_eq!("warn\n", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn print_stays_unbuffered_on_a_normal_run() {
    let dir = unique_temp_dir("print_normal");
    let path = dir.join("a.n");
    fs::write(
        &path,
        "print(\"plain\")\ntest \"t\" {\n  print(\"never\")\n}\n",
    )
    .expect("Failed to write file");
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&path)
        .output()
        .expect("Failed to run neon binary");
    fs::remove_dir_all(&dir).ok();
    assert_eq!("plain\n", stdout_of(&output));
}

#[test]
fn help_lists_test_command() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");
    assert!(stdout_of(&output).contains("neon test"));
}

#[test]
fn help_lists_test_filter() {
    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg("--help")
        .output()
        .expect("Failed to run neon binary");
    assert!(stdout_of(&output).contains("--filter"));
}

#[test]
fn run_file_exits_zero_when_a_global_holds_a_deep_chain() {
    let script_path = std::env::temp_dir().join("neon_cli_test_deep_chain_global.n");
    fs::write(
        &script_path,
        "struct Node {\n  var next\n  val v\n}\nvar head = nil\nfor i in 0..300000 {\n  head = Node(head, i)\n}\nprint(\"built\")\n",
    )
    .expect("Failed to write test script");

    let output = Command::new(env!("CARGO_BIN_EXE_neon"))
        .arg(&script_path)
        .output()
        .expect("Failed to run neon binary");

    fs::remove_file(&script_path).ok();

    assert_eq!(Some(0), output.status.code());
    assert_eq!("built\n", String::from_utf8_lossy(&output.stdout));
}
