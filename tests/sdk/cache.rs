use std::time::Duration;

use bytes::Bytes;
use storkv_sdk::{CacheOptions, ScopeDefinition, StorkvPoolOptions};

use crate::support;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const POLL_ATTEMPTS: u32 = 250;

fn enabled_cache() -> CacheOptions {
    CacheOptions::default().enable()
}

async fn wait_for_value(scope: &storkv_sdk::Scope, expected: Option<&[u8]>) -> bool {
    wait_for_key(scope, "key", expected).await
}

async fn wait_for_key(scope: &storkv_sdk::Scope, key: &str, expected: Option<&[u8]>) -> bool {
    for _ in 0..POLL_ATTEMPTS {
        let current = scope.get(key).await.unwrap_or(None);
        if current.as_deref() == expected {
            return true;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
    false
}

#[test]
fn cache_is_disabled_by_default() {
    let options = StorkvPoolOptions::default();
    assert!(!options.cache.enabled);
    assert_eq!(options.cache.max_entries_per_scope, 1024);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cache_invalidates_after_remote_put_and_delete() {
    let context =
        support::TestContext::networked("cache_invalidate", StorkvPoolOptions::default()).await;
    context
        .pool
        .provision_scopes(&[ScopeDefinition::new("cache_scope")])
        .await
        .unwrap();

    let cached = StorkvPoolOptions::default()
        .cache(enabled_cache())
        .connect(&context.uri)
        .await
        .unwrap();
    let cached_scope = cached.scope("cache_scope");
    let writer = context.pool.scope("cache_scope");

    assert_eq!(cached_scope.get("key").await.unwrap(), None);

    writer.put("key", b"first").await.unwrap();
    assert!(
        wait_for_value(&cached_scope, Some(b"first")).await,
        "remote put must reach the cache"
    );

    writer.put("key", b"second").await.unwrap();
    assert!(
        wait_for_value(&cached_scope, Some(b"second")).await,
        "remote update must invalidate the cached value"
    );

    writer.delete("key").await.unwrap();
    assert!(
        wait_for_value(&cached_scope, None).await,
        "remote delete must invalidate the cached value"
    );

    cached.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embedded_cache_reads_own_writes() {
    let options = StorkvPoolOptions::default().cache(enabled_cache());
    let context = support::TestContext::embedded("cache_embedded", options).await;
    context
        .pool
        .provision_scopes(&[ScopeDefinition::new("cache_scope")])
        .await
        .unwrap();
    let scope = context.pool.scope("cache_scope");

    scope.put("key", b"value").await.unwrap();
    assert_eq!(
        scope.get("key").await.unwrap(),
        Some(Bytes::from_static(b"value"))
    );
    assert_eq!(
        scope.get("key").await.unwrap(),
        Some(Bytes::from_static(b"value"))
    );

    scope.put("key", b"next").await.unwrap();
    assert_eq!(
        scope.get("key").await.unwrap(),
        Some(Bytes::from_static(b"next"))
    );

    scope.delete("key").await.unwrap();
    assert_eq!(scope.get("key").await.unwrap(), None);

    context.pool.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embedded_cache_expires_ttl_entries() {
    let options = StorkvPoolOptions::default().cache(enabled_cache());
    let context = support::TestContext::embedded("cache_ttl", options).await;
    context
        .pool
        .provision_scopes(&[ScopeDefinition::new("cache_scope")])
        .await
        .unwrap();
    let scope = context.pool.scope("cache_scope");

    scope
        .put_with_ttl("key", b"value", Duration::from_millis(150))
        .await
        .unwrap();
    assert_eq!(
        scope.get("key").await.unwrap(),
        Some(Bytes::from_static(b"value"))
    );

    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        scope.get("key").await.unwrap(),
        None,
        "an expired entry must be a cache miss"
    );

    context.pool.close().await;
}
