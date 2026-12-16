use crate::error::{AviError, AviResult};
use crate::models::{
    BrowserTabInfo, DesktopWindowInfo, DisplayInfo, PermissionAuditStatus, ScreenInspection,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use tauri::{
    window::{Effect, EffectsBuilder},
    AppHandle, LogicalPosition, LogicalSize, Position, Size, WebviewWindow,
};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, SetCursorPos, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE,
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TRANSPARENT,
};

pub fn get_cursor_position() -> Option<(f64, f64)> {
    let mut pt = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut pt) };
    if ok != 0 {
        Some((pt.x as f64, pt.y as f64))
    } else {
        None
    }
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
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            let raw = hwnd.0 as _;
            let style = GetWindowLongPtrW(raw, GWL_EXSTYLE);
            SetWindowLongPtrW(
                raw,
                GWL_EXSTYLE,
                style | (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE) as isize,
            );
            SetWindowPos(
                raw,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

pub fn configure_canvas_window(window: &WebviewWindow, interactive: bool) {
    let _ = window.set_ignore_cursor_events(!interactive);
    let _ = window.set_always_on_top(true);
}

pub fn configure_surface_window(window: &WebviewWindow) {
    let _ = window.set_effects(
        EffectsBuilder::new()
            .effects([Effect::Mica, Effect::Acrylic])
            .build(),
    );
}

pub fn configure_command_window(window: &WebviewWindow) {
    configure_surface_window(window);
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

fn powershell_utf8(script: &str) -> std::process::Command {
    let wrapped = format!(
        "$utf8 = New-Object System.Text.UTF8Encoding($false); \
         $OutputEncoding = $utf8; \
         try {{ [Console]::InputEncoding = $utf8 }} catch {{}}; \
         try {{ [Console]::OutputEncoding = $utf8 }} catch {{}}; \
         {script}"
    );
    let mut cmd = crate::process::std_command("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &wrapped]);
    cmd
}

pub fn list_windows() -> Vec<DesktopWindowInfo> {
    let script = r#"
Add-Type @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public struct AviRect { public int Left; public int Top; public int Right; public int Bottom; }
public class AviWinEnum {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern int GetWindowTextLengthW(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out AviRect lpRect);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    public static List<object> Collect() {
        var list = new List<object>();
        EnumWindows((hWnd, lParam) => {
            if (!IsWindowVisible(hWnd) && !IsIconic(hWnd)) return true;
            int len = GetWindowTextLengthW(hWnd);
            if (len <= 0) return true;
            var sb = new StringBuilder(len + 1);
            GetWindowTextW(hWnd, sb, sb.Capacity);
            string title = sb.ToString().Trim();
            if (string.IsNullOrEmpty(title)) return true;
            AviRect r;
            if (!GetWindowRect(hWnd, out r)) return true;
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            string owner = "";
            try { owner = Process.GetProcessById((int)pid).ProcessName; } catch {}
            list.Add(new {
                windowId = (uint)((ulong)hWnd & 0xFFFFFFFFUL),
                ownerName = owner,
                title = title,
                x = (double)r.Left,
                y = (double)r.Top,
                width = (double)Math.Max(0, r.Right - r.Left),
                height = (double)Math.Max(0, r.Bottom - r.Top),
                layer = 0
            });
            return true;
        }, IntPtr.Zero);
        return list;
    }
}
"@
[AviWinEnum]::Collect() | ConvertTo-Json -Compress
"#;
    let Ok(out) = powershell_utf8(script).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw = crate::process::decode_utf8_output(&out.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(list) = serde_json::from_str::<Vec<DesktopWindowInfo>>(trimmed) {
        return list;
    }
    if let Ok(single) = serde_json::from_str::<DesktopWindowInfo>(trimmed) {
        return vec![single];
    }
    Vec::new()
}

pub fn check_permissions() -> PermissionAuditStatus {
    PermissionAuditStatus {
        screen_recording: true,
        accessibility: true,
        microphone: true,
        keychain_available: crate::secrets::SecretStore::is_available(),
        platform: "windows".to_string(),
    }
}

pub fn request_permission(_kind: &str) -> AviResult<bool> {
    Ok(true)
}

pub fn open_privacy_pane(_kind: &str) -> AviResult<()> {
    Ok(())
}

pub fn read_clipboard_text() -> AviResult<String> {
    let out = powershell_utf8("Get-Clipboard -Raw").output()?;
    Ok(crate::process::decode_utf8_output(&out.stdout)
        .trim_end()
        .to_string())
}

pub fn write_clipboard_text(text: &str) -> AviResult<()> {
    let mut child =
        powershell_utf8("$input = [Console]::In.ReadToEnd(); Set-Clipboard -Value $input")
            .stdin(Stdio::piped())
            .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin.write_all(text.as_bytes())?;
    }
    let _ = child.wait()?;
    Ok(())
}

pub fn capture_screen_png(display: Option<&DisplayInfo>) -> AviResult<String> {
    let tmp = std::env::temp_dir().join(format!("avi-capture-{}.png", uuid::Uuid::new_v4()));
    let bounds_expr = match display {
        Some(d) => {
            let scale = d.scale_factor.max(1.0);
            let px = (d.x * scale).round() as i32;
            let py = (d.y * scale).round() as i32;
            let pw = (d.width * scale).round().max(1.0) as i32;
            let ph = (d.height * scale).round().max(1.0) as i32;
            format!("New-Object System.Drawing.Rectangle({px},{py},{pw},{ph})")
        }
        None => "[System.Windows.Forms.Screen]::PrimaryScreen.Bounds".to_string(),
    };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $b={bounds_expr}; \
         $bmp=New-Object System.Drawing.Bitmap($b.Width,$b.Height); \
         $g=[System.Drawing.Graphics]::FromImage($bmp); \
         $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); \
         $bmp.Save('{}',[System.Drawing.Imaging.ImageFormat]::Png);",
        tmp.to_string_lossy().replace('\'', "''")
    );
    let status = powershell_utf8(&script).status()?;
    if !status.success() || !tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
        return Err(AviError::Message("Screen capture failed".to_string()));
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
    let sapi_rate = ((rate - 1.0) * 5.0).round().clamp(-10.0, 10.0) as i32;
    let escaped_text = natural.replace('\'', "''");
    let voice_stmt = match voice.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => {
            let escaped_voice = v.replace('\'', "''");
            format!("try {{ $s.SelectVoice('{escaped_voice}') }} catch {{}}; ")
        }
        None => String::new(),
    };
    let script = format!(
        "Add-Type -AssemblyName System.Speech; \
         $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         {voice_stmt}$s.Rate={sapi_rate}; $s.Speak('{escaped_text}');"
    );
    let child = crate::process::std_command("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        *guard = Some(child);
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
    let script = "Add-Type -AssemblyName System.Speech; \
        (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | \
        Where-Object { $_.Enabled } | \
        ForEach-Object { $_.VoiceInfo.Name + \"`t\" + $_.VoiceInfo.Culture.Name }";
    let Ok(out) = powershell_utf8(script).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = crate::process::decode_utf8_output(&out.stdout);
    let mut entries = Vec::new();
    for line in text.lines() {
        if let Some((name, culture)) = line.split_once('\t') {
            entries.push((name.trim().to_string(), culture.trim().to_string(), 1));
        }
    }
    super::filter_and_sort_voices(entries, preferred_locale)
}

pub fn set_dock_visibility(_app: &AppHandle, _show: bool) {}

pub fn set_launch_at_login(enabled: bool) -> AviResult<()> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let exe = std::env::current_exe()?;
        let _ = crate::process::std_command("reg")
            .args([
                "add",
                key,
                "/v",
                "avi",
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\"", exe.to_string_lossy()),
                "/f",
            ])
            .status();
    } else {
        let _ = crate::process::std_command("reg")
            .args(["delete", key, "/v", "avi", "/f"])
            .status();
    }
    Ok(())
}

