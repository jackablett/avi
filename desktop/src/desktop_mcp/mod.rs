pub mod generative_ui;
pub mod schemas;
pub mod settings_patch;

pub use generative_ui::{parse_generative_blocks_args, parse_generative_blocks_value};
pub use schemas::{
    claude_tools_json, companion_tools_hint, gemini_tools_json, is_desktop_tool_name,
    mcp_tools_json, openai_tools_json,
};
pub use settings_patch::apply_safe_settings_patch;

use crate::commands::{self, AppState};
use crate::error::{AviError, AviResult};
use crate::models::{
    AnnotationKind, AppStateKind, CanvasAnnotation, GenerativeCard, Point2D, StreamEvent,
    ToolActivity,
};
use crate::platform;
use crate::providers::ExecutionContext;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

fn default_canvas_accent(state: &AppState) -> String {
    state
        .storage
        .load_settings()
        .ok()
        .map(|s| s.accent_color)
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| "#0A84FF".to_string())
}

pub async fn invoke_tool_with_events(
    ctx: &ExecutionContext,
    call_id: &str,
    name: &str,
    args: &Value,
    recorded_tools: &mut Vec<ToolActivity>,
) -> String {
    let preview = serde_json::to_string(args).ok();
    let in_progress = ToolActivity {
        id: call_id.to_string(),
        name: name.to_string(),
        title: name.to_string(),
        kind: "desktop".to_string(),
        status: "in_progress".to_string(),
        input_preview: preview.clone(),
        output_preview: None,
    };
    ctx.emit(StreamEvent::StateChanged {
        task_id: ctx.task_id.clone(),
        state: AppStateKind::Executing,
        label: Some(name.to_string()),
    });
    ctx.emit(StreamEvent::ToolCall {
        task_id: ctx.task_id.clone(),
        tool: in_progress,
    });

    let Some(ref app) = ctx.app_handle else {
        return json!({ "error": "Desktop app handle unavailable" }).to_string();
    };

    let (status, output_str) = match execute_desktop_tool(app, name, args).await {
        Ok(val) => ("completed".to_string(), val.to_string()),
        Err(err) => (
            "failed".to_string(),
            json!({ "error": err.to_string() }).to_string(),
        ),
    };

    let finished = ToolActivity {
        id: call_id.to_string(),
        name: name.to_string(),
        title: name.to_string(),
        kind: "desktop".to_string(),
        status,
        input_preview: preview,
        output_preview: Some(output_str.clone()),
    };
    recorded_tools.push(finished.clone());
    ctx.emit(StreamEvent::ToolCall {
        task_id: ctx.task_id.clone(),
        tool: finished,
    });
    output_str
}

