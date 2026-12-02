#[cfg(unix)]
use std::os::unix::fs::symlink;

#[cfg(unix)]
#[test]
fn collect_entries_rejects_symlinks() {
    let root = std::env::temp_dir().join(format!(
        "storkv_archive_symlink_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&root).expect("create root");
    std::fs::write(root.join("regular"), b"data").expect("write regular file");
    symlink("/etc/passwd", root.join("escape")).expect("create symlink");

    let error = storkv_core::backup::sink_pipe::archive::collect_entries_for_test(&root, &root)
        .expect_err("symlink rejected");
    assert!(matches!(
        error,
        storkv_core::StorkvError::BackupCorruption { .. }
    ));

    std::fs::remove_dir_all(&root).expect("cleanup");
}
