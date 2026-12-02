#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::bindings::{
    cpp_methods, java_methods, python_methods, typescript_methods,
};

#[test]
fn extracts_python_methods() {
    let source = "class Scope:\n    def get(self):\n        pass\n    def _hidden(self):\n";
    assert_eq!(python_methods(source), ["get"]);
}

#[test]
fn extracts_typescript_methods() {
    let source =
        "export class Pool {\n  static connect(uri: string) {}\n  raw() {}\n  close() {}\n}\n";
    assert_eq!(typescript_methods(source), ["connect", "close"]);
}

#[test]
fn extracts_cpp_methods() {
    let source = "class Scope {\n    void put(int value) {}\n    void reset() {}\n};\n";
    assert_eq!(cpp_methods(source), ["put"]);
}

#[test]
fn extracts_java_methods() {
    let source =
        "class Scope {\n    public void put(int value) {}\n    private void hidden() {}\n}\n";
    assert_eq!(java_methods(source), ["put"]);
}
