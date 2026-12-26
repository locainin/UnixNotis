use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

use super::super::ExitAction;
use crate::actions::{BuildAccelConfigStatus, BuildAccelDetection};
use crate::app::handlers::{
    handle_build_accel_key, handle_progress_key, handle_reset_menu_key, handle_restore_select_key,
    handle_welcome_key,
};
use crate::app::{App, BuildAccelState, ProgressState, Screen};
use crate::model::ActionMode;

fn key(code: KeyCode) -> KeyEvent {
    // Tests build real crossterm key events so handler behavior matches the TUI path
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn vim_keys_move_welcome_menu_like_arrow_keys() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);

    // j/k should mirror Down/Up without changing menu bounds
    handle_welcome_key(&mut app, key(KeyCode::Char('j')));
    assert_eq!(app.menu_index, 1);

    handle_welcome_key(&mut app, key(KeyCode::Char('k')));
    assert_eq!(app.menu_index, 0);

    // Extra movement at the top should clamp instead of wrapping
    handle_welcome_key(&mut app, key(KeyCode::Char('k')));
    assert_eq!(app.menu_index, 0);
}

#[test]
fn welcome_menu_quit_key_exits_without_starting_action() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);

    let action = handle_welcome_key(&mut app, key(KeyCode::Char('q')));

    // Quit should be an explicit exit action, not a silent screen transition
    assert!(matches!(action, Some(ExitAction::None)));
    assert_eq!(app.screen, Screen::Welcome);
}

#[test]
fn welcome_enter_opens_confirm_or_reset_submenu_for_selected_action() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);

    app.menu_index = 1;
    handle_welcome_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::Confirm(ActionMode::Install));

    app.screen = Screen::Welcome;
    app.menu_index = 2;
    app.reset_menu_index = 2;
    handle_welcome_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::ResetMenu);
    assert_eq!(app.reset_menu_index, 0);
}

#[test]
fn vim_keys_move_reset_menu_like_arrow_keys() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);

    // Reset has a fixed three-entry menu, so j/k must stay within 0..=2
    handle_reset_menu_key(&mut app, key(KeyCode::Char('j')));
    handle_reset_menu_key(&mut app, key(KeyCode::Char('j')));
    handle_reset_menu_key(&mut app, key(KeyCode::Char('j')));
    assert_eq!(app.reset_menu_index, 2);

    handle_reset_menu_key(&mut app, key(KeyCode::Char('k')));
    assert_eq!(app.reset_menu_index, 1);
}

#[test]
fn reset_menu_escape_and_enter_select_expected_destinations() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::ResetMenu;

    handle_reset_menu_key(&mut app, key(KeyCode::Esc));
    assert_eq!(app.screen, Screen::Welcome);

    app.screen = Screen::ResetMenu;
    app.reset_menu_index = 0;
    handle_reset_menu_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::Confirm(ActionMode::Reset));

    app.screen = Screen::ResetMenu;
    app.reset_menu_index = 1;
    handle_reset_menu_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::RestoreSelect);

    app.screen = Screen::ResetMenu;
    app.reset_menu_index = 2;
    handle_reset_menu_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::Welcome);
}

#[test]
fn vim_keys_move_restore_selection_only_when_backups_exist() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);

    // Empty restore lists should not underflow or invent a selection
    handle_restore_select_key(&mut app, key(KeyCode::Char('j')));
    assert_eq!(app.restore_menu_index, 0);

    app.restore_backups = vec!["first".into(), "second".into()];
    handle_restore_select_key(&mut app, key(KeyCode::Char('j')));
    assert_eq!(app.restore_menu_index, 1);

    handle_restore_select_key(&mut app, key(KeyCode::Char('k')));
    assert_eq!(app.restore_menu_index, 0);
}

#[test]
fn restore_selection_escape_and_enter_only_confirm_existing_backup() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::RestoreSelect;

    handle_restore_select_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::RestoreSelect);

    app.restore_backups = vec!["first".into(), "second".into()];
    app.restore_menu_index = 1;
    handle_restore_select_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::Confirm(ActionMode::Reset));

    app.screen = Screen::RestoreSelect;
    handle_restore_select_key(&mut app, key(KeyCode::Esc));
    assert_eq!(app.screen, Screen::ResetMenu);
}

