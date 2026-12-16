use crate::error::{AviError, AviResult};
use crate::models::{
    BrowserTabInfo, DesktopWindowInfo, DisplayInfo, PermissionAuditStatus, ScreenInspection,
};
use crate::process::std_command;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Position, Size, WebviewWindow};

pub fn get_cursor_position() -> Option<(f64, f64)> {
    None
}

pub fn list_displays(app: &AppHandle) -> Vec<DisplayInfo> {
    let Ok(monitors) = app.available_monitors() else {
        return Vec::new();
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let scale = m.scale_factor();
            let pos = m.position().to_logical::<f64>(scale);
            let size = m.size().to_logical::<f64>(scale);
            let work = m.work_area();
            let wpos = work.position.to_logical::<f64>(scale);
            let wsize = work.size.to_logical::<f64>(scale);
            let (safe_top, safe_right, safe_bottom, safe_left, corner_radius) =
                super::compute_display_safe_metrics(
                    size.width,
                    size.height,
                    wpos.x - pos.x,
                    wpos.y - pos.y,
                    wsize.width,
                    wsize.height,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                );
            DisplayInfo {
                id: format!("display-{i}"),
                name: m
                    .name()
                    .cloned()
                    .unwrap_or_else(|| format!("Display {}", i + 1)),
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
                visible_x: wpos.x,
                visible_y: wpos.y,
                visible_width: wsize.width,
                visible_height: wsize.height,
                safe_top,
                safe_right,
                safe_bottom,
                safe_left,
                corner_radius,
                scale_factor: scale,
                is_primary: i == 0,
            }
        })
        .collect()
}

pub fn configure_orb_window(window: &WebviewWindow) {
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.set_always_on_top(true);
}

pub fn configure_canvas_window(window: &WebviewWindow, interactive: bool) {
    let _ = window.set_ignore_cursor_events(!interactive);
    let _ = window.set_always_on_top(true);
}

pub fn configure_surface_window(_window: &WebviewWindow) {}

pub fn configure_command_window(window: &WebviewWindow) {
    let _ = window.set_always_on_top(true);
}

pub fn set_window_click_through(window: &WebviewWindow, ignore: bool) {
    let _ = window.set_ignore_cursor_events(ignore);
}

pub fn position_window_top_left(window: &WebviewWindow, x: f64, y: f64) {
    let _ = window.set_position(Position::Logical(LogicalPosition::new(x, y)));
}

pub fn set_window_frame_top_left(window: &WebviewWindow, x: f64, y: f64, width: f64, height: f64) {
    let _ = window.set_position(Position::Logical(LogicalPosition::new(x, y)));
    let _ = window.set_size(Size::Logical(LogicalSize::new(width, height)));
}

pub fn list_windows() -> Vec<DesktopWindowInfo> {
    Vec::new()
}

pub fn check_permissions() -> PermissionAuditStatus {
    PermissionAuditStatus {
        screen_recording: true,
        accessibility: true,
        microphone: true,
        keychain_available: crate::secrets::SecretStore::is_available(),
        platform: "linux".to_string(),
    }
}

pub fn request_permission(_kind: &str) -> AviResult<bool> {
    Ok(true)
}

pub fn open_privacy_pane(_kind: &str) -> AviResult<()> {
    Ok(())
}

pub fn read_clipboard_text() -> AviResult<String> {
    for (bin, args) in [
        ("wl-paste", vec!["--no-newline"]),
        ("xclip", vec!["-selection", "clipboard", "-o"]),
        ("xsel", vec!["--clipboard", "--output"]),
    ] {
        if let Ok(out) = std_command(bin).args(&args).output() {
            if out.status.success() {
                return Ok(String::from_utf8_lossy(&out.stdout).to_string());
            }
        }
    }
    Err(AviError::NotFound(
        "Install wl-clipboard, xclip, or xsel to read clipboard".to_string(),
    ))
}

pub fn write_clipboard_text(text: &str) -> AviResult<()> {
    for (bin, args) in [
        ("wl-copy", vec![]),
        ("xclip", vec!["-selection", "clipboard"]),
        ("xsel", vec!["--clipboard", "--input"]),
    ] {
        if let Ok(mut child) = std_command(bin).args(&args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            if let Ok(st) = child.wait() {
                if st.success() {
                    return Ok(());
                }
            }
        }
    }
    Err(AviError::NotFound(
        "Install wl-clipboard, xclip, or xsel to copy to clipboard".to_string(),
    ))
}

