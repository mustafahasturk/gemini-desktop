mod app_state;
mod commands;
mod desktop_actions;
mod shortcuts;
mod tray;
mod webview_scripts;
mod window_manager;

use app_state::{sanitize_profile_name, AppState, UserSettings, WindowMode};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_store::StoreExt;
use window_manager::WindowManager;

pub fn create_main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let (active_profile, settings_snapshot) = {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().unwrap();
        (sanitize_profile_name(&settings.active_profile), settings.clone())
    };

    let user_agent = if cfg!(target_os = "windows") {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    } else if cfg!(target_os = "macos") {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    } else {
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    };

    let handle_nav = app.clone();
    let mut builder = WebviewWindowBuilder::new(
        app,
        "main",
        WebviewUrl::External("https://gemini.google.com".parse().unwrap()),
    )
    .title("Gemini")
    .inner_size(1000.0, 650.0)
    .decorations(true)
    .resizable(true)
    .always_on_top(false)
    .user_agent(user_agent)
    .initialization_script(webview_scripts::INIT_SCRIPT)
    .on_navigation(move |url: &tauri::Url| {
        let scheme = url.scheme();
        if scheme == "about" || scheme == "data" || scheme == "blob" || scheme == "javascript" {
            return true;
        }
        let host = url.host_str().unwrap_or("");
        let path = url.path();
        if host == "gemini.google.com"
            || host == "bard.google.com"
            || host == "accounts.google.com"
            || host == "myaccount.google.com"
            || host == "consent.google.com"
            || host == "ogs.google.com"
            || host == "accounts.youtube.com"
            || host == "gds.google.com"
            || host == "passkeys.google.com"
            || host == "tauri.localhost"
            || (host == "www.google.com"
                && (path.starts_with("/recaptcha")
                    || path.starts_with("/sorry")
                    || path.starts_with("/accounts")))
        {
            true
        } else {
            use tauri_plugin_opener::OpenerExt;
            let _ = handle_nav.opener().open_url(url.as_str(), None::<&str>);
            false
        }
    });

    if active_profile != "default" {
        if let Ok(data_dir) = app.path().app_data_dir() {
            let profile_dir = data_dir.join("profiles").join(&active_profile);
            let _ = std::fs::create_dir_all(&profile_dir);
            builder = builder.data_directory(profile_dir);
        }
    }

    let window = builder.build()?;

    let mode = {
        let state = app.state::<AppState>();
        let m = *state.window_mode.lock().unwrap();
        m
    };
    match mode {
        WindowMode::App => {
            let _ = WindowManager::apply_app_mode(&window, &settings_snapshot);
        }
        WindowMode::Mini => {
            let _ = WindowManager::apply_mini_mode(&window, &settings_snapshot);
        }
    }
    let _ = WindowManager::apply_zoom(&window, settings_snapshot.zoom_level);

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let (close_to_tray, settings_to_save) = {
                let state = handle.state::<AppState>();
                let mode = *state.window_mode.lock().unwrap();
                let mut settings = state.settings.lock().unwrap();
                if let Some(w) = handle.get_webview_window("main") {
                    WindowManager::save_current_bounds(&w, mode, &mut settings);
                }
                (settings.close_to_tray, settings.clone())
            };
            let _ = commands::persist_settings(&handle, &settings_to_save);

            if close_to_tray {
                if let Some(w) = handle.get_webview_window("main") {
                    let _ = w.hide();
                }
                api.prevent_close();
            }
        }
    });

    Ok(window)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    {
        let required_flags = "--disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding";
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        if !existing.contains("--disable-background-timer-throttling") {
            let updated = if existing.trim().is_empty() {
                required_flags.to_string()
            } else {
                format!("{} {}", existing.trim(), required_flags)
            };
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", updated);
        }
    }

    #[cfg(target_os = "linux")]
    {
        // Disable DMABUF renderer on Linux to prevent white screen issues caused by GPU driver incompatibilities.
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::toggle_mini_mode,
            commands::close_to_tray,
            commands::exit_app,
            commands::get_settings,
            commands::update_settings,
            commands::update_shortcut,
            commands::update_toggle_shortcut,
            commands::update_settings_hotkey_command,
            commands::update_new_chat_shortcut,
            commands::open_settings_window,
            commands::close_settings_window,
            commands::adjust_zoom,
            commands::reset_zoom,
            commands::hide_if_mini_esc,
            commands::toggle_always_on_top_command,
            commands::reload_main_window,
            commands::switch_profile,
            commands::create_profile,
            commands::delete_profile,
            commands::check_for_updates,
            commands::install_update
        ])
        .setup(|app| {
            let app_handle = app.handle().clone();

            {
                let state = app_handle.state::<AppState>();
                let mut settings_lock = state.settings.lock().unwrap();

                if let Ok(store) = app_handle.store("settings.json") {
                    if let Some(val) = store.get("config") {
                        if let Ok(s) = serde_json::from_value::<UserSettings>(val) {
                            *settings_lock = s;
                        }
                    }
                }
            }

            create_main_window(&app_handle)?;
            tray::setup_tray(&app_handle)?;
            shortcuts::setup_shortcuts(&app_handle)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
