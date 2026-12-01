//! gRPC transport types and request conversion.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    missing_docs,
    unused_qualifications,
    reason = "generated protobuf and tonic code is not hand-maintained"
)]
mod inner {
    include!(concat!(env!("OUT_DIR"), "/storkv.v1.rs"));
}

pub use inner::*;
