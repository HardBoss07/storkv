//! Terminal startup banner and TUI shutdown summary rendering.
//!
//! The banner uses half-block glyphs and a theme-aware RGB diagonal gradient.
//! A caller can disable color with the `NO_COLOR` environment variable. The
//! renderer writes nothing when standard output is not a terminal.

use std::io::{self, Write};
use std::time::Duration;

use crossterm::style::{
    Attribute, Color, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use crossterm::tty::IsTty;

mod gradient;

use gradient::pixel_color;
pub use gradient::{BannerTheme, detect_theme};

/// Crate version resolved directly from `Cargo.toml` at compile time.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Half-block glyph rows for the `STORKV` wordmark (35 columns).
const BANNER_ROWS: [&str; 4] = [
    "▄▀▀▀▀ ▀▀█▀▀ ▄▀▀▀▄ █▀▀▀▄ █  ▄▀ █   █",
    "▀▄▄▄    █   █   █ █▄▄▄▀ █▄▀   ▀▄ ▄▀",
    "    █   █   █   █ █ ▀▄  █ ▀▄   █ █ ",
    "▀▀▀▀    ▀    ▀▀▀  ▀   ▀ ▀   ▀   ▀  ",
];

/// Banner width in terminal cells.
const BANNER_WIDTH: usize = 35;

/// Banner height in sub-pixels (two sub-pixels per character row).
const BANNER_PIXEL_HEIGHT: usize = BANNER_ROWS.len() * 2;

/// Return true when the sub-pixel at `(row, col)` is on.
fn pixel_on(row: usize, col: usize) -> bool {
    let line = BANNER_ROWS.get(row / 2).copied().unwrap_or("");
    let glyph = line.chars().nth(col).unwrap_or(' ');
    match glyph {
        '▀' => row.is_multiple_of(2),
        '▄' => !row.is_multiple_of(2),
        '█' => true,
        _ => false,
    }
}

/// Render the banner with or without ANSI color.
///
/// Plain output is the four UTF-8 glyph rows. Colored output applies the
/// theme gradient to each sub-pixel and resets styling at the end of each row.
#[doc(hidden)]
pub fn render_banner(theme: BannerTheme, color: bool) -> String {
    if !color {
        let mut plain = BANNER_ROWS.join("\n");
        plain.push('\n');
        return plain;
    }

    let mut out = String::new();
    for row in 0..BANNER_ROWS.len() {
        out.push_str(&SetAttribute(Attribute::Bold).to_string());
        for x in 0..BANNER_WIDTH {
            let top = pixel_on(row * 2, x);
            let bottom = pixel_on(row * 2 + 1, x);
            if top && bottom {
                out.push_str(&SetForegroundColor(pixel_color(theme, x, row * 2)).to_string());
                out.push_str(&SetBackgroundColor(pixel_color(theme, x, row * 2 + 1)).to_string());
                out.push('▀');
            } else if top {
                out.push_str(&SetBackgroundColor(Color::Reset).to_string());
                out.push_str(&SetForegroundColor(pixel_color(theme, x, row * 2)).to_string());
                out.push('▀');
            } else if bottom {
                out.push_str(&SetBackgroundColor(Color::Reset).to_string());
                out.push_str(&SetForegroundColor(pixel_color(theme, x, row * 2 + 1)).to_string());
                out.push('▄');
            } else {
                out.push_str(&SetBackgroundColor(Color::Reset).to_string());
                out.push(' ');
            }
        }
        out.push_str(&ResetColor.to_string());
        out.push('\n');
    }
    out
}

/// Write the banner to `out`.
///
/// # Errors
///
/// Returns the error from the underlying writer.
fn write_banner<W: Write>(out: &mut W, color: bool) -> io::Result<()> {
    out.write_all(render_banner(detect_theme(), color).as_bytes())
}

/// Return true when the environment permits ANSI color.
fn use_color() -> bool {
    std::env::var_os("NO_COLOR").is_none()
}

/// Build the version badge with a component tag.
///
/// The function returns ANSI escape codes when `color` is true. It returns
/// plain ASCII text when `color` is false. The `tag` names the running
/// component, such as `server` or `tui`.
#[doc(hidden)]
pub fn format_version_tag(color: bool, tag: &str) -> String {
    if color {
        format!("\x1b[1;93mv{VERSION}\x1b[0m \x1b[2m[{tag}]\x1b[0m")
    } else {
        format!("v{VERSION} [{tag}]")
    }
}

/// Print the startup banner on `storkvd` boot.
///
/// The function writes nothing when `no_banner` is true or when standard
/// output is not an interactive terminal.
///
/// # Errors
///
/// Returns the error from standard output.
pub fn print_startup_banner(
    bind_addr: &str,
    scopes: usize,
    transports: &str,
    no_banner: bool,
) -> io::Result<()> {
    if no_banner || !io::stdout().is_tty() {
        return Ok(());
    }

    let color = use_color();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let tag = format_version_tag(color, "server");
    let mut out = io::stdout().lock();

    write_banner(&mut out, color)?;

    if color {
        writeln!(
            out,
            "\n {tag} \x1b[2m({profile})  |  addr:\x1b[0m {bind_addr}  \x1b[2m|  scopes:\x1b[0m {scopes}  \x1b[2m|  transports:\x1b[0m {transports}\n"
        )?;
    } else {
        writeln!(
            out,
            "\n {tag} ({profile})  |  addr: {bind_addr}  |  scopes: {scopes}  |  transports: {transports}\n"
        )?;
    }

    out.flush()
}

/// Print a compact session summary card after `storkv-top` leaves the
/// alternate screen.
///
/// The function writes nothing when standard output is not an interactive
/// terminal.
///
/// # Errors
///
/// Returns the error from standard output.
pub fn print_shutdown_summary(
    endpoint: &str,
    uptime: Duration,
    ops_observed: u64,
) -> io::Result<()> {
    if !io::stdout().is_tty() {
        return Ok(());
    }

    let color = use_color();
    let secs = uptime.as_secs();
    let duration_fmt = format!("{}m {:02}s", secs / 60, secs % 60);
    let tag = format_version_tag(color, "tui");
    let mut out = io::stdout().lock();

    write_banner(&mut out, color)?;

    if color {
        writeln!(
            out,
            "\n {tag}  \x1b[2m|  endpoint:\x1b[0m {endpoint}  \x1b[2m|  session:\x1b[0m {duration_fmt}  \x1b[2m|  ops:\x1b[0m {ops_observed}\n"
        )?;
    } else {
        writeln!(
            out,
            "\n {tag}  |  endpoint: {endpoint}  |  session: {duration_fmt}  |  ops: {ops_observed}\n"
        )?;
    }

    out.flush()
}
