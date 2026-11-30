use serde::Serialize;
use std::str::FromStr;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tauri_plugin_store::StoreExt;
use tauri_plugin_updater::UpdaterExt;

use crate::app_state::{sanitize_profile_name, AppState, UserSettings, WindowMode};
use crate::window_manager::WindowManager;

#[derive(Debug, Serialize)]
pub struct UpdateCheckResult {
    pub status: String,
    pub version: Option<String>,
    pub message: String,
}

pub fn persist_settings(app: &AppHandle, settings: &UserSettings) -> Result<(), String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    let val = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    store.set("config", val);
    store.save().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn open_settings_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    } else {
        let _settings_window = WebviewWindowBuilder::new(
            &app,
            "settings",
            WebviewUrl::App("index.html".parse().unwrap()),
        )
        .title("Gemini - Settings")
        .inner_size(870.0, 620.0)
        .resizable(false)
        .decorations(true)
        .always_on_top(false)
        .background_color(tauri::window::Color(19, 19, 20, 255))
        .build()
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<UserSettings, String> {
    let settings = state.settings.lock().map_err(|_| "Settings locked")?;
    Ok(settings.clone())
}

fn replace_shortcut<F>(
    app: &AppHandle,
    old_str: &str,
    new_str: &str,
    register_fn: F,
) -> Result<(), String>
where
    F: Fn(&AppHandle, &str) -> tauri::Result<()>,
{
    let shortcut_plugin = app.global_shortcut();
    if let Ok(old_s) = Shortcut::from_str(old_str) {
        let _ = shortcut_plugin.unregister(old_s);
    }
    register_fn(app, new_str).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    new_settings: UserSettings,
) -> Result<(), String> {
    let old = {
        let settings = state.settings.lock().map_err(|_| "Settings locked")?;
        settings.clone()
    };

    if old.shortcut != new_settings.shortcut {
        let _ = replace_shortcut(&app, &old.shortcut, &new_settings.shortcut, crate::shortcuts::register_shortcut);
    }
    if old.toggle_shortcut != new_settings.toggle_shortcut {
        let _ = replace_shortcut(&app, &old.toggle_shortcut, &new_settings.toggle_shortcut, crate::shortcuts::register_mode_toggle_shortcut);
    }
    if old.settings_shortcut != new_settings.settings_shortcut {
        let _ = replace_shortcut(&app, &old.settings_shortcut, &new_settings.settings_shortcut, crate::shortcuts::register_settings_shortcut);
    }
    if old.new_chat_shortcut != new_settings.new_chat_shortcut {
        let _ = replace_shortcut(&app, &old.new_chat_shortcut, &new_settings.new_chat_shortcut, crate::shortcuts::register_new_chat_shortcut);
    }
    if old.ask_clipboard_shortcut != new_settings.ask_clipboard_shortcut {
        let _ = replace_shortcut(&app, &old.ask_clipboard_shortcut, &new_settings.ask_clipboard_shortcut, crate::shortcuts::register_ask_clipboard_shortcut);
    }
    if old.screenshot_shortcut != new_settings.screenshot_shortcut {
        let _ = replace_shortcut(&app, &old.screenshot_shortcut, &new_settings.screenshot_shortcut, crate::shortcuts::register_screenshot_shortcut);
    }
    if old.always_on_top_shortcut != new_settings.always_on_top_shortcut {
        let _ = replace_shortcut(&app, &old.always_on_top_shortcut, &new_settings.always_on_top_shortcut, crate::shortcuts::register_always_on_top_shortcut);
    }

    if let Some(w) = app.get_webview_window("main") {
        let mode = *state.window_mode.lock().unwrap();
        if mode == WindowMode::Mini && old.always_on_top != new_settings.always_on_top {
            let _ = w.set_always_on_top(new_settings.always_on_top);
        }
        if mode == WindowMode::App && old.app_always_on_top != new_settings.app_always_on_top {
            let _ = w.set_always_on_top(new_settings.app_always_on_top);
        }
        if (old.zoom_level - new_settings.zoom_level).abs() > f64::EPSILON {
            let _ = WindowManager::apply_zoom(&w, new_settings.zoom_level);
        }
    }

    let mut merged = new_settings.clone();
    if merged.app_bounds.is_none() {
        merged.app_bounds = old.app_bounds;
    }
    if merged.mini_bounds.is_none() {
        merged.mini_bounds = old.mini_bounds;
    }

    persist_settings(&app, &merged)?;

    {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        *settings = merged.clone();
    }

    if old.language != merged.language || old.profiles != merged.profiles || old.active_profile != merged.active_profile {
        let _ = crate::tray::update_tray_labels(&app, &merged.language);
    }

    Ok(())
}

#[tauri::command]
pub async fn update_shortcut(app: AppHandle, state: State<'_, AppState>, new_shortcut: String) -> Result<(), String> {
    let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
    let old_shortcut_str = settings.shortcut.clone();
    replace_shortcut(&app, &old_shortcut_str, &new_shortcut, crate::shortcuts::register_shortcut)?;
    settings.shortcut = new_shortcut;
    Ok(())
}

#[tauri::command]
pub async fn update_settings_hotkey_command(app: AppHandle, state: State<'_, AppState>, new_shortcut: String) -> Result<(), String> {
    let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
    let old_shortcut_str = settings.settings_shortcut.clone();
    replace_shortcut(&app, &old_shortcut_str, &new_shortcut, crate::shortcuts::register_settings_shortcut)?;
    settings.settings_shortcut = new_shortcut;
    Ok(())
}

#[tauri::command]
pub async fn update_toggle_shortcut(app: AppHandle, state: State<'_, AppState>, new_shortcut: String) -> Result<(), String> {
    let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
    let old_shortcut_str = settings.toggle_shortcut.clone();
    replace_shortcut(&app, &old_shortcut_str, &new_shortcut, crate::shortcuts::register_mode_toggle_shortcut)?;
    settings.toggle_shortcut = new_shortcut;
    Ok(())
}

#[tauri::command]
pub async fn update_new_chat_shortcut(app: AppHandle, state: State<'_, AppState>, new_shortcut: String) -> Result<(), String> {
    let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
    let old_shortcut_str = settings.new_chat_shortcut.clone();
    replace_shortcut(&app, &old_shortcut_str, &new_shortcut, crate::shortcuts::register_new_chat_shortcut)?;
    settings.new_chat_shortcut = new_shortcut;
    Ok(())
}

#[tauri::command]
pub async fn toggle_mini_mode(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Window not found")?;
    let snapshot = {
        let mut mode = state.window_mode.lock().map_err(|_| "Mutex error")?;
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;

        WindowManager::save_current_bounds(&window, *mode, &mut settings);

        match *mode {
            WindowMode::App => {
                WindowManager::apply_mini_mode(&window, &settings).map_err(|e| e.to_string())?;
                *mode = WindowMode::Mini;
            }
            WindowMode::Mini => {
                WindowManager::apply_app_mode(&window, &settings).map_err(|e| e.to_string())?;
                *mode = WindowMode::App;
            }
        }
        settings.clone()
    };
    let _ = persist_settings(&app, &snapshot);
    Ok(())
}

#[tauri::command]
pub async fn close_to_tray(app: AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Window not found")?;
    WindowManager::hide_to_tray(&window).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn close_settings_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.close();
    }
    Ok(())
}

