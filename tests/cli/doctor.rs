use std::io::Write;

use storkv_cli::CliRunner;

use crate::common;

#[test]
fn test_cli_doctor_healthy_and_corrupt() {
    let temp_db = common::TempDb::new("cli_doctor");
    let db = temp_db.db();

    let default_scope = storkv_core::ScopeHandle {
        scope_id: 0,
        name: "default".into(),
    };

    // Put enough entries to flush an SSTable
    for i in 0..100 {
        let k = format!("doctor_k_{i:04}");
        let v = format!("doctor_v_{i:04}");
        db.put(&default_scope, k.as_bytes(), v.as_bytes()).unwrap();
    }
    // Force a flush
    let scope_arc = db.inner().scopes.read().get(&0).cloned().unwrap();
    db.inner().flush_scope_memtable(&scope_arc).unwrap();

    // Run doctor on healthy database
    let report_clean = CliRunner::doctor(&temp_db.path);
    assert_eq!(report_clean.manifests_checked, 1);
    assert!(report_clean.sstables_checked >= 1);
    assert!(
        report_clean.errors.is_empty(),
        "Expected clean DB without errors, got: {:?}",
        report_clean.errors
    );

    // Corrupt one of the SSTable blocks
    let sst_dir = temp_db.path.join("scopes").join("00000000");
    let mut corrupted = false;
    if let Ok(entries) = std::fs::read_dir(&sst_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("sst") {
                let mut f = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&path)
                    .unwrap();
                f.write_all(b"CORRUPT_BYTES").unwrap();
                corrupted = true;
                break;
            }
        }
    }
    assert!(corrupted, "Failed to corrupt SSTable for test");

    // Run doctor on corrupted database
    let report_corrupted = CliRunner::doctor(&temp_db.path);
    assert!(
        !report_corrupted.errors.is_empty(),
        "Doctor should detect corrupted SSTable"
    );
}

#[test]
fn test_doctor_reports_corrupt_manifest_and_missing_current() {
    let mut temp_db = common::TempDb::new("cli_doctor_manifest");
    {
        let db = temp_db.db();
        db.create_scope(
            "doctor_manifest_scope",
            storkv_core::ScopeOptions::default(),
        )
        .unwrap();
        db.create_snapshot("doctor_snap").unwrap();
    }
    temp_db.close();

    let current = std::fs::read_to_string(temp_db.path.join("CURRENT")).unwrap();
    let manifest_path = temp_db.path.join(current.trim());
    let mut data = std::fs::read(&manifest_path).unwrap();
    data[17] ^= 0x01;
    std::fs::write(&manifest_path, &data).unwrap();

    let report = CliRunner::doctor(&temp_db.path);
    assert_eq!(report.manifests_checked, 1);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("manifest") || e.contains("Manifest")),
        "doctor must report manifest corruption: {:?}",
        report.errors
    );

    let empty = std::env::temp_dir().join(format!("storkv_doctor_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty);
    std::fs::create_dir_all(&empty).unwrap();
    let report = CliRunner::doctor(&empty);
    assert!(report.errors.iter().any(|e| e.contains("CURRENT")));
    let _ = std::fs::remove_dir_all(&empty);
}
