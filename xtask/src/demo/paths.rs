//! Binary and target directory lookup for the demonstration.

use std::path::{Path, PathBuf};

/// Return the Cargo target directory for the workspace.
pub(super) fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || root.join("target"),
        |value| {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        },
    )
}

/// Return the debug path of one binary.
pub(super) fn binary(target: &Path, name: &str) -> PathBuf {
    let name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    target.join("debug").join(name)
}
