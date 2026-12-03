use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use storkv_tui::is_quit_key;

const fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

#[test]
fn quit_keys_request_shutdown() {
    assert!(is_quit_key(&press(KeyCode::Char('q'), KeyModifiers::NONE)));
    assert!(is_quit_key(&press(KeyCode::Char('Q'), KeyModifiers::SHIFT)));
    assert!(is_quit_key(&press(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
    )));
}

#[test]
fn other_keys_do_not_request_shutdown() {
    assert!(!is_quit_key(&press(KeyCode::Char('c'), KeyModifiers::NONE)));
    assert!(!is_quit_key(&press(KeyCode::Char('x'), KeyModifiers::NONE)));
    assert!(!is_quit_key(&press(KeyCode::Enter, KeyModifiers::NONE)));

    let release = KeyEvent::new_with_kind(
        KeyCode::Char('q'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    );
    assert!(!is_quit_key(&release));
}
