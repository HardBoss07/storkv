#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::path::PathBuf;

#[test]
fn every_preset_loads_with_the_server_config_model() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("presets");
    for name in [
        "embedded-edge.toml",
        "redis-cache.toml",
        "etcd-sidecar.toml",
        "single-node-prod.toml",
    ] {
        let path = root.join(name);
        let config = storkv_server::FileConfig::load(&path).expect("load preset");
        config.scope_options().expect("validate preset scopes");
    }
}
