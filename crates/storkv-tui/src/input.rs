//! Keyboard input classification for the dashboard.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Return true when `key` requests an immediate dashboard shutdown.
///
/// The dashboard stops on `q`, `Q`, or `Ctrl+C`. The function also accepts
/// `Ctrl+Q` so terminal multiplexers that remap `Ctrl+C` remain usable.
pub fn is_quit_key(key: &KeyEvent) -> bool {
    if key.kind != KeyEventKind::Press {
        return false;
    }
    match key.code {
        KeyCode::Char('q' | 'Q') => true,
        KeyCode::Char('c' | 'C') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}
