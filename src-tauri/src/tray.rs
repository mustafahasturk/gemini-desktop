use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};
use crate::app_state::{AppState, WindowMode};
use crate::window_manager::WindowManager;

use std::time::{Duration, Instant};

const EN_LOCALE: &str = include_str!("../../src/i18n/locales/en.json");
const TR_LOCALE: &str = include_str!("../../src/i18n/locales/tr.json");

fn get_tray_text(app: &AppHandle, lang: &str, key: &str) -> String {
    use tauri::path::BaseDirectory;

    let lang_path = format!("{}.json", lang);
    let resource_path = app
        .path()
        .resolve(format!("../src/i18n/locales/{}", lang_path), BaseDirectory::Resource)
        .unwrap_or_default();

    let json_content = std::fs::read_to_string(&resource_path).unwrap_or_else(|_| {
        let fallback_path = app
            .path()
            .resolve("../src/i18n/locales/en.json", BaseDirectory::Resource)
            .unwrap_or_default();
        std::fs::read_to_string(fallback_path).unwrap_or_else(|_| {
            if lang == "tr" {
                TR_LOCALE.to_string()
            } else {
                EN_LOCALE.to_string()
            }
        })
    });

    let v: serde_json::Value = serde_json::from_str(&json_content).unwrap_or_default();
    if let Some(s) = v.get(key).and_then(|v| v.as_str()) {
        return s.to_string();
    }

    let embedded_fallback = if lang == "tr" { TR_LOCALE } else { EN_LOCALE };
    let v_fb: serde_json::Value = serde_json::from_str(embedded_fallback).unwrap_or_default();
    v_fb.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(key)
        .to_string()
}

fn build_tray_menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let (profiles, active_profile) = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        (s.profiles.clone(), s.active_profile.clone())
    };

    let show_app = MenuItem::with_id(app, "show_app", get_tray_text(app, lang, "tray_open"), true, None::<&str>)?;
    let new_chat = MenuItem::with_id(app, "new_chat", get_tray_text(app, lang, "tray_new_chat"), true, None::<&str>)?;
    let ask_clipboard = MenuItem::with_id(app, "ask_clipboard", get_tray_text(app, lang, "tray_ask_clipboard"), true, None::<&str>)?;
    let screenshot = MenuItem::with_id(app, "screenshot", get_tray_text(app, lang, "tray_screenshot"), true, None::<&str>)?;
    let reload = MenuItem::with_id(app, "reload", get_tray_text(app, lang, "tray_reload"), true, None::<&str>)?;
    let toggle_pin = MenuItem::with_id(app, "toggle_pin", get_tray_text(app, lang, "tray_always_on_top"), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", get_tray_text(app, lang, "tray_settings"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", get_tray_text(app, lang, "tray_quit"), true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    if profiles.len() > 1 {
        let mut profile_items: Vec<MenuItem<tauri::Wry>> = Vec::with_capacity(profiles.len());
        for p in &profiles {
            let label = if *p == active_profile {
                format!("✓ {}", p)
            } else {
                p.clone()
            };
            profile_items.push(MenuItem::with_id(app, format!("profile:{}", p), label, true, None::<&str>)?);
        }
        let item_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = profile_items
            .iter()
            .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
            .collect();
        let profile_submenu = Submenu::with_items(app, get_tray_text(app, lang, "tray_profiles"), true, &item_refs)?;

        Menu::with_items(
            app,
            &[
                &show_app,
                &new_chat,
                &ask_clipboard,
                &screenshot,
                &sep1,
                &reload,
                &toggle_pin,
                &profile_submenu,
                &sep2,
                &settings,
                &quit,
            ],
        )
    } else {
        Menu::with_items(
            app,
            &[
                &show_app,
                &new_chat,
                &ask_clipboard,
                &screenshot,
                &sep1,
                &reload,
                &toggle_pin,
                &sep2,
                &settings,
                &quit,
            ],
        )
    }
}

pub fn update_tray_labels(app: &AppHandle, lang: &str) -> tauri::Result<()> {
    let menu = build_tray_menu(app, lang)?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_menu(Some(menu));
    }
    Ok(())
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let lang = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        s.language.clone()
    };

    let menu = build_tray_menu(app, &lang)?;

    let _ = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .icon(app.default_window_icon().unwrap().clone())
        .on_menu_event(move |app, event| {
            let id = event.id.as_ref();
            if let Some(profile_name) = id.strip_prefix("profile:") {
                let handle = app.clone();
                let profile = profile_name.to_string();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::commands::switch_profile(handle.clone(), handle.state(), profile).await;
                });
                return;
            }

            match id {
                "show_app" => {
                    let snapshot = {
                        let state = app.state::<AppState>();
                        let mut mode = state.window_mode.lock().unwrap();
                        let mut settings = state.settings.lock().unwrap();
                        if let Some(w) = app.get_webview_window("main") {
                            WindowManager::save_current_bounds(&w, *mode, &mut settings);
                            let _ = WindowManager::apply_app_mode(&w, &settings);
                            *mode = WindowMode::App;
                        }
                        settings.clone()
                    };
                    let _ = crate::commands::persist_settings(app, &snapshot);
                }
                "new_chat" => {
                    crate::desktop_actions::trigger_new_chat(app);
                }
                "ask_clipboard" => {
                    crate::desktop_actions::ask_clipboard(app);
                }
                "screenshot" => {
                    crate::desktop_actions::screenshot_to_gemini(app);
                }
                "reload" => {
                    if let Some(w) = app.get_webview_window("main") {
                        let _ = w.eval("window.location.reload();");
                    }
                }
                "toggle_pin" => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::commands::toggle_always_on_top_command(handle.clone(), handle.state()).await;
                    });
                }
                "settings" => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::commands::open_settings_window(handle).await;
                    });
                }
                "quit" => {
                    if let Some(w) = app.get_webview_window("main") {
                        WindowManager::save_and_persist_bounds(app, &w);
                    }
                    app.exit(0);
                }
                _ => (),
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button, .. } = event {
                if button == tauri::tray::MouseButton::Left {
                    let app = tray.app_handle();
                    let app_state = app.state::<AppState>();

                    {
                        let mut last_trigger = app_state.last_tray_trigger.lock().unwrap();
                        if let Some(last) = *last_trigger {
                            if last.elapsed() < Duration::from_millis(500) {
                                return;
                            }
                        }
                        *last_trigger = Some(Instant::now());
                    }

                    if let Some(w) = app.get_webview_window("main") {
                        let is_visible = w.is_visible().unwrap_or(false);

                        if is_visible {
                            let _ = WindowManager::save_bounds_and_hide(app, &w);
                        } else {
                            let mut mode = app_state.window_mode.lock().unwrap();
                            let settings = app_state.settings.lock().unwrap();
                            let _ = WindowManager::apply_mini_mode(&w, &settings);
                            *mode = WindowMode::Mini;
                        }
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}
