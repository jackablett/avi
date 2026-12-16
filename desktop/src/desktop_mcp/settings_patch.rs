use crate::error::{AviError, AviResult};
use crate::models::{AppSettings, OrbPositionPreset, ThemeMode};
use serde_json::Value;

fn normalize_hex_color(raw: &str) -> AviResult<String> {
    let cleaned = raw.trim().trim_start_matches('#');
    let expanded = if cleaned.len() == 3 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut s = String::with_capacity(6);
        for c in cleaned.chars() {
            s.push(c);
            s.push(c);
        }
        s
    } else if cleaned.len() == 6 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        cleaned.to_string()
    } else {
        return Err(AviError::Message(format!(
            "Invalid hex color \"{raw}\". Use #RRGGBB format such as #AF52DE."
        )));
    };
    Ok(format!("#{}", expanded.to_ascii_uppercase()))
}

pub fn apply_safe_settings_patch(
    current: &AppSettings,
    args: &Value,
    valid_provider_ids: &[String],
) -> AviResult<(AppSettings, Vec<String>)> {
    let source = args
        .get("settings")
        .and_then(Value::as_object)
        .or_else(|| args.as_object())
        .ok_or_else(|| AviError::Message("Expected settings patch object".to_string()))?;

    const BLOCKED_KEYS: &[&str] = &[
        "apiKey",
        "apikey",
        "api_key",
        "secret",
        "secrets",
        "token",
        "credentials",
        "keychain",
        "customHeaders",
        "custom_headers",
        "envVars",
        "env_vars",
        "mcpServers",
        "mcp_servers",
        "privacy",
        "executionMode",
        "execution_mode",
        "allowScreenContext",
        "allowClipboardContext",
        "allowWindowOrchestration",
        "requireApprovalForActions",
    ];
    for key in source.keys() {
        let lower = key.to_ascii_lowercase();
        if BLOCKED_KEYS.iter().any(|b| b.eq_ignore_ascii_case(&lower))
            || lower.contains("secret")
            || lower.contains("password")
            || lower.contains("apikey")
            || lower.contains("api_key")
            || lower.contains("token")
        {
            return Err(AviError::PermissionDenied(format!(
                "Setting \"{key}\" is protected (credentials, privacy gates, and execution mode can only be updated by the user in Settings)."
            )));
        }
    }

    let mut next = current.clone();
    let mut changed = Vec::new();

    if let Some(theme_val) = source.get("theme").and_then(Value::as_str) {
        next.theme = match theme_val.trim().to_ascii_lowercase().as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            "system" | "auto" => ThemeMode::System,
            other => {
                return Err(AviError::Message(format!(
                    "Invalid theme \"{other}\". Use system, light, or dark."
                )))
            }
        };
        changed.push("theme".to_string());
    }

    if let Some(color_val) = source
        .get("accentColor")
        .or_else(|| source.get("accent_color"))
        .and_then(Value::as_str)
    {
        next.accent_color = normalize_hex_color(color_val)?;
        changed.push("accentColor".to_string());
    }

    if let Some(opacity) = source
        .get("glassOpacity")
        .or_else(|| source.get("glass_opacity"))
        .and_then(Value::as_f64)
    {
        next.glass_opacity = opacity.clamp(0.45, 1.0);
        changed.push("glassOpacity".to_string());
    }

    if let Some(dock) = source
        .get("showDockIcon")
        .or_else(|| source.get("show_dock_icon"))
        .and_then(Value::as_bool)
    {
        next.show_dock_icon = dock;
        changed.push("showDockIcon".to_string());
    }

    if let Some(login) = source
        .get("launchAtLogin")
        .or_else(|| source.get("launch_at_login"))
        .and_then(Value::as_bool)
    {
        next.launch_at_login = login;
        changed.push("launchAtLogin".to_string());
    }

    if let Some(sound) = source
        .get("soundEffects")
        .or_else(|| source.get("sound_effects"))
        .and_then(Value::as_bool)
    {
        next.sound_effects = sound;
        changed.push("soundEffects".to_string());
    }

    if let Some(pid) = source
        .get("activeProviderId")
        .or_else(|| source.get("active_provider_id"))
        .and_then(Value::as_str)
    {
        let clean = pid.trim();
        if !valid_provider_ids.iter().any(|p| p == clean) {
            return Err(AviError::NotFound(format!("Unknown provider \"{clean}\"")));
        }
        next.active_provider_id = clean.to_string();
        changed.push("activeProviderId".to_string());
    }

    if let Some(mid_val) = source
        .get("activeModelId")
        .or_else(|| source.get("active_model_id"))
    {
        if mid_val.is_null() {
            next.active_model_id = None;
            changed.push("activeModelId".to_string());
        } else if let Some(mid) = mid_val.as_str() {
            let trimmed = mid.trim();
            next.active_model_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
            changed.push("activeModelId".to_string());
        }
    }

    if let Some(dir_val) = source
        .get("activeProjectDir")
        .or_else(|| source.get("active_project_dir"))
    {
        if dir_val.is_null() {
            next.active_project_dir = None;
            changed.push("activeProjectDir".to_string());
        } else if let Some(dir) = dir_val.as_str() {
            let trimmed = dir.trim();
            next.active_project_dir = (!trimmed.is_empty()).then(|| trimmed.to_string());
            changed.push("activeProjectDir".to_string());
        }
    }

    if let Some(cc) = source
        .get("cursorCompanion")
        .or_else(|| source.get("cursor_companion"))
        .and_then(Value::as_object)
    {
        if let Some(v) = cc.get("enabled").and_then(Value::as_bool) {
            next.cursor_companion.enabled = v;
        }
        if let Some(v) = cc
            .get("followCursor")
            .or_else(|| cc.get("follow_cursor"))
            .and_then(Value::as_bool)
        {
            next.cursor_companion.follow_cursor = v;
        }
        if let Some(v) = cc
            .get("allowAutonomousRoaming")
            .or_else(|| cc.get("allow_autonomous_roaming"))
            .and_then(Value::as_bool)
        {
            next.cursor_companion.allow_autonomous_roaming = v;
        }
        if let Some(v) = cc.get("preset").and_then(Value::as_str) {
            next.cursor_companion.preset = match v.trim().to_ascii_lowercase().as_str() {
                "bottom_right" => OrbPositionPreset::BottomRight,
                "bottom_left" => OrbPositionPreset::BottomLeft,
                "top_right" => OrbPositionPreset::TopRight,
                "top_left" => OrbPositionPreset::TopLeft,
                other => {
                    return Err(AviError::Message(format!(
                        "Invalid cursor preset \"{other}\""
                    )))
                }
            };
        }
        if let Some(v) = cc
            .get("offsetX")
            .or_else(|| cc.get("offset_x"))
            .and_then(Value::as_f64)
        {
            next.cursor_companion.offset_x = v.clamp(-200.0, 200.0);
        }
        if let Some(v) = cc
            .get("offsetY")
            .or_else(|| cc.get("offset_y"))
            .and_then(Value::as_f64)
        {
            next.cursor_companion.offset_y = v.clamp(-200.0, 200.0);
        }
        if let Some(v) = cc.get("smoothing").and_then(Value::as_f64) {
            next.cursor_companion.smoothing = v.clamp(0.08, 0.85);
        }
        if let Some(v) = cc
            .get("trailEnabled")
            .or_else(|| cc.get("trail_enabled"))
            .and_then(Value::as_bool)
        {
            next.cursor_companion.trail_enabled = v;
        }
        if let Some(v) = cc
            .get("orbScale")
            .or_else(|| cc.get("orb_scale"))
            .and_then(Value::as_f64)
        {
            next.cursor_companion.orb_scale = v.clamp(0.65, 1.6);
        }
        changed.push("cursorCompanion".to_string());
    }

    if let Some(voice) = source.get("voice").and_then(Value::as_object) {
        if let Some(v) = voice
            .get("inputEnabled")
            .or_else(|| voice.get("input_enabled"))
            .and_then(Value::as_bool)
        {
            next.voice.input_enabled = v;
        }
        if let Some(v) = voice
            .get("spokenResponses")
            .or_else(|| voice.get("spoken_responses"))
            .and_then(Value::as_bool)
        {
            next.voice.spoken_responses = v;
        }
        if let Some(v) = voice.get("language").and_then(Value::as_str) {
            next.voice.language = v.trim().to_string();
        }
        if let Some(v) = voice.get("rate").and_then(Value::as_f64) {
            next.voice.rate = v.clamp(0.6, 1.8);
        }
        if let Some(vn) = voice.get("voiceName").or_else(|| voice.get("voice_name")) {
            if vn.is_null() {
                next.voice.voice_name = None;
            } else if let Some(s) = vn.as_str() {
                let t = s.trim();
                next.voice.voice_name = (!t.is_empty()).then(|| t.to_string());
            }
        }
        changed.push("voice".to_string());
    }

    if let Some(sc) = source.get("shortcuts").and_then(Value::as_object) {
        if let Some(v) = sc
            .get("toggleCommand")
            .or_else(|| sc.get("toggle_command"))
            .and_then(Value::as_str)
        {
            if !v.trim().is_empty() {
                next.shortcuts.toggle_command = v.trim().to_string();
            }
        }
        if let Some(v) = sc
            .get("toggleAnnotate")
            .or_else(|| sc.get("toggle_annotate"))
            .and_then(Value::as_str)
        {
            if !v.trim().is_empty() {
                next.shortcuts.toggle_annotate = v.trim().to_string();
            }
        }
        if let Some(v) = sc
            .get("toggleOrb")
            .or_else(|| sc.get("toggle_orb"))
            .and_then(Value::as_str)
        {
            if !v.trim().is_empty() {
                next.shortcuts.toggle_orb = v.trim().to_string();
            }
        }
        if let Some(v) = sc
            .get("toggleSpeech")
            .or_else(|| sc.get("toggle_speech"))
            .and_then(Value::as_str)
        {
            if !v.trim().is_empty() {
                next.shortcuts.toggle_speech = v.trim().to_string();
            }
        }
        changed.push("shortcuts".to_string());
    }

    if changed.is_empty() {
        return Err(AviError::Message(
            "No recognized editable settings fields provided.".to_string(),
        ));
    }
    Ok((next, changed))
}
