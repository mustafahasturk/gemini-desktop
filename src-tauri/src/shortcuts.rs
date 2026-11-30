use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use std::str::FromStr;
use std::time::{Duration, Instant};
use crate::app_state::{AppState, WindowMode};
use crate::window_manager::WindowManager;

pub fn setup_shortcuts(app: &AppHandle) -> tauri::Result<()> {
    let (
        hotkey_str,
        toggle_hotkey_str,
        settings_hotkey_str,
        new_chat_hotkey_str,
        ask_clipboard_str,
        screenshot_str,
        always_on_top_str,
    ) = {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().unwrap();
        (
            settings.shortcut.clone(),
            settings.toggle_shortcut.clone(),
            settings.settings_shortcut.clone(),
            settings.new_chat_shortcut.clone(),
            settings.ask_clipboard_shortcut.clone(),
            settings.screenshot_shortcut.clone(),
            settings.always_on_top_shortcut.clone(),
        )
    };

    register_shortcut(app, &hotkey_str)?;
    register_settings_shortcut(app, &settings_hotkey_str)?;
    register_mode_toggle_shortcut(app, &toggle_hotkey_str)?;
    register_new_chat_shortcut(app, &new_chat_hotkey_str)?;
    register_ask_clipboard_shortcut(app, &ask_clipboard_str)?;
    register_screenshot_shortcut(app, &screenshot_str)?;
    register_always_on_top_shortcut(app, &always_on_top_str)?;
    Ok(())
}

pub fn register_new_chat_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            crate::desktop_actions::trigger_new_chat(app);
        }
    });

    Ok(())
}

pub fn register_ask_clipboard_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            crate::desktop_actions::ask_clipboard(app);
        }
    });

    Ok(())
}

pub fn register_screenshot_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            crate::desktop_actions::screenshot_to_gemini(app);
        }
    });

    Ok(())
}

pub fn register_always_on_top_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::toggle_always_on_top_command(app_handle.clone(), app_handle.state()).await;
            });
        }
    });

    Ok(())
}

pub fn register_mode_toggle_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::toggle_mini_mode(app_handle.clone(), app_handle.state()).await;
            });
        }
    });
    Ok(())
}

pub fn register_settings_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::open_settings_window(app_handle).await;
            });
        }
    });

    Ok(())
}

pub fn register_shortcut(app: &AppHandle, hotkey_str: &str) -> tauri::Result<()> {
    if hotkey_str.trim().is_empty() {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(hotkey_str)
        .map_err(|e| tauri::Error::from(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

    let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let state = app.state::<AppState>();

            {
                let mut last_trigger = state.last_shortcut_trigger.lock().unwrap();
                if let Some(last) = *last_trigger {
                    if last.elapsed() < Duration::from_millis(300) {
                        return;
                    }
                }
                *last_trigger = Some(Instant::now());
            }

            if let Some(main) = app.get_webview_window("main") {
                let is_visible = main.is_visible().unwrap_or(false);
                let is_focused = main.is_focused().unwrap_or(false);
                let is_mini = *state.window_mode.lock().unwrap() == WindowMode::Mini;

                if is_visible && (is_focused || is_mini) {
                    let _ = WindowManager::save_bounds_and_hide(app, &main);
                } else {
                    let snapshot = {
                        let mut mode = state.window_mode.lock().unwrap();
                        let mut settings = state.settings.lock().unwrap();
                        WindowManager::save_current_bounds(&main, *mode, &mut settings);
                        let _ = WindowManager::apply_mini_mode(&main, &settings);
                        *mode = WindowMode::Mini;
                        settings.clone()
                    };
                    let _ = crate::commands::persist_settings(app, &snapshot);
                }
            }
        }
    });

    Ok(())
}
