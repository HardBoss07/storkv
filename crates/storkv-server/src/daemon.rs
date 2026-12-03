//! Daemon entry point and startup helpers for `storkvd`.

mod args;
mod run;
mod startup;

pub use run::run as run_cli;
