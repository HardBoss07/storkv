//! Theme detection and diagonal gradient colors for the terminal banner.

use crossterm::style::Color;

use super::{BANNER_PIXEL_HEIGHT, BANNER_WIDTH};

/// Terminal background theme that selects the gradient endpoints.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerTheme {
    /// Dark terminal background.
    Dark,
    /// Light terminal background.
    Light,
}

/// Return the gradient start and end RGB colors for a theme.
const fn theme_colors(theme: BannerTheme) -> ((u8, u8, u8), (u8, u8, u8)) {
    match theme {
        BannerTheme::Dark => ((255, 255, 255), (255, 85, 85)),
        BannerTheme::Light => ((20, 20, 20), (220, 38, 38)),
    }
}

/// Detect the terminal background theme from `COLORFGBG`.
///
/// The function defaults to [`BannerTheme::Dark`] when the variable is absent
/// or malformed. Index 7 and higher names a light background in the usual
/// `foreground;background` value.
#[doc(hidden)]
pub fn detect_theme() -> BannerTheme {
    let Ok(value) = std::env::var("COLORFGBG") else {
        return BannerTheme::Dark;
    };
    match value
        .rsplit(';')
        .next()
        .map(str::trim)
        .and_then(|v| v.parse::<u8>().ok())
    {
        Some(index) if index >= 7 => BannerTheme::Light,
        _ => BannerTheme::Dark,
    }
}

/// Return the interpolated RGB color for one sub-pixel.
pub(super) fn pixel_color(theme: BannerTheme, x: usize, y: usize) -> Color {
    let (start, end) = theme_colors(theme);
    let raw_t = f32::midpoint(
        x as f32 / (BANNER_WIDTH - 1) as f32,
        y as f32 / (BANNER_PIXEL_HEIGHT - 1) as f32,
    );
    let t = (raw_t / 0.62).min(1.0);
    let channel = |from: u8, to: u8| {
        (f32::from(to) - f32::from(from))
            .mul_add(t, f32::from(from))
            .round() as u8
    };
    Color::Rgb {
        r: channel(start.0, end.0),
        g: channel(start.1, end.1),
        b: channel(start.2, end.2),
    }
}
