//! Build script generating `tonic` gRPC server bindings for `storkv.v1`.

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc_path = protoc_bin_vendored::protoc_bin_path()?;
    let protoc_include = protoc_bin_vendored::include_path()?;

    #[expect(
        unsafe_code,
        reason = "build scripts run single-threaded before spawning threads"
    )]
    // SAFETY: build scripts run single-threaded before any other thread is spawned.
    unsafe {
        std::env::set_var("PROTOC", &protoc_path);
    }

    // The proto copy ships inside the crate so `cargo package` can verify it.
    let proto_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("proto");
    let proto_file = proto_root.join("storkv/v1/storkv.proto");

    println!("cargo:rerun-if-changed={}", proto_file.display());

    tonic_prost_build::configure()
        .build_client(false)
        .build_server(true)
        .compile_protos(&[&proto_file], &[&proto_root, &protoc_include])?;

    Ok(())
}