pub fn transcribe_wav_native(_wav_path: &std::path::Path, _language: &str) -> AviResult<String> {
    Err(AviError::NotFound(
        "Native OS transcription not available on Windows; using configured API or CLI".to_string(),
    ))
}

pub fn move_mouse(x: f64, y: f64) -> AviResult<()> {
    unsafe {
        SetCursorPos(x.round() as i32, y.round() as i32);
    }
    Ok(())
}

pub fn mouse_click(x: f64, y: f64, button: &str, clicks: u32) -> AviResult<bool> {
    move_mouse(x, y)?;
    let (down_flag, up_flag) = if button.eq_ignore_ascii_case("right") {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    for _ in 0..clicks.clamp(1, 3) {
        let inputs = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: down_flag,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: up_flag,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }
    Ok(true)
}

pub fn scroll_mouse(x: Option<f64>, y: Option<f64>, delta_y: i32) -> AviResult<bool> {
    if let (Some(px), Some(py)) = (x, y) {
        move_mouse(px, py)?;
    }
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: (delta_y * 120) as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
    Ok(true)
}

pub fn type_keyboard_text(text: &str) -> AviResult<bool> {
    let mut inputs = Vec::new();
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }
    Ok(true)
}

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultLocaleName(lpLocaleName: *mut u16, cchLocaleName: i32) -> i32;
}

