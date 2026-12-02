//! `storkv-benchmarks` command line entry point.

use std::process::ExitCode;

fn main() -> ExitCode {
    match storkv_benchmarks::run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("benchmark error: {error}");
            ExitCode::FAILURE
        }
    }
}
