//! Umbrella crate for the `StorKV` storage engine.
//!
//! Add this crate to use the Rust SDK. The [`core`] module exposes the
//! embedding engine, [`client`] exposes the network client, and [`sdk`] exposes
//! the pooled API that works for both local and remote URIs.

#![warn(missing_docs)]

pub use storkv_client as client;
pub use storkv_core as core;
pub use storkv_sdk as sdk;
