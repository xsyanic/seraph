// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use super::*;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn offline_account_can_be_added_without_a_microsoft_account() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::None,
    };

    assert!(handle_key(&key(KeyCode::Char('a')), &mut state));
    assert!(matches!(state.add_mode, AddMode::ChooseType));

    assert!(handle_key(&key(KeyCode::Char('o')), &mut state));
    assert!(matches!(state.add_mode, AddMode::OfflineNameInput(_)));
    for character in "Steve".chars() {
        assert!(handle_key(&key(KeyCode::Char(character)), &mut state));
    }
    assert!(handle_key(&key(KeyCode::Enter), &mut state));
    assert!(matches!(state.add_mode, AddMode::None));
    assert_eq!(state.store.accounts.len(), 1);
    assert_eq!(state.store.accounts[0].account_type, AccountType::Offline);
}

#[test]
fn a_cancelled_login_cannot_publish_the_next_attempts_device_code() {
    let temp = tempfile::tempdir().unwrap();
    let first = auth::MicrosoftAuth::default();
    let stale_display = first.device_code.clone();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::DeviceCodeWaiting {
            info: DeviceCodeInfo {
                user_code: String::new(),
                verification_uri: String::new(),
            },
            pending: first,
        },
    };
    handle_key(&key(KeyCode::Esc), &mut state);
    let second = auth::MicrosoftAuth::default();
    *second.device_code.lock().unwrap() = Some(DeviceCodeInfo {
        user_code: "current".to_owned(),
        verification_uri: "current-uri".to_owned(),
    });
    state.add_mode = AddMode::DeviceCodeWaiting {
        info: DeviceCodeInfo {
            user_code: String::new(),
            verification_uri: String::new(),
        },
        pending: second,
    };
    *stale_display.lock().unwrap() = Some(DeviceCodeInfo {
        user_code: "stale".to_owned(),
        verification_uri: "stale-uri".to_owned(),
    });
    drain_device_code(&mut state);
    let AddMode::DeviceCodeWaiting { info, .. } = &state.add_mode else {
        panic!("login must still be pending")
    };
    assert_eq!(info.user_code, "current");
}

#[test]
fn account_type_popup_uses_the_theme_surface() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::ChooseType,
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();

    terminal
        .draw(|frame| render(frame, frame.area(), FocusedArea::Account, &mut state))
        .unwrap();

    assert_eq!(
        terminal.backend().buffer().cell((11, 3)).unwrap().bg,
        THEME.as_ref().surface()
    );
}

#[test]
fn device_code_popup_shows_browser_and_cancel_keybinds() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::DeviceCodeWaiting {
            info: DeviceCodeInfo {
                user_code: "ABCD".to_owned(),
                verification_uri: "https://example.com/device".to_owned(),
            },
            pending: auth::MicrosoftAuth::default(),
        },
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();

    terminal
        .draw(|frame| render(frame, frame.area(), FocusedArea::Account, &mut state))
        .unwrap();
    let screen = terminal.backend().to_string();

    assert!(screen.contains("b"));
    assert!(screen.contains("open in browser"));
    assert!(screen.contains("Esc"));
    assert!(screen.contains("cancel"));
}

#[test]
fn invalid_offline_username_prompts_before_adding() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::OfflineNameInput("bad name!".to_owned()),
    };

    assert!(handle_key(&key(KeyCode::Enter), &mut state));
    assert!(matches!(
        &state.add_mode,
        AddMode::ConfirmInvalidOfflineName(name) if name == "bad name!"
    ));
    assert!(state.store.accounts.is_empty());

    let mut terminal = Terminal::new(TestBackend::new(60, 14)).unwrap();
    terminal
        .draw(|frame| render(frame, frame.area(), FocusedArea::Account, &mut state))
        .unwrap();
    let screen = terminal.backend().to_string();
    assert!(screen.contains("invalid"));
    assert!(screen.contains("servers"));
    assert!(screen.contains("continue"));
    assert!(screen.contains("edit"));

    // Declining returns to editing without adding the account.
    assert!(handle_key(&key(KeyCode::Esc), &mut state));
    assert!(matches!(
        &state.add_mode,
        AddMode::OfflineNameInput(name) if name == "bad name!"
    ));
    assert!(state.store.accounts.is_empty());

    // Confirming adds the account anyway.
    assert!(handle_key(&key(KeyCode::Enter), &mut state));
    assert!(handle_key(&key(KeyCode::Enter), &mut state));
    assert!(matches!(state.add_mode, AddMode::None));
    assert_eq!(state.store.accounts.len(), 1);
    assert_eq!(state.store.accounts[0].username, "bad name!");
}

