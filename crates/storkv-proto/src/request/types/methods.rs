//! Validation and admin classification methods for protocol requests.

use super::enum_def::Request;

impl Request {
    /// Return true when the request mutates global state or exposes backups.
    ///
    /// The server honours these requests only on an admin connection when it
    /// runs in strict-admin mode.
    pub const fn is_admin_only(&self) -> bool {
        matches!(
            self,
            Self::Checkpoint { .. }
                | Self::Compact
                | Self::CompactRange { .. }
                | Self::CreateSnapshot { .. }
                | Self::UnpinSnapshot { .. }
                | Self::DropScope { .. }
                | Self::TriggerBackup { .. }
                | Self::VerifyBackup { .. }
                | Self::ListBackups
                | Self::ReplicationStart { .. }
        )
    }

    /// Return true when the request mutates stored data or scope layout.
    ///
    /// Replicas reject these requests with [`crate::StorkvWireError::NotPrimary`].
    pub const fn is_write(&self) -> bool {
        matches!(
            self,
            Self::Put { .. }
                | Self::PutWithTtl { .. }
                | Self::PutIf { .. }
                | Self::Delete { .. }
                | Self::DeleteRange { .. }
                | Self::Merge { .. }
                | Self::TxCommit { .. }
                | Self::DropScope { .. }
                | Self::CreateScope { .. }
        )
    }
}