#[test]
fn progress_screen_ignores_keys_while_running_and_returns_after_completion() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Uninstall);
    app.progress_state = ProgressState::Running;

    let action = handle_progress_key(&mut app, key(KeyCode::Char('q')));
    assert!(action.is_none());
    assert_eq!(app.screen, Screen::Progress(ActionMode::Uninstall));

    app.progress_state = ProgressState::Completed;
    app.progress_ready_at = None;
    handle_progress_key(&mut app, key(KeyCode::Enter));
    assert_eq!(app.screen, Screen::Welcome);
    assert_eq!(app.progress_state, ProgressState::Idle);
}

#[test]
fn progress_screen_quit_and_escape_work_after_action_finishes() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Install);
    app.progress_state = ProgressState::Failed;
    app.last_error = Some("failed".into());
    app.logs.push_back("stale log".into());
    app.progress_ready_at = None;

    let action = handle_progress_key(&mut app, key(KeyCode::Char('Q')));
    assert!(matches!(action, Some(ExitAction::None)));

    app.screen = Screen::Progress(ActionMode::Install);
    let action = handle_progress_key(&mut app, key(KeyCode::Esc));
    assert!(action.is_none());
    assert_eq!(app.screen, Screen::Welcome);
    assert_eq!(app.progress_state, ProgressState::Idle);
    assert!(app.last_error.is_none());
    assert!(app.logs.is_empty());
}

#[test]
fn recovery_required_progress_allows_only_quit() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Install);
    app.progress_state = ProgressState::RecoveryRequired;
    app.progress_ready_at = None;

    assert!(handle_progress_key(&mut app, key(KeyCode::Enter)).is_none());
    assert_eq!(app.screen, Screen::Progress(ActionMode::Install));
    assert!(handle_progress_key(&mut app, key(KeyCode::Esc)).is_none());
    assert_eq!(app.screen, Screen::Progress(ActionMode::Install));
    assert!(matches!(
        handle_progress_key(&mut app, key(KeyCode::Char('q'))),
        Some(ExitAction::None)
    ));
}

#[test]
fn progress_screen_respects_ready_delay_after_completion() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Reset);
    app.progress_state = ProgressState::Completed;
    app.progress_ready_at = Some(Instant::now() + Duration::from_mins(1));

    let action = handle_progress_key(&mut app, key(KeyCode::Enter));

    // The short delay prevents fast key repeats from skipping the completion state
    assert!(action.is_none());
    assert_eq!(app.screen, Screen::Progress(ActionMode::Reset));
    assert_eq!(app.progress_state, ProgressState::Completed);
}

#[test]
fn completed_install_progress_enters_build_accel_prompt() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Install);
    app.progress_state = ProgressState::Completed;
    app.progress_ready_at = None;

    handle_progress_key(&mut app, key(KeyCode::Enter));

    // Successful install should offer the optional build acceleration prompt before returning
    assert_eq!(app.screen, Screen::BuildAccel);
    assert!(app.build_accel.is_some());
}

#[test]
fn vim_keys_move_build_accel_menu_like_arrow_keys() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.build_accel = Some(BuildAccelState {
        detection: BuildAccelDetection {
            sccache_installed: true,
            mold_installed: false,
            config_status: BuildAccelConfigStatus::Missing,
        },
        outcome: None,
    });

    // Build acceleration uses dynamic menu length, so j/k must respect that mode
    handle_build_accel_key(&mut app, key(KeyCode::Char('j')));
    handle_build_accel_key(&mut app, key(KeyCode::Char('j')));
    assert_eq!(app.build_accel_menu_index, 1);

    handle_build_accel_key(&mut app, key(KeyCode::Char('k')));
    assert_eq!(app.build_accel_menu_index, 0);
}

#[test]
fn build_accel_escape_and_quit_have_distinct_outcomes() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::BuildAccel;
    app.progress_state = ProgressState::Completed;

    let quit = handle_build_accel_key(&mut app, key(KeyCode::Char('q')));
    assert!(matches!(quit, Some(ExitAction::None)));
    assert_eq!(app.screen, Screen::BuildAccel);

    handle_build_accel_key(&mut app, key(KeyCode::Esc));

    // Escape returns to the menu and clears stale progress, unlike q which exits
    assert_eq!(app.screen, Screen::Welcome);
    assert_eq!(app.progress_state, ProgressState::Idle);
}

#[test]
fn archive_install_skips_source_build_setup() {
    let _lock = crate::test_support::env::test_env_lock();
    let mut app = App::new(None);
    app.screen = Screen::Progress(ActionMode::Install);
    app.progress_state = ProgressState::Completed;
    app.checks.release_archive = true;

    handle_progress_key(&mut app, key(KeyCode::Enter));

    assert_eq!(app.screen, Screen::Welcome);
    assert!(app.build_accel.is_none());
}
