//! Build and release automation for the `StorKV` workspace.
//!
//! The `xtask` binary and the workspace hygiene checks use these modules.

#![warn(missing_docs)]

pub mod archive;
pub mod bench;
pub mod build_rust;
pub mod cli;
pub mod demo;
pub mod docs_lint;
pub mod error;
pub mod hygiene;
pub mod metadata;
pub mod publish_crates;
pub mod sandbox;
pub mod stage_native;
pub mod stage_sdks;
pub mod test_runner;
pub mod tools;
