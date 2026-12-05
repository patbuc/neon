use neon::vm::{InterpretResult, VirtualMachine};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// Helper function to create a temporary test file with content
#[allow(clippy::expect_used)]
fn create_test_file(name: &str, content: &str) -> PathBuf {
    let temp_dir = std::env::temp_dir();
    let file_path = temp_dir.join(format!("neon_test_{}", name));

    // Clean up if it exists
    let _ = fs::remove_file(&file_path);

    // Create and write the content
    let mut file = fs::File::create(&file_path).expect("Failed to create test file");
    file.write_all(content.as_bytes())
        .expect("Failed to write test file");

    file_path
}

fn assert_runtime_error(source: &str, expected_message: &str) {
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(source.to_string())
    );
    let message = vm.get_runtime_error().map(|e| e.message.clone());
    assert_eq!(Some(expected_message.to_string()), message);
}

/// Helper function to clean up a test file
fn cleanup_test_file(path: &PathBuf) {
    let _ = fs::remove_file(path);
}

#[test]
fn test_file_constructor_from_neon() {
    let mut vm = VirtualMachine::new();
    let source = r#"
        use "std/file"
        var f = file.open("test.txt")
        print(f)
    "#;

    let result = vm.interpret(source.to_string());
    assert_eq!(InterpretResult::Ok, result);

    // The output should contain file representation
    let output = vm.get_output();
    assert!(
        output.contains("test.txt"),
        "Output should contain file path: {}",
        output
    );
}

#[test]
fn test_file_constructor_relative_and_absolute_paths() {
    let absolute = std::env::temp_dir().join("neon_test_constructor_absolute.txt");
    let source = format!(
        r#"
        use "std/file"
        var relative = file.open("../data/input.txt")
        var absolute = file.open("{}")
        print("File created")
    "#,
        absolute.to_str().unwrap()
    );

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(source));
    assert_eq!("File created", vm.get_output());
}

#[test]
fn test_file_constructor_wrong_arg_count() {
    for source in [
        "use \"std/file\"\nvar f = file.open()",
        "use \"std/file\"\nvar f = file.open(\"a.txt\", \"b.txt\")",
    ] {
        let mut vm = VirtualMachine::new();
        assert_eq!(
            InterpretResult::CompileError,
            vm.interpret(source.to_string()),
            "{}",
            source
        );
    }
    assert_runtime_error(
        "use \"std/file\"\nval open = file.open\nopen()",
        "file.open() expects 1 argument, got 0",
    );
}

#[test]
fn test_file_constructor_invalid_type() {
    for source in [
        "use \"std/file\"\nvar f = file.open(42)",
        "use \"std/file\"\nvar f = file.open(true)",
        "use \"std/file\"\nvar f = file.open(nil)",
    ] {
        assert_runtime_error(source, "file.open() path must be a string");
    }
}

