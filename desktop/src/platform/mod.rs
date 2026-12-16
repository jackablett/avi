#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::error::AviResult;
use crate::models::{
    BrowserTabInfo, CursorCompanionSettings, DesktopWindowInfo, DisplayInfo, OrbPositionPreset,
    PermissionAuditStatus, QuickChatAnchorSide, QuickChatPlacement, ScreenInspection, ThemeMode,
};
use tauri::{AppHandle, Manager, Theme, WebviewWindow};

#[cfg(target_os = "linux")]
pub use linux as current;
#[cfg(target_os = "macos")]
pub use macos as current;
#[cfg(target_os = "windows")]
pub use windows as current;

pub const ORB_WINDOW_SIZE: f64 = 156.0;
pub const QUICK_CHAT_WINDOW_WIDTH: f64 = 360.0;
pub const QUICK_CHAT_WINDOW_HEIGHT: f64 = 148.0;

pub fn get_cursor_position() -> Option<(f64, f64)> {
    current::get_cursor_position()
}

pub fn list_displays(app: &AppHandle) -> Vec<DisplayInfo> {
    current::list_displays(app)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorBounds {
    pub display_id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub visible_x: f64,
    pub visible_y: f64,
    pub visible_width: f64,
    pub visible_height: f64,
    pub scale_factor: f64,
    pub is_primary: bool,
}

impl From<&DisplayInfo> for MonitorBounds {
    fn from(d: &DisplayInfo) -> Self {
        Self {
            display_id: d.id.clone(),
            x: d.x,
            y: d.y,
            width: d.width,
            height: d.height,
            visible_x: d.visible_x,
            visible_y: d.visible_y,
            visible_width: d.visible_width,
            visible_height: d.visible_height,
            scale_factor: d.scale_factor,
            is_primary: d.is_primary,
        }
    }
}

pub fn active_display(app: &AppHandle) -> Option<DisplayInfo> {
    let displays = list_displays(app);
    let cursor = get_cursor_position().or_else(|| app.cursor_position().ok().map(|p| (p.x, p.y)));
    match cursor {
        Some((cx, cy)) => find_display_for_point(&displays, cx, cy),
        None => displays
            .iter()
            .find(|d| d.is_primary)
            .cloned()
            .or_else(|| displays.into_iter().next()),
    }
}

pub fn active_monitor_bounds(app: &AppHandle) -> Option<MonitorBounds> {
    active_display(app).as_ref().map(MonitorBounds::from)
}

pub fn position_window_on_active_monitor(app: &AppHandle, window: &WebviewWindow) {
    let Some(disp) = active_display(app) else {
        return;
    };
    let scale = window
        .scale_factor()
        .ok()
        .unwrap_or(disp.scale_factor)
        .max(1.0);
    let win_size = window
        .outer_size()
        .ok()
        .map(|s| (s.width as f64 / scale, s.height as f64 / scale))
        .unwrap_or((680.0, 520.0));
    let current_on_disp = window.outer_position().ok().map(|pos| {
        let lx = pos.x as f64 / scale;
        let ly = pos.y as f64 / scale;
        lx >= disp.x && lx < disp.x + disp.width && ly >= disp.y && ly < disp.y + disp.height
    });
    if current_on_disp == Some(true) {
        return;
    }
    let target_x = disp.visible_x + ((disp.visible_width - win_size.0) / 2.0).max(12.0);
    let target_y = disp.visible_y + ((disp.visible_height - win_size.1) * 0.24).max(24.0);
    let (clamped_x, clamped_y) =
        clamp_to_display(target_x, target_y, win_size.0, win_size.1, &disp);
    position_window_top_left(window, clamped_x, clamped_y);
}

pub fn find_display_for_point(displays: &[DisplayInfo], x: f64, y: f64) -> Option<DisplayInfo> {
    displays
        .iter()
        .find(|d| x >= d.x && x < d.x + d.width && y >= d.y && y < d.y + d.height)
        .cloned()
        .or_else(|| displays.iter().find(|d| d.is_primary).cloned())
        .or_else(|| displays.first().cloned())
}

#[allow(clippy::too_many_arguments)]
pub fn compute_display_safe_metrics(
    width: f64,
    height: f64,
    vis_left_inset: f64,
    vis_top_inset: f64,
    vis_width: f64,
    vis_height: f64,
    hw_top: f64,
    hw_right: f64,
    hw_bottom: f64,
    hw_left: f64,
) -> (f64, f64, f64, f64, f64) {
    let safe_top = vis_top_inset.max(hw_top).max(0.0);
    let safe_left = vis_left_inset.max(hw_left).max(0.0);
    let safe_right = (width - (vis_left_inset + vis_width))
        .max(hw_right)
        .max(0.0);
    let safe_bottom = (height - (vis_top_inset + vis_height))
        .max(hw_bottom)
        .max(0.0);
    let corner_radius = if hw_top > 0.0 {
        (hw_top * 0.42).clamp(10.0, 20.0)
    } else {
        0.0
    };
    (safe_top, safe_right, safe_bottom, safe_left, corner_radius)
}

pub fn compute_orb_target(
    cursor_x: f64,
    cursor_y: f64,
    settings: &CursorCompanionSettings,
) -> (f64, f64) {
    let half = ORB_WINDOW_SIZE / 2.0;
    let (dx, dy) = match settings.preset {
        OrbPositionPreset::BottomRight => (settings.offset_x, settings.offset_y),
        OrbPositionPreset::BottomLeft => (-settings.offset_x, settings.offset_y),
        OrbPositionPreset::TopRight => (settings.offset_x, -settings.offset_y),
        OrbPositionPreset::TopLeft => (-settings.offset_x, -settings.offset_y),
    };
    (cursor_x + dx - half, cursor_y + dy - half)
}

pub fn compute_quick_chat_placement(
    orb_center_x: f64,
    orb_center_y: f64,
    bubble_width: f64,
    bubble_height: f64,
    display: &DisplayInfo,
) -> QuickChatPlacement {
    let gap = 28.0;
    let margin = 12.0;
    let vis_left = display.visible_x + margin;
    let vis_right = (display.visible_x + display.visible_width - margin).max(vis_left);
    let vis_top = display.visible_y + margin;
    let vis_bottom = (display.visible_y + display.visible_height - margin).max(vis_top);
    let max_x = (vis_right - bubble_width).max(vis_left);
    let max_y = (vis_bottom - bubble_height).max(vis_top);

    let right_x = orb_center_x + gap;
    let left_x = orb_center_x - gap - bubble_width;
    let centered_y = (orb_center_y - bubble_height * 0.5).clamp(vis_top, max_y);

    let (x, y, anchor_side) = if right_x + bubble_width <= vis_right {
        (
            right_x.clamp(vis_left, max_x),
            centered_y,
            QuickChatAnchorSide::Right,
        )
    } else if left_x >= vis_left {
        (
            left_x.clamp(vis_left, max_x),
            centered_y,
            QuickChatAnchorSide::Left,
        )
    } else {
        let centered_x = (orb_center_x - bubble_width * 0.5).clamp(vis_left, max_x);
        let top_y = orb_center_y - gap - bubble_height;
        let bottom_y = orb_center_y + gap;
        if top_y >= vis_top {
            (
                centered_x,
                top_y.clamp(vis_top, max_y),
                QuickChatAnchorSide::Top,
            )
        } else {
            (
                centered_x,
                bottom_y.clamp(vis_top, max_y),
                QuickChatAnchorSide::Bottom,
            )
        }
    };

    QuickChatPlacement {
        x,
        y,
        width: bubble_width,
        height: bubble_height,
        anchor_side,
        display_id: display.id.clone(),
        scale_factor: display.scale_factor.max(1.0),
    }
}

pub fn clamp_to_display(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    display: &DisplayInfo,
) -> (f64, f64) {
    let margin = 12.0;
    let min_x = display.visible_x + margin;
    let max_x = (display.visible_x + display.visible_width - width - margin).max(min_x);
    let min_y = display.visible_y + margin;
    let max_y = (display.visible_y + display.visible_height - height - margin).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

pub fn smooth_step(current: f64, target: f64, smoothing: f64) -> f64 {
    let alpha = smoothing.clamp(0.06, 0.92);
    let next = current + (target - current) * alpha;
    if (target - next).abs() < 0.15 {
        target
    } else {
        next
    }
}

pub fn configure_orb_window(window: &WebviewWindow) {
    current::configure_orb_window(window);
}

pub fn configure_canvas_window(window: &WebviewWindow, interactive: bool) {
    current::configure_canvas_window(window, interactive);
}

pub fn configure_command_window(window: &WebviewWindow) {
    current::configure_command_window(window);
}

pub fn configure_surface_window(window: &WebviewWindow) {
    current::configure_surface_window(window);
}

pub fn set_window_click_through(window: &WebviewWindow, ignore: bool) {
    current::set_window_click_through(window, ignore);
}

pub fn position_window_top_left(window: &WebviewWindow, x: f64, y: f64) {
    current::position_window_top_left(window, x, y);
}

pub fn set_window_frame_top_left(window: &WebviewWindow, x: f64, y: f64, width: f64, height: f64) {
    current::set_window_frame_top_left(window, x, y, width, height);
}

pub fn list_windows() -> Vec<DesktopWindowInfo> {
    current::list_windows()
}

pub fn check_permissions() -> PermissionAuditStatus {
    current::check_permissions()
}

pub fn request_permission(kind: &str) -> AviResult<bool> {
    current::request_permission(kind)
}

pub fn open_privacy_pane(kind: &str) -> AviResult<()> {
    current::open_privacy_pane(kind)
}

pub fn read_clipboard_text() -> AviResult<String> {
    current::read_clipboard_text()
}

pub fn write_clipboard_text(text: &str) -> AviResult<()> {
    current::write_clipboard_text(text)
}

pub fn capture_screen_png(display: Option<&DisplayInfo>) -> AviResult<String> {
    current::capture_screen_png(display)
}

pub fn speak_text(text: &str, rate: f64, voice: Option<&str>) -> AviResult<()> {
    current::speak_text(text, rate, voice)
}

pub fn stop_speaking() {
    current::stop_speaking();
}

pub fn is_speaking() -> bool {
    current::is_speaking()
}

fn normalize_lang_tag(raw: &str) -> String {
    raw.trim().replace('_', "-").to_ascii_lowercase()
}

pub(crate) fn filter_and_sort_voices(
    entries: Vec<(String, String, u8)>,
    preferred_locale: &str,
) -> Vec<String> {
    let target_norm = normalize_lang_tag(preferred_locale);
    let target_lang = target_norm.split('-').next().unwrap_or("").to_string();

    let mut exact = Vec::new();
    let mut same_lang = Vec::new();
    let mut other = Vec::new();

    for (name, v_loc, quality) in entries {
        let clean_name = name.trim().to_string();
        if clean_name.is_empty() {
            continue;
        }
        let loc_norm = normalize_lang_tag(&v_loc);
        let loc_lang = loc_norm.split('-').next().unwrap_or("");
        if !target_norm.is_empty() && loc_norm == target_norm {
            exact.push((quality, clean_name));
        } else if !target_lang.is_empty() && loc_lang == target_lang {
            same_lang.push((quality, clean_name));
        } else {
            other.push((quality, clean_name));
        }
    }

    let sort_tier = |list: &mut Vec<(u8, String)>| {
        list.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
        });
    };
    sort_tier(&mut exact);
    sort_tier(&mut same_lang);
    sort_tier(&mut other);

    let mut out = Vec::new();
    let has_matching_lang = !exact.is_empty() || !same_lang.is_empty();
    for (_, item) in exact.into_iter().chain(same_lang) {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    if !has_matching_lang {
        for (_, item) in other {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

pub fn list_voices(preferred_locale: Option<&str>) -> Vec<String> {
    let resolved = preferred_locale
        .map(resolve_locale)
        .unwrap_or_else(detect_system_locale);
    current::list_voices(&resolved)
}

pub fn set_dock_visibility(app: &AppHandle, show: bool) {
    current::set_dock_visibility(app, show);
}

pub fn set_launch_at_login(enabled: bool) -> AviResult<()> {
    current::set_launch_at_login(enabled)
}

pub fn transcribe_wav_native(wav_path: &std::path::Path, language: &str) -> AviResult<String> {
    current::transcribe_wav_native(wav_path, language)
}

pub fn apply_window_theme(app: &AppHandle, mode: ThemeMode) {
    let target = match mode {
        ThemeMode::System => None,
        ThemeMode::Light => Some(Theme::Light),
        ThemeMode::Dark => Some(Theme::Dark),
    };
    for label in ["command", "settings", "onboarding"] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = win.set_theme(target);
        }
    }
}

pub fn move_mouse(x: f64, y: f64) -> AviResult<()> {
    current::move_mouse(x, y)
}

pub fn mouse_click(x: f64, y: f64, button: &str, clicks: u32) -> AviResult<bool> {
    current::mouse_click(x, y, button, clicks)
}

pub fn scroll_mouse(x: Option<f64>, y: Option<f64>, delta_y: i32) -> AviResult<bool> {
    current::scroll_mouse(x, y, delta_y)
}

pub fn type_keyboard_text(text: &str) -> AviResult<bool> {
    current::type_keyboard_text(text)
}

pub fn press_shortcut(key: &str, modifiers: &[String]) -> AviResult<bool> {
    current::press_shortcut(key, modifiers)
}

pub fn open_url(url: &str, app_hint: Option<&str>) -> AviResult<()> {
    let check = crate::safety::check_link(url);
    if check.level == crate::safety::TrustLevel::Block {
        return Err(crate::error::AviError::PermissionDenied(check.reason));
    }
    current::open_url(url, app_hint)
}

pub fn focus_app(app_query: &str) -> AviResult<Option<DesktopWindowInfo>> {
    current::focus_app(app_query)
}

pub fn list_browser_tabs() -> Vec<BrowserTabInfo> {
    current::list_browser_tabs()
}

pub fn activate_browser_tab(
    query: Option<&str>,
    direction: Option<&str>,
    index: Option<u32>,
    app_query: Option<&str>,
) -> AviResult<Option<BrowserTabInfo>> {
    current::activate_browser_tab(query, direction, index, app_query)
}

pub fn inspect_screen(
    app: &AppHandle,
    window_query: Option<&str>,
    include_image: bool,
) -> AviResult<ScreenInspection> {
    current::inspect_screen(app, window_query, include_image)
}

pub fn detect_system_locale() -> String {
    current::detect_system_locale()
        .or_else(|| {
            std::env::var("LANG").ok().and_then(|v| {
                let base = v.split('.').next()?.split('@').next()?.trim().to_string();
                if base.is_empty()
                    || base.eq_ignore_ascii_case("C")
                    || base.eq_ignore_ascii_case("POSIX")
                {
                    None
                } else {
                    Some(base.replace('_', "-"))
                }
            })
        })
        .unwrap_or_else(|| "en".to_string())
}

pub fn resolve_locale(configured: &str) -> String {
    let trimmed = configured.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.eq_ignore_ascii_case("system")
    {
        detect_system_locale()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_display(
        id: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        scale_factor: f64,
    ) -> DisplayInfo {
        DisplayInfo {
            id: id.to_string(),
            name: id.to_string(),
            x,
            y,
            width,
            height,
            visible_x: x,
            visible_y: y + 24.0,
            visible_width: width,
            visible_height: height - 64.0,
            scale_factor,
            is_primary: x == 0.0 && y == 0.0,
            safe_top: 24.0,
            safe_right: 0.0,
            safe_bottom: 40.0,
            safe_left: 0.0,
            corner_radius: 0.0,
        }
    }

    #[test]
    fn quick_chat_anchors_right_when_space_available() {
        let disp = sample_display("primary", 0.0, 0.0, 1440.0, 900.0, 2.0);
        let p = compute_quick_chat_placement(
            300.0,
            400.0,
            QUICK_CHAT_WINDOW_WIDTH,
            QUICK_CHAT_WINDOW_HEIGHT,
            &disp,
        );
        assert_eq!(p.anchor_side, QuickChatAnchorSide::Right);
        assert_eq!(p.x, 328.0);
        assert_eq!(p.scale_factor, 2.0);
        assert_eq!(p.display_id, "primary");
    }

    #[test]
    fn quick_chat_flips_left_near_right_edge() {
        let disp = sample_display("primary", 0.0, 0.0, 1440.0, 900.0, 1.0);
        let p = compute_quick_chat_placement(
            1380.0,
            400.0,
            QUICK_CHAT_WINDOW_WIDTH,
            QUICK_CHAT_WINDOW_HEIGHT,
            &disp,
        );
        assert_eq!(p.anchor_side, QuickChatAnchorSide::Left);
        assert!(p.x + p.width <= disp.visible_x + disp.visible_width - 12.0);
    }

    #[test]
    fn quick_chat_supports_secondary_hidpi_monitor() {
        let disp = sample_display("secondary", 1920.0, 0.0, 2560.0, 1440.0, 2.0);
        let p = compute_quick_chat_placement(
            4400.0,
            100.0,
            QUICK_CHAT_WINDOW_WIDTH,
            QUICK_CHAT_WINDOW_HEIGHT,
            &disp,
        );
        assert_eq!(p.anchor_side, QuickChatAnchorSide::Left);
        assert_eq!(p.display_id, "secondary");
        assert!(p.x >= disp.visible_x + 12.0);
        assert!(p.y >= disp.visible_y + 12.0);
    }

    #[test]
    fn quick_chat_flips_vertically_on_narrow_display() {
        let disp = sample_display("narrow", 0.0, 0.0, 480.0, 900.0, 1.0);
        let p_top = compute_quick_chat_placement(
            240.0,
            600.0,
            QUICK_CHAT_WINDOW_WIDTH,
            QUICK_CHAT_WINDOW_HEIGHT,
            &disp,
        );
        assert_eq!(p_top.anchor_side, QuickChatAnchorSide::Top);

        let p_bottom = compute_quick_chat_placement(
            240.0,
            80.0,
            QUICK_CHAT_WINDOW_WIDTH,
            QUICK_CHAT_WINDOW_HEIGHT,
            &disp,
        );
        assert_eq!(p_bottom.anchor_side, QuickChatAnchorSide::Bottom);
    }
}