pub fn capture_screen_png(_display: Option<&DisplayInfo>) -> AviResult<String> {
    let tmp = std::env::temp_dir().join(format!("avi-capture-{}.png", uuid::Uuid::new_v4()));
    let mut captured = false;
    for (bin, args) in [
        ("grim", vec![tmp.to_string_lossy().to_string()]),
        ("scrot", vec![tmp.to_string_lossy().to_string()]),
    ] {
        if let Ok(status) = std_command(bin).args(&args).status() {
            if status.success() && tmp.exists() {
                captured = true;
                break;
            }
        }
    }
    if !captured {
        let _ = std::fs::remove_file(&tmp);
        return Err(AviError::NotFound(
            "Install grim (Wayland) or scrot (X11) for screen capture".to_string(),
        ));
    }
    let bytes = std::fs::read(&tmp)?;
    let _ = std::fs::remove_file(&tmp);
    Ok(STANDARD.encode(bytes))
}

static SPEECH_CHILD: Mutex<Option<Child>> = Mutex::new(None);

pub fn speak_text(text: &str, rate: f64, voice: Option<&str>) -> AviResult<()> {
    stop_speaking();
    let natural = crate::voice::naturalize_for_speech(text);
    if natural.is_empty() {
        return Ok(());
    }
    let espeak_wpm = (162.0 * rate.clamp(0.5, 2.0)).round() as i32;
    let spd_rate = ((rate - 1.0) * 50.0).round().clamp(-100.0, 100.0) as i32;
    let clean_voice = voice.map(str::trim).filter(|s| !s.is_empty());

    if clean_voice.is_none() {
        if let Ok(child) = std_command("spd-say")
            .args(["-r", &spd_rate.to_string(), &natural])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Ok(mut guard) = SPEECH_CHILD.lock() {
                *guard = Some(child);
            }
            return Ok(());
        }
    }

    for bin in ["espeak-ng", "espeak"] {
        let mut cmd = std_command(bin);
        cmd.arg("-s").arg(espeak_wpm.to_string());
        if let Some(v) = clean_voice {
            cmd.arg("-v").arg(v);
        }
        if let Ok(child) = cmd
            .arg(&natural)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Ok(mut guard) = SPEECH_CHILD.lock() {
                *guard = Some(child);
            }
            return Ok(());
        }
    }
    Ok(())
}

pub fn stop_speaking() {
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn is_speaking() -> bool {
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        if let Some(child) = guard.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                return true;
            }
            *guard = None;
        }
    }
    false
}

pub fn list_voices(preferred_locale: &str) -> Vec<String> {
    for bin in ["espeak-ng", "espeak"] {
        if let Ok(out) = std_command(bin).arg("--voices").output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut entries = Vec::new();
                for line in text.lines().skip(1) {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 4 {
                        let lang = cols[1].trim();
                        let name = cols[3].trim();
                        if !name.is_empty() && !name.eq_ignore_ascii_case("VoiceName") {
                            entries.push((name.to_string(), lang.to_string(), 1));
                        }
                    }
                }
                if !entries.is_empty() {
                    return super::filter_and_sort_voices(entries, preferred_locale);
                }
            }
        }
    }
    Vec::new()
}

pub fn set_dock_visibility(_app: &AppHandle, _show: bool) {}

pub fn set_launch_at_login(enabled: bool) -> AviResult<()> {
    let Some(config_dir) = dirs::config_dir() else {
        return Ok(());
    };
    let desktop_path = config_dir.join("autostart").join("avi.desktop");
    if !enabled {
        if desktop_path.exists() {
            std::fs::remove_file(&desktop_path)?;
        }
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    if let Some(parent) = desktop_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=avi.\nExec={}\nX-GNOME-Autostart-enabled=true\n",
        exe.to_string_lossy()
    );
    std::fs::write(desktop_path, entry)?;
    Ok(())
}

pub fn transcribe_wav_native(_wav_path: &std::path::Path, _language: &str) -> AviResult<String> {
    Err(AviError::NotFound(
        "Native OS transcription not available on Linux; using configured API or CLI".to_string(),
    ))
}

pub fn move_mouse(x: f64, y: f64) -> AviResult<()> {
    let _ = std_command("xdotool")
        .args(["mousemove", &x.round().to_string(), &y.round().to_string()])
        .status();
    Ok(())
}

