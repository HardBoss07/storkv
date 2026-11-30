//! Scope creation, lookup, and drop operations.
use crate::db::{DbInner, ScopeHandle};
use crate::manifest::{
    CompactionStyleMode, DurabilityMode, EditRecord, RetentionMode, StorageModeMode, VersionEdit,
};
use crate::mvcc::TransactionContext;
use crate::scope::Scope;
use crate::vfs::FileSystem;
use crate::wal::{Durability, WalBatchFrame, WalOp};
use crate::watch::ChangeEvent;
use crate::{CompactionStyle, Retention, StorkvError};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl<FS: FileSystem + 'static> DbInner<FS> {
    /// Create a scope and persist it in the manifest.
    ///
    /// The database holds at most [`crate::MAX_SCOPES`] scopes.
    ///
    /// # Errors
    ///
    /// Returns `StorkvError::ScopeAlreadyExists` when the name is taken, or
    /// `StorkvError::InvalidOperation` when the scope count is at the limit.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "public API accepts an owned scope name for caller ergonomics"
    )]
    pub fn create_scope(
        &self,
        name: String,
        options: crate::ScopeOptions,
    ) -> crate::Result<ScopeHandle> {
        let mut names = self.scope_names.write();
        if names.contains_key(&name) {
            return Err(StorkvError::ScopeAlreadyExists(name));
        }

        let mut scopes = self.scopes.write();
        if scopes.len() >= crate::MAX_SCOPES {
            return Err(StorkvError::InvalidOperation(format!(
                "the database reached the scope limit of {}",
                crate::MAX_SCOPES
            )));
        }
        let scope_id = (scopes.len() as u32) + 1;

        let scope_fs = if options.storage_mode == crate::StorageMode::Disk {
            self.fs.clone()
        } else {
            self.fs.memory_view().unwrap_or_else(|| self.fs.clone())
        };

        let scope = Arc::new(Scope::new(
            scope_id,
            name.clone(),
            options.clone(),
            scope_fs,
            &self.scopes_dir,
            self.block_cache.clone(),
        )?);
        scopes.insert(scope_id, scope);
        names.insert(name.clone(), scope_id);
        drop(scopes);
        drop(names);

        let manifest_edit = scope_creation_edit(scope_id, &name, &options);
        self.manifest_mgr.log_edit(manifest_edit)?;

        Ok(ScopeHandle { scope_id, name })
    }

    /// Apply declared guardrails to an existing scope.
    ///
    /// The method replaces only `min_ttl`, `max_ttl`, `allow_permanent`, and
    /// `active_ttl_tracking`. Existing keys and the scope structure stay
    /// unchanged.
    ///
    /// # Errors
    ///
    /// Returns `StorkvError::ScopeNotFound` when the name is unknown.
    pub fn update_scope_guardrails(
        &self,
        name: &str,
        options: &crate::ScopeOptions,
    ) -> crate::Result<()> {
        let scope_id = *self
            .scope_names
            .read()
            .get(name)
            .ok_or_else(|| StorkvError::ScopeNotFound(name.to_owned()))?;
        let scopes = self.scopes.read();
        let scope = scopes
            .get(&scope_id)
            .ok_or_else(|| StorkvError::ScopeNotFound(name.to_owned()))?;
        scope.apply_guardrails(options);
        drop(scopes);
        Ok(())
    }

    /// Drop a scope, record the drop in the WAL and manifest, and notify
    /// watchers.
    ///
    /// # Errors
    ///
    /// Returns `StorkvError::ScopeNotFound` when the name is unknown.
    pub fn drop_scope(&self, name: &str) -> crate::Result<()> {
        let _commit_guard = self.commit_lock.lock();
        let scope_id = remove_scope_name(self, name)?;
        let drop_seq = self.last_visible_seq.fetch_add(1, Ordering::SeqCst) + 1;

        if let Some(scope) = self.scopes.read().get(&scope_id) {
            scope.mark_dropped(drop_seq);
        }

        write_drop_scope_to_wal(self, scope_id, drop_seq)?;
        log_drop_scope_edit(self, scope_id, drop_seq)?;
        self.replication_registry.broadcast(WalBatchFrame::new(
            drop_seq,
            vec![WalOp::DropScope { scope_id }],
        ));
        self.watch_registry.broadcast(ChangeEvent::DropScope {
            scope_id,
            seq: drop_seq,
        });

        Ok(())
    }

    /// Begin a transaction at the newest committed sequence number.
    pub fn begin_tx(self: &Arc<Self>) -> crate::Transaction<FS> {
        let read_seq = {
            let _guard = self.commit_lock.lock();
            self.last_visible_seq.load(Ordering::Acquire)
        };
        self.begin_tx_at(read_seq)
    }

    /// Begin a transaction pinned to `read_seq`, retaining the snapshot for
    /// compaction while the transaction is alive.
    pub fn begin_tx_at(self: &Arc<Self>, read_seq: u64) -> crate::Transaction<FS> {
        self.active_tx_readers.write().push(read_seq);
        crate::Transaction {
            db: self.clone(),
            ctx: TransactionContext::new(read_seq),
        }
    }
}

