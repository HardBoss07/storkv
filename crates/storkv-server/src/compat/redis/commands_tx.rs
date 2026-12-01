//! Redis `MULTI`/`EXEC`/`WATCH` implemented on one MVCC transaction.

use bytes::Bytes;
use storkv_core::{StorkvError, Transaction};

use super::codec::Resp;
use super::commands::{MILLIS_PER_SECOND, RedisSession, WatchState};
use super::helpers::{storage_error, upper, wrong_arity};

pub mod composites;
pub mod counters;
pub mod expiry;
pub mod keys_ext;
pub mod scan;
pub mod strings;
pub mod strings_ext;

use composites::{
    tx_hdel, tx_hexists, tx_hget, tx_hgetall, tx_hincrby, tx_hkeys, tx_hlen, tx_hmget, tx_hset,
    tx_hvals, tx_sadd, tx_scard, tx_sismember, tx_smembers, tx_srem,
};
use counters::{tx_counter, tx_counter_by};
use expiry::{tx_expire, tx_persist, tx_ttl};
use keys_ext::{tx_expire_at, tx_expiretime, tx_rename, tx_type};
use scan::{tx_keys, tx_scan};
use strings::{
    tx_append, tx_delete, tx_exists, tx_get, tx_mget, tx_mset, tx_set, tx_setex, tx_setnx,
    tx_strlen,
};
use strings_ext::{tx_getdel, tx_getex, tx_msetnx};

impl RedisSession {
    pub(super) fn watch(&mut self, args: &[Bytes]) -> Resp {
        if self.multi.is_some() {
            return Resp::error("ERR WATCH inside MULTI is not allowed");
        }
        if args.len() < 2 {
            return wrong_arity("watch");
        }
        let scope = match self.scope() {
            Ok(scope) => scope,
            Err(response) => return response,
        };
        let read_seq = self
            .db()
            .inner()
            .last_visible_seq
            .load(std::sync::atomic::Ordering::Acquire);
        let state = self.watch.get_or_insert_with(|| WatchState {
            read_seq,
            keys: Vec::new(),
        });
        for key in &args[1..] {
            state.keys.push((scope.scope_id, key.clone()));
        }
        Resp::simple("OK")
    }

    pub(super) fn exec(&mut self) -> Resp {
        if self.server.ensure_primary().is_err() {
            return super::helpers::readonly_error();
        }
        let Some(queue) = self.multi.take() else {
            return Resp::error("ERR EXEC without MULTI");
        };
        let had_error = std::mem::replace(&mut self.multi_error, false);
        let watch = self.watch.take();
        if had_error {
            return Resp::error("EXECABORT Transaction discarded because of previous errors.");
        }
        let db = self.server.db().clone();
        let mut transaction = watch
            .as_ref()
            .map_or_else(|| db.begin_tx(), |state| db.begin_tx_at(state.read_seq));
        if let Some(state) = &watch {
            for (scope_id, key) in &state.keys {
                transaction.record_read(*scope_id, key);
            }
        }
        let mut results = Vec::with_capacity(queue.len());
        for args in queue {
            let command = args.first().map_or_default(|bytes| upper(bytes));
            results.push(self.execute_in_tx(&mut transaction, &command, &args));
        }
        match transaction.commit() {
            Ok(()) => Resp::array(results),
            Err(StorkvError::WriteConflict { .. }) => Resp::Array(None),
            Err(error) => storage_error(error),
        }
    }

    fn execute_in_tx(
        &mut self,
        transaction: &mut Transaction,
        command: &str,
        args: &[Bytes],
    ) -> Resp {
        match command {
            "PING" | "ECHO" | "HELLO" | "SELECT" | "INFO" | "DBSIZE" | "AUTH" | "CLIENT"
            | "COMMAND" => self.execute_now(command, args),
            "UNWATCH" => {
                self.watch = None;
                Resp::simple("OK")
            }
            "FLUSHDB" | "FLUSHALL" => Resp::error("ERR command is not allowed inside MULTI"),
            _ => self.execute_tx_data(transaction, command, args),
        }
    }

    fn execute_tx_data(&self, tx: &mut Transaction, command: &str, args: &[Bytes]) -> Resp {
        let scope = match self.scope() {
            Ok(scope) => scope,
            Err(response) => return response,
        };
        match command {
            "GET" => tx_get(tx, &scope, args),
            "GETDEL" => tx_getdel(tx, &scope, args),
            "GETEX" => tx_getex(tx, &scope, args),
            "SET" => tx_set(self, tx, &scope, args),
            "SETEX" => tx_setex(tx, &scope, args, MILLIS_PER_SECOND),
            "PSETEX" => tx_setex(tx, &scope, args, 1),
            "SETNX" => tx_setnx(tx, &scope, args),
            "MGET" => tx_mget(tx, &scope, args),
            "MSET" => tx_mset(tx, &scope, args),
            "MSETNX" => tx_msetnx(tx, &scope, args),
            "DEL" | "UNLINK" => tx_delete(tx, &scope, args),
            "EXISTS" => tx_exists(tx, &scope, args),
            "RENAME" => tx_rename(tx, &scope, args, false),
            "RENAMENX" => tx_rename(tx, &scope, args, true),
            "TYPE" => tx_type(tx, &scope, args),
            "INCR" => tx_counter(self, tx, &scope, args, 1),
            "DECR" => tx_counter(self, tx, &scope, args, -1),
            "INCRBY" => tx_counter_by(self, tx, &scope, args, 1),
            "DECRBY" => tx_counter_by(self, tx, &scope, args, -1),
            "APPEND" => tx_append(self, tx, &scope, args),
            "STRLEN" => tx_strlen(tx, &scope, args),
            "HSET" => tx_hset(tx, &scope, args),
            "HGET" => tx_hget(tx, &scope, args),
            "HMGET" => tx_hmget(tx, &scope, args),
            "HGETALL" => tx_hgetall(tx, &scope, args),
            "HDEL" => tx_hdel(tx, &scope, args),
            "HINCRBY" => tx_hincrby(tx, &scope, args),
            "HEXISTS" => tx_hexists(tx, &scope, args),
            "HLEN" => tx_hlen(tx, &scope, args),
            "HKEYS" => tx_hkeys(tx, &scope, args),
            "HVALS" => tx_hvals(tx, &scope, args),
            "SADD" => tx_sadd(tx, &scope, args),
            "SREM" => tx_srem(tx, &scope, args),
            "SMEMBERS" => tx_smembers(tx, &scope, args),
            "SISMEMBER" => tx_sismember(tx, &scope, args),
            "SCARD" => tx_scard(tx, &scope, args),
            "EXPIRE" => tx_expire(tx, &scope, args, MILLIS_PER_SECOND),
            "PEXPIRE" => tx_expire(tx, &scope, args, 1),
            "EXPIREAT" => tx_expire_at(tx, &scope, args, MILLIS_PER_SECOND),
            "PEXPIREAT" => tx_expire_at(tx, &scope, args, 1),
            "EXPIRETIME" => tx_expiretime(tx, &scope, args, MILLIS_PER_SECOND),
            "PEXPIRETIME" => tx_expiretime(tx, &scope, args, 1),
            "PERSIST" => tx_persist(tx, &scope, args),
            "TTL" => tx_ttl(self, &scope, args, MILLIS_PER_SECOND),
            "PTTL" => tx_ttl(self, &scope, args, 1),
            "KEYS" => tx_keys(tx, &scope, args),
            "SCAN" => tx_scan(tx, &scope, args),
            other => Resp::error(format!("ERR unknown command '{other}'")),
        }
    }
}
