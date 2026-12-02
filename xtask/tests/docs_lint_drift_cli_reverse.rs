#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::cli_reverse::{invocations, long_flags, unknown_flags};

#[test]
fn extracts_multiline_flags() {
    let source = "struct Args {\n    #[arg(\n        long,\n        env = \"STORKV_DATA_DIR\"\n    )]\n    pub(super) data_dir: String,\n    #[arg(long = \"backup-pipe-arg\")]\n    pub(super) backup_pipe_args: Vec<String>,\n}\n";
    assert_eq!(long_flags(source), ["--backup-pipe-arg", "--data-dir"]);
}

#[test]
fn joins_continuation_lines() {
    let text = "# title\nstorkvd \\\n  --data-dir ./data \\\n  --listen 127.0.0.1:7878\n";
    let commands = invocations(text);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].0, 2);
    assert!(commands[0].1.contains("--listen"));
}

#[test]
fn reports_unknown_flags_only() {
    let valid = ["--data-dir".to_owned(), "--listen".to_owned()];
    let command = "storkvd --data-dir x --typo y --<flag>";
    assert_eq!(unknown_flags(command, &valid, &[]), ["--typo"]);
}

#[test]
fn skips_a_value_that_starts_with_dashes() {
    let valid = ["--backup-pipe-arg".to_owned()];
    let values = ["--backup-pipe-arg".to_owned()];
    let command = "storkvd --backup-pipe-arg --bucket --backup-pipe-arg prod";
    assert_eq!(
        unknown_flags(command, &valid, &values),
        Vec::<String>::new()
    );
}