#[test]
fn minecraft_username_validation_checks_length_and_characters() {
    assert!(auth::is_valid_minecraft_username("Steve"));
    assert!(auth::is_valid_minecraft_username("abc"));
    assert!(auth::is_valid_minecraft_username("A_b1234567890123"));
    assert!(!auth::is_valid_minecraft_username("ab"));
    assert!(!auth::is_valid_minecraft_username("A_b12345678901234"));
    assert!(!auth::is_valid_minecraft_username("bad name"));
    assert!(!auth::is_valid_minecraft_username("steve!"));
}

#[test]
fn elyby_account_menu_lookup_and_not_found_popup() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AccountState {
        store: AccountStore::empty_for_test(temp.path().join("accounts.json")),
        list_state: Default::default(),
        add_mode: AddMode::ChooseType,
    };

    let mut terminal = Terminal::new(TestBackend::new(60, 14)).unwrap();
    terminal
        .draw(|frame| render(frame, frame.area(), FocusedArea::Account, &mut state))
        .unwrap();
    assert!(
        terminal
            .backend()
            .to_string()
            .contains("Ely.by Account (Skins Only)")
    );

    assert!(handle_key(&key(KeyCode::Char('e')), &mut state));
    assert!(matches!(state.add_mode, AddMode::ElyByNameInput(_)));

    // Simulate a successful Ely.by lookup result.
    let result = std::sync::Arc::new(std::sync::Mutex::new(Some(Ok(auth::Account {
        uuid: "70bceb62-a2aa-41c3-bfac-7b30b4bddb52".to_owned(),
        username: "PrathviKushwaha".to_owned(),
        account_type: AccountType::ElyBy,
        active: false,
        refresh_token: None,
        cached_mc_token: None,
        cached_mc_token_expires_at: None,
    }))));
    state.add_mode = AddMode::ElyByLookingUp {
        username: "PrathviKushwaha".to_owned(),
        result,
    };
    state.drain_auth_result();
    assert!(matches!(state.add_mode, AddMode::None));
    assert_eq!(state.store.accounts.len(), 1);
    assert_eq!(
        state.store.accounts[0].uuid,
        "70bceb62-a2aa-41c3-bfac-7b30b4bddb52"
    );
    assert_eq!(state.store.accounts[0].username, "PrathviKushwaha");
    assert_eq!(state.store.accounts[0].account_type, AccountType::ElyBy);

    // Simulate a not-found lookup result.
    let result = std::sync::Arc::new(std::sync::Mutex::new(Some(Err(ElyByError::NotFound(
        "MissingUser".to_owned(),
    )))));
    state.add_mode = AddMode::ElyByLookingUp {
        username: "MissingUser".to_owned(),
        result,
    };
    state.drain_auth_result();
    assert!(matches!(
        &state.add_mode,
        AddMode::ElyByNotFound { username } if username == "MissingUser"
    ));

    terminal
        .draw(|frame| render(frame, frame.area(), FocusedArea::Account, &mut state))
        .unwrap();
    let screen = terminal.backend().to_string();
    assert!(screen.contains("not found"));
    assert!(screen.contains("ely.by"));
    assert!(screen.contains("open in browser"));

    assert!(handle_key(&key(KeyCode::Esc), &mut state));
    assert!(matches!(
        &state.add_mode,
        AddMode::ElyByNameInput(name) if name == "MissingUser"
    ));
}
