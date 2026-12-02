#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::path::{Path, PathBuf};

use xtask::hygiene::violations;

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("storkv-hygiene-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create workspace");
    root
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create directory");
    std::fs::write(path, contents).expect("write file");
}

#[test]
fn clean_workspace_has_no_violations() {
    let root = workspace("clean");
    write(&root, "xtask/src/main.rs", "fn main() {}\n");
    write(
        &root,
        "crates/storkv-core/src/lib.rs",
        "pub fn value() -> u8 { 1 }\n",
    );
    assert_eq!(violations(&root).expect("scan").len(), 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn flags_inline_cfg_test_in_source() {
    let root = workspace("cfg");
    write(&root, "xtask/src/lib.rs", "#[cfg(test)]\nmod tests {}\n");
    write(
        &root,
        "xtask/src/unix.rs",
        "#[cfg(all(test, unix))]\nmod tests {}\n",
    );
    let found = violations(&root).expect("scan");
    let inline = found
        .iter()
        .filter(|line| line.contains("cfg-test-in-src"))
        .count();
    assert_eq!(inline, 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn flags_long_files_and_mod_rs() {
    let root = workspace("layout");
    let long = "fn value() {}\n".repeat(251);
    write(&root, "crates/storkv-core/src/long.rs", &long);
    write(&root, "crates/storkv-core/src/mod.rs", "");
    let found = violations(&root).expect("scan");
    assert!(found.iter().any(|line| line.contains("file-length")));
    assert!(found.iter().any(|line| line.contains("mod-rs")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn flags_long_and_mod_rs_files_in_tests_but_allows_panics() {
    let root = workspace("test-layout");
    let long = "fn helper() {}\n".repeat(251);
    write(&root, "tests/suite/long.rs", &long);
    write(&root, "tests/suite/mod.rs", "");
    write(
        &root,
        "tests/suite/panics.rs",
        "fn helper() -> u8 { Some(1).unwrap() }\n",
    );
    let found = violations(&root).expect("scan");
    assert!(
        found
            .iter()
            .any(|line| line.contains("tests/suite/long.rs"))
    );
    assert!(found.iter().any(|line| line.contains("tests/suite/mod.rs")));
    assert!(!found.iter().any(|line| line.contains("panic-call")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn flags_panicking_calls_in_library_source() {
    let root = workspace("panic");
    write(
        &root,
        "crates/storkv-core/src/lib.rs",
        "pub fn value() -> u8 { Some(1).unwrap() }\n",
    );
    write(
        &root,
        "crates/storkv-core/src/ok.rs",
        "// Call .unwrap() only in tests.\nconst TEXT: &str = \"panic!(\";\n",
    );
    write(
        &root,
        "crates/storkv-core/src/lifetime.rs",
        "pub fn value<'a>(text: &'a str) -> u8 { Some(text.len()).unwrap() as u8 }\n",
    );
    write(
        &root,
        "crates/storkv-server/src/lib.rs",
        "pub fn value() -> u8 { Some(1).unwrap() }\n",
    );
    let found = violations(&root).expect("scan");
    let panics: Vec<&String> = found
        .iter()
        .filter(|line| line.contains("panic-call"))
        .collect();
    assert_eq!(panics.len(), 2);
    assert!(panics.iter().any(|line| line.contains("lifetime.rs")));
    let _ = std::fs::remove_dir_all(root);
}