fn parse_annotation_kind(kind_str: &str) -> AnnotationKind {
    match kind_str {
        "arrow_pointer" => AnnotationKind::ArrowPointer,
        "spotlight_ring" => AnnotationKind::SpotlightRing,
        "callout_label" | "badge" => AnnotationKind::CalloutLabel,
        "freehand_path" => AnnotationKind::FreehandPath,
        "card_panel" => AnnotationKind::CardPanel,
        _ => AnnotationKind::HighlightRect,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub async fn execute_desktop_tool(app: &AppHandle, name: &str, args: &Value) -> AviResult<Value> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| AviError::Message("App state unavailable".to_string()))?;
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_window_orchestration {
        return Err(AviError::PermissionDenied(
            "Desktop and cursor actions are disabled in Settings > Privacy.".to_string(),
        ));
    }

    match name {
        "avi_list_displays" => {
            let displays = platform::list_displays(app);
            Ok(json!({ "displays": displays }))
        }
        "avi_list_windows" => {
            let windows = platform::list_windows();
            let cursor = platform::get_cursor_position();
            Ok(json!({
                "cursor": cursor.map(|(x, y)| json!({ "x": x, "y": y })),
                "windows": windows
            }))
        }
        "avi_move_buddy" => {
            if args.get("returnToCursor").and_then(Value::as_bool) == Some(true) {
                state.orchestrator.return_to_cursor(app);
                return Ok(json!({ "ok": true, "mode": "follow_cursor" }));
            }
            let x = args.get("x").and_then(Value::as_f64).unwrap_or(400.0);
            let y = args.get("y").and_then(Value::as_f64).unwrap_or(300.0);
            let duration_ms = args.get("durationMs").and_then(Value::as_u64);
            let label = args
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_string);
            state.orchestrator.roam_to(app, x, y, duration_ms, label);
            Ok(json!({ "ok": true, "x": x, "y": y }))
        }
        "avi_move_cursor" => {
            let cur = platform::get_cursor_position().unwrap_or((400.0, 300.0));
            let target_x = args
                .get("x")
                .and_then(Value::as_f64)
                .unwrap_or_else(|| cur.0 + args.get("dx").and_then(Value::as_f64).unwrap_or(0.0));
            let target_y = args
                .get("y")
                .and_then(Value::as_f64)
                .unwrap_or_else(|| cur.1 + args.get("dy").and_then(Value::as_f64).unwrap_or(0.0));
            let label = args
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| Some("Moving cursor".to_string()));
            state
                .orchestrator
                .animate_cursor_to(app, target_x, target_y, label)
                .await?;
            let _ = state.storage.record_audit(
                "orchestration",
                &format!("Moved cursor to ({target_x:.0}, {target_y:.0})"),
                None,
            );
            Ok(json!({ "ok": true, "x": target_x, "y": target_y }))
        }
        "avi_click_at" => {
            let cur = platform::get_cursor_position().unwrap_or((400.0, 300.0));
            let target_x = args.get("x").and_then(Value::as_f64).unwrap_or(cur.0);
            let target_y = args.get("y").and_then(Value::as_f64).unwrap_or(cur.1);
            let button = args.get("button").and_then(Value::as_str).unwrap_or("left");
            let clicks = args.get("clicks").and_then(Value::as_u64).unwrap_or(1) as u32;
            let raw_label = args.get("label").and_then(Value::as_str);
            if let Some(l) = raw_label {
                let risky = crate::safety::check_risky_click(l);
                if risky.level != crate::safety::TrustLevel::Safe {
                    let allow_actions = state
                        .storage
                        .load_settings()
                        .map(|s| s.execution_mode == crate::models::ExecutionMode::Auto)
                        .unwrap_or(false);
                    if !allow_actions {
                        return Err(AviError::PermissionDenied(risky.reason));
                    }
                }
            }
            let hit_window = platform::list_windows().into_iter().find(|w| {
                target_x >= w.x
                    && target_x <= w.x + w.width
                    && target_y >= w.y
                    && target_y <= w.y + w.height
            });
            if let Some(win) = hit_window {
                if crate::safety::is_protected_app(&win.owner_name) {
                    return Err(AviError::PermissionDenied(format!(
                        "{} is protected from automated clicks.",
                        win.owner_name
                    )));
                }
            }
            let label = raw_label
                .map(str::to_string)
                .or_else(|| Some(format!("Click ({target_x:.0}, {target_y:.0})")));
            state
                .orchestrator
                .animate_cursor_to(app, target_x, target_y, label)
                .await?;
            let trusted = platform::mouse_click(target_x, target_y, button, clicks)?;
            let accent = default_canvas_accent(&state);
            state
                .orchestrator
                .emit_action_pulse(app, target_x, target_y, accent);
            let _ = state.storage.record_audit(
                "orchestration",
                &format!("Clicked {button} x{clicks} at ({target_x:.0}, {target_y:.0})"),
                None,
            );
            Ok(json!({
                "ok": true,
                "x": target_x,
                "y": target_y,
                "button": button,
                "clicks": clicks,
                "accessibilityTrusted": trusted
            }))
        }
        "avi_scroll" => {
            let delta_y = args.get("deltaY").and_then(Value::as_i64).unwrap_or(-3) as i32;
            let x = args.get("x").and_then(Value::as_f64);
            let y = args.get("y").and_then(Value::as_f64);
            let trusted = state.orchestrator.smooth_scroll(app, x, y, delta_y).await?;
            Ok(json!({ "ok": true, "deltaY": delta_y, "accessibilityTrusted": trusted }))
        }
        "avi_type_text" => {
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| AviError::Message("Missing text argument".to_string()))?;
            if let (Some(tx), Some(ty)) = (
                args.get("x").and_then(Value::as_f64),
                args.get("y").and_then(Value::as_f64),
            ) {
                let hit_window = platform::list_windows().into_iter().find(|w| {
                    tx >= w.x && tx <= w.x + w.width && ty >= w.y && ty <= w.y + w.height
                });
                if let Some(win) = hit_window {
                    if crate::safety::is_protected_app(&win.owner_name) {
                        return Err(AviError::PermissionDenied(format!(
                            "{} is protected from automated interaction.",
                            win.owner_name
                        )));
                    }
                }
                state
                    .orchestrator
                    .animate_cursor_to(app, tx, ty, Some("Focusing input".to_string()))
                    .await?;
                let _ = platform::mouse_click(tx, ty, "left", 1)?;
                state
                    .orchestrator
                    .emit_action_pulse(app, tx, ty, default_canvas_accent(&state));
                tokio::time::sleep(tokio::time::Duration::from_millis(90)).await;
            }
            if let Some(front) = platform::list_windows().into_iter().find(|w| w.layer == 0) {
                if crate::safety::is_protected_app(&front.owner_name) {
                    return Err(AviError::PermissionDenied(format!(
                        "{} is protected from automated keyboard entry.",
                        front.owner_name
                    )));
                }
            }
            let clear_first = args
                .get("clearFirst")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if clear_first {
                let _ = platform::press_shortcut("a", &["primary".to_string()]);
                tokio::time::sleep(tokio::time::Duration::from_millis(45)).await;
                let _ = platform::press_shortcut("backspace", &[]);
                tokio::time::sleep(tokio::time::Duration::from_millis(45)).await;
            }
            let smooth = args.get("smooth").and_then(Value::as_bool).unwrap_or(true);
            let press_enter = args
                .get("pressEnter")
                .and_then(Value::as_bool)
                .or_else(|| args.get("submit").and_then(Value::as_bool))
                .unwrap_or(false);
            let char_count = text.chars().count();
            let mut trusted = false;
            if smooth && char_count > 1 && char_count <= 180 {
                let step_ms = if char_count > 64 { 10 } else { 18 };
                let mut single_buf = [0u8; 4];
                for ch in text.chars() {
                    if ch == '\n' {
                        trusted = platform::press_shortcut("Return", &[])?;
                    } else {
                        let slice = ch.encode_utf8(&mut single_buf);
                        trusted = platform::type_keyboard_text(slice)?;
                    }
                    tokio::time::sleep(tokio::time::Duration::from_millis(step_ms)).await;
                }
            } else {
                let mut segments = text.split('\n').peekable();
                while let Some(seg) = segments.next() {
                    if !seg.is_empty() {
                        trusted = platform::type_keyboard_text(seg)?;
                    }
                    if segments.peek().is_some() {
                        trusted = platform::press_shortcut("Return", &[])?;
                    }
                }
            }
            if press_enter {
                tokio::time::sleep(tokio::time::Duration::from_millis(55)).await;
                trusted = platform::press_shortcut("Return", &[])?;
            }
            let _ = state.storage.record_audit(
                "orchestration",
                &format!(
                    "Typed text on desktop ({})",
                    crate::safety::redact_tool_summary("type", text)
                ),
                None,
            );
            Ok(json!({
                "ok": true,
                "length": char_count,
                "smooth": smooth,
                "submitted": press_enter,
                "accessibilityTrusted": trusted
            }))
        }
        "avi_draw_sketch" => {
            let shapes = args
                .get("shapes")
                .and_then(Value::as_array)
                .ok_or_else(|| AviError::Message("Missing shapes array".to_string()))?;
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string);
            let show_bg = args
                .get("background")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let default_accent = default_canvas_accent(&state);
            let accent = args
                .get("accentColor")
                .and_then(Value::as_str)
                .unwrap_or(&default_accent)
                .to_string();
            let expires_at_ms = args
                .get("durationMs")
                .and_then(Value::as_u64)
                .map(|d| now_ms() + d);

            let mut max_lx = 220.0_f64;
            let mut max_ly = 160.0_f64;
            for shape in shapes {
                let sx = shape.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let sy = shape.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                max_lx =
                    max_lx.max(sx + shape.get("width").and_then(Value::as_f64).unwrap_or(40.0));
                max_ly =
                    max_ly.max(sy + shape.get("height").and_then(Value::as_f64).unwrap_or(40.0));
                if let Some(tx) = shape.get("toX").and_then(Value::as_f64) {
                    max_lx = max_lx.max(tx + 24.0);
                }
                if let Some(ty) = shape.get("toY").and_then(Value::as_f64) {
                    max_ly = max_ly.max(ty + 24.0);
                }
                if let Some(pts) = shape.get("points").and_then(Value::as_array) {
                    for p in pts {
                        if let Some(px) = p.get("x").and_then(Value::as_f64) {
                            max_lx = max_lx.max(px + 20.0);
                        }
                        if let Some(py) = p.get("y").and_then(Value::as_f64) {
                            max_ly = max_ly.max(py + 20.0);
                        }
                    }
                }
            }

            let pad_x = 22.0;
            let header_h = if title
                .as_ref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            {
                36.0
            } else {
                16.0
            };
            let card_w = args
                .get("width")
                .and_then(Value::as_f64)
                .map(|w| w.max(max_lx + pad_x * 2.0))
                .unwrap_or(max_lx + pad_x * 2.0);
            let card_h = args
                .get("height")
                .and_then(Value::as_f64)
                .map(|h| h.max(max_ly + header_h + 24.0))
                .unwrap_or(max_ly + header_h + 24.0);
            let card_x = args.get("x").and_then(Value::as_f64).unwrap_or(64.0);
            let card_y = args.get("y").and_then(Value::as_f64).unwrap_or(64.0);
            let origin_x = card_x + pad_x;
            let origin_y = card_y + header_h + 10.0;

            let mut batch = Vec::with_capacity(shapes.len() + 1);
            if show_bg {
                batch.push(CanvasAnnotation {
                    id: Uuid::new_v4().to_string(),
                    kind: AnnotationKind::CardPanel,
                    x: card_x,
                    y: card_y,
                    width: Some(card_w),
                    height: Some(card_h),
                    to_x: None,
                    to_y: None,
                    points: Vec::new(),
                    label: title.clone(),
                    step_number: None,
                    color: accent.clone(),
                    expires_at_ms,
                });
            }

            for shape in shapes {
                let kind_str = shape
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("freehand_path");
                let kind = parse_annotation_kind(kind_str);
                let sx = origin_x + shape.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let sy = origin_y + shape.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                let points: Vec<Point2D> = shape
                    .get("points")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|p| {
                                Some(Point2D {
                                    x: origin_x + p.get("x")?.as_f64()?,
                                    y: origin_y + p.get("y")?.as_f64()?,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                batch.push(CanvasAnnotation {
                    id: Uuid::new_v4().to_string(),
                    kind,
                    x: sx,
                    y: sy,
                    width: shape.get("width").and_then(Value::as_f64),
                    height: shape.get("height").and_then(Value::as_f64),
                    to_x: shape
                        .get("toX")
                        .and_then(Value::as_f64)
                        .map(|v| origin_x + v),
                    to_y: shape
                        .get("toY")
                        .and_then(Value::as_f64)
                        .map(|v| origin_y + v),
                    points,
                    label: shape
                        .get("label")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    step_number: None,
                    color: shape
                        .get("color")
                        .and_then(Value::as_str)
                        .unwrap_or(&accent)
                        .to_string(),
                    expires_at_ms,
                });
            }

            let count = batch.len();
            state.orchestrator.push_annotations_batch(app, batch);
            Ok(json!({
                "ok": true,
                "x": card_x,
                "y": card_y,
                "width": card_w,
                "height": card_h,
                "items": count
            }))
        }
        "avi_draw_on_screen" => {
            let kind_str = args
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("highlight_rect");
            let kind = parse_annotation_kind(kind_str);
            let x = args.get("x").and_then(Value::as_f64).unwrap_or(300.0);
            let y = args.get("y").and_then(Value::as_f64).unwrap_or(300.0);
            let points: Vec<Point2D> = args
                .get("points")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            Some(Point2D {
                                x: p.get("x")?.as_f64()?,
                                y: p.get("y")?.as_f64()?,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let expires_at_ms = args
                .get("durationMs")
                .and_then(Value::as_u64)
                .map(|d| now_ms() + d);
            let default_accent = default_canvas_accent(&state);
            let color = args
                .get("color")
                .and_then(Value::as_str)
                .unwrap_or(&default_accent)
                .to_string();
            let label = args
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_string);
            let mut batch = Vec::new();
            if args.get("background").and_then(Value::as_bool) == Some(true)
                && kind != AnnotationKind::CardPanel
            {
                let bg_w = args.get("width").and_then(Value::as_f64).unwrap_or(260.0) + 32.0;
                let bg_h = args.get("height").and_then(Value::as_f64).unwrap_or(160.0) + 48.0;
                batch.push(CanvasAnnotation {
                    id: Uuid::new_v4().to_string(),
                    kind: AnnotationKind::CardPanel,
                    x: (x - 16.0).max(8.0),
                    y: (y - 36.0).max(8.0),
                    width: Some(bg_w),
                    height: Some(bg_h),
                    to_x: None,
                    to_y: None,
                    points: Vec::new(),
                    label: label.clone(),
                    step_number: None,
                    color: color.clone(),
                    expires_at_ms,
                });
            }
            batch.push(CanvasAnnotation {
                id: Uuid::new_v4().to_string(),
                kind,
                x,
                y,
                width: args.get("width").and_then(Value::as_f64),
                height: args.get("height").and_then(Value::as_f64),
                to_x: args.get("toX").and_then(Value::as_f64),
                to_y: args.get("toY").and_then(Value::as_f64),
                points,
                label,
                step_number: None,
                color,
                expires_at_ms,
            });
            state.orchestrator.push_annotations_batch(app, batch);
            Ok(json!({ "ok": true, "kind": kind_str, "x": x, "y": y }))
        }
        "avi_annotate_window" => {
            let query = args
                .get("ownerQuery")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            let windows = platform::list_windows();
            let matched = windows.into_iter().find(|w| {
                w.owner_name.to_lowercase().contains(&query)
                    || w.title.to_lowercase().contains(&query)
            });
            if let Some(win) = matched {
                let label = args
                    .get("label")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| win.owner_name.clone());
                let default_accent = default_canvas_accent(&state);
                let color = args
                    .get("color")
                    .and_then(Value::as_str)
                    .unwrap_or(&default_accent)
                    .to_string();
                state.orchestrator.push_annotation(
                    app,
                    CanvasAnnotation {
                        id: Uuid::new_v4().to_string(),
                        kind: AnnotationKind::HighlightRect,
                        x: win.x,
                        y: win.y,
                        width: Some(win.width),
                        height: Some(win.height),
                        to_x: None,
                        to_y: None,
                        points: Vec::new(),
                        label: Some(label),
                        step_number: None,
                        color,
                        expires_at_ms: None,
                    },
                );
                Ok(json!({ "ok": true, "window": win }))
            } else {
                Ok(json!({ "ok": false, "message": "No matching visible window found" }))
            }
        }
        "avi_render_ui" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("avi.")
                .to_string();
            let subtitle = args
                .get("subtitle")
                .and_then(Value::as_str)
                .map(str::to_string);
            let tone = args
                .get("tone")
                .and_then(Value::as_str)
                .unwrap_or("accent")
                .to_string();
            let width = match args.get("size").and_then(Value::as_str) {
                Some("compact") => 290.0,
                Some("wide") => 540.0,
                _ => 360.0,
            };
            let pinned = args.get("pinned").and_then(Value::as_bool).unwrap_or(false);
            let x = args.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = args.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let expires_at_ms = args
                .get("durationMs")
                .and_then(Value::as_u64)
                .map(|d| now_ms() + d);
            let blocks = parse_generative_blocks_args(args)?;

            let card_id = Uuid::new_v4().to_string();
            state.orchestrator.push_generative_card(
                app,
                GenerativeCard {
                    id: card_id.clone(),
                    title: title.clone(),
                    subtitle,
                    display_id: None,
                    x,
                    y,
                    width,
                    pinned,
                    expanded: false,
                    tone,
                    blocks,
                    expires_at_ms,
                    created_at_ms: now_ms(),
                },
            );
            let _ = state.storage.record_audit(
                "orchestration",
                &format!("Rendered generative UI card: {title}"),
                None,
            );
            Ok(json!({ "ok": true, "cardId": card_id }))
        }
        "avi_open_url" => {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AviError::Message("Missing url argument".to_string()))?;
            let app_hint = args.get("app").and_then(Value::as_str);
            let focus_existing = args
                .get("focusExisting")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let check = crate::safety::check_link(url);
            if check.level == crate::safety::TrustLevel::Block {
                return Err(AviError::PermissionDenied(check.reason));
            }

            if focus_existing {
                let host = url
                    .split("://")
                    .nth(1)
                    .unwrap_or(url)
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches("www.")
                    .to_string();
                if !host.is_empty() {
                    if let Ok(Some(tab)) =
                        platform::activate_browser_tab(Some(&host), None, None, app_hint)
                    {
                        let _ = state.storage.record_audit(
                            "orchestration",
                            &format!("Switched to open tab: {}", tab.url),
                            None,
                        );
                        return Ok(json!({ "ok": true, "reusedTab": true, "tab": tab }));
                    }
                }
            }

            platform::open_url(url, app_hint)?;
            tokio::time::sleep(tokio::time::Duration::from_millis(450)).await;
            let active_tabs = platform::list_browser_tabs();
            if let Some(front) = platform::list_windows().into_iter().find(|w| w.layer == 0) {
                let cx = front.x + front.width * 0.5;
                let cy = (front.y + 42.0).min(front.y + front.height * 0.25);
                state.orchestrator.roam_to(
                    app,
                    cx,
                    cy,
                    Some(1200),
                    Some("Opened page".to_string()),
                );
                state
                    .orchestrator
                    .emit_action_pulse(app, cx, cy, default_canvas_accent(&state));
            }
            let _ =
                state
                    .storage
                    .record_audit("orchestration", &format!("Opened URL: {url}"), None);
            Ok(json!({
                "ok": true,
                "reusedTab": false,
                "url": url,
                "activeTabs": active_tabs
            }))
        }
        "avi_list_browser_tabs" => {
            let tabs = platform::list_browser_tabs();
            Ok(json!({ "tabs": tabs }))
        }
        "avi_focus_app" => {
            let query = args
                .get("appQuery")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AviError::Message("Missing appQuery argument".to_string()))?;
            let win = platform::focus_app(query)?;
            if let Some(ref w) = win {
                let cx = w.x + w.width * 0.5;
                let cy = (w.y + 48.0).min(w.y + w.height * 0.3);
                state
                    .orchestrator
                    .roam_to(app, cx, cy, Some(1400), Some(w.owner_name.clone()));
                state
                    .orchestrator
                    .emit_action_pulse(app, cx, cy, default_canvas_accent(&state));
            }
            Ok(json!({ "ok": true, "window": win }))
        }
        "avi_switch_tab" => {
            let query = args.get("query").and_then(Value::as_str);
            let direction = args.get("direction").and_then(Value::as_str);
            let index = args.get("index").and_then(Value::as_u64).map(|n| n as u32);
            let app_query = args.get("appQuery").and_then(Value::as_str);
            let tab = platform::activate_browser_tab(query, direction, index, app_query)?;
            if let Some(first_win) = platform::list_windows().into_iter().find(|w| w.layer == 0) {
                let cx = first_win.x + (first_win.width * 0.38);
                let cy = first_win.y + 22.0;
                state.orchestrator.roam_to(
                    app,
                    cx,
                    cy,
                    Some(950),
                    Some("Switching tab".to_string()),
                );
                state
                    .orchestrator
                    .emit_action_pulse(app, cx, cy, default_canvas_accent(&state));
            }
            Ok(json!({ "ok": true, "tab": tab }))
        }
        "avi_press_key" => {
            let key = args
                .get("key")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AviError::Message("Missing key argument".to_string()))?;
            let modifiers: Vec<String> = args
                .get("modifiers")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let has_primary = modifiers.iter().any(|m| {
                matches!(
                    m.to_ascii_lowercase().as_str(),
                    "primary" | "cmd" | "command" | "meta" | "alt"
                )
            });
            if has_primary && (key.eq_ignore_ascii_case("q") || key.eq_ignore_ascii_case("f4")) {
                return Err(AviError::PermissionDenied(
                    "Blocked automated app quit shortcut for safety.".to_string(),
                ));
            }
            if let Some(front) = platform::list_windows().into_iter().find(|w| w.layer == 0) {
                if crate::safety::is_protected_app(&front.owner_name) {
                    return Err(AviError::PermissionDenied(format!(
                        "{} is protected from automated keyboard shortcuts.",
                        front.owner_name
                    )));
                }
            }
            let trusted = platform::press_shortcut(key, &modifiers)?;
            Ok(
                json!({ "ok": true, "key": key, "modifiers": modifiers, "accessibilityTrusted": trusted }),
            )
        }
        "avi_inspect_screen" => {
            if !settings.privacy.allow_screen_context {
                return Err(AviError::PermissionDenied(
                    "Screen reading is disabled in Settings > Privacy.".to_string(),
                ));
            }
            let window_query = args.get("windowQuery").and_then(Value::as_str);
            let include_image = args
                .get("includeImage")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let app_clone = app.clone();
            let win_owned = window_query.map(str::to_string);
            let inspection = tokio::task::spawn_blocking(move || {
                platform::inspect_screen(&app_clone, win_owned.as_deref(), include_image)
            })
            .await
            .map_err(|e| AviError::Message(format!("Screen inspect task failed: {e}")))??;
            Ok(serde_json::to_value(inspection)?)
        }
        "avi_get_settings" => {
            let providers: Vec<Value> = state
                .storage
                .list_providers()?
                .into_iter()
                .map(|p| {
                    json!({
                        "id": p.id,
                        "name": p.name,
                        "kind": p.kind,
                        "enabled": p.enabled,
                        "defaultModel": p.default_model,
                        "models": p.models.iter().map(|m| json!({ "id": m.id, "name": m.name })).collect::<Vec<_>>()
                    })
                })
                .collect();
            let voices = platform::list_voices(Some(&settings.voice.language));
            Ok(json!({
                "settings": {
                    "theme": settings.theme,
                    "accentColor": settings.accent_color,
                    "glassOpacity": settings.glass_opacity,
                    "activeProviderId": settings.active_provider_id,
                    "activeModelId": settings.active_model_id,
                    "activeProjectDir": settings.active_project_dir,
                    "showDockIcon": settings.show_dock_icon,
                    "launchAtLogin": settings.launch_at_login,
                    "cursorCompanion": settings.cursor_companion,
                    "voice": settings.voice,
                    "shortcuts": settings.shortcuts
                },
                "availableProviders": providers,
                "availableVoices": voices,
                "redacted": ["apiKeys", "secrets", "providerEnvVars", "customHeaders", "mcpServerAuth"]
            }))
        }
        "avi_update_settings" => {
            let valid_provider_ids: Vec<String> = state
                .storage
                .list_providers()?
                .into_iter()
                .map(|p| p.id)
                .collect();
            let (next_settings, changed) =
                apply_safe_settings_patch(&settings, args, &valid_provider_ids)?;
            let saved = commands::apply_and_save_settings(app, &state, next_settings)?;
            let _ = state.storage.record_audit(
                "settings",
                &format!("Updated app settings ({})", changed.join(", ")),
                None,
            );
            Ok(json!({
                "ok": true,
                "updatedFields": changed,
                "settings": {
                    "theme": saved.theme,
                    "accentColor": saved.accent_color,
                    "glassOpacity": saved.glass_opacity,
                    "activeProviderId": saved.active_provider_id,
                    "activeModelId": saved.active_model_id,
                    "activeProjectDir": saved.active_project_dir,
                    "showDockIcon": saved.show_dock_icon,
                    "launchAtLogin": saved.launch_at_login,
                    "cursorCompanion": saved.cursor_companion,
                    "voice": saved.voice,
                    "shortcuts": saved.shortcuts
                }
            }))
        }
        "avi_clear_screen" => {
            state.orchestrator.clear_annotations(app);
            state.orchestrator.return_to_cursor(app);
            Ok(json!({ "ok": true }))
        }
        _ => Err(AviError::NotFound(format!("Unknown desktop tool: {name}"))),
    }
}

