//! Regenerate `bindings/c/storkv.h` from the FFI crate.

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let config_path = manifest.join("cbindgen.toml");
    let config = cbindgen::Config::from_file(&config_path)?;
    let bindings = cbindgen::Builder::new()
        .with_crate(&manifest)
        .with_config(config)
        .generate()?;
    let output = manifest
        .join("..")
        .join("..")
        .join("bindings")
        .join("c")
        .join("storkv.h");
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    bindings.write_to_file(&output);
    println!("wrote {}", output.display());
    Ok(())
}
