use colored::Colorize;
use std::io::{Read, Write};
use std::process::exit;

use std::fs::{self, File};
use std::path::Path;
use std::time::Instant;
use std::{env, io};

use neon::compiler::module_graph::EntryLocation;
use neon::vm::{InterpretResult, VirtualMachine};

#[allow(clippy::print_stderr)]
fn main() {
    setup_logging();

    let args: Vec<String> = env::args().collect();

    if args.len() == 1 {
        print_banner();
        run_repl();
    } else if args.len() >= 2 {
        match args[1].as_str() {
            "help" | "--help" | "-h" => {
                print_help();
            }
            "--version" | "-V" => {
                print_version();
            }
            "--tokens" => {
                if args.len() < 3 {
                    eprintln!("Usage: neon --tokens <file>");
                    exit(64);
                }
                print_tokens(&args[2]);
            }
            "--semantic-tokens" => {
                let [path] = &args[2..] else {
                    eprintln!("Usage: neon --semantic-tokens <file>");
                    exit(64);
                };
                print_semantic_tokens(path);
            }
            "--check" => {
                let json = args.get(2).map(String::as_str) == Some("--json");
                let rest = if json { &args[3..] } else { &args[2..] };
                let [path] = rest else {
                    eprintln!("Usage: neon --check [--json] <file>");
                    exit(64);
                };
                if json {
                    check_file_json(path);
                } else {
                    check_file(path);
                }
            }
            "-e" | "--eval" => {
                if args.len() < 3 {
                    eprintln!("Usage: neon -e <code> [args...]");
                    exit(64);
                }
                run_source(args[2].clone(), args[3..].to_vec(), "<eval>");
            }
            "-" => {
                run_source(read_stdin(), args[2..].to_vec(), "<stdin>");
            }
            "fmt" => {
                fmt_command(&args[2..]);
            }
            "test" => {
                test_command(&args[2..]);
            }
            _ => {
                let file_path = &args[1];
                let script_args = args[2..].to_vec();
                run_file(file_path, script_args);
            }
        }
    }
}

fn setup_logging() {
    env_logger::init();
}

#[allow(clippy::print_stdout)]
fn print_banner() {
    let (r, g, b) = (0xec, 0x59, 0x7c);
    let side = "│".truecolor(r, g, b);
    println!("{}", "╭────────────╮".truecolor(r, g, b));
    println!(
        "{side}{}{side}   neon {}",
        " █▄  █ ▄▀▀▄ ".bold(),
        env!("NEON_VERSION")
    );
    println!(
        "{side}{}{side}   a toy language you didn't wait for",
        " █ ▀▄█ █▀▀▀ ".bold()
    );
    println!(
        "{}   Type 'exit' or Ctrl+D to quit",
        "╰────────────╯".truecolor(r, g, b)
    );
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn run_repl() {
    // REPL has no command-line arguments
    let dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("Failed to get the current directory: {}", err);
            exit(74);
        }
    };
    let mut vm = VirtualMachine::new();
    loop {
        print_prompt();
        let line = match read_line() {
            Some(line) => line,
            None => break,
        };
        if line == "exit" {
            println!("Ciao 👋 - May your coffee be strong");
            break;
        }
        let result = vm.interpret_line_in(line, &dir);
        match result {
            InterpretResult::Ok => {}
            InterpretResult::CompileError => {
                let formatted_errors = vm.get_formatted_errors("<repl>");
                eprintln!("{}", formatted_errors);
            }
            InterpretResult::RuntimeError => {
                if let Some(error) = vm.get_runtime_error() {
                    eprintln!("{}", error.report());
                }
                eprintln!("{}", "Runtime error.".red());
            }
            InterpretResult::Exit(code) => exit(i32::from(code)),
        }
        println!();
    }
}