#[tauri::command]
pub async fn exit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn adjust_zoom(app: AppHandle, state: State<'_, AppState>, delta: f64) -> Result<f64, String> {
    let window = app.get_webview_window("main").ok_or("Window not found")?;
    let (clamped, snapshot) = {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        let next = WindowManager::apply_zoom(&window, settings.zoom_level + delta).map_err(|e| e.to_string())?;
        settings.zoom_level = next;
        (next, settings.clone())
    };
    let _ = persist_settings(&app, &snapshot);
    Ok(clamped)
}

#[tauri::command]
pub async fn reset_zoom(app: AppHandle, state: State<'_, AppState>) -> Result<f64, String> {
    let window = app.get_webview_window("main").ok_or("Window not found")?;
    let (clamped, snapshot) = {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        let next = WindowManager::apply_zoom(&window, 1.0).map_err(|e| e.to_string())?;
        settings.zoom_level = next;
        (next, settings.clone())
    };
    let _ = persist_settings(&app, &snapshot);
    Ok(clamped)
}

#[tauri::command]
pub async fn hide_if_mini_esc(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (is_mini, esc_enabled) = {
        let mode = state.window_mode.lock().map_err(|_| "Mutex error")?;
        let settings = state.settings.lock().map_err(|_| "Settings locked")?;
        (*mode == WindowMode::Mini, settings.esc_to_hide_mini)
    };
    if is_mini && esc_enabled {
        if let Some(w) = app.get_webview_window("main") {
            let _ = WindowManager::hide_to_tray(&w);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn toggle_always_on_top_command(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    let (new_val, snapshot) = {
        let mode = *state.window_mode.lock().map_err(|_| "Mutex error")?;
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        let val = match mode {
            WindowMode::Mini => {
                settings.always_on_top = !settings.always_on_top;
                settings.always_on_top
            }
            WindowMode::App => {
                settings.app_always_on_top = !settings.app_always_on_top;
                settings.app_always_on_top
            }
        };
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_always_on_top(val);
        }
        (val, settings.clone())
    };
    let _ = persist_settings(&app, &snapshot);
    Ok(new_val)
}

#[tauri::command]
pub async fn reload_main_window(app: AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Window not found")?;
    window.eval("window.location.reload();").map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn switch_profile(app: AppHandle, state: State<'_, AppState>, profile: String) -> Result<UserSettings, String> {
    let clean = sanitize_profile_name(&profile);
    let snapshot = {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        if !settings.profiles.contains(&clean) {
            settings.profiles.push(clean.clone());
        }
        settings.active_profile = clean;
        settings.clone()
    };
    persist_settings(&app, &snapshot)?;

    if let Some(w) = app.get_webview_window("main") {
        let _ = w.close();
    }
    crate::create_main_window(&app).map_err(|e| e.to_string())?;
    let _ = crate::tray::update_tray_labels(&app, &snapshot.language);
    Ok(snapshot)
}

#[tauri::command]
pub async fn create_profile(app: AppHandle, state: State<'_, AppState>, profile: String) -> Result<UserSettings, String> {
    let clean = sanitize_profile_name(&profile);
    let snapshot = {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        if !settings.profiles.contains(&clean) {
            settings.profiles.push(clean);
        }
        settings.clone()
    };
    persist_settings(&app, &snapshot)?;
    let _ = crate::tray::update_tray_labels(&app, &snapshot.language);
    Ok(snapshot)
}

#[tauri::command]
pub async fn delete_profile(app: AppHandle, state: State<'_, AppState>, profile: String) -> Result<UserSettings, String> {
    let clean = sanitize_profile_name(&profile);
    if clean == "default" {
        return Err("Cannot delete default profile".to_string());
    }
    let (was_active, snapshot) = {
        let mut settings = state.settings.lock().map_err(|_| "Settings locked")?;
        settings.profiles.retain(|p| p != &clean);
        if settings.profiles.is_empty() {
            settings.profiles.push("default".to_string());
        }
        let was_active = settings.active_profile == clean;
        if was_active {
            settings.active_profile = "default".to_string();
        }
        (was_active, settings.clone())
    };
    persist_settings(&app, &snapshot)?;

    if was_active {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.close();
        }
        crate::create_main_window(&app).map_err(|e| e.to_string())?;
    }
    let _ = crate::tray::update_tray_labels(&app, &snapshot.language);
    Ok(snapshot)
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateCheckResult, String> {
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            return Ok(UpdateCheckResult {
                status: "unconfigured".to_string(),
                version: None,
                message: e.to_string(),
            });
        }
    };

    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateCheckResult {
            status: "available".to_string(),
            version: Some(update.version.clone()),
            message: format!("Update {} available", update.version),
        }),
        Ok(None) => Ok(UpdateCheckResult {
            status: "up_to_date".to_string(),
            version: None,
            message: "You are on the latest version".to_string(),
        }),
        Err(e) => {
            let msg = e.to_string();
            let status = if msg.to_lowercase().contains("pubkey") || msg.to_lowercase().contains("signature") {
                "unconfigured"
            } else {
                "error"
            };
            Ok(UpdateCheckResult {
                status: status.to_string(),
                version: None,
                message: msg,
            })
        }
    }
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    if let Some(update) = updater.check().await.map_err(|e| e.to_string())? {
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}
