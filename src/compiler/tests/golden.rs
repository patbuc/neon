use super::helpers::{check_golden, wants_update};
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neon-golden-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn passes_when_matching() {
    let dir = temp_dir("match");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.disasm");
    std::fs::write(&path, "Return\n").unwrap();
    assert_eq!(check_golden(&path, "Return\n", false), Ok(()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fails_showing_expected_and_actual() {
    let dir = temp_dir("differ");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.disasm");
    std::fs::write(&path, "EXPECTED_TEXT").unwrap();
    let result = check_golden(&path, "ACTUAL_TEXT", false);
    std::fs::remove_dir_all(&dir).unwrap();
    let message = result.unwrap_err();
    assert!(message.contains("EXPECTED_TEXT") && message.contains("ACTUAL_TEXT"));
    assert!(message.contains("UPDATE_GOLDEN=1"));
}

#[test]
fn fails_naming_update_golden_when_missing() {
    let path = temp_dir("missing").join("a.disasm");
    let message = check_golden(&path, "x", false).unwrap_err();
    assert!(message.contains("UPDATE_GOLDEN=1"));
}

#[test]
fn unreadable_golden_shows_real_error() {
    let dir = temp_dir("unreadable");
    std::fs::create_dir_all(&dir).unwrap();
    let message = check_golden(&dir, "x", false).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(message.contains("cannot read") && !message.contains("UPDATE_GOLDEN=1"));
}

#[test]
fn only_one_requests_update() {
    assert!(wants_update(Some("1".into())));
    assert!(!wants_update(Some("0".into())));
    assert!(!wants_update(None));
}

#[test]
fn rewrites_golden_file_when_updating() {
    let dir = temp_dir("update");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.disasm");
    std::fs::write(&path, "old\n").unwrap();
    assert_eq!(check_golden(&path, "new\n", true), Ok(()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn creates_missing_directories_when_updating() {
    let dir = temp_dir("update-nested");
    let path = dir.join("nested/deeper/a.disasm");
    assert_eq!(check_golden(&path, "new\n", true), Ok(()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
    std::fs::remove_dir_all(&dir).unwrap();
}