#[allow(clippy::print_stderr)]
fn read_line() -> Option<String> {
    let mut input = String::new();
    match io::stdin().read_line(&mut input) {
        Ok(0) => None,
        Ok(_) => Some(String::from(input.trim())),
        Err(err) => {
            eprintln!("Failed to read line: {}", err);
            exit(74);
        }
    }
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn print_prompt() {
    print!(">> ");
    if let Err(err) = io::stdout().flush() {
        eprintln!("Failed to flush stdout: {}", err);
        exit(74);
    }
}

fn run_file(path: &str, args: Vec<String>) {
    let source = read_file(path);
    let mut vm = VirtualMachine::with_args(args);

    let result: InterpretResult = vm.interpret_file(Path::new(path), source);
    finish_run(&vm, result, path);
}

fn run_source(source: String, args: Vec<String>, name: &str) {
    let mut vm = VirtualMachine::with_args(args);
    let result = vm.interpret(source);
    finish_run(&vm, result, name);
}

#[allow(clippy::print_stderr)]
fn read_stdin() -> String {
    let mut source = String::new();
    match io::stdin().read_to_string(&mut source) {
        Ok(_) => source,
        Err(err) => {
            eprintln!("Failed to read stdin: {}", err);
            exit(74);
        }
    }
}

#[allow(clippy::print_stderr)]
fn finish_run(vm: &VirtualMachine, result: InterpretResult, name: &str) {
    let exit_code = match result {
        InterpretResult::Ok => None,
        InterpretResult::CompileError => {
            // Print formatted compilation errors
            let formatted_errors = vm.get_formatted_errors(name);
            eprintln!("{}", formatted_errors);
            Some(65)
        }
        InterpretResult::RuntimeError => {
            if let Some(error) = vm.get_runtime_error() {
                eprintln!("{}", error.report());
            }
            Some(70)
        }
        InterpretResult::Exit(code) => Some(i32::from(code)),
    };

    #[cfg(feature = "opcode-stats")]
    {
        let report = vm.opcode_stats_report();
        if !report.is_empty() {
            eprintln!("{}", report);
        }
    }

    if let Some(code) = exit_code {
        exit(code);
    }
}

#[allow(clippy::print_stdout)]
fn print_tokens(path: &str) {
    let source = read_file(path);
    println!("{}", neon::compiler::tokens_to_json(&source));
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn print_semantic_tokens(path: &str) {
    let (source, entry) = if path == "-" {
        let dir = env::current_dir().unwrap_or_else(|err| {
            eprintln!("Failed to get the current directory: {}", err);
            exit(74);
        });
        (read_stdin(), EntryLocation::Directory(dir))
    } else {
        (
            read_file(path),
            EntryLocation::File(Path::new(path).to_path_buf()),
        )
    };

    match neon::compiler::semantic_tokens_to_json(&source, entry) {
        Some(json) => println!("{}", json),
        None => exit(65),
    }
}

#[allow(clippy::print_stderr)]
fn check_file(path: &str) {
    let source = read_file(path);
    let mut vm = VirtualMachine::new();

    if vm.check(EntryLocation::File(Path::new(path).to_path_buf()), source)
        == InterpretResult::CompileError
    {
        let formatted_errors = vm.get_formatted_errors(path);
        eprintln!("{}", formatted_errors);
        exit(65);
    }
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn check_file_json(path: &str) {
    let mut vm = VirtualMachine::new();
    let result = if path == "-" {
        let source = read_stdin();
        let dir = env::current_dir().unwrap_or_else(|err| {
            eprintln!("Failed to get the current directory: {}", err);
            exit(74);
        });
        vm.check(EntryLocation::Directory(dir), source)
    } else {
        let source = read_file(path);
        vm.check(EntryLocation::File(Path::new(path).to_path_buf()), source)
    };

    println!(
        "{}",
        neon::compiler::compile_errors_to_json(vm.get_compile_errors())
    );
    if result == InterpretResult::CompileError {
        exit(65);
    }
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn fmt_command(args: &[String]) {
    let check_mode = args.first().map(|arg| arg == "--check").unwrap_or(false);
    let paths = if check_mode { &args[1..] } else { args };

    if paths.is_empty() {
        eprintln!("Usage: neon fmt [--check] <paths...>");
        exit(64);
    }

    for path in paths {
        if path != "-" && !Path::new(path).exists() {
            eprintln!("Path not found: {}", path);
            exit(66);
        }
    }

    let mut had_io_error = false;
    let mut files = Vec::new();
    for path in paths {
        if path == "-" {
            files.push(path.clone());
        } else if Path::new(path).is_dir() {
            collect_n_files(Path::new(path), &mut files, &mut had_io_error);
        } else {
            files.push(path.clone());
        }
    }

    let mut had_syntax_error = false;
    let mut would_change = false;

    for file in &files {
        let source = if file == "-" {
            let mut source = String::new();
            match io::stdin().read_to_string(&mut source) {
                Ok(_) => source,
                Err(err) => {
                    eprintln!("Failed to read stdin: {}", err);
                    had_io_error = true;
                    continue;
                }
            }
        } else {
            match read_file_for_fmt(file) {
                Some(source) => source,
                None => {
                    had_io_error = true;
                    continue;
                }
            }
        };

        match neon::compiler::format(&source) {
            Ok(formatted) => {
                let changed = formatted != source;
                would_change |= changed;
                if check_mode {
                    if changed {
                        println!("{}", file);
                    }
                } else if file == "-" {
                    print!("{}", formatted);
                } else if changed && let Err(err) = fs::write(file, &formatted) {
                    eprintln!("Failed to write the file {}: {}", file, err);
                    had_io_error = true;
                }
            }
            Err(errors) => {
                had_syntax_error = true;
                let rendered = neon::common::error_renderer::ErrorRenderer::default()
                    .render_errors(&errors, &source, file);
                eprintln!("{}", rendered);
            }
        }
    }

    if had_io_error {
        exit(74);
    }
    if had_syntax_error {
        exit(65);
    }
    if check_mode && would_change {
        exit(1);
    }
}

#[allow(clippy::print_stdout, clippy::print_stderr)]
fn test_command(args: &[String]) {
    let mut filter: Option<&str> = None;
    let mut paths: Vec<String> = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--filter" {
            match rest.next() {
                Some(text) => filter = Some(text),
                None => {
                    eprintln!("Usage: neon test [--filter <text>] <paths...>");
                    exit(64);
                }
            }
        } else {
            paths.push(arg.clone());
        }
    }
    if paths.is_empty() {
        eprintln!("Usage: neon test [--filter <text>] <paths...>");
        exit(64);
    }

    let mut missing = false;
    for path in &paths {
        if !Path::new(path).exists() {
            eprintln!("Path not found: {}", path);
            missing = true;
        }
    }
    if missing {
        exit(66);
    }

    let mut had_io_error = false;
    let mut files = Vec::new();
    for path in &paths {
        if Path::new(path).is_dir() {
            collect_n_files(Path::new(path), &mut files, &mut had_io_error);
        } else {
            files.push(path.clone());
        }
    }

    let start = Instant::now();
    let mut total = 0;
    let mut failed = 0;
    let mut had_compile_error = false;
    let mut had_top_level_failure = false;

    for file in &files {
        let Some(source) = read_file_for_fmt(file) else {
            had_io_error = true;
            continue;
        };
        let mut vm = VirtualMachine::new();
        let names = match vm.load_tests(Path::new(file), source, filter) {
            Ok(names) => names,
            Err(InterpretResult::CompileError) => {
                eprintln!("{}", vm.get_formatted_errors(file));
                had_compile_error = true;
                continue;
            }
            Err(InterpretResult::Exit(code)) => {
                println!("{}", file);
                println!("  exit({}) called", code);
                had_top_level_failure = true;
                continue;
            }
            Err(_) => {
                println!("{}", file);
                if let Some(error) = vm.get_runtime_error() {
                    print_indented(&error.report(), 2);
                }
                had_top_level_failure = true;
                continue;
            }
        };
        if names.is_empty() {
            continue;
        }

        println!("{}", file);
        for (index, name) in names.iter().enumerate() {
            let test_start = Instant::now();
            let result = vm.run_test(index);
            let ms = test_start.elapsed().as_millis();
            let output = vm.take_test_output();
            total += 1;
            match result {
                InterpretResult::Ok => println!("  ok    {} ({} ms)", name, ms),
                InterpretResult::Exit(code) => {
                    failed += 1;
                    println!("  FAIL  {} ({} ms)", name, ms);
                    println!("        exit({}) called", code);
                    print_test_output(&output);
                }
                _ => {
                    failed += 1;
                    println!("  FAIL  {} ({} ms)", name, ms);
                    if let Some(error) = vm.get_runtime_error() {
                        print_indented(&error.report(), 8);
                    }
                    print_test_output(&output);
                }
            }
        }
    }

    println!();
    println!(
        "{} tests: {} passed, {} failed ({} ms)",
        total,
        total - failed,
        failed,
        start.elapsed().as_millis()
    );

    if had_io_error {
        exit(74);
    }
    if had_compile_error {
        exit(65);
    }
    if failed > 0 || had_top_level_failure {
        exit(1);
    }
}

#[allow(clippy::print_stdout)]
fn print_test_output(output: &str) {
    if !output.is_empty() {
        println!("        --- output ---");
        print_indented(output, 8);
    }
}

#[allow(clippy::print_stdout)]
fn print_indented(text: &str, indent: usize) {
    for line in text.lines() {
        println!("{:indent$}{}", "", line);
    }
}

#[allow(clippy::print_stderr)]
fn read_file_for_fmt(path: &str) -> Option<String> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("Failed to open the file {}: {}", path, err);
            return None;
        }
    };

    let mut contents = String::new();
    match file.read_to_string(&mut contents) {
        Ok(_) => Some(contents),
        Err(err) => {
            eprintln!("Failed to read the file {}: {}", path, err);
            None
        }
    }
}