pub fn detect_system_locale() -> Option<String> {
    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if len > 1 {
        let slice = &buf[..(len as usize).saturating_sub(1)];
        let tag = String::from_utf16_lossy(slice).trim().to_string();
        if !tag.is_empty() {
            return Some(tag);
        }
    }
    None
}

pub fn press_shortcut(key: &str, modifiers: &[String]) -> AviResult<bool> {
    let lower = key.trim().to_ascii_lowercase();
    let vk: u16 = match lower.as_str() {
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "escape" | "esc" => 0x1B,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "left" | "arrowleft" => 0x25,
        "up" | "arrowup" => 0x26,
        "right" | "arrowright" => 0x27,
        "down" | "arrowdown" => 0x28,
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                u16::from(b)
            } else {
                return Err(AviError::Message(format!("Unsupported key: {key}")));
            }
        }
        _ => return Err(AviError::Message(format!("Unsupported key: {key}"))),
    };
    let mut mods: Vec<u16> = Vec::new();
    for m in modifiers {
        match m.trim().to_ascii_lowercase().as_str() {
            "primary" | "ctrl" | "control" => mods.push(0x11),
            "alt" | "option" => mods.push(0x12),
            "shift" => mods.push(0x10),
            "cmd" | "command" | "meta" | "super" => mods.push(0x5B),
            _ => {}
        }
    }
    let mut inputs = Vec::new();
    let push_vk = |list: &mut Vec<INPUT>, code: u16, up: bool| {
        list.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: code,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    };
    for &m in &mods {
        push_vk(&mut inputs, m, false);
    }
    push_vk(&mut inputs, vk, false);
    push_vk(&mut inputs, vk, true);
    for &m in mods.iter().rev() {
        push_vk(&mut inputs, m, true);
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
    Ok(true)
}

