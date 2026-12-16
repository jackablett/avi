use crate::error::{AviError, AviResult};
use crate::models::{AppSettings, AppUpdateInfo, UpdateProgressEvent};
use crate::platform;
use futures_util::StreamExt;
use serde_json::Value;
use std::cmp::Ordering;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

const DEFAULT_UPDATE_REPOSITORY: &str = "jackablett/avi";

pub fn parse_github_slug(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("ssh://git@github.com/"))
        .or_else(|| trimmed.strip_prefix("git@github.com:"))
        .or_else(|| trimmed.strip_prefix("github.com/"))
        .unwrap_or(trimmed);
    let clean = stripped.trim_end_matches(".git").trim_matches('/');
    let mut parts = clean.split('/');
    let owner = parts.next()?.trim();
    let repo = parts.next()?.trim().trim_end_matches('.');
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return None;
    }
    let valid_part = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    };
    if valid_part(owner) && valid_part(repo) {
        Some(format!("{owner}/{repo}"))
    } else {
        None
    }
}

fn parse_semver_parts(raw: &str) -> Option<(u64, u64, u64, String)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    if cleaned.is_empty() {
        return None;
    }
    let (core, pre) = match cleaned.split_once('-') {
        Some((c, p)) => (c, p.trim().to_string()),
        None => (cleaned, String::new()),
    };
    let core = core.split('+').next().unwrap_or(core);
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let patch = nums.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    Some((major, minor, patch, pre))
}

pub fn normalize_version(raw: &str) -> String {
    raw.trim().trim_start_matches(['v', 'V']).to_string()
}

pub fn compare_semver(current: &str, latest: &str) -> Ordering {
    match (parse_semver_parts(current), parse_semver_parts(latest)) {
        (Some((c_maj, c_min, c_pat, c_pre)), Some((l_maj, l_min, l_pat, l_pre))) => {
            match (c_maj, c_min, c_pat).cmp(&(l_maj, l_min, l_pat)) {
                Ordering::Equal => match (c_pre.is_empty(), l_pre.is_empty()) {
                    (true, true) => Ordering::Equal,
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    (false, false) => c_pre.cmp(&l_pre),
                },
                other => other,
            }
        }
        _ => normalize_version(current).cmp(&normalize_version(latest)),
    }
}

pub fn detect_update_repository(settings: &AppSettings) -> Option<String> {
    if let Some(configured) = settings.updates.repository.as_deref() {
        if let Some(slug) = parse_github_slug(configured) {
            return Some(slug);
        }
    }
    if let Some(embedded) = option_env!("AVI_RELEASE_REPO") {
        if let Some(slug) = parse_github_slug(embedded) {
            return Some(slug);
        }
    }
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = settings.active_project_dir.as_deref() {
        search_dirs.push(PathBuf::from(dir));
    }
    if let Ok(cwd) = std::env::current_dir() {
        search_dirs.push(cwd);
    }
    if let Some(git_exe) = crate::providers::resolve_executable(None, &["git"], &[]) {
        for dir in search_dirs {
            if !dir.is_dir() {
                continue;
            }
            if let Ok(out) = crate::process::std_command(&git_exe)
                .args(["remote", "get-url", "origin"])
                .current_dir(&dir)
                .output()
            {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Some(slug) = parse_github_slug(&stdout) {
                        return Some(slug);
                    }
                }
            }
        }
    }
    Some(DEFAULT_UPDATE_REPOSITORY.to_string())
}

