#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::config_api::{
    cli_flags, db_options_fields, rpc_names, toml_keys, v1_routes,
};

#[test]
fn extracts_option_fields() {
    let source =
        "pub struct DbOptions {\n    /// docs\n    pub first: usize,\n    pub second: bool,\n}\n";
    assert_eq!(db_options_fields(source), ["first", "second"]);
}

#[test]
fn extracts_v1_routes() {
    let source = r#".route("/v1/health", get(health))"#;
    assert_eq!(v1_routes(source), ["/v1/health"]);
}

#[test]
fn extracts_cli_flags() {
    let source = "struct Args {\n    #[arg(long)]\n    pub(super) data_dir: String,\n    #[arg(long = \"backup-pipe-arg\")]\n    pub(super) backup_pipe_args: Vec<String>,\n}\n";
    assert_eq!(cli_flags(source), ["--data-dir", "--backup-pipe-arg"]);
}

#[test]
fn extracts_rpc_names() {
    let source = "service Storkv {\n  rpc Get(GetRequest) returns (GetReply);\n}\n";
    assert_eq!(rpc_names(source), ["Get"]);
}

#[test]
fn extracts_toml_keys() {
    let source = "# data_dir = \"./data\"\n# [[scopes]]\n#   name = \"x\"\n";
    assert_eq!(toml_keys(source), ["data_dir", "name"]);
}