#[test]
fn test_file_read_basic() {
    let test_file = create_test_file("read_basic.txt", "Hello, World!");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var content = f.read()
        print(content)
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result, "VM interpretation failed");

    let output = vm.get_output();
    assert_eq!("Hello, World!", output, "File content mismatch");

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_multiline() {
    let test_content = "Line 1\nLine 2\nLine 3";
    let test_file = create_test_file("read_multiline.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var content = f.read()
        print(content)
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert_eq!(test_content, output);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_empty_file() {
    let test_file = create_test_file("read_empty.txt", "");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var content = f.read()
        print("start")
        print(content)
        print("end")
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    assert_eq!("start\n\nend", vm.get_output());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_unicode() {
    let test_content = "Hello 世界! 🌍 Καλημέρα";
    let test_file = create_test_file("read_unicode.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var content = f.read()
        print(content)
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert_eq!(test_content, output.trim());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_not_found() {
    assert_runtime_error(
        r#"
        use "std/file"
        var f = file.open("/nonexistent/path/to/file.txt")
        var content = f.read()
        print(content)
    "#,
        "File not found: /nonexistent/path/to/file.txt",
    );
}

#[test]
fn test_file_read_lines_basic() {
    let test_content = "Line 1\nLine 2\nLine 3";
    let test_file = create_test_file("readlines_basic.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        for line in lines {{
            print(line)
        }}
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    let output_lines: Vec<&str> = output.trim().split('\n').collect();
    assert_eq!(3, output_lines.len());
    assert_eq!("Line 1", output_lines[0]);
    assert_eq!("Line 2", output_lines[1]);
    assert_eq!("Line 3", output_lines[2]);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_with_empty_lines() {
    let test_content = "Line 1\n\nLine 3\n\n";
    let test_file = create_test_file("readlines_empty.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        print(lines.size())
        for line in lines {{
            print("[" + line + "]")
        }}
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert!(
        output.contains("4"),
        "Should have 4 lines including empty ones"
    );
    assert!(output.contains("[Line 1]"));
    assert!(output.contains("[]")); // Empty lines
    assert!(output.contains("[Line 3]"));

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_crlf() {
    let test_content = "Line 1\r\nLine 2\r\nLine 3";
    let test_file = create_test_file("readlines_crlf.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        for line in lines {{
            print(line)
        }}
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    let output_lines: Vec<&str> = output.trim().split('\n').collect();
    // Line endings should be stripped
    assert_eq!("Line 1", output_lines[0]);
    assert_eq!("Line 2", output_lines[1]);
    assert_eq!("Line 3", output_lines[2]);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_empty_file() {
    let test_file = create_test_file("readlines_empty_file.txt", "");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        print(lines.size())
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    assert_eq!("0", vm.get_output());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_single_line_no_newline() {
    let test_file = create_test_file("readlines_single.txt", "Single line");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        print(lines.size())
         print(lines[0])
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    assert_eq!("1\nSingle line", vm.get_output());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_not_found() {
    assert_runtime_error(
        r#"
        use "std/file"
        var f = file.open("/nonexistent/path/to/file.txt")
        var lines = f.readLines()
        print(lines)
    "#,
        "File not found: /nonexistent/path/to/file.txt",
    );
}

#[test]
fn test_file_write_basic() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_write_basic.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        f.write("Hello from Neon!")
        print("Write successful")
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert!(output.contains("Write successful"));

    // Verify the file was created with correct content
    let content = fs::read_to_string(&test_file).expect("Failed to read written file");
    assert_eq!("Hello from Neon!", content);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_multiline() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_write_multiline.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        f.write("Line 1\nLine 2\nLine 3")
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let content = fs::read_to_string(&test_file).expect("Failed to read written file");
    assert_eq!("Line 1\nLine 2\nLine 3", content);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_empty_content() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_write_empty.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        f.write("")
         print("Done")
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    // Verify the file was created and is empty
    let content = fs::read_to_string(&test_file).expect("Failed to read written file");
    assert_eq!("", content);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_refuses_to_overwrite_existing_file() {
    let test_file = create_test_file("write_exists.txt", "Existing content");
    let file_path = test_file.to_str().unwrap();

    assert_runtime_error(
        &format!(
            r#"
        use "std/file"
        var f = file.open("{}")
        f.write("New content")
         print("This should not print")
    "#,
            file_path
        ),
        &format!("File already exists: {}", file_path),
    );

    // Verify the original content was not changed
    let content = fs::read_to_string(&test_file).expect("Failed to read file");
    assert_eq!("Existing content", content);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_invalid_directory() {
    let mut vm = VirtualMachine::new();
    let source = r#"
        use "std/file"
        var f = file.open("/nonexistent/directory/file.txt")
        f.write("content")
         print("This should not print")
    "#;

    let result = vm.interpret(source.to_string());
    // Should result in a runtime error
    assert_eq!(InterpretResult::RuntimeError, result);
}

#[test]
fn test_file_end_to_end_write_then_read() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_end_to_end.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f1 = file.open("{}")
        f1.write("Test content for end-to-end")

        var f2 = file.open("{}")
        var content = f2.read()
        print(content)
    "#,
        file_path, file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert_eq!("Test content for end-to-end", output.trim());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_end_to_end_write_then_read_lines() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_write_readlines.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    // Create the file with actual newlines via Rust first
    {
        let mut file = fs::File::create(&test_file).unwrap();
        file.write_all(b"First\nSecond\nThird").unwrap();
    }

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        for line in lines {{
            print(line)
        }}
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    let output_lines: Vec<&str> = output.trim().split('\n').collect();
    assert_eq!(3, output_lines.len());
    assert_eq!("First", output_lines[0]);
    assert_eq!("Second", output_lines[1]);
    assert_eq!("Third", output_lines[2]);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_multiple_operations_same_file_object() {
    let test_file = create_test_file("multiple_ops.txt", "Line 1\nLine 2\nLine 3");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var content = f.read()
        print(content)

        var lines = f.readLines()
        print(lines.size())
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert!(output.contains("Line 1"));
    assert!(output.contains("3"));

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_constructor_with_variable_path() {
    let test_file = create_test_file("var_path.txt", "Content");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var path = "{}"
        var f = file.open(path)
        var content = f.read()
        print(content)
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert_eq!("Content", output.trim());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_in_function() {
    let test_file = create_test_file("in_function.txt", "Function test");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        fn readFile(path) {{
            var f = file.open(path)
            return f.read()
        }}

        var content = readFile("{}")
        print(content)
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert_eq!("Function test", output.trim());

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_in_function() {
    let test_file = create_test_file("readlines_function.txt", "A\nB\nC");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        fn getLines(path) {{
            var f = file.open(path)
            return f.readLines()
        }}

        var lines = getLines("{}")
        for line in lines {{
            print(line)
        }}
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert!(output.contains("A"));
    assert!(output.contains("B"));
    assert!(output.contains("C"));

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_in_function() {
    let temp_dir = std::env::temp_dir();
    let test_file = temp_dir.join("neon_test_write_function.txt");
    let file_path = test_file.to_str().unwrap();

    // Ensure file doesn't exist
    let _ = fs::remove_file(&test_file);

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        fn writeFile(path, content) {{
            var f = file.open(path)
            f.write(content)
        }}

        writeFile("{}", "Written from function")
         print("Done")
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    // Verify the file content
    let content = fs::read_to_string(&test_file).expect("Failed to read written file");
    assert_eq!("Written from function", content);

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_practical_example_process_lines() {
    let test_content = "apple\nbanana\ncherry\ndate";
    let test_file = create_test_file("process_lines.txt", test_content);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        var lines = f.readLines()
        var count = 0

        for line in lines {{
            if (line.size() > 5) {{
                print(line)
                count = count + 1
            }}
        }}

        print("Found: " + count.toString())
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result);

    let output = vm.get_output();
    assert!(output.contains("banana"));
    assert!(output.contains("cherry"));
    assert!(output.contains("Found: 2"));

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_write_wrong_arg_count() {
    let test_file = std::env::temp_dir().join("neon_test_write_wrong_args.txt");
    let _ = fs::remove_file(&test_file);

    assert_runtime_error(
        &format!(
            r#"
        use "std/file"
        var f = file.open("{}")
        f.write()
    "#,
            test_file.to_str().unwrap()
        ),
        "write() expects 1 argument, got 0",
    );
    assert!(!test_file.exists());
}

#[test]
fn test_file_read_wrong_arg_count() {
    let test_file = create_test_file("read_wrong_args.txt", "test");

    assert_runtime_error(
        &format!(
            r#"
        use "std/file"
        var f = file.open("{}")
        f.read("unexpected")
    "#,
            test_file.to_str().unwrap()
        ),
        "read() expects 0 arguments (only receiver), got 1",
    );

    cleanup_test_file(&test_file);
}

#[test]
fn test_file_read_lines_wrong_arg_count() {
    let test_file = create_test_file("readlines_wrong_args.txt", "test");

    assert_runtime_error(
        &format!(
            r#"
        use "std/file"
        var f = file.open("{}")
        f.readLines("unexpected")
    "#,
            test_file.to_str().unwrap()
        ),
        "readLines() expects 0 arguments (only receiver), got 1",
    );

    cleanup_test_file(&test_file);
}

#[test]
fn test_impl_on_file_user_method() {
    // file.open(path) only wraps a path, so this exercises impl-on-builtin
    // dispatch without touching the filesystem.
    let path = std::env::temp_dir().join("neon_test_impl_on_file_unused.txt");
    let source = format!(
        r#"
        use "std/file"
        impl File {{
            fn describe(self) {{
                return "a file"
            }}
        }}
        print(file.open("{}").describe())
    "#,
        path.to_str().unwrap()
    );

    let mut vm = VirtualMachine::new();
    assert_eq!(InterpretResult::Ok, vm.interpret(source));
    assert_eq!("a file", vm.get_output());
}

#[test]
fn test_std_file_open_read() {
    let test_file = create_test_file("std_file_open_read.txt", "Hello, std!");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        print(file.open("{}").read())
    "#,
        file_path
    );

    let result = vm.interpret(source);
    assert_eq!(InterpretResult::Ok, result, "VM interpretation failed");
    assert_eq!("Hello, std!", vm.get_output());

    cleanup_test_file(&test_file);
}

#[allow(clippy::expect_used)]
fn create_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neon_test_{}", name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).expect("Failed to create test dir");
    dir
}

#[allow(clippy::unwrap_used)]
fn run_with_path(body: &str, path: &std::path::Path) -> (VirtualMachine, InterpretResult) {
    let source = format!(
        "use \"std/file\"\n{}",
        body.replace("PATH", path.to_str().unwrap())
    );
    let mut vm = VirtualMachine::new();
    let result = vm.interpret(source);
    (vm, result)
}

#[test]
fn test_file_exists_file_and_directory() {
    let dir = create_test_dir("exists_dir");
    let test_file = dir.join("a.txt");
    fs::write(&test_file, "x").unwrap();

    let (vm, result) = run_with_path("print(file.exists(\"PATH\"))", &test_file);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("true", vm.get_output());

    let (vm, result) = run_with_path("print(file.exists(\"PATH\"))", &dir);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("true", vm.get_output());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_file_exists_missing() {
    let path = std::env::temp_dir().join("neon_test_exists_missing");
    let _ = fs::remove_file(&path);
    let (vm, result) = run_with_path("print(file.exists(\"PATH\"))", &path);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("false", vm.get_output());
}

#[test]
fn test_file_remove_deletes_file() {
    let test_file = create_test_file("remove_deletes.txt", "x");
    let (vm, result) = run_with_path(
        "file.remove(\"PATH\")\nprint(file.exists(\"PATH\"))",
        &test_file,
    );
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("false", vm.get_output());
    assert!(!test_file.exists());
}

#[test]
#[allow(clippy::unwrap_used)]
fn test_file_remove_missing_path() {
    let path = std::env::temp_dir().join("neon_test_remove_missing");
    let _ = fs::remove_file(&path);
    let p = path.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.remove(\"{p}\")"),
        &format!("File not found: {p}"),
    );
}

#[test]
#[allow(clippy::unwrap_used)]
fn test_file_remove_directory() {
    let dir = create_test_dir("remove_dir");
    let p = dir.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.remove(\"{p}\")"),
        &format!("Is a directory: {p}"),
    );
    assert!(dir.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
#[allow(clippy::unwrap_used)]
fn test_file_read_directory() {
    let dir = create_test_dir("read_dir");
    let p = dir.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.open(\"{p}\").read()"),
        &format!("Is a directory: {p}"),
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
#[allow(clippy::unwrap_used)]
fn test_file_read_lines_directory() {
    let dir = create_test_dir("read_lines_dir");
    let p = dir.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.open(\"{p}\").readLines()"),
        &format!("Is a directory: {p}"),
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
#[allow(clippy::unwrap_used)]
fn test_file_write_under_a_file() {
    let file = create_test_file("write_under_file.txt", "x");
    let path = file.join("x");
    let p = path.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.open(\"{p}\").write(\"y\")"),
        &format!("Not a directory: {p}"),
    );
    cleanup_test_file(&file);
}

#[test]
#[cfg(unix)]
#[allow(clippy::unwrap_used)]
fn test_file_remove_symlink_to_directory() {
    let dir = create_test_dir("remove_symlink_target");
    let link = std::env::temp_dir().join("neon_test_remove_symlink");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let (_, result) = run_with_path("file.remove(\"PATH\")", &link);
    assert_eq!(result, InterpretResult::Ok);
    assert!(fs::symlink_metadata(&link).is_err());
    assert!(dir.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_file_list_sorted_names() {
    let dir = create_test_dir("list_sorted");
    fs::write(dir.join("b.txt"), "x").unwrap();
    fs::write(dir.join("a.txt"), "x").unwrap();
    fs::create_dir(dir.join("sub")).unwrap();

    let (vm, result) = run_with_path("print(file.list(\"PATH\"))", &dir);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("[a.txt, b.txt, sub]", vm.get_output());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_file_list_empty_directory() {
    let dir = create_test_dir("list_empty");
    let (vm, result) = run_with_path("print(file.list(\"PATH\"))", &dir);
    assert_eq!(InterpretResult::Ok, result);
    assert_eq!("[]", vm.get_output());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[allow(clippy::unwrap_used)]
fn test_file_list_missing_path_and_file() {
    let missing = std::env::temp_dir().join("neon_test_list_missing");
    let _ = fs::remove_file(&missing);
    let p = missing.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.list(\"{p}\")"),
        &format!("File not found: {p}"),
    );

    let test_file = create_test_file("list_file.txt", "x");
    let p = test_file.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.list(\"{p}\")"),
        &format!("Not a directory: {p}"),
    );
    cleanup_test_file(&test_file);
}

#[test]
fn test_file_natives_reject_non_string() {
    for name in ["exists", "remove", "list"] {
        assert_runtime_error(
            &format!("use \"std/file\"\nfile.{name}(5)"),
            &format!("file.{name}() path must be a string"),
        );
    }
}

#[test]
#[allow(clippy::unwrap_used)]
fn test_file_remove_error_caught_by_try() {
    let path = std::env::temp_dir().join("neon_test_remove_try");
    let _ = fs::remove_file(&path);
    let p = path.to_str().unwrap();
    let mut vm = VirtualMachine::new();
    let source = format!(
        "use \"std/file\"\ntry {{\n    file.remove(\"{p}\")\n}} catch (e) {{\n    print(e.message)\n}}"
    );
    assert_eq!(InterpretResult::Ok, vm.interpret(source));
    assert_eq!(format!("File not found: {p}"), vm.get_output());
}

#[test]
fn test_file_append_creates_missing_file() {
    let test_file = std::env::temp_dir().join("neon_test_append_creates.txt");
    let _ = fs::remove_file(&test_file);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        file.open("{}").append("new")
    "#,
        file_path
    );
    assert_eq!(InterpretResult::Ok, vm.interpret(source));

    assert_eq!("new", fs::read_to_string(&test_file).unwrap());
    cleanup_test_file(&test_file);
}

#[test]
fn test_file_append_keeps_existing_content() {
    let test_file = create_test_file("append_existing.txt", "Hello");
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        file.open("{}").append(", world")
    "#,
        file_path
    );
    assert_eq!(InterpretResult::Ok, vm.interpret(source));

    assert_eq!("Hello, world", fs::read_to_string(&test_file).unwrap());
    cleanup_test_file(&test_file);
}

#[test]
fn test_file_append_twice_in_order() {
    let test_file = std::env::temp_dir().join("neon_test_append_twice.txt");
    let _ = fs::remove_file(&test_file);
    let file_path = test_file.to_str().unwrap();

    let mut vm = VirtualMachine::new();
    let source = format!(
        r#"
        use "std/file"
        var f = file.open("{}")
        f.append("a")
        f.append("b")
    "#,
        file_path
    );
    assert_eq!(InterpretResult::Ok, vm.interpret(source));

    assert_eq!("ab", fs::read_to_string(&test_file).unwrap());
    cleanup_test_file(&test_file);
}

#[test]
fn test_file_append_non_string_argument() {
    let test_file = std::env::temp_dir().join("neon_test_append_non_string.txt");
    let _ = fs::remove_file(&test_file);
    let file_path = test_file.to_str().unwrap();

    assert_runtime_error(
        &format!(
            r#"
        use "std/file"
        file.open("{}").append(5)
    "#,
            file_path
        ),
        "append() content must be a string",
    );

    assert!(!test_file.exists());
}

#[test]
#[allow(clippy::unwrap_used)]
fn test_file_append_missing_directory() {
    let dir = std::env::temp_dir().join("neon_test_append_no_dir");
    let _ = fs::remove_dir_all(&dir);
    let path = dir.join("f.txt");
    let p = path.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.open(\"{p}\").append(\"x\")"),
        &format!("Directory not found for file: {p}"),
    );
}

#[test]
#[cfg(target_os = "linux")]
#[allow(clippy::unwrap_used)]
fn test_file_list_non_utf8_name() {
    use std::os::unix::ffi::OsStrExt;
    let dir = create_test_dir("list_non_utf8");
    fs::write(dir.join(std::ffi::OsStr::from_bytes(b"bad\xff")), "x").unwrap();
    let p = dir.to_str().unwrap();
    assert_runtime_error(
        &format!("use \"std/file\"\nfile.list(\"{p}\")"),
        &format!("Entry \"bad\\xFF\" in '{p}' is not valid UTF-8"),
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg(target_os = "linux")]
fn test_file_exists_error_is_surfaced() {
    let path = "a".repeat(300);
    let mut vm = VirtualMachine::new();
    assert_eq!(
        InterpretResult::RuntimeError,
        vm.interpret(format!("use \"std/file\"\nprint(file.exists(\"{path}\"))"))
    );
    let message = vm
        .get_runtime_error()
        .map(|e| e.message.clone())
        .unwrap_or_default();
    assert!(
        message.starts_with(&format!("Failed to check '{path}': ")),
        "{message}"
    );
}
