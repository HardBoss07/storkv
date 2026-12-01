use serde_json::{Value, json};
use storkv_proto::{
    WireBackupEntry, WireBackupKind, WireBackupReport, WireBackupStatus, WireBackupVerifyReport,
};

#[expect(
    clippy::needless_pass_by_value,
    reason = "the caller owns the wire status"
)]
pub(super) fn backup_status_value(status: WireBackupStatus) -> Value {
    json!({
        "enabled": status.enabled,
        "backup_root": status.backup_root,
        "last_backup_timestamp_ms": status.last_backup_timestamp_ms,
        "last_backup_seq": status.last_backup_seq,
        "backups_completed_total": status.backups_completed_total,
        "backups_failed_total": status.backups_failed_total,
        "wal_segments_shipped_total": status.wal_segments_shipped_total,
        "next_full_backup_in_ms": status.next_full_backup_in_ms,
        "last_error": status.last_error,
        "sink": status.sink,
    })
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the caller owns the wire report"
)]
pub(super) fn backup_report_value(report: WireBackupReport) -> Value {
    json!({
        "generation_id": report.generation_id,
        "sequence": report.sequence,
        "files": report.files,
        "bytes": report.bytes,
        "generations_removed": report.generations_removed,
        "wal_segments_removed": report.wal_segments_removed,
        "bytes_freed": report.bytes_freed,
    })
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the caller owns the wire report"
)]
pub(super) fn verify_report_value(report: WireBackupVerifyReport) -> Value {
    json!({
        "generations_checked": report.generations_checked,
        "files_checked": report.files_checked,
        "bytes_checked": report.bytes_checked,
        "wal_segments_checked": report.wal_segments_checked,
        "errors": report.errors.iter().map(|error| json!({
            "path": error.path,
            "detail": error.detail,
        })).collect::<Vec<_>>(),
    })
}

pub(super) fn catalog_entry_value(entry: &WireBackupEntry) -> Value {
    json!({
        "generation_id": entry.generation_id,
        "kind": match entry.kind {
            WireBackupKind::Full => "full",
            WireBackupKind::Wal => "wal",
            _ => "unknown",
        },
        "created_at_ms": entry.created_at_ms,
        "min_seq": entry.min_seq,
        "max_seq": entry.max_seq,
        "total_bytes": entry.total_bytes,
        "files": entry.files,
        "compression": entry.compression,
    })
}