pub fn mouse_click(x: f64, y: f64, button: &str, clicks: u32) -> AviResult<bool> {
    let btn = if button.eq_ignore_ascii_case("right") {
        "3"
    } else {
        "1"
    };
    let status = std_command("xdotool")
        .args([
            "mousemove",
            &x.round().to_string(),
            &y.round().to_string(),
            "click",
            "--repeat",
            &clicks.clamp(1, 3).to_string(),
            btn,
        ])
        .status()?;
    Ok(status.success())
}

pub fn scroll_mouse(x: Option<f64>, y: Option<f64>, delta_y: i32) -> AviResult<bool> {
    if let (Some(px), Some(py)) = (x, y) {
        move_mouse(px, py)?;
    }
    let btn = if delta_y >= 0 { "4" } else { "5" };
    let count = delta_y.abs().clamp(1, 15).to_string();
    let status = std_command("xdotool")
        .args(["click", "--repeat", &count, btn])
        .status()?;
    Ok(status.success())
}

pub fn type_keyboard_text(text: &str) -> AviResult<bool> {
    let status = std_command("xdotool")
        .args(["type", "--clearmodifiers", text])
        .status()?;
    Ok(status.success())
}

pub fn detect_system_locale() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(raw) = std::env::var(key) {
            let first = raw.split(':').next().unwrap_or("").trim();
            let base = first
                .split('.')
                .next()
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("")
                .trim();
            if !base.is_empty()
                && !base.eq_ignore_ascii_case("C")
                && !base.eq_ignore_ascii_case("POSIX")
            {
                return Some(base.replace('_', "-"));
            }
        }
    }
    None
}

pub fn press_shortcut(key: &str, modifiers: &[String]) -> AviResult<bool> {
    let mut parts: Vec<String> = modifiers
        .iter()
        .filter_map(|m| match m.trim().to_ascii_lowercase().as_str() {
            "primary" | "ctrl" | "control" => Some("ctrl".to_string()),
            "alt" | "option" => Some("alt".to_string()),
            "shift" => Some("shift".to_string()),
            "cmd" | "command" | "meta" | "super" => Some("super".to_string()),
            _ => None,
        })
        .collect();
    let lower = key.trim().to_ascii_lowercase();
    let xkey = match lower.as_str() {
        "enter" | "return" => "Return",
        "tab" => "Tab",
        "escape" | "esc" => "Escape",
        "space" => "space",
        "backspace" => "BackSpace",
        "left" | "arrowleft" => "Left",
        "up" | "arrowup" => "Up",
        "right" | "arrowright" => "Right",
        "down" | "arrowdown" => "Down",
        other => other,
    };
    parts.push(xkey.to_string());
    let status = std_command("xdotool")
        .args(["key", &parts.join("+")])
        .status()?;
    Ok(status.success())
}

pub fn open_url(url: &str, _app_hint: Option<&str>) -> AviResult<()> {
    let status = std_command("xdg-open").arg(url).status()?;
    if !status.success() {
        return Err(AviError::Message(format!("Unable to open URL: {url}")));
    }
    Ok(())
}

pub fn focus_app(app_query: &str) -> AviResult<Option<DesktopWindowInfo>> {
    let _ = std_command("wmctrl").args(["-a", app_query]).status();
    Ok(None)
}

pub fn list_browser_tabs() -> Vec<BrowserTabInfo> {
    Vec::new()
}

pub fn activate_browser_tab(
    _query: Option<&str>,
    direction: Option<&str>,
    index: Option<u32>,
    app_query: Option<&str>,
) -> AviResult<Option<BrowserTabInfo>> {
    if let Some(aq) = app_query.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = focus_app(aq);
    }
    if let Some(idx) = index {
        if (1..=9).contains(&idx) {
            press_shortcut(&idx.to_string(), &["primary".to_string()])?;
        }
    } else if let Some(dir) = direction {
        if dir.eq_ignore_ascii_case("prev") || dir.eq_ignore_ascii_case("previous") {
            press_shortcut("tab", &["ctrl".to_string(), "shift".to_string()])?;
        } else {
            press_shortcut("tab", &["ctrl".to_string()])?;
        }
    }
    Ok(None)
}

pub fn inspect_screen(
    app: &AppHandle,
    _window_query: Option<&str>,
    include_image: bool,
) -> AviResult<ScreenInspection> {
    let _ = app;
    let img = if include_image {
        Some(capture_screen_png(None)?)
    } else {
        None
    };
    Ok(ScreenInspection {
        window: None,
        visible_text: Vec::new(),
        browser_tabs: Vec::new(),
        image_base64: img,
    })
}
