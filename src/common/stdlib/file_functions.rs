use crate::common::Value;
use crate::{extract_arg, extract_receiver, extract_string_value, string};

/// Native implementation of file.open(path)
/// Creates a new File object with the given path
pub fn native_file_constructor(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "file.open() expects 1 argument, got {}",
            args.len()
        ));
    }

    let s = extract_arg!(args, 0, String, "path", "file.open")?;
    Ok(Value::new_file(s.to_string()))
}

#[cfg(not(target_arch = "wasm32"))]
fn io_error_message(e: &std::io::Error, op: &str, path: &str, not_found: &str) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("{}: {}", not_found, path),
        std::io::ErrorKind::PermissionDenied => format!("Permission denied: {}", path),
        std::io::ErrorKind::IsADirectory => format!("Is a directory: {}", path),
        std::io::ErrorKind::NotADirectory => format!("Not a directory: {}", path),
        _ => format!("Failed to {} '{}': {}", op, path, e),
    }
}

/// Native implementation of file.exists(path)
/// True for an existing file or directory, false for a missing path; any
/// other I/O error is a runtime error
#[cfg(not(target_arch = "wasm32"))]
pub fn native_file_exists(args: &[Value]) -> Result<Value, String> {
    let path = extract_arg!(args, 0, String, "path", "file.exists")?;
    std::path::Path::new(path.as_str())
        .try_exists()
        .map(Value::Boolean)
        .map_err(|e| io_error_message(&e, "check", path.as_str(), "File not found"))
}

/// Native implementation of file.remove(path)
/// Deletes a file; a missing path or a directory is an error
#[cfg(not(target_arch = "wasm32"))]
pub fn native_file_remove(args: &[Value]) -> Result<Value, String> {
    let path = extract_arg!(args, 0, String, "path", "file.remove")?;
    let is_dir = std::fs::symlink_metadata(path.as_str())
        .map_err(|e| io_error_message(&e, "remove", path.as_str(), "File not found"))?
        .is_dir();
    if is_dir {
        return Err(format!("Is a directory: {}", path.as_str()));
    }
    std::fs::remove_file(path.as_str())
        .map_err(|e| io_error_message(&e, "remove", path.as_str(), "File not found"))?;
    Ok(Value::Nil)
}

/// Native implementation of file.list(dir)
/// Returns the entry names of a directory as an array of strings sorted by
/// name; a name that is not valid UTF-8 is an error
#[cfg(not(target_arch = "wasm32"))]
pub fn native_file_list(args: &[Value]) -> Result<Value, String> {
    let path = extract_arg!(args, 0, String, "path", "file.list")?;
    let list_error =
        |e: std::io::Error| io_error_message(&e, "list", path.as_str(), "File not found");
    let mut names = Vec::new();
    for entry in std::fs::read_dir(path.as_str()).map_err(list_error)? {
        let name = entry.map_err(list_error)?.file_name();
        let name = name.into_string().map_err(|name| {
            format!("Entry {:?} in '{}' is not valid UTF-8", name, path.as_str())
        })?;
        names.push(name);
    }
    names.sort();
    Ok(Value::new_array(
        names.into_iter().map(|name| string!(name)).collect(),
    ))
}

/// Native implementation of file.exists(path) on wasm32: the browser has no
/// file system, so this always errors instead.
#[cfg(target_arch = "wasm32")]
pub fn native_file_exists(_args: &[Value]) -> Result<Value, String> {
    Err("file.exists() is not supported in the browser".to_string())
}

/// Native implementation of file.remove(path) on wasm32: see
/// `native_file_exists`.
#[cfg(target_arch = "wasm32")]
pub fn native_file_remove(_args: &[Value]) -> Result<Value, String> {
    Err("file.remove() is not supported in the browser".to_string())
}

/// Native implementation of file.list(dir) on wasm32: see
/// `native_file_exists`.
#[cfg(target_arch = "wasm32")]
pub fn native_file_list(_args: &[Value]) -> Result<Value, String> {
    Err("file.list() is not supported in the browser".to_string())
}