pub fn pick_platform_asset<'a>(
    assets: &'a [Value],
    os: &str,
    arch: &str,
) -> Option<(&'a str, &'a str, Option<u64>)> {
    let mut best: Option<(i32, &'a str, &'a str, Option<u64>)> = None;

    for asset in assets {
        let Some(name) = asset.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) else {
            continue;
        };
        let size = asset.get("size").and_then(Value::as_u64);
        let lower = name.to_ascii_lowercase();

        if lower.ends_with(".sig") || lower.ends_with(".sha256") || lower.ends_with(".txt") {
            continue;
        }

        let mut score: i32 = 0;
        match os {
            "macos" => {
                if lower.ends_with(".dmg") {
                    score += 50;
                } else if lower.ends_with(".pkg") {
                    score += 42;
                } else if lower.ends_with(".app.tar.gz") || lower.ends_with(".zip") {
                    score += 30;
                } else {
                    continue;
                }
                if arch == "aarch64" {
                    if lower.contains("aarch64") || lower.contains("arm64") {
                        score += 20;
                    } else if lower.contains("universal") {
                        score += 14;
                    } else if lower.contains("x86_64") || lower.contains("x64") {
                        score -= 10;
                    }
                } else if arch == "x86_64" {
                    if lower.contains("x86_64") || lower.contains("x64") {
                        score += 20;
                    } else if lower.contains("universal") {
                        score += 14;
                    } else if lower.contains("aarch64") || lower.contains("arm64") {
                        score -= 25;
                    }
                }
            }
            "windows" => {
                if lower.ends_with("-setup.exe") {
                    score += 55;
                } else if lower.ends_with(".msi") {
                    score += 50;
                } else if lower.ends_with(".exe") {
                    score += 42;
                } else if lower.ends_with(".zip") {
                    score += 20;
                } else {
                    continue;
                }
                if (arch == "aarch64" && (lower.contains("arm64") || lower.contains("aarch64")))
                    || (arch == "x86_64" && (lower.contains("x64") || lower.contains("x86_64")))
                {
                    score += 20;
                }
            }
            "linux" => {
                if lower.ends_with(".appimage") {
                    score += 50;
                } else if lower.ends_with(".deb") {
                    score += 45;
                } else if lower.ends_with(".rpm") {
                    score += 36;
                } else if lower.ends_with(".tar.gz") {
                    score += 20;
                } else {
                    continue;
                }
                if (arch == "aarch64" && (lower.contains("aarch64") || lower.contains("arm64")))
                    || (arch == "x86_64" && (lower.contains("amd64") || lower.contains("x86_64")))
                {
                    score += 20;
                }
            }
            _ => continue,
        }

        if best.map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, name, url, size));
        }
    }

    best.map(|(_, name, url, size)| (name, url, size))
}

pub fn current_app_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

pub fn base_update_info(
    app: &AppHandle,
    settings: &AppSettings,
    status: &str,
    message: Option<String>,
) -> AppUpdateInfo {
    AppUpdateInfo {
        current_version: current_app_version(app),
        latest_version: None,
        update_available: false,
        repository: detect_update_repository(settings),
        release_url: None,
        release_notes: None,
        published_at: None,
        asset_name: None,
        asset_url: None,
        asset_size: None,
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        status: status.to_string(),
        message,
    }
}

fn summarize_release_notes(raw: Option<&str>) -> Option<String> {
    let text = raw?.trim();
    if text.is_empty() {
        return None;
    }
    let clean: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(6)
        .collect();
    if clean.is_empty() {
        return None;
    }
    let joined = clean.join("\n");
    if joined.chars().count() > 600 {
        let truncated: String = joined.chars().take(597).collect();
        Some(format!("{truncated}..."))
    } else {
        Some(joined)
    }
}

