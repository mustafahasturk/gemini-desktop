use tauri::{LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, Size, WebviewWindow};
use crate::app_state::{AppState, UserSettings, WindowBounds, WindowMode};

pub struct WindowManager;

impl WindowManager {
    pub fn capture_bounds(window: &WebviewWindow) -> Option<WindowBounds> {
        let pos = window.outer_position().ok()?;
        let size = window.inner_size().ok()?;
        if size.width >= 320 && size.height >= 320 {
            Some(WindowBounds {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            })
        } else {
            None
        }
    }

    pub fn save_current_bounds(window: &WebviewWindow, mode: WindowMode, settings: &mut UserSettings) {
        if let Some(bounds) = Self::capture_bounds(window) {
            match mode {
                WindowMode::App => settings.app_bounds = Some(bounds),
                WindowMode::Mini => settings.mini_bounds = Some(bounds),
            }
        }
    }

    pub fn save_and_persist_bounds(app: &tauri::AppHandle, window: &WebviewWindow) {
        let state = app.state::<AppState>();
        let snapshot = {
            let mode = state.window_mode.lock().unwrap();
            let mut settings = state.settings.lock().unwrap();
            Self::save_current_bounds(window, *mode, &mut settings);
            settings.clone()
        };
        let _ = crate::commands::persist_settings(app, &snapshot);
    }

    pub fn save_bounds_and_hide(app: &tauri::AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
        Self::save_and_persist_bounds(app, window);
        window.hide()
    }

    pub fn apply_zoom(window: &WebviewWindow, zoom: f64) -> tauri::Result<f64> {
        let clamped = (zoom.clamp(0.5, 2.0) * 100.0).round() / 100.0;
        window.set_zoom(clamped)?;
        Ok(clamped)
    }

    pub fn apply_app_mode(window: &WebviewWindow, settings: &UserSettings) -> tauri::Result<()> {
        if let Some(ref b) = settings.app_bounds {
            if b.width >= 320 && b.height >= 320 {
                window.set_size(Size::Physical(PhysicalSize::new(b.width, b.height)))?;
                window.set_position(Position::Physical(PhysicalPosition::new(b.x, b.y)))?;
            } else {
                window.set_size(LogicalSize::new(1000.0, 650.0))?;
            }
        } else {
            window.set_size(LogicalSize::new(1000.0, 650.0))?;
        }
        window.set_always_on_top(settings.app_always_on_top)?;
        window.set_skip_taskbar(false)?;
        let _ = Self::apply_zoom(window, settings.zoom_level);
        window.show()?;
        window.set_focus()?;
        Ok(())
    }

    pub fn apply_mini_mode(window: &WebviewWindow, settings: &UserSettings) -> tauri::Result<()> {
        if let Some(ref b) = settings.mini_bounds {
            if b.width >= 320 && b.height >= 320 {
                window.set_size(Size::Physical(PhysicalSize::new(b.width, b.height)))?;
            } else {
                window.set_size(LogicalSize::new(450.0, 600.0))?;
            }
        } else {
            window.set_size(LogicalSize::new(450.0, 600.0))?;
        }

        let pos_str = settings.mini_position.as_str();
        if pos_str == "remember" {
            if let Some(ref b) = settings.mini_bounds {
                window.set_position(Position::Physical(PhysicalPosition::new(b.x, b.y)))?;
            } else {
                Self::position_mini_on_monitor(window, "bottom-right")?;
            }
        } else {
            Self::position_mini_on_monitor(window, pos_str)?;
        }

        window.set_always_on_top(settings.always_on_top)?;
        window.set_skip_taskbar(true)?;
        let _ = Self::apply_zoom(window, settings.zoom_level);
        window.show()?;
        window.set_focus()?;

        if settings.auto_focus_input {
            let _ = window.eval("window.__geminiDesktopFocusInput && window.__geminiDesktopFocusInput();");
        }
        Ok(())
    }

    fn position_mini_on_monitor(window: &WebviewWindow, position: &str) -> tauri::Result<()> {
        let monitor = window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| window.primary_monitor().ok().flatten());

        if let Some(mon) = monitor {
            let mon_pos = mon.position();
            let mon_size = mon.size();
            let win_size = window.outer_size().unwrap_or(PhysicalSize::new(450, 600));
            let margin = 24i32;

            let (x, y) = match position {
                "bottom-left" => (
                    mon_pos.x + margin,
                    mon_pos.y + mon_size.height as i32 - win_size.height as i32 - margin - 40,
                ),
                "top-right" => (
                    mon_pos.x + mon_size.width as i32 - win_size.width as i32 - margin,
                    mon_pos.y + margin,
                ),
                "top-left" => (
                    mon_pos.x + margin,
                    mon_pos.y + margin,
                ),
                "center" => (
                    mon_pos.x + (mon_size.width as i32 - win_size.width as i32) / 2,
                    mon_pos.y + (mon_size.height as i32 - win_size.height as i32) / 2,
                ),
                _ => (
                    mon_pos.x + mon_size.width as i32 - win_size.width as i32 - margin,
                    mon_pos.y + mon_size.height as i32 - win_size.height as i32 - margin - 40,
                ),
            };
            window.set_position(Position::Physical(PhysicalPosition::new(x, y)))?;
        }
        Ok(())
    }
}