#[allow(clippy::print_stderr)]
fn collect_n_files(dir: &Path, out: &mut Vec<String>, had_io_error: &mut bool) {
    let read_dir = match fs::read_dir(dir) {
        Ok(read_dir) => read_dir,
        Err(err) => {
            eprintln!("Failed to read directory {}: {}", dir.display(), err);
            *had_io_error = true;
            return;
        }
    };

    let mut entries = Vec::new();
    for entry in read_dir {
        match entry {
            Ok(entry) => entries.push(entry),
            Err(err) => {
                eprintln!(
                    "Failed to read entry in directory {}: {}",
                    dir.display(),
                    err
                );
                *had_io_error = true;
            }
        }
    }
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(err) => {
                eprintln!(
                    "Failed to read file type of {}: {}",
                    entry.path().display(),
                    err
                );
                *had_io_error = true;
                continue;
            }
        };
        if file_type.is_symlink() {
            continue;
        }

        let path = entry.path();
        if file_type.is_dir() {
            collect_n_files(&path, out, had_io_error);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("n") {
            out.push(path.to_string_lossy().into_owned());
        }
    }
}

#[allow(clippy::print_stderr)]
fn read_file(path: &str) -> String {
    let mut file = File::open(path).unwrap_or_else(|err| {
        eprintln!("Failed to open the file {}: {}", path, err);
        exit(66);
    });

    // Read the file contents into a string
    let mut contents = String::new();
    file.read_to_string(&mut contents).unwrap_or_else(|err| {
        eprintln!("Failed to read the file {}: {}", path, err);
        exit(74);
    });
    contents
}