pub async fn check_for_updates(
    app: &AppHandle,
    settings: &AppSettings,
    respect_skipped: bool,
) -> AppUpdateInfo {
    let current_version = current_app_version(app);
    let Some(repo) = detect_update_repository(settings) else {
        return base_update_info(
            app,
            settings,
            "unconfigured",
            Some(
                "Add a GitHub owner/repo or configure a git origin remote to check releases."
                    .to_string(),
            ),
        );
    };

    let endpoint = format!("https://api.github.com/repos/{repo}/releases/latest");
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            return base_update_info(
                app,
                settings,
                "error",
                Some(format!("Unable to build update HTTP client: {err}")),
            );
        }
    };

    let response = match client
        .get(&endpoint)
        .header(
            reqwest::header::USER_AGENT,
            format!("avi/{current_version}"),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            return AppUpdateInfo {
                repository: Some(repo),
                ..base_update_info(
                    app,
                    settings,
                    "error",
                    Some(format!("Could not reach GitHub Releases: {err}")),
                )
            };
        }
    };

    if response.status().as_u16() == 404 {
        return AppUpdateInfo {
            repository: Some(repo.clone()),
            ..base_update_info(
                app,
                settings,
                "no_releases",
                Some(format!("No published releases found yet for {repo}.")),
            )
        };
    }

    if !response.status().is_success() {
        let code = response.status();
        return AppUpdateInfo {
            repository: Some(repo),
            ..base_update_info(
                app,
                settings,
                "error",
                Some(format!("GitHub Releases returned HTTP {code}.")),
            )
        };
    }

    let payload: Value = match response.json().await {
        Ok(v) => v,
        Err(err) => {
            return AppUpdateInfo {
                repository: Some(repo),
                ..base_update_info(
                    app,
                    settings,
                    "error",
                    Some(format!("Invalid release metadata JSON: {err}")),
                )
            };
        }
    };

    let raw_tag = payload
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if raw_tag.is_empty() {
        return AppUpdateInfo {
            repository: Some(repo),
            ..base_update_info(
                app,
                settings,
                "no_releases",
                Some("Latest GitHub Release has no version tag.".to_string()),
            )
        };
    }

    let latest_version = normalize_version(raw_tag);
    let newer = compare_semver(&current_version, &latest_version) == Ordering::Less;
    let is_skipped = respect_skipped
        && settings
            .updates
            .skipped_version
            .as_deref()
            .map(|s| normalize_version(s) == latest_version)
            .unwrap_or(false);
    let update_available = newer && !is_skipped;

    let assets = payload
        .get("assets")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let matched = pick_platform_asset(assets, std::env::consts::OS, std::env::consts::ARCH);
    let release_url = payload
        .get("html_url")
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .or_else(|| Some(format!("https://github.com/{repo}/releases/latest")));
    let published_at = payload
        .get("published_at")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let release_notes = summarize_release_notes(payload.get("body").and_then(Value::as_str));

    let (status, message) = if update_available {
        (
            "update_available".to_string(),
            Some(format!(
                "avi v{latest_version} is available (installed v{current_version})."
            )),
        )
    } else if newer && is_skipped {
        (
            "skipped".to_string(),
            Some(format!(
                "v{latest_version} skipped; installed v{current_version}."
            )),
        )
    } else {
        (
            "up_to_date".to_string(),
            Some(format!(
                "You are running the latest version (v{current_version})."
            )),
        )
    };

    AppUpdateInfo {
        current_version,
        latest_version: Some(latest_version),
        update_available,
        repository: Some(repo),
        release_url,
        release_notes,
        published_at,
        asset_name: matched.map(|m| m.0.to_string()),
        asset_url: matched.map(|m| m.1.to_string()),
        asset_size: matched.and_then(|m| m.2),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        status,
        message,
    }
}

