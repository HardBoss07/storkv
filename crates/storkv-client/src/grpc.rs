//! gRPC transport types and request conversion.
#[allow(clippy::all, clippy::pedantic, clippy::nursery, unused_qualifications)]
#[expect(
    missing_docs,
    reason = "generated protobuf code is not hand-maintained"
)]
mod inner {
    include!(concat!(env!("OUT_DIR"), "/storkv.v1.rs"));
}

pub use inner::*;