pub async fn start_loopback_mcp_server(app: AppHandle) -> AviResult<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| AviError::Message(format!("Failed to bind desktop MCP server: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AviError::Message(e.to_string()))?
        .port();
    let url = format!("http://127.0.0.1:{port}/mcp");

    tauri::async_runtime::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = handle_http_connection(stream, app_clone).await;
            });
        }
    });

    Ok(url)
}

async fn handle_http_connection(stream: TcpStream, app: AppHandle) -> AviResult<()> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut chunked = false;
    loop {
        let mut header_line = String::new();
        if reader.read_line(&mut header_line).await? == 0 {
            break;
        }
        let trimmed = header_line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            } else if key == "transfer-encoding" && val.to_ascii_lowercase().contains("chunked") {
                chunked = true;
            }
        }
    }

    let body_bytes = if chunked {
        read_chunked_body(&mut reader).await?
    } else if content_length > 0 {
        let mut buf = vec![0_u8; content_length.min(4 * 1024 * 1024)];
        reader.read_exact(&mut buf).await?;
        buf
    } else {
        Vec::new()
    };

    if method != "POST" || path != "/mcp" {
        write_http_response(&mut write_half, "404 Not Found", b"").await?;
        return Ok(());
    }

    let Ok(rpc) = serde_json::from_slice::<Value>(&body_bytes) else {
        write_http_response(&mut write_half, "400 Bad Request", b"").await?;
        return Ok(());
    };

    let rpc_method = rpc.get("method").and_then(Value::as_str).unwrap_or("");
    let rpc_id = rpc.get("id").cloned();

    if rpc_id.is_none() || rpc_method.starts_with("notifications/") {
        write_http_response(&mut write_half, "202 Accepted", b"").await?;
        return Ok(());
    }

    let id = rpc_id.unwrap_or(Value::Null);
    let response_json = match rpc_method {
        "server/discover" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "avi-desktop",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": mcp_tools_json() }
        }),
        "tools/call" => {
            let tool_name = rpc
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let args = rpc
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match execute_desktop_tool(&app, tool_name, &args).await {
                Ok(mut out) => {
                    let mut content = Vec::new();
                    if let Some(obj) = out.as_object_mut() {
                        if let Some(Value::String(img_b64)) = obj.remove("imageBase64") {
                            if !img_b64.is_empty() {
                                content.push(json!({
                                    "type": "image",
                                    "data": img_b64,
                                    "mimeType": "image/png"
                                }));
                            }
                        }
                    }
                    content.insert(
                        0,
                        json!({
                            "type": "text",
                            "text": serde_json::to_string(&out).unwrap_or_default()
                        }),
                    );
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "content": content }
                    })
                }
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "isError": true,
                        "content": [{ "type": "text", "text": err.to_string() }]
                    }
                }),
            }
        }
        _ => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
    };

    let bytes = serde_json::to_vec(&response_json)?;
    write_http_response(&mut write_half, "200 OK", &bytes).await?;
    Ok(())
}

async fn read_chunked_body<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> AviResult<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        if reader.read_line(&mut size_line).await? == 0 {
            break;
        }
        let hex_str = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(hex_str, 16).unwrap_or(0);
        if size == 0 {
            let mut trailer = String::new();
            let _ = reader.read_line(&mut trailer).await;
            break;
        }
        let mut chunk = vec![0_u8; size];
        reader.read_exact(&mut chunk).await?;
        out.extend_from_slice(&chunk);
        let mut crlf = [0_u8; 2];
        let _ = reader.read_exact(&mut crlf).await;
    }
    Ok(out)
}

async fn write_http_response(
    write_half: &mut tokio::net::tcp::OwnedWriteHalf,
    status: &str,
    body: &[u8],
) -> AviResult<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    write_half.write_all(header.as_bytes()).await?;
    if !body.is_empty() {
        write_half.write_all(body).await?;
    }
    write_half.flush().await?;
    Ok(())
}