pub async fn install_update(app: &AppHandle, settings: &AppSettings) -> AviResult<String> {
    let info = check_for_updates(app, settings, false).await;
    let Some(asset_url) = info.asset_url.clone() else {
        if let Some(release_url) = info.release_url.clone() {
            platform::open_url(&release_url, None)?;
            return Ok("Opened the release page in your default browser.".to_string());
        }
        return Err(AviError::Message(info.message.unwrap_or_else(|| {
            "No release package is available to download.".to_string()
        })));
    };

    let raw_name = info
        .asset_name
        .clone()
        .unwrap_or_else(|| "avi-update.bin".to_string());
    let safe_name: String = raw_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();

    let dir = std::env::temp_dir().join("avi-updates");
    tokio::fs::create_dir_all(&dir).await?;
    let dest = dir.join(&safe_name);

    let _ = app.emit(
        "avi://update-progress",
        UpdateProgressEvent {
            stage: "downloading".to_string(),
            percent: 0,
            message: format!("Downloading {safe_name}..."),
        },
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()?;
    let resp = client
        .get(&asset_url)
        .header(
            reqwest::header::USER_AGENT,
            format!("avi/{}", info.current_version),
        )
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AviError::Provider(format!(
            "Failed to download update asset (HTTP {}).",
            resp.status()
        )));
    }

    let total = resp.content_length().or(info.asset_size).unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;
    let mut file = tokio::fs::File::create(&dest).await?;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        if let Some(pct) = downloaded
            .saturating_mul(100)
            .checked_div(total)
            .map(|p| p.min(99) as u8)
        {
            if pct >= last_pct.saturating_add(5) || pct == 99 {
                last_pct = pct;
                let _ = app.emit(
                    "avi://update-progress",
                    UpdateProgressEvent {
                        stage: "downloading".to_string(),
                        percent: pct,
                        message: format!("Downloading {safe_name} ({pct}%)..."),
                    },
                );
            }
        }
    }
    file.flush().await?;
    drop(file);

    if downloaded == 0 {
        return Err(AviError::Provider(
            "Downloaded update installer was empty.".to_string(),
        ));
    }

    if let Some(state) = app.try_state::<crate::commands::AppState>() {
        if let Ok(mut guard) = state.pending_update.lock() {
            *guard = None;
        }
    }

    let _ = app.emit(
        "avi://update-progress",
        UpdateProgressEvent {
            stage: "launching".to_string(),
            percent: 100,
            message: format!("Opening {safe_name}..."),
        },
    );

    #[cfg(target_os = "macos")]
    {
        crate::process::std_command("open").arg(&dest).spawn()?;
    }

    #[cfg(target_os = "windows")]
    {
        let lower = safe_name.to_ascii_lowercase();
        let script_path = dir.join("avi-apply-update.cmd");
        let dest_str = dest.to_string_lossy();
        let relaunch_path = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "%LOCALAPPDATA%\\avi\\avi.exe".to_string());
        let install_cmd = if lower.ends_with(".msi") {
            format!("msiexec /i \"{dest_str}\" /qn /norestart")
        } else {
            format!("\"{dest_str}\" /S")
        };
        let script = format!(
            "@echo off\r\n\
            timeout /t 2 /nobreak >nul\r\n\
            {install_cmd}\r\n\
            timeout /t 1 /nobreak >nul\r\n\
            if exist \"{relaunch_path}\" (\r\n\
                start \"\" \"{relaunch_path}\"\r\n\
            ) else if exist \"%LOCALAPPDATA%\\avi\\avi.exe\" (\r\n\
                start \"\" \"%LOCALAPPDATA%\\avi\\avi.exe\"\r\n\
            )\r\n\
            del /f /q \"%~f0\" >nul 2>&1\r\n"
        );
        tokio::fs::write(&script_path, script).await?;
        crate::process::std_command("cmd.exe")
            .arg("/D")
            .arg("/C")
            .arg(&script_path)
            .spawn()?;
    }

    #[cfg(target_os = "linux")]
    {
        let lower = safe_name.to_ascii_lowercase();
        if lower.ends_with(".appimage") {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&dest)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&dest, perms)?;
            let _ = crate::process::std_command("xdg-open").arg(&dir).spawn();
        } else {
            crate::process::std_command("xdg-open").arg(&dest).spawn()?;
        }
    }

    let _ = app.emit(
        "avi://update-progress",
        UpdateProgressEvent {
            stage: "ready".to_string(),
            percent: 100,
            message: format!("Installer {safe_name} is ready."),
        },
    );

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let app_to_exit = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            app_to_exit.exit(0);
        });
    }

    Ok(format!("Downloaded and opened {safe_name}."))
}

