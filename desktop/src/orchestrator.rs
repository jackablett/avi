use crate::error::AviResult;
use crate::models::{
    AnnotationKind, AppSettings, AppStateKind, CanvasAnnotation, CanvasSnapshot, DisplayInfo,
    GenerativeCard, HitRect, OrbBehavior, OrbSnapshot, Point2D, TaskTrail,
};
use crate::platform::{self, ORB_WINDOW_SIZE};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

pub struct Orchestrator {
    inner: Arc<Mutex<OrchestratorInner>>,
}

struct OrchestratorInner {
    orb: OrbSnapshot,
    canvas: CanvasSnapshot,
    settings: AppSettings,
    roam_until_ms: Option<u64>,
    orbit_phase: f64,
    idle_phase: f64,
    last_cursor: (f64, f64),
    last_cursor_moved_ms: u64,
    orbit_center: Option<(f64, f64)>,
    last_canvas_display_id: Option<String>,
    last_emitted_state: AppStateKind,
    last_emitted_behavior: OrbBehavior,
    last_orb_emit_pos: (f64, f64),
    last_orb_emit_ms: u64,
    last_positioned_orb: Option<(f64, f64)>,
    cached_displays: Vec<DisplayInfo>,
    last_displays_refresh_ms: u64,
    hit_rects: Vec<HitRect>,
    last_canvas_interactive: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Orchestrator {
    pub fn new(settings: AppSettings) -> Self {
        let visible = settings.onboarding_completed && settings.cursor_companion.enabled;
        let scale = settings.cursor_companion.orb_scale;
        Self {
            inner: Arc::new(Mutex::new(OrchestratorInner {
                orb: OrbSnapshot {
                    state: AppStateKind::Idle,
                    behavior: OrbBehavior::FollowCursor,
                    status_label: None,
                    visible,
                    cursor_x: 320.0,
                    cursor_y: 240.0,
                    orb_x: 320.0,
                    orb_y: 240.0,
                    target_x: None,
                    target_y: None,
                    scale,
                    docked: false,
                },
                canvas: CanvasSnapshot {
                    interactive: false,
                    display_id: None,
                    display_x: 0.0,
                    display_y: 0.0,
                    display_width: 1440.0,
                    display_height: 900.0,
                    safe_top: 0.0,
                    safe_right: 0.0,
                    safe_bottom: 0.0,
                    safe_left: 0.0,
                    corner_radius: 0.0,
                    annotations: Vec::new(),
                    trail_points: Vec::new(),
                    cards: Vec::new(),
                    task_trail: None,
                },
                settings,
                roam_until_ms: None,
                orbit_phase: 0.0,
                idle_phase: 0.0,
                last_cursor: (320.0, 240.0),
                last_cursor_moved_ms: now_ms(),
                orbit_center: None,
                last_canvas_display_id: None,
                last_emitted_state: AppStateKind::Idle,
                last_emitted_behavior: OrbBehavior::FollowCursor,
                last_orb_emit_pos: (320.0, 240.0),
                last_orb_emit_ms: now_ms(),
                last_positioned_orb: None,
                cached_displays: Vec::new(),
                last_displays_refresh_ms: 0,
                hit_rects: Vec::new(),
                last_canvas_interactive: false,
            })),
        }
    }

    pub fn update_settings(&self, app: &AppHandle, settings: AppSettings) {
        let onboarding_open = app
            .get_webview_window("onboarding")
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);
        let mut emit_orb = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.orb.visible = settings.onboarding_completed
                && settings.cursor_companion.enabled
                && !onboarding_open;
            guard.orb.scale = settings.cursor_companion.orb_scale;
            guard.settings = settings;
            emit_orb = Some(guard.orb.clone());
        }
        if let Some(orb_win) = app.get_webview_window("orb") {
            let visible = emit_orb.as_ref().map(|o| o.visible).unwrap_or(false);
            let _ = app.run_on_main_thread(move || {
                if visible {
                    let _ = orb_win.show();
                } else {
                    let _ = orb_win.hide();
                }
            });
        }
        if let Some(orb) = emit_orb {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub fn set_state(&self, app: &AppHandle, state: AppStateKind, label: Option<String>) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.orb.state = state;
            guard.orb.status_label = label;
            if matches!(state, AppStateKind::Thinking | AppStateKind::Executing)
                && guard.settings.cursor_companion.allow_autonomous_roaming
            {
                if guard.orb.behavior == OrbBehavior::FollowCursor {
                    guard.orb.behavior = OrbBehavior::Orbiting;
                    guard.orbit_center = Some((guard.orb.cursor_x, guard.orb.cursor_y));
                }
            } else if matches!(
                state,
                AppStateKind::Idle | AppStateKind::Completed | AppStateKind::Error
            ) && guard.roam_until_ms.is_none()
            {
                guard.orb.behavior = OrbBehavior::FollowCursor;
                guard.orb.target_x = None;
                guard.orb.target_y = None;
                guard.orbit_center = None;
            }
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub fn dock_orb(&self, app: &AppHandle, x: f64, y: f64) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.orb.visible || !guard.settings.onboarding_completed {
                return;
            }
            guard.orb.docked = true;
            guard.orb.status_label = None;
            guard.orb.behavior = OrbBehavior::RoamingToTarget;
            guard.orb.target_x = Some(x);
            guard.orb.target_y = Some(y);
            guard.roam_until_ms = None;
            guard.orbit_center = None;
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub fn undock_orb(&self, app: &AppHandle) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.orb.docked {
                return;
            }
            guard.orb.docked = false;
            guard.orb.target_x = None;
            guard.orb.target_y = None;
            guard.roam_until_ms = None;
            guard.orbit_center = None;
            guard.orb.behavior = if matches!(
                guard.orb.state,
                AppStateKind::Thinking | AppStateKind::Executing
            ) && guard.settings.cursor_companion.allow_autonomous_roaming
            {
                OrbBehavior::Orbiting
            } else {
                OrbBehavior::FollowCursor
            };
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub fn roam_to(
        &self,
        app: &AppHandle,
        x: f64,
        y: f64,
        duration_ms: Option<u64>,
        label: Option<String>,
    ) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.orb.behavior = OrbBehavior::RoamingToTarget;
            guard.orb.target_x = Some(x);
            guard.orb.target_y = Some(y);
            if let Some(l) = label {
                guard.orb.status_label = Some(l);
            }
            guard.roam_until_ms = Some(now_ms() + duration_ms.unwrap_or(5000));
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    fn spawn_roam_waypoints(
        inner: &Arc<Mutex<OrchestratorInner>>,
        app: &AppHandle,
        waypoints: Vec<(f64, f64, u64)>,
        hold_after_ms: u64,
    ) {
        let inner_arc = Arc::clone(inner);
        let app_clone = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut prev_ms = 0u64;
            for (idx, (wx, wy, at_ms)) in waypoints.into_iter().enumerate() {
                let wait = at_ms.saturating_sub(prev_ms);
                prev_ms = at_ms;
                if wait > 0 {
                    tokio::time::sleep(tokio::time::Duration::from_millis(wait)).await;
                }
                let snap = {
                    let Ok(mut guard) = inner_arc.lock() else {
                        return;
                    };
                    if idx > 0 && guard.roam_until_ms.is_none() {
                        return;
                    }
                    guard.orb.state = AppStateKind::Executing;
                    guard.orb.docked = false;
                    guard.orb.status_label = None;
                    guard.orb.behavior = OrbBehavior::RoamingToTarget;
                    guard.orb.target_x = Some(wx);
                    guard.orb.target_y = Some(wy);
                    guard.roam_until_ms = Some(now_ms() + hold_after_ms);
                    guard.orb.clone()
                };
                let _ = app_clone.emit("avi://orb", snap);
            }
        });
    }

    pub fn return_to_cursor(&self, app: &AppHandle) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.orb.docked = false;
            guard.orb.behavior = OrbBehavior::FollowCursor;
            guard.orb.target_x = None;
            guard.orb.target_y = None;
            guard.roam_until_ms = None;
            guard.orbit_center = None;
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub async fn animate_cursor_to(
        &self,
        app: &AppHandle,
        target_x: f64,
        target_y: f64,
        label: Option<String>,
    ) -> AviResult<()> {
        let (start_x, start_y) = platform::get_cursor_position().unwrap_or((target_x, target_y));
        let dx = target_x - start_x;
        let dy = target_y - start_y;
        let dist = dx.hypot(dy);
        if dist < 2.0 {
            platform::move_mouse(target_x, target_y)?;
            return Ok(());
        }

        let duration_ms = (135.0 + dist * 0.24).clamp(135.0, 440.0);
        let steps = (duration_ms / 9.0).round().clamp(16.0, 48.0) as usize;
        let step_ms = ((duration_ms / (steps as f64)).round() as u64).max(7);
        self.roam_to(
            app,
            target_x,
            target_y,
            Some(duration_ms as u64 + 1600),
            label,
        );

        let inv_dist = 1.0 / dist;
        let perp_x = -dy * inv_dist;
        let perp_y = dx * inv_dist;
        let arc_amp = (dist * 0.055).clamp(0.0, 24.0);
        let mid_x = (start_x + target_x) * 0.5 + perp_x * arc_amp;
        let mid_y = (start_y + target_y) * 0.5 + perp_y * arc_amp;

        for step in 1..=steps {
            let raw_t = (step as f64) / (steps as f64);
            let t = raw_t * raw_t * raw_t * (raw_t * (raw_t * 6.0 - 15.0) + 10.0);
            let mt = 1.0 - t;
            let ix = mt * mt * start_x + 2.0 * mt * t * mid_x + t * t * target_x;
            let iy = mt * mt * start_y + 2.0 * mt * t * mid_y + t * t * target_y;
            platform::move_mouse(ix, iy)?;
            tokio::time::sleep(tokio::time::Duration::from_millis(step_ms)).await;
        }
        Ok(())
    }

    pub fn emit_action_pulse(&self, app: &AppHandle, x: f64, y: f64, color: String) {
        self.push_annotation(
            app,
            CanvasAnnotation {
                id: Uuid::new_v4().to_string(),
                kind: AnnotationKind::SpotlightRing,
                x,
                y,
                width: Some(24.0),
                height: Some(24.0),
                to_x: None,
                to_y: None,
                points: Vec::new(),
                label: None,
                step_number: None,
                color,
                expires_at_ms: Some(now_ms() + 480),
            },
        );
    }

    pub async fn smooth_scroll(
        &self,
        app: &AppHandle,
        x: Option<f64>,
        y: Option<f64>,
        delta_y: i32,
    ) -> AviResult<bool> {
        if let (Some(px), Some(py)) = (x, y) {
            self.animate_cursor_to(app, px, py, Some("Scrolling".to_string()))
                .await?;
        }
        let ticks = (delta_y.abs().clamp(1, 24) / 2).clamp(1, 6);
        let per_tick = if delta_y >= 0 {
            (delta_y / ticks).max(1)
        } else {
            (delta_y / ticks).min(-1)
        };
        let mut remainder = delta_y;
        let mut trusted = true;
        for idx in 0..ticks {
            let chunk = if idx + 1 == ticks {
                remainder
            } else {
                remainder -= per_tick;
                per_tick
            };
            if chunk != 0 {
                trusted = platform::scroll_mouse(None, None, chunk)?;
                tokio::time::sleep(tokio::time::Duration::from_millis(16)).await;
            }
        }
        Ok(trusted)
    }

    pub fn hide_orb(&self, app: &AppHandle) {
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.orb.visible = false;
            guard.orb.docked = false;
            guard.orb.status_label = None;
            guard.orb.target_x = None;
            guard.orb.target_y = None;
            guard.roam_until_ms = None;
            guard.orbit_center = None;
            guard.canvas.trail_points.clear();
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb_win) = app.get_webview_window("orb") {
            let _ = app.run_on_main_thread(move || {
                let _ = orb_win.hide();
            });
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
    }

    pub fn launch_from_onboarding(
        &self,
        app: &AppHandle,
        origin_x: Option<f64>,
        origin_y: Option<f64>,
    ) {
        let displays = platform::list_displays(app);
        let fallback_center = displays
            .first()
            .map(|d| (d.x + d.width / 2.0, d.y + d.height / 2.0))
            .unwrap_or((640.0, 420.0));
        let ox = origin_x.unwrap_or(fallback_center.0);
        let oy = origin_y.unwrap_or(fallback_center.1);
        let half = ORB_WINDOW_SIZE / 2.0;

        let (snapshot, should_show) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let enabled =
                guard.settings.onboarding_completed && guard.settings.cursor_companion.enabled;
            guard.orb.visible = enabled;
            guard.orb.docked = false;
            guard.orb.behavior = OrbBehavior::FollowCursor;
            guard.orb.target_x = None;
            guard.orb.target_y = None;
            guard.roam_until_ms = None;
            guard.orbit_center = None;
            guard.canvas.trail_points.clear();
            if enabled {
                guard.orb.orb_x = ox - half;
                guard.orb.orb_y = oy - half;
                guard.orb.state = AppStateKind::Completed;
                guard.orb.status_label = Some("Ready".to_string());
                guard.last_emitted_state = AppStateKind::Completed;
                guard.last_emitted_behavior = OrbBehavior::FollowCursor;
                guard.last_orb_emit_pos = (guard.orb.orb_x, guard.orb.orb_y);
                guard.last_orb_emit_ms = now_ms();
            }
            (guard.orb.clone(), enabled)
        };

        if let Some(orb_win) = app.get_webview_window("orb") {
            let start_x = snapshot.orb_x;
            let start_y = snapshot.orb_y;
            let _ = app.run_on_main_thread(move || {
                if should_show {
                    platform::position_window_top_left(&orb_win, start_x, start_y);
                    let _ = orb_win.show();
                } else {
                    let _ = orb_win.hide();
                }
            });
        }

        let _ = app.emit("avi://orb", snapshot);

        if should_show {
            self.emit_action_pulse(app, ox, oy, "#30D158".to_string());
            let inner_arc = Arc::clone(&self.inner);
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(tokio::time::Duration::from_millis(1100)).await;
                let settle = {
                    let Ok(mut guard) = inner_arc.lock() else {
                        return;
                    };
                    if guard.orb.state == AppStateKind::Completed {
                        guard.orb.state = AppStateKind::Idle;
                        guard.orb.status_label = None;
                        Some(guard.orb.clone())
                    } else {
                        None
                    }
                };
                if let Some(orb) = settle {
                    let _ = app_clone.emit("avi://orb", orb);
                }
            });
        }
    }

    pub fn toggle_orb_visible(&self, app: &AppHandle) -> bool {
        let mut next = false;
        let mut snapshot = None;
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.settings.onboarding_completed {
                guard.orb.visible = false;
                next = false;
            } else {
                guard.orb.visible = !guard.orb.visible;
                next = guard.orb.visible;
            }
            snapshot = Some(guard.orb.clone());
        }
        if let Some(orb_win) = app.get_webview_window("orb") {
            let _ = app.run_on_main_thread(move || {
                if next {
                    let _ = orb_win.show();
                } else {
                    let _ = orb_win.hide();
                }
            });
        }
        if let Some(orb) = snapshot {
            let _ = app.emit("avi://orb", orb);
        }
        next
    }

    pub fn set_canvas_interactive(&self, app: &AppHandle, interactive: bool) {
        let mut snap = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.canvas.interactive = interactive;
            snap = Some(guard.canvas.clone());
        }
        if let Some(canvas_win) = app.get_webview_window("canvas") {
            let _ = app.run_on_main_thread(move || {
                platform::set_window_click_through(&canvas_win, !interactive);
                if interactive {
                    let _ = canvas_win.show();
                    let _ = canvas_win.set_focus();
                }
            });
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn push_annotation(&self, app: &AppHandle, annotation: CanvasAnnotation) {
        self.push_annotations_batch(app, vec![annotation]);
    }

    pub fn push_annotations_batch(&self, app: &AppHandle, mut items: Vec<CanvasAnnotation>) {
        if items.is_empty() {
            return;
        }
        let mut focus_point: Option<(f64, f64, Option<String>)> = None;
        for annotation in &mut items {
            if annotation.id.is_empty() {
                annotation.id = Uuid::new_v4().to_string();
            }
            if annotation.color.is_empty() {
                annotation.color = "#0A84FF".to_string();
            }
            if focus_point.is_none() {
                let fx = annotation.x + annotation.width.unwrap_or(0.0) / 2.0;
                let fy = annotation.y;
                focus_point = Some((fx, fy, annotation.label.clone()));
            }
        }

        let mut snap = None;
        let mut waypoints: Vec<(f64, f64, u64)> = Vec::new();
        let mut orb_visible = false;
        if let Ok(mut guard) = self.inner.lock() {
            orb_visible = guard.orb.visible;
            if orb_visible {
                if let Some(first) = items.first() {
                    match first.kind {
                        AnnotationKind::ArrowPointer => {
                            let tx = first.to_x.unwrap_or(first.x + 80.0);
                            let ty = first.to_y.unwrap_or(first.y + 80.0);
                            waypoints.push((first.x, first.y, 0));
                            waypoints.push((tx, ty, 240));
                            waypoints.push((tx + 24.0, (ty - 16.0).max(24.0), 460));
                        }
                        AnnotationKind::HighlightRect | AnnotationKind::CardPanel => {
                            let w = first.width.unwrap_or(140.0);
                            let h = first.height.unwrap_or(80.0);
                            waypoints.push((first.x, first.y, 0));
                            waypoints.push((first.x + w, first.y + h, 240));
                            waypoints.push((first.x + w + 20.0, first.y + 18.0, 480));
                        }
                        AnnotationKind::FreehandPath if first.points.len() >= 2 => {
                            let p0 = &first.points[0];
                            let pm = &first.points[first.points.len() / 2];
                            let p1 = &first.points[first.points.len() - 1];
                            waypoints.push((p0.x, p0.y, 0));
                            waypoints.push((pm.x, pm.y, 180));
                            waypoints.push((p1.x, p1.y, 360));
                        }
                        _ => {
                            if let Some((fx, fy, _)) = focus_point {
                                waypoints.push((fx, fy, 0));
                            }
                        }
                    }
                }
            }
            guard.canvas.annotations.extend(items);
            snap = Some(guard.canvas.clone());
        }
        if orb_visible && !waypoints.is_empty() {
            Self::spawn_roam_waypoints(&self.inner, app, waypoints, 1800);
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn add_freehand_stroke(
        &self,
        app: &AppHandle,
        points: Vec<Point2D>,
        color: String,
        label: Option<String>,
    ) {
        if points.len() < 2 {
            return;
        }
        let first = points[0].clone();
        self.push_annotation(
            app,
            CanvasAnnotation {
                id: Uuid::new_v4().to_string(),
                kind: AnnotationKind::FreehandPath,
                x: first.x,
                y: first.y,
                width: None,
                height: None,
                to_x: None,
                to_y: None,
                points,
                label,
                step_number: None,
                color,
                expires_at_ms: None,
            },
        );
    }

    pub fn clear_annotations(&self, app: &AppHandle) {
        let mut snap = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.canvas.annotations.clear();
            guard.canvas.cards.clear();
            guard.canvas.task_trail = None;
            guard.hit_rects.clear();
            snap = Some(guard.canvas.clone());
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn update_canvas_hit_rects(&self, rects: Vec<HitRect>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.hit_rects = rects;
        }
    }

    pub fn push_generative_card(&self, app: &AppHandle, mut card: GenerativeCard) {
        if card.id.is_empty() {
            card.id = Uuid::new_v4().to_string();
        }
        if card.created_at_ms == 0 {
            card.created_at_ms = now_ms();
        }
        if card.width <= 0.0 {
            card.width = 340.0;
        }

        let displays = platform::list_displays(app);
        let windows = platform::list_windows();

        let (roam_target, snap) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let half = ORB_WINDOW_SIZE / 2.0;
            let ref_x = guard.orb.cursor_x.max(guard.orb.orb_x + half);
            let ref_y = guard.orb.cursor_y.max(guard.orb.orb_y + half);
            let disp = platform::find_display_for_point(&displays, ref_x, ref_y)
                .or_else(|| displays.first().cloned());
            if card.display_id.is_none() {
                card.display_id = disp.as_ref().map(|d| d.id.clone());
            }

            let unpinned_indices: Vec<usize> = guard
                .canvas
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.pinned && c.display_id == card.display_id)
                .map(|(idx, _)| idx)
                .collect();
            if unpinned_indices.len() >= 6 {
                if let Some(&first_unpinned) = unpinned_indices.first() {
                    guard.canvas.cards.remove(first_unpinned);
                }
            }

            if card.x <= 0.0 && card.y <= 0.0 {
                let (dx, dy, dw, dh) = disp
                    .map(|d| (d.visible_x, d.visible_y, d.visible_width, d.visible_height))
                    .unwrap_or((
                        guard.canvas.display_x + 16.0,
                        guard.canvas.display_y + 36.0,
                        guard.canvas.display_width.max(1000.0),
                        guard.canvas.display_height.max(700.0),
                    ));
                let est_h = (120.0 + card.blocks.len() as f64 * 90.0).min(460.0);
                let front_win = windows.iter().find(|w| {
                    !w.owner_name.eq_ignore_ascii_case("avi")
                        && !w.owner_name.eq_ignore_ascii_case("avi.")
                        && w.width > 240.0
                        && w.height > 180.0
                });
                let mut candidates_x = Vec::new();
                if let Some(fw) = front_win {
                    let right_spot = fw.x + fw.width + 18.0;
                    if right_spot + card.width + 16.0 <= dx + dw {
                        candidates_x.push(right_spot);
                    }
                    let left_spot = fw.x - card.width - 18.0;
                    if left_spot >= dx + 16.0 {
                        candidates_x.push(left_spot);
                    }
                }
                candidates_x.push(dx + dw - card.width - 20.0);
                candidates_x.push(dx + dw - card.width * 2.0 - 36.0);
                candidates_x.push(dx + 20.0);

                let mut placed = None;
                'outer: for cand_x in candidates_x {
                    let cx = cand_x.clamp(dx + 20.0, (dx + dw - card.width - 20.0).max(dx + 20.0));
                    let mut cy = dy + 42.0;
                    while cy + est_h <= dy + dh - 24.0 {
                        let overlaps = guard.canvas.cards.iter().any(|existing| {
                            let eh = (140.0 + existing.blocks.len() as f64 * 85.0).min(460.0);
                            cx < existing.x + existing.width + 14.0
                                && cx + card.width + 14.0 > existing.x
                                && cy < existing.y + eh + 14.0
                                && cy + est_h + 14.0 > existing.y
                        });
                        if !overlaps {
                            placed = Some((cx, cy));
                            break 'outer;
                        }
                        cy += 48.0;
                    }
                }
                let (px, py) = placed.unwrap_or((
                    (dx + dw - card.width - 28.0).max(dx + 20.0),
                    dy + 48.0 + (guard.canvas.cards.len() as f64 * 28.0),
                ));
                card.x = px;
                card.y = py;
            }

            let build_waypoints = if guard.orb.visible {
                let est_h = (120.0 + card.blocks.len() as f64 * 90.0).min(460.0);
                vec![
                    (card.x + 6.0, card.y + 6.0, 0),
                    (card.x + card.width * 0.56, card.y + est_h * 0.44, 210),
                    (card.x + card.width - 6.0, card.y + est_h * 0.78, 420),
                    (card.x + card.width + 24.0, card.y + 26.0, 640),
                ]
            } else {
                Vec::new()
            };
            let orb_visible = guard.orb.visible;
            guard.canvas.cards.push(card);
            ((orb_visible, build_waypoints), guard.canvas.clone())
        };

        if roam_target.0 && !roam_target.1.is_empty() {
            Self::spawn_roam_waypoints(&self.inner, app, roam_target.1, 1750);
        }
        let _ = app.emit("avi://canvas", snap);
    }

    pub fn update_generative_card(
        &self,
        app: &AppHandle,
        id: &str,
        x: Option<f64>,
        y: Option<f64>,
        pinned: Option<bool>,
        expanded: Option<bool>,
    ) {
        let mut snap = None;
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(card) = guard.canvas.cards.iter_mut().find(|c| c.id == id) {
                if let Some(nx) = x {
                    card.x = nx;
                }
                if let Some(ny) = y {
                    card.y = ny;
                }
                if let Some(p) = pinned {
                    card.pinned = p;
                }
                if let Some(e) = expanded {
                    card.expanded = e;
                }
                snap = Some(guard.canvas.clone());
            }
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn dismiss_generative_card(&self, app: &AppHandle, id: &str) {
        let mut snap = None;
        if let Ok(mut guard) = self.inner.lock() {
            let before = guard.canvas.cards.len();
            guard.canvas.cards.retain(|c| c.id != id);
            if guard.canvas.cards.len() != before {
                snap = Some(guard.canvas.clone());
            }
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn set_task_trail(&self, app: &AppHandle, trail: Option<TaskTrail>) {
        let mut snap = None;
        if let Ok(mut guard) = self.inner.lock() {
            guard.canvas.task_trail = trail;
            snap = Some(guard.canvas.clone());
        }
        if let Some(c) = snap {
            let _ = app.emit("avi://canvas", c);
        }
    }

    pub fn orb_snapshot(&self) -> OrbSnapshot {
        self.inner
            .lock()
            .map(|g| g.orb.clone())
            .unwrap_or(OrbSnapshot {
                state: AppStateKind::Idle,
                behavior: OrbBehavior::FollowCursor,
                status_label: None,
                visible: true,
                cursor_x: 0.0,
                cursor_y: 0.0,
                orb_x: 0.0,
                orb_y: 0.0,
                target_x: None,
                target_y: None,
                scale: 1.0,
                docked: false,
            })
    }

    pub fn canvas_snapshot(&self) -> CanvasSnapshot {
        self.inner
            .lock()
            .map(|g| g.canvas.clone())
            .unwrap_or(CanvasSnapshot {
                interactive: false,
                display_id: None,
                display_x: 0.0,
                display_y: 0.0,
                display_width: 1440.0,
                display_height: 900.0,
                safe_top: 0.0,
                safe_right: 0.0,
                safe_bottom: 0.0,
                safe_left: 0.0,
                corner_radius: 0.0,
                annotations: Vec::new(),
                trail_points: Vec::new(),
                cards: Vec::new(),
                task_trail: None,
            })
    }

    pub fn start_loop(&self, app: AppHandle) {
        let inner = Arc::clone(&self.inner);
        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(tokio::time::Duration::from_millis(16));
            loop {
                ticker.tick().await;
                let app_clone = app.clone();
                let inner_clone = Arc::clone(&inner);
                let _ = app.run_on_main_thread(move || {
                    tick_on_main(&app_clone, &inner_clone);
                });
            }
        });
    }
}

