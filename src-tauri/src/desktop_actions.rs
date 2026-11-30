use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};
use crate::app_state::{AppState, WindowMode};
use crate::window_manager::WindowManager;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

pub fn read_clipboard_text() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("powershell")
            .creation_flags(0x08000000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim_end_matches(&['\r', '\n'][..]).to_string())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).to_string())
        }
    }
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("pbpaste")
            .output()
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("wl-paste")
            .args(["--no-newline"])
            .output()
        {
            if out.status.success() {
                return Ok(String::from_utf8_lossy(&out.stdout).to_string());
            }
        }
        let xclip = std::process::Command::new("xclip")
            .args(["-o", "-selection", "clipboard"])
            .output()
            .map_err(|e| format!("Failed to read clipboard via wl-paste or xclip: {}", e))?;
        if xclip.status.success() {
            Ok(String::from_utf8_lossy(&xclip.stdout).to_string())
        } else {
            Err(format!(
                "Clipboard command failed: {}",
                String::from_utf8_lossy(&xclip.stderr)
            ))
        }
    }
}

#[allow(dead_code)]
fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(triple & 0x3F) as usize] as char } else { '=' });
    }
    out
}

pub fn capture_screenshot_base64() -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let ps_script = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point($bounds.X, $bounds.Y)
$form.Size = New-Object System.Drawing.Size($bounds.Width, $bounds.Height)
$form.TopMost = $true
$form.BackColor = [System.Drawing.Color]::Black
$form.Opacity = 0.25
$form.Cursor = [System.Windows.Forms.Cursors]::Cross
$script:start = $null
$script:end = $null
$script:rect = $null
$form.Add_KeyDown({
    if ($_.KeyCode -eq 'Escape') {
        $script:rect = $null
        $form.Close()
    }
})
$form.Add_MouseDown({
    if ($_.Button -eq 'Left') {
        $script:start = $_.Location
        $script:end = $_.Location
    }
})
$form.Add_MouseMove({
    if ($script:start -ne $null) {
        $script:end = $_.Location
        $form.Invalidate()
    }
})
$form.Add_Paint({
    if ($script:start -ne $null -and $script:end -ne $null) {
        $x = [Math]::Min($script:start.X, $script:end.X)
        $y = [Math]::Min($script:start.Y, $script:end.Y)
        $w = [Math]::Abs($script:start.X - $script:end.X)
        $h = [Math]::Abs($script:start.Y - $script:end.Y)
        $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::DeepSkyBlue, 2)
        $_.Graphics.DrawRectangle($pen, $x, $y, $w, $h)
        $pen.Dispose()
    }
})
$form.Add_MouseUp({
    if ($_.Button -eq 'Left' -and $script:start -ne $null) {
        $x = [Math]::Min($script:start.X, $_.X) + $bounds.X
        $y = [Math]::Min($script:start.Y, $_.Y) + $bounds.Y
        $w = [Math]::Abs($script:start.X - $_.X)
        $h = [Math]::Abs($script:start.Y - $_.Y)
        if ($w -ge 8 -and $h -ge 8) {
            $script:rect = New-Object System.Drawing.Rectangle($x, $y, $w, $h)
        }
        $form.Close()
    }
})
[void]$form.ShowDialog()
if ($script:rect -ne $null) {
    $bmp = New-Object System.Drawing.Bitmap($script:rect.Width, $script:rect.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($script:rect.Location, [System.Drawing.Point]::Empty, $script:rect.Size)
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    [Convert]::ToBase64String($ms.ToArray())
    $g.Dispose()
    $bmp.Dispose()
    $ms.Dispose()
}
"#;
        let output = std::process::Command::new("powershell")
            .creation_flags(0x08000000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                ps_script,
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if stdout.is_empty() {
            Ok(None)
        } else {
            Ok(Some(stdout))
        }
    }
    #[cfg(target_os = "macos")]
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!(
            "gemini_desktop_shot_{}_{}.png",
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_file(&tmp);
        let tmp_str = tmp.to_string_lossy().to_string();
        let status = std::process::Command::new("screencapture")
            .args(["-i", &tmp_str])
            .status()
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                e.to_string()
            })?;
        let res = if status.success() && tmp.exists() {
            let bytes = std::fs::read(&tmp).map_err(|e| e.to_string());
            bytes.map(|b| Some(encode_base64(&b)))
        } else {
            Ok(None)
        };
        let _ = std::fs::remove_file(&tmp);
        res
    }
    #[cfg(target_os = "linux")]
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!(
            "gemini_desktop_shot_{}_{}.png",
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_file(&tmp);
        let tmp_str = tmp.to_string_lossy().to_string();
        let ok = if let Ok(slurp) = std::process::Command::new("slurp").output() {
            if slurp.status.success() {
                let geom = String::from_utf8_lossy(&slurp.stdout).trim().to_string();
                std::process::Command::new("grim")
                    .args(["-g", &geom, &tmp_str])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            } else {
                false
            }
        } else {
            std::process::Command::new("gnome-screenshot")
                .args(["-a", "-f", &tmp_str])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        let res = if ok && tmp.exists() {
            let bytes = std::fs::read(&tmp).map_err(|e| e.to_string());
            bytes.map(|b| Some(encode_base64(&b)))
        } else {
            Ok(None)
        };
        let _ = std::fs::remove_file(&tmp);
        res
    }
}

