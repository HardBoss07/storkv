//! In-process embedded engine adapter.

use std::path::Path;

use storkv_core::{Db, DbOptions, ScopeHandle, ScopeOptions};

use crate::error::Result;
use crate::runner::Engine;

/// Embedded `storkv-core` engine for one benchmark scope.
pub struct EmbeddedEngine {
    db: Db,
    scope: ScopeHandle,
}

impl EmbeddedEngine {
    /// Open a database and create the benchmark scope.
    ///
    /// # Errors
    ///
    /// Returns an error when the database cannot open or the scope exists.
    pub fn open(data_dir: &Path) -> Result<Self> {
        let options = DbOptions {
            enable_background_compaction: true,
            ..DbOptions::default()
        };
        let db = Db::open(data_dir, options)?;
        let scope = db.create_scope("bench", ScopeOptions::default())?;
        Ok(Self { db, scope })
    }
}

impl Engine for EmbeddedEngine {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(self.db.get(&self.scope, key)?.map(|value| value.to_vec()))
    }

    fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        self.db.put(&self.scope, key, value)?;
        Ok(())
    }

    fn scan(&self, start: &[u8], end: &[u8]) -> Result<usize> {
        Ok(self.db.scan(&self.scope, Some(start), Some(end))?.len())
    }
}