fn tick_on_main(app: &AppHandle, inner: &Arc<Mutex<OrchestratorInner>>) {
    let cursor =
        platform::get_cursor_position().or_else(|| app.cursor_position().ok().map(|p| (p.x, p.y)));
    let now = now_ms();

    let need_display_refresh = inner
        .lock()
        .map(|g| {
            g.cached_displays.is_empty() || now.saturating_sub(g.last_displays_refresh_ms) >= 1000
        })
        .unwrap_or(true);
    let refreshed_displays = if need_display_refresh {
        Some(platform::list_displays(app))
    } else {
        None
    };

    let (orb_pos, orb_visible, canvas_update, orb_event, display_resize, click_through_change) = {
        let Ok(mut guard) = inner.lock() else {
            return;
        };

        if let Some(d) = refreshed_displays {
            guard.cached_displays = d;
            guard.last_displays_refresh_ms = now;
        }
        let displays = guard.cached_displays.clone();

        if let Some((cx, cy)) = cursor {
            if (cx - guard.last_cursor.0).abs() > 1.2 || (cy - guard.last_cursor.1).abs() > 1.2 {
                guard.last_cursor = (cx, cy);
                guard.last_cursor_moved_ms = now;
            }
            guard.orb.cursor_x = cx;
            guard.orb.cursor_y = cy;
        }
        guard.idle_phase += 0.035;

        if let Some(until) = guard.roam_until_ms {
            if now >= until {
                guard.roam_until_ms = None;
                guard.orb.target_x = None;
                guard.orb.target_y = None;
                guard.orb.behavior =
                    if matches!(
                        guard.orb.state,
                        AppStateKind::Thinking | AppStateKind::Executing
                    ) && guard.settings.cursor_companion.allow_autonomous_roaming
                    {
                        OrbBehavior::Orbiting
                    } else {
                        OrbBehavior::FollowCursor
                    };
            }
        }

        let half = ORB_WINDOW_SIZE / 2.0;
        let (target_x, target_y) = match guard.orb.behavior {
            OrbBehavior::RoamingToTarget => {
                if let (Some(tx), Some(ty)) = (guard.orb.target_x, guard.orb.target_y) {
                    (tx - half, ty - half)
                } else {
                    platform::compute_orb_target(
                        guard.orb.cursor_x,
                        guard.orb.cursor_y,
                        &guard.settings.cursor_companion,
                    )
                }
            }
            OrbBehavior::Orbiting => {
                guard.orbit_phase += 0.045;
                let (cx, cy) = guard
                    .orbit_center
                    .unwrap_or((guard.orb.cursor_x, guard.orb.cursor_y));
                let radius = 34.0;
                let ox = cx + guard.orbit_phase.cos() * radius - half;
                let oy = cy + guard.orbit_phase.sin() * radius - half;
                (ox, oy)
            }
            OrbBehavior::FollowCursor => {
                if guard.settings.cursor_companion.follow_cursor {
                    let (base_x, base_y) = platform::compute_orb_target(
                        guard.orb.cursor_x,
                        guard.orb.cursor_y,
                        &guard.settings.cursor_companion,
                    );
                    if guard.settings.cursor_companion.allow_autonomous_roaming
                        && now.saturating_sub(guard.last_cursor_moved_ms) > 1600
                    {
                        let p = guard.idle_phase;
                        let bob_x = (p * 0.65).sin() * 4.5 + (p * 1.35).sin() * 1.4;
                        let bob_y =
                            (p * 0.92).cos() * 3.4 - ((p * 0.35).sin().max(0.0)).powi(3) * 5.0;
                        (base_x + bob_x, base_y + bob_y)
                    } else {
                        (base_x, base_y)
                    }
                } else {
                    (guard.orb.orb_x, guard.orb.orb_y)
                }
            }
        };

        let smoothing = if guard.orb.docked {
            0.46
        } else if guard.orb.behavior == OrbBehavior::RoamingToTarget {
            0.22
        } else {
            guard.settings.cursor_companion.smoothing
        };
        let prev_orb_x = guard.orb.orb_x;
        let prev_orb_y = guard.orb.orb_y;
        guard.orb.orb_x = platform::smooth_step(guard.orb.orb_x, target_x, smoothing);
        guard.orb.orb_y = platform::smooth_step(guard.orb.orb_y, target_y, smoothing);

        let step_dist = (guard.orb.orb_x - prev_orb_x).hypot(guard.orb.orb_y - prev_orb_y);
        let target_dist = (target_x - guard.orb.orb_x).hypot(target_y - guard.orb.orb_y);
        let active_glide = guard.orb.behavior != OrbBehavior::FollowCursor
            || step_dist > 5.0
            || target_dist > 26.0;

        let trail_changed = if !guard.orb.visible
            || !guard.settings.cursor_companion.trail_enabled
            || guard.orb.docked
        {
            if !guard.canvas.trail_points.is_empty() {
                guard.canvas.trail_points.clear();
                true
            } else {
                false
            }
        } else if active_glide {
            let pt = Point2D {
                x: guard.orb.orb_x + half,
                y: guard.orb.orb_y + half,
            };
            let should_push = guard
                .canvas
                .trail_points
                .last()
                .map(|last| (pt.x - last.x).hypot(pt.y - last.y) >= 3.0)
                .unwrap_or(true);
            if should_push {
                guard.canvas.trail_points.push(pt);
                if guard.canvas.trail_points.len() > 18 {
                    let excess = guard.canvas.trail_points.len() - 18;
                    guard.canvas.trail_points.drain(..excess);
                }
                true
            } else {
                false
            }
        } else if !guard.canvas.trail_points.is_empty() {
            let drop_count = guard.canvas.trail_points.len().min(2);
            guard.canvas.trail_points.drain(..drop_count);
            true
        } else {
            false
        };

        let before_len = guard.canvas.annotations.len();
        guard
            .canvas
            .annotations
            .retain(|a| a.expires_at_ms.map(|exp| now < exp).unwrap_or(true));
        let before_cards = guard.canvas.cards.len();
        guard
            .canvas
            .cards
            .retain(|c| c.pinned || c.expires_at_ms.map(|exp| now < exp).unwrap_or(true));
        let trail_expired = guard
            .canvas
            .task_trail
            .as_ref()
            .and_then(|t| t.expires_at_ms)
            .map(|exp| now >= exp)
            .unwrap_or(false);
        if trail_expired {
            guard.canvas.task_trail = None;
        }
        let expired = guard.canvas.annotations.len() != before_len
            || guard.canvas.cards.len() != before_cards
            || trail_expired;

        let over_hit = guard.hit_rects.iter().any(|r| {
            guard.orb.cursor_x >= r.x
                && guard.orb.cursor_x <= r.x + r.width
                && guard.orb.cursor_y >= r.y
                && guard.orb.cursor_y <= r.y + r.height
        });
        let want_interactive = guard.canvas.interactive || over_hit;
        let click_through_change = if want_interactive != guard.last_canvas_interactive {
            guard.last_canvas_interactive = want_interactive;
            Some(!want_interactive)
        } else {
            None
        };

        let active_x = guard.orb.orb_x + half;
        let active_y = guard.orb.orb_y + half;
        let active_display = platform::find_display_for_point(&displays, active_x, active_y);
        let mut resize_needed = None;
        let mut metrics_changed = false;
        if let Some(disp) = active_display {
            let bounds_changed = guard.last_canvas_display_id.as_deref() != Some(disp.id.as_str())
                || (guard.canvas.display_x - disp.x).abs() > 1.0
                || (guard.canvas.display_y - disp.y).abs() > 1.0
                || (guard.canvas.display_width - disp.width).abs() > 1.0
                || (guard.canvas.display_height - disp.height).abs() > 1.0;
            let safe_changed = (guard.canvas.safe_top - disp.safe_top).abs() > 0.5
                || (guard.canvas.safe_right - disp.safe_right).abs() > 0.5
                || (guard.canvas.safe_bottom - disp.safe_bottom).abs() > 0.5
                || (guard.canvas.safe_left - disp.safe_left).abs() > 0.5
                || (guard.canvas.corner_radius - disp.corner_radius).abs() > 0.5;
            if bounds_changed || safe_changed {
                guard.last_canvas_display_id = Some(disp.id.clone());
                guard.canvas.display_id = Some(disp.id.clone());
                guard.canvas.display_x = disp.x;
                guard.canvas.display_y = disp.y;
                guard.canvas.display_width = disp.width;
                guard.canvas.display_height = disp.height;
                guard.canvas.safe_top = disp.safe_top;
                guard.canvas.safe_right = disp.safe_right;
                guard.canvas.safe_bottom = disp.safe_bottom;
                guard.canvas.safe_left = disp.safe_left;
                guard.canvas.corner_radius = disp.corner_radius;
                metrics_changed = true;
                if bounds_changed {
                    resize_needed = Some(disp);
                }
            }
        }

        let state_changed = guard.last_emitted_state != guard.orb.state
            || guard.last_emitted_behavior != guard.orb.behavior;
        let moved_enough = ((guard.orb.orb_x - guard.last_orb_emit_pos.0).abs()
            + (guard.orb.orb_y - guard.last_orb_emit_pos.1).abs())
            > 8.0
            && now.saturating_sub(guard.last_orb_emit_ms) >= 65;
        let should_emit_orb = state_changed || moved_enough;
        if should_emit_orb {
            guard.last_emitted_state = guard.orb.state;
            guard.last_emitted_behavior = guard.orb.behavior;
            guard.last_orb_emit_pos = (guard.orb.orb_x, guard.orb.orb_y);
            guard.last_orb_emit_ms = now;
        }

        let should_move_orb = guard.orb.visible
            && guard
                .last_positioned_orb
                .map(|(lx, ly)| {
                    (guard.orb.orb_x - lx).abs() > 0.35 || (guard.orb.orb_y - ly).abs() > 0.35
                })
                .unwrap_or(true);
        let orb_move_target = if should_move_orb {
            guard.last_positioned_orb = Some((guard.orb.orb_x, guard.orb.orb_y));
            Some((guard.orb.orb_x, guard.orb.orb_y))
        } else {
            None
        };

        (
            orb_move_target,
            guard.orb.visible,
            if expired || metrics_changed || trail_changed {
                Some(guard.canvas.clone())
            } else {
                None
            },
            if should_emit_orb {
                Some(guard.orb.clone())
            } else {
                None
            },
            resize_needed,
            click_through_change,
        )
    };

    if let Some(ignore) = click_through_change {
        if let Some(canvas_win) = app.get_webview_window("canvas") {
            platform::set_window_click_through(&canvas_win, ignore);
        }
    }

    if orb_visible {
        if let Some((ox, oy)) = orb_pos {
            if let Some(orb_win) = app.get_webview_window("orb") {
                platform::position_window_top_left(&orb_win, ox, oy);
            }
        }
    }

    if let Some(disp) = display_resize {
        if let Some(canvas_win) = app.get_webview_window("canvas") {
            platform::set_window_frame_top_left(
                &canvas_win,
                disp.x,
                disp.y,
                disp.width,
                disp.height,
            );
        }
    }

    if let Some(c) = canvas_update {
        let _ = app.emit("avi://canvas", c);
    }
    if let Some(o) = orb_event {
        let _ = app.emit("avi://orb", o);
    }
}
