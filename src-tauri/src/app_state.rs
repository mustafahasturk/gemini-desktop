use std::sync::{atomic::AtomicBool, Mutex};
use std::time::Instant;
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowMode {
    Mini,
    App,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn default_shortcut() -> String { "Alt+Space".to_string() }
fn default_toggle_shortcut() -> String { "Alt+F".to_string() }
fn default_settings_shortcut() -> String { "Ctrl+.".to_string() }
fn default_new_chat_shortcut() -> String { "Alt+N".to_string() }
fn default_ask_clipboard_shortcut() -> String { "Alt+Q".to_string() }
fn default_screenshot_shortcut() -> String { "Alt+S".to_string() }
fn default_always_on_top_shortcut() -> String { "Alt+T".to_string() }
fn default_false() -> bool { false }
fn default_true() -> bool { true }
fn default_zoom() -> f64 { 1.0 }
fn default_mini_position() -> String { "bottom-right".to_string() }
fn default_empty_string() -> String { String::new() }
fn default_profile() -> String { "default".to_string() }
fn default_profiles() -> Vec<String> { vec!["default".to_string()] }
fn default_language() -> String {
    let sys_lang = sys_locale::get_locale().unwrap_or_else(|| String::from("en"));
    let short_lang = sys_lang.split('-').next().unwrap_or("en").to_string();
    let supported_langs = ["tr", "az", "en", "de", "es", "fr", "pt", "it", "zh", "ja", "ru", "ko", "ar", "hi", "id", "vi", "th", "nl", "sv", "pl", "uk"];
    if supported_langs.contains(&short_lang.as_str()) {
        short_lang
    } else {
        "en".to_string()
    }
}

pub fn sanitize_profile_name(name: &str) -> String {
    let sanitized: String = name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(32)
        .collect();
    if sanitized.is_empty() {
        "default".to_string()
    } else {
        sanitized
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserSettings {
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    #[serde(default = "default_toggle_shortcut")]
    pub toggle_shortcut: String,
    #[serde(default = "default_settings_shortcut")]
    pub settings_shortcut: String,
    #[serde(default = "default_new_chat_shortcut")]
    pub new_chat_shortcut: String,
    #[serde(default = "default_ask_clipboard_shortcut")]
    pub ask_clipboard_shortcut: String,
    #[serde(default = "default_screenshot_shortcut")]
    pub screenshot_shortcut: String,
    #[serde(default = "default_always_on_top_shortcut")]
    pub always_on_top_shortcut: String,
    #[serde(default = "default_false")]
    pub always_on_top: bool,
    #[serde(default = "default_false")]
    pub app_always_on_top: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_false")]
    pub start_at_startup: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_zoom")]
    pub zoom_level: f64,
    #[serde(default = "default_mini_position")]
    pub mini_position: String,
    #[serde(default = "default_true")]
    pub esc_to_hide_mini: bool,
    #[serde(default = "default_true")]
    pub auto_focus_input: bool,
    #[serde(default = "default_empty_string")]
    pub clipboard_prompt_prefix: String,
    #[serde(default = "default_profile")]
    pub active_profile: String,
    #[serde(default = "default_profiles")]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub app_bounds: Option<WindowBounds>,
    #[serde(default)]
    pub mini_bounds: Option<WindowBounds>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            shortcut: default_shortcut(),
            toggle_shortcut: default_toggle_shortcut(),
            settings_shortcut: default_settings_shortcut(),
            new_chat_shortcut: default_new_chat_shortcut(),
            ask_clipboard_shortcut: default_ask_clipboard_shortcut(),
            screenshot_shortcut: default_screenshot_shortcut(),
            always_on_top_shortcut: default_always_on_top_shortcut(),
            always_on_top: false,
            app_always_on_top: false,
            close_to_tray: true,
            start_at_startup: false,
            language: default_language(),
            zoom_level: default_zoom(),
            mini_position: default_mini_position(),
            esc_to_hide_mini: true,
            auto_focus_input: true,
            clipboard_prompt_prefix: String::new(),
            active_profile: default_profile(),
            profiles: default_profiles(),
            app_bounds: None,
            mini_bounds: None,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct UserSettingsPatch {
    pub shortcut: Option<String>,
    pub toggle_shortcut: Option<String>,
    pub settings_shortcut: Option<String>,
    pub new_chat_shortcut: Option<String>,
    pub ask_clipboard_shortcut: Option<String>,
    pub screenshot_shortcut: Option<String>,
    pub always_on_top_shortcut: Option<String>,
    pub always_on_top: Option<bool>,
    pub app_always_on_top: Option<bool>,
    pub close_to_tray: Option<bool>,
    pub start_at_startup: Option<bool>,
    pub language: Option<String>,
    pub zoom_level: Option<f64>,
    pub mini_position: Option<String>,
    pub esc_to_hide_mini: Option<bool>,
    pub auto_focus_input: Option<bool>,
    pub clipboard_prompt_prefix: Option<String>,
}

pub struct AppState {
    pub window_mode: Mutex<WindowMode>,
    pub last_shortcut_trigger: Mutex<Option<Instant>>,
    pub last_tray_trigger: Mutex<Option<Instant>>,
    pub settings: Mutex<UserSettings>,
    pub replacing_main_window: AtomicBool,
    pub screenshot_in_progress: AtomicBool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            window_mode: Mutex::new(WindowMode::App),
            last_shortcut_trigger: Mutex::new(None),
            last_tray_trigger: Mutex::new(None),
            settings: Mutex::new(UserSettings::default()),
            replacing_main_window: AtomicBool::new(false),
            screenshot_in_progress: AtomicBool::new(false),
        }
    }
}