#[allow(clippy::print_stdout)]
fn print_version() {
    println!("neon {}", env!("NEON_VERSION"));
}

#[allow(clippy::print_stdout)]
fn print_help() {
    println!(
        "Neon {} - a toy language you didn't wait for",
        env!("NEON_VERSION")
    );
    println!();
    println!("Usage:");
    println!("  neon                     Start interactive REPL");
    println!("  neon <file.n> [args...]  Interpret source file");
    println!("  neon --check <file.n>    Compile without executing");
    println!("  neon --check --json <file.n|->  Print compile errors as JSON");
    println!("  neon --semantic-tokens <file.n|->  Print resolved names as JSON");
    println!("  neon -e <code> [args...]  Run a snippet");
    println!("  neon - [args...]         Run a script read from stdin");
    println!("  neon fmt [--check] <paths...>  Format .n files in place");
    println!("  neon test [--filter <text>] <paths...>  Run the test declarations in .n files");
    println!("  neon --version, -V       Print the version");
    println!("  neon help                Show this help message");
    println!();
    println!("Examples:");
    println!("  neon script.n            # Interpret script.n");
    println!("  neon script.n arg1 arg2  # Interpret script.n with arguments");
    println!("  neon fmt src/            # Format every .n file under src/");
    println!("  neon fmt --check src/    # Print files that would change, exit 1 if any");
}
