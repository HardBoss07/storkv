//! Build and release automation for the `StorKV` workspace.

use std::process::ExitCode;

use xtask::cli::{self, Action, DistOptions, TestOptions};
use xtask::error::Result;
use xtask::publish_crates;
use xtask::{
    archive, bench, build_rust, demo, docs_lint, hygiene, metadata, sandbox, stage_native,
    stage_sdks, test_runner,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let action = cli::parse(std::env::args().skip(1))?;
    let root = metadata::workspace_root()?;
    match action {
        Action::Help => {
            print!("{}", cli::usage());
            Ok(())
        }
        Action::VerifyHeaders => build_rust::verify_header(&root),
        Action::DocsLint => docs_lint::run(&root),
        Action::CheckLayout => hygiene::check(&root),
        Action::PublishCrates(options) => publish_crates::run(&root, &options),
        Action::Dist(options) => run_dist(&root, &options),
        Action::Demo(options) => demo::run(&root, &options),
        Action::Bench(options) => bench::run(&root, &options),
        Action::Test(options) => run_test(&root, &options),
        Action::Sandbox(options) => sandbox::run(&root, &options),
    }
}

fn run_dist(root: &std::path::Path, options: &DistOptions) -> Result<()> {
    let version = metadata::workspace_version(root)?;
    let target = metadata::target_triple(options.target.as_deref())?;
    build_rust::build_workspace(root, &target)?;
    build_rust::generate_header(root)?;
    let stage = stage_native::stage(root, &version, &target)?;
    stage_sdks::stage(root, &version, &target, &stage, options.strict_sdks)?;
    if !options.skip_archive {
        archive::create(root, &version, &target, &stage)?;
    }
    println!("staged {}", stage.display());
    Ok(())
}

fn run_test(root: &std::path::Path, options: &TestOptions) -> Result<()> {
    test_runner::run(
        root,
        options.tier,
        options.live_uri.as_deref(),
        options.with_server,
        options.proptest_cases,
    )
}
