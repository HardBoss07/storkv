#![allow(
    unsafe_code,
    reason = "Rust 2024 marks environment mutation unsafe; this test exercises Clap env parsing"
)]

use clap::Parser;
use storkv_tui::TopArgs;

#[test]
fn parses_admin_token_flag() {
    let args = TopArgs::try_parse_from(["storkv-top", "--admin-token", "flag-secret"]).unwrap();
    assert_eq!(args.admin_token.as_deref(), Some("flag-secret"));
    assert_eq!(args.sock, "127.0.0.1:7878");
    assert_eq!(args.interval_ms, 1000);
}

#[test]
fn reads_admin_token_from_environment() {
    // SAFETY: this test binary has no other test that reads this variable.
    unsafe {
        std::env::set_var("STORKV_ADMIN_TOKEN", "env-secret");
    }
    let args = TopArgs::try_parse_from(["storkv-top"]).unwrap();
    // SAFETY: the value is removed before the test returns.
    unsafe {
        std::env::remove_var("STORKV_ADMIN_TOKEN");
    }
    assert_eq!(args.admin_token.as_deref(), Some("env-secret"));
}
