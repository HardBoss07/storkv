#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

//! Tests for the terminal banner component tag.

use storkv_core::banner::{BannerTheme, VERSION, format_version_tag, render_banner};

#[test]
fn plain_banner_has_four_35_column_rows() {
    let banner = render_banner(BannerTheme::Dark, false);
    let rows: Vec<&str> = banner.lines().collect();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.chars().count() == 35));
    assert!(!banner.contains('\x1b'));
    assert!(banner.contains('█'));
}

#[test]
fn colored_banner_uses_truecolor_gradient() {
    let dark = render_banner(BannerTheme::Dark, true);
    let light = render_banner(BannerTheme::Light, true);
    assert!(dark.contains("\x1b[38;2;"));
    assert!(dark.contains("\x1b[48;2;"));
    assert!(dark.contains("\x1b[38;2;255;235;235m"));
    assert!(light.contains("\x1b[38;2;43;22;22m"));
    assert!(dark.contains(";2;255;85;85m"));
    assert!(light.contains(";2;220;38;38m"));
    assert!(dark.lines().all(|line| line.ends_with("\x1b[0m")));
    assert!(light.lines().all(|line| line.ends_with("\x1b[0m")));
    assert!(!dark.contains('█'));
    assert_ne!(dark, light);
}

#[test]
fn plain_server_tag_is_ascii() {
    let tag = format_version_tag(false, "server");
    assert_eq!(tag, format!("v{VERSION} [server]"));
    assert!(!tag.contains('\x1b'));
}

#[test]
fn plain_tui_tag_is_ascii() {
    let tag = format_version_tag(false, "tui");
    assert_eq!(tag, format!("v{VERSION} [tui]"));
    assert!(!tag.contains('\x1b'));
}

#[test]
fn colored_server_tag_uses_ansi() {
    let tag = format_version_tag(true, "server");
    assert!(tag.contains("\x1b[1;93m"));
    assert!(tag.contains("[server]"));
    assert!(tag.ends_with("\x1b[0m"));
}

#[test]
fn colored_tui_tag_uses_ansi() {
    let tag = format_version_tag(true, "tui");
    assert!(tag.contains("\x1b[1;93m"));
    assert!(tag.contains("[tui]"));
    assert!(tag.ends_with("\x1b[0m"));
}