fn remove_scope_name<FS: FileSystem>(db: &DbInner<FS>, name: &str) -> crate::Result<u32> {
    let mut names = db.scope_names.write();
    names
        .remove(name)
        .ok_or_else(|| StorkvError::ScopeNotFound(name.to_owned()))
}

fn write_drop_scope_to_wal<FS: FileSystem>(
    db: &DbInner<FS>,
    scope_id: u32,
    drop_seq: u64,
) -> crate::Result<()> {
    let frame = WalBatchFrame::new(drop_seq, vec![WalOp::DropScope { scope_id }]);
    db.wal_mgr.write_batch(&frame, Durability::StrictFsync)
}

fn log_drop_scope_edit<FS: FileSystem>(
    db: &DbInner<FS>,
    scope_id: u32,
    drop_seq: u64,
) -> crate::Result<()> {
    let mut edit = VersionEdit::new();
    edit.add(EditRecord::DropScope { scope_id, drop_seq });
    db.manifest_mgr.log_edit(edit)
}

fn scope_creation_edit(scope_id: u32, name: &str, options: &crate::ScopeOptions) -> VersionEdit {
    let durability = match options.durability {
        Durability::StrictFsync => DurabilityMode::StrictFsync as u8,
        Durability::Buffered { .. } => DurabilityMode::Buffered as u8,
    };
    let sync_ms = match options.durability {
        Durability::Buffered { sync_interval } => sync_interval.as_millis() as u32,
        _ => 0,
    };
    let (retention, default_ttl_ms, compaction_style) = match options.retention {
        Retention::Permanent => (
            RetentionMode::Permanent as u8,
            0,
            CompactionStyleMode::Leveled as u8,
        ),
        Retention::Ttl {
            default_ttl,
            compaction_style,
        } => (
            RetentionMode::Ttl as u8,
            default_ttl.as_millis() as u64,
            match compaction_style {
                CompactionStyle::Leveled => CompactionStyleMode::Leveled as u8,
                CompactionStyle::Fifo => CompactionStyleMode::Fifo as u8,
            },
        ),
    };

    let mut edit = VersionEdit::new();
    edit.add(EditRecord::CreateScope {
        scope_id,
        durability,
        sync_ms,
        retention,
        default_ttl_ms,
        compaction_style,
        storage_mode: match options.storage_mode {
            crate::StorageMode::Disk => StorageModeMode::Disk as u8,
            crate::StorageMode::InMemory => StorageModeMode::InMemory as u8,
            crate::StorageMode::InMemoryPersistent => StorageModeMode::InMemoryPersistent as u8,
        },
        name: name.to_owned(),
    });
    edit
}
