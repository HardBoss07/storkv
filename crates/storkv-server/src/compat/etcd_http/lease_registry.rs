//! In-memory lease table for the etcd gateway.

use std::collections::HashMap;

use bytes::Bytes;
use parking_lot::{Mutex, MutexGuard};

use super::now_ms;

struct Lease {
    deadline_ms: u64,
    granted_ttl_ms: u64,
    keys: Vec<Bytes>,
}

struct RegistryInner {
    next_id: u64,
    leases: HashMap<u64, Lease>,
    key_index: HashMap<Bytes, u64>,
}

/// In-memory lease table shared by every HTTP connection of one server.
pub(crate) struct LeaseRegistry {
    inner: Mutex<RegistryInner>,
}

impl Default for LeaseRegistry {
    fn default() -> Self {
        Self {
            inner: Mutex::new(RegistryInner {
                next_id: 1,
                leases: HashMap::new(),
                key_index: HashMap::new(),
            }),
        }
    }
}

fn detach_key(inner: &mut RegistryInner, key: &[u8]) {
    let Some(previous) = inner.key_index.remove(key) else {
        return;
    };
    if let Some(lease) = inner.leases.get_mut(&previous) {
        lease.keys.retain(|owned| owned.as_ref() != key);
    }
}

impl LeaseRegistry {
    fn lock(&self) -> MutexGuard<'_, RegistryInner> {
        self.inner.lock()
    }

    /// Create a lease and return its identifier.
    pub(crate) fn grant(&self, ttl_ms: u64) -> u64 {
        // Bound the registry: drop leases whose deadline already passed.
        self.evict_expired(now_ms());
        let mut inner = self.lock();
        if inner.next_id == 0 {
            inner.next_id = 1;
        }
        let id = inner.next_id;
        inner.next_id = inner.next_id.checked_add(1).unwrap_or(1);
        inner.leases.insert(
            id,
            Lease {
                deadline_ms: now_ms().saturating_add(ttl_ms),
                granted_ttl_ms: ttl_ms,
                keys: Vec::new(),
            },
        );
        id
    }

    /// Return the absolute expiry of a live lease, or `None` when it is gone.
    pub(crate) fn expiry(&self, id: u64, now_ms: u64) -> Option<u64> {
        let mut inner = self.lock();
        match inner.leases.get(&id) {
            Some(lease) if lease.deadline_ms > now_ms => Some(lease.deadline_ms),
            Some(_) => {
                remove_lease(&mut inner, id);
                None
            }
            None => None,
        }
    }

    /// Return the lease that owns a key, or `0` when no live lease owns it.
    pub(crate) fn lease_for(&self, key: &[u8]) -> u64 {
        let mut inner = self.lock();
        let Some(id) = inner.key_index.get(key).copied() else {
            return 0;
        };
        match inner.leases.get(&id) {
            Some(lease) if lease.deadline_ms > now_ms() => id,
            Some(_) => {
                remove_lease(&mut inner, id);
                0
            }
            None => {
                inner.key_index.remove(key);
                0
            }
        }
    }

    /// Return true when a lease exists and has not reached its deadline.
    pub(crate) fn is_live(&self, id: u64) -> bool {
        if id == 0 {
            return true;
        }
        self.lock()
            .leases
            .get(&id)
            .is_some_and(|lease| lease.deadline_ms > now_ms())
    }

    /// Attach a key to a lease. A `0` identifier detaches the key.
    ///
    /// Returns false when a non-zero identifier is missing or expired.
    pub(crate) fn set_key_lease(&self, key: &[u8], id: u64) -> bool {
        let mut inner = self.lock();
        detach_key(&mut inner, key);
        if id == 0 {
            drop(inner);
            return true;
        }
        let result = match inner.leases.get_mut(&id) {
            Some(lease) if lease.deadline_ms > now_ms() => {
                lease.keys.push(Bytes::copy_from_slice(key));
                inner.key_index.insert(Bytes::copy_from_slice(key), id);
                true
            }
            Some(_) => {
                remove_lease(&mut inner, id);
                false
            }
            None => false,
        };
        drop(inner);
        result
    }

    /// Remove a key from every lease.
    pub(crate) fn detach(&self, key: &[u8]) {
        detach_key(&mut self.lock(), key);
    }

    /// Return the granted lifetime and keys of a live lease.
    pub(crate) fn snapshot(&self, id: u64, now_ms: u64) -> Option<(u64, Vec<Bytes>)> {
        let mut inner = self.lock();
        match inner.leases.get(&id) {
            Some(lease) if lease.deadline_ms > now_ms => {
                Some((lease.granted_ttl_ms, lease.keys.clone()))
            }
            Some(_) => {
                remove_lease(&mut inner, id);
                None
            }
            None => None,
        }
    }

    /// Move a live lease deadline forward after a keepalive.
    ///
    /// Returns false when the lease is missing or already expired.
    pub(crate) fn refresh(&self, id: u64, deadline_ms: u64) -> bool {
        let mut inner = self.lock();
        match inner.leases.get_mut(&id) {
            Some(lease) if lease.deadline_ms > now_ms() => {
                lease.deadline_ms = deadline_ms;
                true
            }
            Some(_) => {
                remove_lease(&mut inner, id);
                false
            }
            None => false,
        }
    }

    /// Remove a lease and return its attached keys.
    pub(crate) fn take(&self, id: u64) -> Option<Vec<Bytes>> {
        let mut inner = self.lock();
        let Some(lease) = inner.leases.remove(&id) else {
            drop(inner);
            return None;
        };
        for key in &lease.keys {
            inner.key_index.remove(key);
        }
        drop(inner);
        Some(lease.keys)
    }

    /// Return deadline, granted lifetime, and keys of a live lease.
    pub(crate) fn status(&self, id: u64, now_ms: u64) -> Option<(u64, u64, Vec<Bytes>)> {
        let mut inner = self.lock();
        match inner.leases.get(&id) {
            Some(lease) if lease.deadline_ms > now_ms => {
                Some((lease.deadline_ms, lease.granted_ttl_ms, lease.keys.clone()))
            }
            Some(_) => {
                remove_lease(&mut inner, id);
                None
            }
            None => None,
        }
    }

    /// Remove every lease whose deadline passed. Returns the removed keys.
    pub(crate) fn evict_expired(&self, now_ms: u64) -> Vec<Bytes> {
        let mut inner = self.lock();
        let expired: Vec<u64> = inner
            .leases
            .iter()
            .filter(|(_, lease)| lease.deadline_ms <= now_ms)
            .map(|(id, _)| *id)
            .collect();
        let mut detached = Vec::new();
        for id in expired {
            if let Some(lease) = inner.leases.remove(&id) {
                for key in &lease.keys {
                    inner.key_index.remove(key);
                }
                detached.extend(lease.keys);
            }
        }
        drop(inner);
        detached
    }
}

fn remove_lease(inner: &mut RegistryInner, id: u64) {
    if let Some(lease) = inner.leases.remove(&id) {
        for key in &lease.keys {
            inner.key_index.remove(key);
        }
    }
}