/// Native implementation of File.read()
/// Reads the entire contents of the file and returns it as a string
pub fn native_file_read(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "read() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let file_path = extract_receiver!(args, File, "read")?;

    // Read the file contents using std::fs::read_to_string
    match std::fs::read_to_string(file_path.as_ref()) {
        Ok(contents) => {
            // Return the contents as a String value
            Ok(string!(contents))
        }
        Err(e) => {
            // Return descriptive error message based on error kind
            let error_msg = match e.kind() {
                std::io::ErrorKind::NotFound => {
                    format!("File not found: {}", file_path.as_ref())
                }
                std::io::ErrorKind::PermissionDenied => {
                    format!("Permission denied: {}", file_path.as_ref())
                }
                _ => {
                    format!("Failed to read file '{}': {}", file_path.as_ref(), e)
                }
            };
            Err(error_msg)
        }
    }
}

/// Native implementation of File.readLines()
/// Reads the file and returns an array of strings, one per line
/// Line endings (\n, \r\n) are stripped from each line
pub fn native_file_read_lines(args: &[Value]) -> Result<Value, String> {
    if args.len() != 1 {
        return Err(format!(
            "readLines() expects 0 arguments (only receiver), got {}",
            args.len() - 1
        ));
    }

    let file_path = extract_receiver!(args, File, "readLines")?;

    // Read the file contents using std::fs::read_to_string
    match std::fs::read_to_string(file_path.as_ref()) {
        Ok(contents) => {
            // Split by lines - this automatically strips \n and \r\n line endings
            let lines: Vec<Value> = contents.lines().map(|line| string!(line)).collect();

            // Return an array of string values
            Ok(Value::new_array(lines))
        }
        Err(e) => {
            // Return descriptive error message based on error kind
            let error_msg = match e.kind() {
                std::io::ErrorKind::NotFound => {
                    format!("File not found: {}", file_path.as_ref())
                }
                std::io::ErrorKind::PermissionDenied => {
                    format!("Permission denied: {}", file_path.as_ref())
                }
                _ => {
                    format!("Failed to read file '{}': {}", file_path.as_ref(), e)
                }
            };
            Err(error_msg)
        }
    }
}

/// Native implementation of File.write()
/// Writes content to the file, fails if file already exists for safety
pub fn native_file_write(args: &[Value]) -> Result<Value, String> {
    if args.len() != 2 {
        return Err(format!(
            "write() expects 1 argument, got {}",
            args.len() - 1
        ));
    }

    let file_path = extract_receiver!(args, File, "write")?;
    let content = extract_string_value!(args, 1, "content", "write");

    // Check if file already exists
    if std::path::Path::new(file_path.as_ref()).exists() {
        return Err(format!("File already exists: {}", file_path.as_ref()));
    }

    // Write the content to the file
    match std::fs::write(file_path.as_ref(), content) {
        Ok(()) => Ok(Value::Nil),
        Err(e) => {
            // Return descriptive error message based on error kind
            let error_msg = match e.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    format!("Permission denied: {}", file_path.as_ref())
                }
                std::io::ErrorKind::NotFound => {
                    format!("Directory not found for file: {}", file_path.as_ref())
                }
                _ => {
                    format!("Failed to write file '{}': {}", file_path.as_ref(), e)
                }
            };
            Err(error_msg)
        }
    }
}

/// Native implementation of File.append()
/// Appends content to the file, creating it if it does not exist
#[cfg(not(target_arch = "wasm32"))]
pub fn native_file_append(args: &[Value]) -> Result<Value, String> {
    use std::io::Write;

    if args.len() != 2 {
        return Err(format!(
            "append() expects 1 argument, got {}",
            args.len() - 1
        ));
    }

    let file_path = extract_receiver!(args, File, "append")?;
    let content = extract_string_value!(args, 1, "content", "append");

    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path.as_ref())
        .and_then(|mut f| f.write_all(content.as_bytes()))
        .map_err(|e| {
            io_error_message(
                &e,
                "append to",
                file_path.as_ref(),
                "Directory not found for file",
            )
        })?;
    Ok(Value::Nil)
}

/// Native implementation of File.append() on wasm32: see `native_file_exists`.
#[cfg(target_arch = "wasm32")]
pub fn native_file_append(_args: &[Value]) -> Result<Value, String> {
    Err("File.append() is not supported in the browser".to_string())
}