pub fn trigger_new_chat(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.__geminiDesktopNewChat && window.__geminiDesktopNewChat();");
    }
}

pub fn ask_clipboard(app: &AppHandle) {
    let text = match read_clipboard_text() {
        Ok(t) if !t.trim().is_empty() => t,
        _ => return,
    };

    let state = app.state::<AppState>();
    let (prefix, snapshot) = {
        let mut mode = state.window_mode.lock().unwrap();
        let mut settings = state.settings.lock().unwrap();
        if let Some(w) = app.get_webview_window("main") {
            WindowManager::save_current_bounds(&w, *mode, &mut settings);
            let _ = WindowManager::apply_mini_mode(&w, &settings);
            *mode = WindowMode::Mini;
        }
        (settings.clipboard_prompt_prefix.clone(), settings.clone())
    };
    let _ = crate::commands::persist_settings(app, &snapshot);

    let full_text = if prefix.trim().is_empty() {
        text
    } else {
        format!("{}\n\n{}", prefix.trim(), text)
    };

    let app_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        if let Some(w) = app_handle.get_webview_window("main") {
            if let Ok(json_text) = serde_json::to_string(&full_text) {
                let js = format!(
                    "window.__geminiDesktopInsertText && window.__geminiDesktopInsertText({});",
                    json_text
                );
                let _ = w.eval(&js);
            }
        }
    });
}

struct ScreenshotInProgressGuard<'a>(&'a AppState);

impl<'a> Drop for ScreenshotInProgressGuard<'a> {
    fn drop(&mut self) {
        self.0.screenshot_in_progress.store(false, Ordering::SeqCst);
    }
}

pub fn screenshot_to_gemini(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state
        .screenshot_in_progress
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_handle = app.clone();
    std::thread::spawn(move || {
        let state_ref = app_handle.state::<AppState>();
        let _guard = ScreenshotInProgressGuard(&state_ref);

        if let Some(w) = app_handle.get_webview_window("main") {
            if w.is_visible().unwrap_or(false) {
                WindowManager::save_and_persist_bounds(&app_handle, &w);
                let _ = w.hide();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(150));

        let shot = capture_screenshot_base64().ok().flatten();

        {
            let mut mode = state_ref.window_mode.lock().unwrap();
            let settings = state_ref.settings.lock().unwrap();
            if let Some(w) = app_handle.get_webview_window("main") {
                let _ = WindowManager::apply_mini_mode(&w, &settings);
                *mode = WindowMode::Mini;
            }
        }

        if let Some(b64) = shot {
            std::thread::sleep(std::time::Duration::from_millis(120));
            if let Some(w) = app_handle.get_webview_window("main") {
                if let Ok(json_b64) = serde_json::to_string(&b64) {
                    let js = format!(
                        "window.__geminiDesktopPasteImage && window.__geminiDesktopPasteImage({});",
                        json_b64
                    );
                    let _ = w.eval(&js);
                }
            }
        }
    });
}