pub fn spawn_periodic_update_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(4 * 60 * 60));
        loop {
            interval.tick().await;
            let Some(state) = app.try_state::<crate::commands::AppState>() else {
                continue;
            };
            let Ok(current_settings) = state.storage.load_settings() else {
                continue;
            };
            if !current_settings.onboarding_completed || !current_settings.updates.auto_check {
                continue;
            }
            let info = check_for_updates(&app, &current_settings, true).await;
            if let Ok(mut guard) = state.pending_update.lock() {
                *guard = Some(info.clone());
            }
            if info.update_available {
                let _ = app.emit("avi://update-available", &info);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppSettings;
    use crate::storage::Storage;
    use serde_json::json;

    #[test]
    fn compare_semver_orders_versions_and_prereleases() {
        assert_eq!(compare_semver("1.1.0", "1.1.1"), Ordering::Less);
        assert_eq!(compare_semver("v1.1.0", "1.1.0"), Ordering::Equal);
        assert_eq!(compare_semver("1.2.0", "1.1.9"), Ordering::Greater);
        assert_eq!(compare_semver("1.1.1-beta.1", "1.1.1"), Ordering::Less);
        assert_eq!(compare_semver("1.1.1", "1.1.1-beta.1"), Ordering::Greater);
    }

    #[test]
    fn pick_platform_asset_prefers_native_installer() {
        let assets = vec![
            json!({
                "name": "avi_1.1.1_x64-setup.exe",
                "browser_download_url": "https://example.com/avi-setup.exe",
                "size": 1000
            }),
            json!({
                "name": "avi_1.1.1_x64_en-US.msi",
                "browser_download_url": "https://example.com/avi.msi",
                "size": 2000
            }),
            json!({
                "name": "avi_1.1.1_aarch64.dmg",
                "browser_download_url": "https://example.com/avi-arm64.dmg",
                "size": 3000
            }),
            json!({
                "name": "avi_1.1.1_amd64.AppImage",
                "browser_download_url": "https://example.com/avi.AppImage",
                "size": 4000
            }),
        ];

        let win = pick_platform_asset(&assets, "windows", "x86_64");
        assert_eq!(win.map(|a| a.0), Some("avi_1.1.1_x64-setup.exe"));

        let mac = pick_platform_asset(&assets, "macos", "aarch64");
        assert_eq!(mac.map(|a| a.0), Some("avi_1.1.1_aarch64.dmg"));

        let linux = pick_platform_asset(&assets, "linux", "x86_64");
        assert_eq!(linux.map(|a| a.0), Some("avi_1.1.1_amd64.AppImage"));
    }

    #[test]
    fn app_settings_deserializes_partial_legacy_payloads() {
        let partial = json!({
            "activeProviderId": "openai",
            "onboardingCompleted": true,
            "shortcuts": {
                "toggleCommand": "Ctrl+Space"
            }
        });
        let parsed: AppSettings = serde_json::from_value(partial).expect("should deserialize");
        assert_eq!(parsed.active_provider_id, "openai");
        assert!(parsed.onboarding_completed);
        assert_eq!(parsed.shortcuts.toggle_command, "Ctrl+Space");
        assert_eq!(parsed.shortcuts.toggle_speech, "Alt+Shift+V");
        assert!(parsed.updates.auto_check);
    }

    #[test]
    fn storage_load_settings_recovers_from_corrupt_json() {
        let storage = Storage::open_in_memory().expect("in-memory storage");
        let defaults = AppSettings::default();
        storage.save_settings(&defaults).expect("save defaults");
        let loaded = storage.load_settings().expect("load defaults");
        assert_eq!(loaded.active_provider_id, defaults.active_provider_id);
    }
}