pub fn open_url(url: &str, _app_hint: Option<&str>) -> AviResult<()> {
    let status = crate::process::std_command("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .status()?;
    if !status.success() {
        return Err(AviError::Message(format!("Unable to open URL: {url}")));
    }
    Ok(())
}

pub fn focus_app(app_query: &str) -> AviResult<Option<DesktopWindowInfo>> {
    let escaped = app_query.replace('\'', "''");
    let script = format!(
        "$p=Get-Process | Where-Object {{ $_.MainWindowHandle -ne 0 -and ($_.ProcessName -like '*{escaped}*' -or $_.MainWindowTitle -like '*{escaped}*') }} | Select-Object -First 1; \
         if ($p) {{ \
           Add-Type -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool SetForegroundWindow(IntPtr hWnd); [DllImport(\"user32.dll\")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);' -Name Win32 -Namespace Avi; \
           [Avi.Win32]::ShowWindow($p.MainWindowHandle, 9) | Out-Null; \
           [Avi.Win32]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; \
         }}"
    );
    let _ = powershell_utf8(&script).status();
    Ok(None)
}

pub fn list_browser_tabs() -> Vec<BrowserTabInfo> {
    let script = r#"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public class AviBrowserWinEnum {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern int GetWindowTextLengthW(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    public static List<object> Collect(string[] browsers) {
        var set = new HashSet<string>(browsers, StringComparer.OrdinalIgnoreCase);
        var list = new List<object>();
        EnumWindows((hWnd, lParam) => {
            if (!IsWindowVisible(hWnd) && !IsIconic(hWnd)) return true;
            int len = GetWindowTextLengthW(hWnd);
            if (len <= 0) return true;
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            string owner = "";
            try { owner = Process.GetProcessById((int)pid).ProcessName; } catch { return true; }
            if (!set.Contains(owner)) return true;
            var sb = new StringBuilder(len + 1);
            GetWindowTextW(hWnd, sb, sb.Capacity);
            string title = sb.ToString().Trim();
            if (string.IsNullOrEmpty(title)) return true;
            list.Add(new { hwnd = (long)hWnd, ownerName = owner, title = title, minimized = IsIconic(hWnd) });
            return true;
        }, IntPtr.Zero);
        return list;
    }
}
"@
$browsers = @('chrome','msedge','brave','firefox','opera','vivaldi','arc','waterfox','librewolf','chromium','zen','floorp','thorium','comet')
$windows = [AviBrowserWinEnum]::Collect($browsers)
$results = @()
$winIndex = 0
foreach ($w in $windows) {
    $winIndex++
    $browserName = $w.ownerName
    $foundAny = $false
    if (-not $w.minimized) {
        try {
            $el = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$w.hwnd)
            if ($el -ne $null) {
                $cond = New-Object System.Windows.Automation.PropertyCondition(
                    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                    [System.Windows.Automation.ControlType]::TabItem
                )
                $tabs = $el.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
                $tabIdx = 0
                foreach ($t in $tabs) {
                    $name = $t.Current.Name
                    if ([string]::IsNullOrWhiteSpace($name)) { continue }
                    $tabIdx++
                    $isActive = $false
                    try {
                        $sel = $t.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
                        $isActive = [bool]$sel.Current.IsSelected
                    } catch {}
                    $results += [PSCustomObject]@{
                        appName = $browserName
                        windowIndex = $winIndex
                        tabIndex = $tabIdx
                        title = $name.Trim()
                        url = ""
                        active = $isActive
                    }
                    $foundAny = $true
                }
            }
        } catch {}
    }
    if (-not $foundAny -and -not [string]::IsNullOrWhiteSpace($w.title)) {
        $results += [PSCustomObject]@{
            appName = $browserName
            windowIndex = $winIndex
            tabIndex = 1
            title = $w.title.Trim()
            url = ""
            active = $true
        }
    }
}
if ($results.Count -eq 0) {
    "[]"
} else {
    $results | ConvertTo-Json -Compress
}
"#;
    let Ok(out) = powershell_utf8(script).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw = crate::process::decode_utf8_output(&out.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(list) = serde_json::from_str::<Vec<BrowserTabInfo>>(trimmed) {
        return list;
    }
    if let Ok(single) = serde_json::from_str::<BrowserTabInfo>(trimmed) {
        return vec![single];
    }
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
    window_query: Option<&str>,
    include_image: bool,
) -> AviResult<ScreenInspection> {
    let windows = list_windows();
    let matched_window = if let Some(q) = window_query.map(str::trim).filter(|s| !s.is_empty()) {
        let ql = q.to_ascii_lowercase();
        windows
            .iter()
            .find(|w| {
                w.owner_name.to_ascii_lowercase().contains(&ql)
                    || w.title.to_ascii_lowercase().contains(&ql)
            })
            .cloned()
    } else {
        windows
            .iter()
            .find(|w| {
                w.width > 0.0
                    && w.height > 0.0
                    && !w.owner_name.eq_ignore_ascii_case("avi")
                    && !w.owner_name.eq_ignore_ascii_case("avi.")
            })
            .cloned()
    };
    let browser_tabs = list_browser_tabs();
    let img = if include_image {
        let displays = list_displays(app);
        let active_disp = get_cursor_position()
            .and_then(|(cx, cy)| super::find_display_for_point(&displays, cx, cy))
            .or_else(|| displays.into_iter().next());
        Some(capture_screen_png(active_disp.as_ref())?)
    } else {
        None
    };
    Ok(ScreenInspection {
        window: matched_window,
        visible_text: Vec::new(),
        browser_tabs,
        image_base64: img,
    })
}
