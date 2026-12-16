use crate::commands::AppState;
use crate::error::{AviError, AviResult};
use crate::models::{
    AppStateKind, ExecutionMode, ModelInfo, ProviderConfig, ProviderKind, RunPromptRequest,
    VoiceSettings,
};
use crate::platform;
use crate::providers::http_shared::{build_client, load_api_key, trim_base_url};
use crate::providers::{
    pick_preferred_default_model, resolve_executable, ExecutionContext, PermissionBroker,
};
use crate::runner;
use base64::{engine::general_purpose::STANDARD, Engine};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};

struct WarmAgySession {
    binary: PathBuf,
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    session_id: String,
    next_id: i64,
}

pub struct VoiceRecorderState {
    active: Arc<AtomicBool>,
    stop_signal: Mutex<Option<Arc<AtomicBool>>>,
    voice_conversation_id: Mutex<Option<String>>,
    warm_agy: tokio::sync::Mutex<Option<WarmAgySession>>,
}

impl Default for VoiceRecorderState {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceRecorderState {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            stop_signal: Mutex::new(None),
            voice_conversation_id: Mutex::new(None),
            warm_agy: tokio::sync::Mutex::new(None),
        }
    }

    pub fn is_listening(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.stop_signal.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
        self.active.store(false, Ordering::Relaxed);
    }

    pub fn clear_conversation(&self) {
        if let Ok(mut conv) = self.voice_conversation_id.lock() {
            *conv = None;
        }
    }

    pub async fn reset(&self) {
        self.stop();
        if let Ok(mut conv) = self.voice_conversation_id.lock() {
            *conv = None;
        }
        let mut guard = self.warm_agy.lock().await;
        if let Some(mut session) = guard.take() {
            let _ = session.child.kill().await;
        }
    }

    pub fn start(&self, app: AppHandle, language: String, continuous: bool) -> AviResult<()> {
        if self.active.load(Ordering::Relaxed) {
            return Ok(());
        }

        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| AviError::NotFound("No microphone input device found".to_string()))?;
        let supported = device
            .default_input_config()
            .map_err(|e| AviError::Message(format!("Unable to read microphone config: {e}")))?;

        let sample_rate = supported.sample_rate();
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();

        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.stop_signal.lock() {
            *guard = Some(Arc::clone(&stop_flag));
        }
        self.active.store(true, Ordering::Relaxed);

        let active_flag = Arc::clone(&self.active);
        let _ = app.emit("avi://voice-listening", true);

        std::thread::spawn(move || {
            let result = capture_and_transcribe_sync(
                &app,
                device,
                config,
                sample_format,
                sample_rate,
                channels,
                &stop_flag,
                &language,
            );
            active_flag.store(false, Ordering::Relaxed);
            let _ = app.emit("avi://voice-status", "idle");
            let _ = app.emit("avi://voice-listening", false);
            let _ = app.emit("avi://voice-level", 0.0_f64);

            match result {
                Ok(Some(text)) if !text.trim().is_empty() => {
                    let clean = text.trim().to_string();
                    let _ = app.emit(
                        "avi://voice-transcript",
                        serde_json::json!({
                            "text": clean,
                            "continuous": continuous
                        }),
                    );
                    if continuous {
                        let app_headless = app.clone();
                        let prompt_text = clean;
                        tauri::async_runtime::spawn(async move {
                            let Some(state) = app_headless.try_state::<AppState>() else {
                                return;
                            };
                            if !state.speech_mode.load(Ordering::Relaxed) {
                                return;
                            }
                            let conv_id = state
                                .voice_recorder
                                .voice_conversation_id
                                .lock()
                                .ok()
                                .and_then(|g| g.clone());
                            match runner::execute_prompt_task(
                                &app_headless,
                                &state,
                                RunPromptRequest {
                                    conversation_id: conv_id,
                                    prompt: prompt_text,
                                    provider_id: None,
                                    model_id: None,
                                    project_dir: None,
                                    execution_mode: None,
                                    attachments: Vec::new(),
                                },
                            )
                            .await
                            {
                                Ok(info) => {
                                    if let Ok(mut guard) =
                                        state.voice_recorder.voice_conversation_id.lock()
                                    {
                                        *guard = Some(info.conversation_id);
                                    }
                                }
                                Err(err) => {
                                    let _ = app_headless.emit("avi://voice-error", err.to_string());
                                    state.orchestrator.set_state(
                                        &app_headless,
                                        AppStateKind::Error,
                                        Some("Voice error".to_string()),
                                    );
                                }
                            }
                        });
                    }
                }
                Ok(_) => {
                    if let Some(state) = app.try_state::<AppState>() {
                        if continuous && state.speech_mode.load(Ordering::Relaxed) {
                            let app_retry = app.clone();
                            let lang_retry = language.clone();
                            tauri::async_runtime::spawn(async move {
                                tokio::time::sleep(Duration::from_millis(250)).await;
                                if let Some(s) = app_retry.try_state::<AppState>() {
                                    if s.speech_mode.load(Ordering::Relaxed)
                                        && !s.voice_recorder.is_listening()
                                    {
                                        let _ = s.voice_recorder.start(
                                            app_retry.clone(),
                                            lang_retry,
                                            true,
                                        );
                                    }
                                }
                            });
                        } else {
                            state.orchestrator.set_state(&app, AppStateKind::Idle, None);
                        }
                    }
                }
                Err(err) => {
                    let _ = app.emit("avi://voice-error", err.to_string());
                    if let Some(state) = app.try_state::<AppState>() {
                        state.speech_mode.store(false, Ordering::Relaxed);
                        if let Ok(guard) = state.speech_menu_item.lock() {
                            if let Some(item) = guard.as_ref() {
                                let _ = item.set_checked(false);
                            }
                        }
                        let _ = app.emit("avi://speech-mode", false);
                        state.orchestrator.set_state(&app, AppStateKind::Idle, None);
                    }
                }
            }
        });

        Ok(())
    }
}

pub struct AdaptiveVoiceTracker {
    noise_floor: f32,
    warmed_up: bool,
    active_streak: u8,
    pub heard_speech: bool,
    speech_started_ms: Option<u64>,
    last_speech_ms: u64,
}

impl Default for AdaptiveVoiceTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptiveVoiceTracker {
    pub fn new() -> Self {
        Self {
            noise_floor: 0.0025,
            warmed_up: false,
            active_streak: 0,
            heard_speech: false,
            speech_started_ms: None,
            last_speech_ms: 0,
        }
    }

    pub fn update(&mut self, rms: f32, elapsed_ms: u64) -> f64 {
        if elapsed_ms < 140 {
            self.noise_floor = (self.noise_floor * 0.72 + rms * 0.28).clamp(0.001, 0.04);
            return f64::from((rms * 14.0).clamp(0.0, 1.0));
        }
        self.warmed_up = true;

        let onset_threshold = (self.noise_floor * 3.1).clamp(0.0095, 0.09);
        let hold_threshold = (self.noise_floor * 2.0)
            .max(0.0055)
            .min(onset_threshold * 0.8);
        let threshold = if self.heard_speech {
            hold_threshold
        } else {
            onset_threshold
        };

        if rms >= threshold {
            self.active_streak = self.active_streak.saturating_add(1);
            if !self.heard_speech && self.active_streak >= 2 {
                self.heard_speech = true;
                self.speech_started_ms = Some(elapsed_ms);
            }
            if self.heard_speech {
                self.last_speech_ms = elapsed_ms;
            }
        } else {
            self.active_streak = 0;
            if rms < self.noise_floor * 1.9 {
                self.noise_floor = (self.noise_floor * 0.94 + rms * 0.06).clamp(0.001, 0.04);
            }
        }

        let effective = (rms - self.noise_floor * 0.85).max(0.0);
        f64::from((effective * 15.0).clamp(0.0, 1.0))
    }

    pub fn should_stop(
        &self,
        elapsed_ms: u64,
        max_utterance_ms: u64,
        no_speech_timeout_ms: u64,
    ) -> bool {
        if elapsed_ms >= max_utterance_ms {
            return true;
        }
        if !self.heard_speech {
            return elapsed_ms >= no_speech_timeout_ms;
        }
        let silent_ms = elapsed_ms.saturating_sub(self.last_speech_ms);
        let spoken_ms = self
            .speech_started_ms
            .map(|s| self.last_speech_ms.saturating_sub(s))
            .unwrap_or(0);
        let hangover_ms = if spoken_ms >= 1400 {
            760
        } else if spoken_ms >= 600 {
            920
        } else {
            1080
        };
        silent_ms >= hangover_ms
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_and_transcribe_sync(
    app: &AppHandle,
    device: cpal::Device,
    config: cpal::StreamConfig,
    sample_format: SampleFormat,
    sample_rate: u32,
    channels: usize,
    stop_flag: &Arc<AtomicBool>,
    language: &str,
) -> AviResult<Option<String>> {
    let mono_samples = Arc::new(Mutex::new(Vec::<f32>::new()));
    let latest_level_milli = Arc::new(AtomicU32::new(0));
    let tracker = Arc::new(Mutex::new(AdaptiveVoiceTracker::new()));
    let ch = channels.max(1);
    let stream_started = Instant::now();

    let stream = match sample_format {
        SampleFormat::F32 => build_input_stream_for_sample::<f32>(
            &device,
            config,
            ch,
            Arc::clone(&mono_samples),
            Arc::clone(&tracker),
            Arc::clone(&latest_level_milli),
            stream_started,
            |s| s,
        ),
        SampleFormat::I16 => build_input_stream_for_sample::<i16>(
            &device,
            config,
            ch,
            Arc::clone(&mono_samples),
            Arc::clone(&tracker),
            Arc::clone(&latest_level_milli),
            stream_started,
            |s| f32::from(s) / 32768.0,
        ),
        SampleFormat::U16 => build_input_stream_for_sample::<u16>(
            &device,
            config,
            ch,
            Arc::clone(&mono_samples),
            Arc::clone(&tracker),
            Arc::clone(&latest_level_milli),
            stream_started,
            |s| (f32::from(s) - 32768.0) / 32768.0,
        ),
        _ => {
            return Err(AviError::Message(
                "Unsupported microphone sample format".to_string(),
            ))
        }
    }?;

    stream
        .play()
        .map_err(|e| AviError::Message(format!("Failed to start microphone stream: {e}")))?;

    loop {
        std::thread::sleep(Duration::from_millis(45));
        let level = f64::from(latest_level_milli.load(Ordering::Relaxed)) / 1000.0;
        let _ = app.emit("avi://voice-level", level);

        if stop_flag.load(Ordering::Relaxed) {
            break;
        }
        let elapsed_ms = stream_started.elapsed().as_millis() as u64;
        let stop_now = tracker
            .lock()
            .map(|t| t.should_stop(elapsed_ms, 28_000, 10_000))
            .unwrap_or(false);
        if stop_now {
            break;
        }
    }

    drop(stream);

    let heard = tracker.lock().map(|t| t.heard_speech).unwrap_or(false);
    if !heard {
        return Ok(None);
    }

    let raw_samples = mono_samples.lock().map(|g| g.clone()).unwrap_or_default();
    let trimmed = trim_and_normalize_samples(&raw_samples, sample_rate);
    if trimmed.len() < (sample_rate as usize / 6) {
        return Ok(None);
    }

    let resampled = resample_to_16k(&trimmed, sample_rate);
    let wav_bytes = encode_pcm16_wav(&resampled, 16_000);
    let tmp_path = std::env::temp_dir().join(format!("avi-voice-{}.wav", uuid::Uuid::new_v4()));
    std::fs::write(&tmp_path, &wav_bytes)?;

    if let Some(state) = app.try_state::<AppState>() {
        state.orchestrator.set_state(
            app,
            AppStateKind::Thinking,
            Some("Transcribing".to_string()),
        );
    }
    let _ = app.emit("avi://voice-status", "transcribing");

    let native_res = platform::transcribe_wav_native(&tmp_path, language);
    if let Ok(ref text) = native_res {
        let cleaned = clean_transcript(text);
        if !cleaned.is_empty() {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = app.emit("avi://voice-status", "idle");
            return Ok(Some(cleaned));
        }
    }

    if let Some(text) = try_local_whisper_cli(&tmp_path, language) {
        let cleaned = clean_transcript(&text);
        if !cleaned.is_empty() {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = app.emit("avi://voice-status", "idle");
            return Ok(Some(cleaned));
        }
    }
    let _ = std::fs::remove_file(&tmp_path);

    let wav_b64 = STANDARD.encode(&wav_bytes);
    let app_clone = app.clone();
    let fallback = tauri::async_runtime::block_on(async move {
        let Some(state) = app_clone.try_state::<AppState>() else {
            return Err(AviError::Message("App state unavailable".to_string()));
        };
        transcribe_wav_cloud_or_cli_with_app(Some(&app_clone), &state, &wav_b64).await
    });
    let _ = app.emit("avi://voice-status", "idle");

    match fallback {
        Ok(text) => {
            let cleaned = clean_transcript(&text);
            if cleaned.is_empty() {
                Ok(None)
            } else {
                Ok(Some(cleaned))
            }
        }
        Err(fallback_err) => match native_res {
            Err(AviError::PermissionDenied(msg)) => Err(AviError::PermissionDenied(msg)),
            _ => Err(fallback_err),
        },
    }
}

pub fn trim_and_normalize_samples(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    if samples.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let win = ((sample_rate as usize) / 50).max(1);
    let margin = ((sample_rate as usize) / 6).max(win);
    let threshold = 0.004_f32;

    let mut first_active = None;
    let mut last_active = 0usize;
    for (idx, chunk) in samples.chunks(win).enumerate() {
        let rms = (chunk.iter().map(|&s| s * s).sum::<f32>() / (chunk.len() as f32)).sqrt();
        if rms > threshold {
            let start = idx * win;
            if first_active.is_none() {
                first_active = Some(start);
            }
            last_active = (start + chunk.len()).min(samples.len());
        }
    }

    let Some(first) = first_active else {
        return Vec::new();
    };
    let start = first.saturating_sub(margin);
    let end = (last_active + margin).min(samples.len());
    let slice = &samples[start..end];

    let peak = slice.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
    let gain = if peak > 0.015 && peak < 0.55 {
        (0.72 / peak).min(5.0)
    } else {
        1.0
    };

    slice.iter().map(|&s| (s * gain).clamp(-1.0, 1.0)).collect()
}

pub fn clean_transcript(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || lower == "[blank_audio]"
        || lower == "(blank audio)"
        || lower == "[silence]"
        || lower == "(silence)"
    {
        return String::new();
    }
    trimmed.to_string()
}

#[allow(clippy::too_many_arguments)]
fn build_input_stream_for_sample<T: cpal::SizedSample + Copy + 'static>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mono_samples: Arc<Mutex<Vec<f32>>>,
    tracker: Arc<Mutex<AdaptiveVoiceTracker>>,
    latest_level_milli: Arc<AtomicU32>,
    stream_started: Instant,
    to_f32: fn(T) -> f32,
) -> AviResult<cpal::Stream> {
    let err_fn = |err| {
        tracing::warn!("Audio input stream error: {err}");
    };
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if data.is_empty() {
                    return;
                }
                let mut sum_sq = 0.0_f32;
                let mut frame_count = 0usize;
                if let Ok(mut buf) = mono_samples.try_lock() {
                    for chunk in data.chunks(channels) {
                        let sum: f32 = chunk.iter().copied().map(to_f32).sum();
                        let avg = sum / (chunk.len().max(1) as f32);
                        buf.push(avg);
                        sum_sq += avg * avg;
                        frame_count += 1;
                    }
                }
                let rms = (sum_sq / (frame_count.max(1) as f32)).sqrt();
                let elapsed_ms = stream_started.elapsed().as_millis() as u64;
                let level = tracker
                    .lock()
                    .map(|mut t| t.update(rms, elapsed_ms))
                    .unwrap_or_else(|_| f64::from((rms * 14.0).clamp(0.0, 1.0)));
                latest_level_milli.store((level * 1000.0).round() as u32, Ordering::Relaxed);
            },
            err_fn,
            None,
        )
        .map_err(|e| AviError::Message(format!("Failed to open microphone: {e}")))
}

fn try_local_whisper_cli(wav_path: &std::path::Path, language: &str) -> Option<String> {
    let bin = resolve_executable(None, &["whisper-cli", "whisper"], &[])?;
    let lang = language.split(['-', '_']).next().unwrap_or("en");
    let out = crate::process::std_command(bin)
        .args(["-f"])
        .arg(wav_path)
        .args(["-l", lang, "--no-timestamps", "-nt"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = clean_transcript(&String::from_utf8_lossy(&out.stdout));
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn resample_to_16k(samples: &[f32], src_rate: u32) -> Vec<f32> {
    if src_rate == 16_000 || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = f64::from(src_rate) / 16_000.0;
    let out_len = ((samples.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - (idx as f64)) as f32;
        let a = samples.get(idx).copied().unwrap_or(0.0);
        let b = samples.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

pub fn encode_pcm16_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = if clamped < 0.0 {
            (clamped * 32768.0) as i16
        } else {
            (clamped * 32767.0) as i16
        };
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

pub async fn transcribe_wav_cloud_or_cli(state: &AppState, wav_base64: &str) -> AviResult<String> {
    transcribe_wav_cloud_or_cli_with_app(None, state, wav_base64).await
}

pub async fn transcribe_wav_cloud_or_cli_with_app(
    app: Option<&AppHandle>,
    state: &AppState,
    wav_base64: &str,
) -> AviResult<String> {
    let audio_bytes = STANDARD
        .decode(wav_base64.trim())
        .map_err(|e| AviError::Message(format!("Invalid WAV audio payload: {e}")))?;

    let providers = state.storage.list_providers()?;
    let client = build_client()?;

    for p in providers.iter().filter(|p| {
        p.enabled
            && matches!(
                p.kind,
                ProviderKind::OpenAi | ProviderKind::OpenAiCompatible
            )
    }) {
        if let Ok(Some(key)) = load_api_key(p) {
            let mut candidate_models = p.models.clone();
            if candidate_models.is_empty() {
                if let Ok(discovered) = state
                    .registry
                    .connector_for(p.kind)
                    .discover_models(p)
                    .await
                {
                    candidate_models = discovered;
                }
            }
            let stt_model = candidate_models
                .iter()
                .find(|m| {
                    let id = m.id.to_ascii_lowercase();
                    id.contains("transcribe") || id.contains("whisper")
                })
                .map(|m| m.id.clone());
            let Some(stt_model) = stt_model else {
                continue;
            };
            let base = trim_base_url(p.base_url.as_deref(), "https://api.openai.com/v1");
            let part = reqwest::multipart::Part::bytes(audio_bytes.clone())
                .file_name("speech.wav")
                .mime_str("audio/wav")
                .map_err(|e| AviError::Message(e.to_string()))?;
            let form = reqwest::multipart::Form::new()
                .part("file", part)
                .text("model", stt_model);
            let resp = client
                .post(format!("{base}/audio/transcriptions"))
                .bearer_auth(key)
                .multipart(form)
                .send()
                .await?;
            if resp.status().is_success() {
                let val: serde_json::Value = resp.json().await?;
                if let Some(text) = val.get("text").and_then(serde_json::Value::as_str) {
                    let cleaned = clean_transcript(text);
                    if !cleaned.is_empty() {
                        return Ok(cleaned);
                    }
                }
            }
        }
    }

    for p in providers
        .iter()
        .filter(|p| p.enabled && p.kind == ProviderKind::Gemini)
    {
        if let Ok(Some(key)) = load_api_key(p) {
            let chosen_model =
                pick_preferred_default_model(p.kind, &p.models).or_else(|| p.default_model.clone());
            let Some(model) = chosen_model else {
                continue;
            };
            let base = trim_base_url(
                p.base_url.as_deref(),
                "https://generativelanguage.googleapis.com/v1beta",
            );
            let payload = serde_json::json!({
                "contents": [{
                    "parts": [
                        { "text": "Transcribe the user's spoken audio verbatim. Return only the transcription text with no markdown or commentary." },
                        { "inlineData": { "mimeType": "audio/wav", "data": wav_base64 } }
                    ]
                }]
            });
            let resp = client
                .post(format!("{base}/models/{model}:generateContent?key={key}"))
                .json(&payload)
                .send()
                .await?;
            if resp.status().is_success() {
                let val: serde_json::Value = resp.json().await?;
                if let Some(text) = val
                    .pointer("/candidates/0/content/parts/0/text")
                    .and_then(serde_json::Value::as_str)
                {
                    let cleaned = clean_transcript(text);
                    if !cleaned.is_empty() {
                        return Ok(cleaned);
                    }
                }
            }
        }
    }

    if let Some(agy_cfg) = providers
        .iter()
        .find(|p| p.enabled && p.kind == ProviderKind::AgyCli)
    {
        if let Some(binary) = resolve_executable(agy_cfg.executable_path.as_deref(), &["agy"], &[])
        {
            let fast_model = pick_preferred_default_model(agy_cfg.kind, &agy_cfg.models)
                .or_else(|| agy_cfg.default_model.clone());
            let text =
                transcribe_via_warm_agy_acp(state, app, &binary, wav_base64, fast_model.as_deref())
                    .await?;
            let cleaned = clean_transcript(&text);
            if !cleaned.is_empty() {
                return Ok(cleaned);
            }
        }
    }

    Err(AviError::NotFound(
        "No speech transcription result returned. Ensure AGY CLI, OpenAI, or Gemini is ready."
            .to_string(),
    ))
}

async fn send_json_line(stdin: &mut ChildStdin, val: &serde_json::Value) -> AviResult<()> {
    let mut bytes = serde_json::to_vec(val)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await?;
    stdin.flush().await?;
    Ok(())
}

async fn init_warm_agy_session(
    binary: &std::path::Path,
    preferred_model: Option<&str>,
) -> AviResult<WarmAgySession> {
    let cwd = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let mut child = crate::process::tokio_command(binary)
        .arg("acp")
        .arg("--stdio")
        .current_dir(cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| AviError::Provider("Missing agy acp stdin".to_string()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AviError::Provider("Missing agy acp stdout".to_string()))?;
    let mut reader = BufReader::new(stdout);

    send_json_line(
        &mut stdin,
        &serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": { "name": "avi-voice", "version": env!("CARGO_PKG_VERSION") }
            }
        }),
    )
    .await?;

    let mut line = String::new();
    let mut session_id = String::new();
    let work = async {
        loop {
            line.clear();
            if reader.read_line(&mut line).await? == 0 {
                break;
            }
            let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                continue;
            };
            match val.get("id").and_then(serde_json::Value::as_i64) {
                Some(1) => {
                    send_json_line(
                        &mut stdin,
                        &serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": 2,
                            "method": "session/new",
                            "params": { "cwd": ".", "mcpServers": [] }
                        }),
                    )
                    .await?;
                }
                Some(2) => {
                    let Some(sid) = val
                        .pointer("/result/sessionId")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                    else {
                        return Err(AviError::Provider(
                            "AGY voice missing sessionId".to_string(),
                        ));
                    };
                    session_id = sid.clone();
                    let mut chosen_model = preferred_model.map(str::to_string);
                    if let Some(arr) = val
                        .pointer("/result/models/availableModels")
                        .and_then(serde_json::Value::as_array)
                    {
                        let discovered: Vec<ModelInfo> = arr
                            .iter()
                            .filter_map(|m| {
                                let id = m.get("modelId")?.as_str()?.to_string();
                                let name = m
                                    .get("name")
                                    .and_then(serde_json::Value::as_str)
                                    .unwrap_or(&id)
                                    .to_string();
                                Some(ModelInfo {
                                    id,
                                    name,
                                    context_window: None,
                                    supports_vision: true,
                                    supports_tools: true,
                                })
                            })
                            .collect();
                        if let Some(fast) =
                            pick_preferred_default_model(ProviderKind::AgyCli, &discovered)
                        {
                            chosen_model = Some(fast);
                        }
                    }
                    if let Some(model_id) = chosen_model {
                        let _ = send_json_line(
                            &mut stdin,
                            &serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": 3,
                                "method": "session/set_model",
                                "params": { "sessionId": sid, "modelId": model_id }
                            }),
                        )
                        .await;
                    }
                    break;
                }
                _ => {}
            }
        }
        Ok::<(), AviError>(())
    };

    tokio::time::timeout(Duration::from_secs(15), work)
        .await
        .map_err(|_| AviError::Provider("Timed out warming AGY voice session".to_string()))??;

    if session_id.is_empty() {
        let _ = child.kill().await;
        return Err(AviError::Provider(
            "Failed to initialize AGY voice session".to_string(),
        ));
    }

    Ok(WarmAgySession {
        binary: binary.to_path_buf(),
        child,
        stdin,
        reader,
        session_id,
        next_id: 10,
    })
}

async fn create_isolated_session_on_warm(
    session: &mut WarmAgySession,
    preferred_model: Option<&str>,
) -> AviResult<String> {
    let req_id = session.next_id;
    session.next_id += 1;

    send_json_line(
        &mut session.stdin,
        &serde_json::json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": "session/new",
            "params": { "cwd": ".", "mcpServers": [] }
        }),
    )
    .await?;

    let mut line = String::new();
    let mut sid = String::new();
    let mut available: Vec<ModelInfo> = Vec::new();
    let work = async {
        loop {
            line.clear();
            if session.reader.read_line(&mut line).await? == 0 {
                return Err(AviError::Provider("AGY session closed".to_string()));
            }
            let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                continue;
            };
            if val.get("id").and_then(serde_json::Value::as_i64) == Some(req_id) {
                if let Some(err) = val
                    .pointer("/error/message")
                    .and_then(serde_json::Value::as_str)
                {
                    return Err(AviError::Provider(format!("AGY error: {err}")));
                }
                sid = val
                    .pointer("/result/sessionId")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_default();
                if let Some(arr) = val
                    .pointer("/result/models/availableModels")
                    .and_then(serde_json::Value::as_array)
                {
                    available = arr
                        .iter()
                        .filter_map(|m| {
                            let id = m.get("modelId")?.as_str()?.to_string();
                            let name = m
                                .get("name")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or(&id)
                                .to_string();
                            Some(ModelInfo {
                                id,
                                name,
                                context_window: None,
                                supports_vision: true,
                                supports_tools: true,
                            })
                        })
                        .collect();
                }
                break;
            }
        }
        Ok::<(), AviError>(())
    };

    tokio::time::timeout(Duration::from_secs(8), work)
        .await
        .map_err(|_| AviError::Provider("Timed out opening AGY voice sub-session".to_string()))??;

    if sid.is_empty() {
        return Err(AviError::Provider(
            "AGY sub-session missing sessionId".to_string(),
        ));
    }

    let chosen_model = pick_preferred_default_model(ProviderKind::AgyCli, &available)
        .or_else(|| preferred_model.map(str::to_string));
    if let Some(model_id) = chosen_model {
        let model_req_id = session.next_id;
        session.next_id += 1;
        let _ = send_json_line(
            &mut session.stdin,
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": model_req_id,
                "method": "session/set_model",
                "params": { "sessionId": sid, "modelId": model_id }
            }),
        )
        .await;
    }

    Ok(sid)
}

async fn run_items_on_warm_session(
    session: &mut WarmAgySession,
    target_session_id: &str,
    app: Option<&AppHandle>,
    items: serde_json::Value,
    timeout_secs: u64,
    emit_partials: bool,
) -> AviResult<String> {
    let prompt_id = session.next_id;
    session.next_id += 1;

    send_json_line(
        &mut session.stdin,
        &serde_json::json!({
            "jsonrpc": "2.0",
            "id": prompt_id,
            "method": "session/prompt",
            "params": {
                "sessionId": target_session_id,
                "prompt": items
            }
        }),
    )
    .await?;

    let mut line = String::new();
    let mut output = String::new();

    let work = async {
        loop {
            line.clear();
            if session.reader.read_line(&mut line).await? == 0 {
                return Err(AviError::Provider("AGY session closed".to_string()));
            }
            let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                continue;
            };
            let msg_id = val.get("id").and_then(serde_json::Value::as_i64);
            if msg_id == Some(prompt_id) {
                if let Some(err_msg) = val
                    .pointer("/error/message")
                    .and_then(serde_json::Value::as_str)
                {
                    return Err(AviError::Provider(format!("AGY error: {err_msg}")));
                }
                break;
            }
            if val.get("method").and_then(serde_json::Value::as_str) == Some("session/update")
                && val
                    .pointer("/params/update/sessionUpdate")
                    .and_then(serde_json::Value::as_str)
                    == Some("agent_message_chunk")
            {
                if let Some(t) = val
                    .pointer("/params/update/content/text")
                    .and_then(serde_json::Value::as_str)
                {
                    output.push_str(t);
                    if emit_partials {
                        if let Some(app_ref) = app {
                            let clean_partial = clean_transcript(&output);
                            if !clean_partial.is_empty() {
                                let _ = app_ref.emit("avi://voice-partial", &clean_partial);
                            }
                        }
                    }
                }
            }
        }
        Ok::<(), AviError>(())
    };

    tokio::time::timeout(Duration::from_secs(timeout_secs), work)
        .await
        .map_err(|_| AviError::Provider("AGY session timed out".to_string()))??;

    Ok(clean_transcript(&output))
}

async fn run_prompt_on_warm_session(
    session: &mut WarmAgySession,
    app: Option<&AppHandle>,
    wav_base64: &str,
    preferred_model: Option<&str>,
) -> AviResult<String> {
    let sid = create_isolated_session_on_warm(session, preferred_model)
        .await
        .unwrap_or_else(|_| session.session_id.clone());
    let items = serde_json::json!([
        { "type": "audio", "data": wav_base64, "mimeType": "audio/wav" },
        { "type": "text", "text": "Transcribe the spoken audio verbatim in the exact spoken language. Return only the words spoken." }
    ]);
    run_items_on_warm_session(session, &sid, app, items, 20, true).await
}

async fn ensure_warm_agy_session(
    guard: &mut Option<WarmAgySession>,
    binary: &std::path::Path,
    preferred_model: Option<&str>,
) -> AviResult<()> {
    let needs_reset = match guard.as_mut() {
        Some(existing) => {
            existing.binary != binary || !matches!(existing.child.try_wait(), Ok(None))
        }
        None => true,
    };

    if needs_reset {
        if let Some(mut old) = guard.take() {
            let _ = old.child.kill().await;
        }
        *guard = Some(init_warm_agy_session(binary, preferred_model).await?);
    }
    Ok(())
}

async fn transcribe_via_warm_agy_acp(
    state: &AppState,
    app: Option<&AppHandle>,
    binary: &std::path::Path,
    wav_base64: &str,
    preferred_model: Option<&str>,
) -> AviResult<String> {
    let mut guard = state.voice_recorder.warm_agy.lock().await;
    ensure_warm_agy_session(&mut guard, binary, preferred_model).await?;

    if let Some(session) = guard.as_mut() {
        match run_prompt_on_warm_session(session, app, wav_base64, preferred_model).await {
            Ok(text) => return Ok(text),
            Err(_) => {
                if let Some(mut stale) = guard.take() {
                    let _ = stale.child.kill().await;
                }
            }
        }
    }

    let mut fresh = init_warm_agy_session(binary, preferred_model).await?;
    let res = run_prompt_on_warm_session(&mut fresh, app, wav_base64, preferred_model).await;
    if res.is_ok() {
        *guard = Some(fresh);
    } else {
        let _ = fresh.child.kill().await;
    }
    res
}

pub fn strip_markdown_for_speech(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_code_fence = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence {
            continue;
        }
        let without_heading = trimmed.trim_start_matches('#').trim();
        let without_bullet = without_heading
            .strip_prefix("- ")
            .or_else(|| without_heading.strip_prefix("* "))
            .or_else(|| without_heading.strip_prefix("> "))
            .unwrap_or(without_heading);
        if without_bullet.is_empty()
            || without_bullet
                .chars()
                .all(|c| c == '-' || c == '|' || c == '=')
        {
            continue;
        }

        let cleaned_line = strip_inline_markdown(without_bullet);
        if !cleaned_line.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&cleaned_line);
        }
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_inline_markdown(text: &str) -> String {
    let mut s = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']') {
                let end_label = i + 1 + close_bracket;
                if chars.get(end_label + 1) == Some(&'(') {
                    if let Some(close_paren) = chars[end_label + 2..].iter().position(|&c| c == ')')
                    {
                        for &ch in &chars[i + 1..end_label] {
                            s.push(ch);
                        }
                        i = end_label + 2 + close_paren + 1;
                        continue;
                    }
                }
            }
        }
        let ch = chars[i];
        if ch == '`' || ch == '*' || ch == '_' {
            i += 1;
            continue;
        }
        s.push(ch);
        i += 1;
    }

    s.split_whitespace()
        .filter(|tok| {
            !tok.starts_with("http://")
                && !tok.starts_with("https://")
                && !tok.starts_with('{')
                && !tok.ends_with('}')
        })
        .map(|tok| {
            if tok.contains('/') && tok.len() > 20 {
                tok.rsplit('/').next().unwrap_or(tok)
            } else {
                tok
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn naturalize_for_speech(text: &str) -> String {
    let mut out = text
        .replace("avi.", "Avi")
        .replace("Avi.", "Avi")
        .replace(" - ", ", ")
        .replace(": ", ", ");

    let mut without_parens = String::with_capacity(out.len());
    let mut depth = 0usize;
    for ch in out.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => without_parens.push(ch),
            _ => {}
        }
    }
    out = without_parens;
    out = out.replace(" ,", ",").replace(",,", ",");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn looks_too_technical_for_raw_speech(raw: &str, stripped: &str) -> bool {
    raw.contains("```")
        || raw.contains('\n')
        || raw.contains('{')
        || raw.contains('(')
        || raw.contains('[')
        || raw.contains('_')
        || raw.contains(": ")
        || raw.contains("http://")
        || raw.contains("https://")
        || raw.contains('/')
        || stripped.chars().count() > 95
}

fn supports_fast_http_summary(kind: ProviderKind) -> bool {
    matches!(
        kind,
        ProviderKind::OpenAi
            | ProviderKind::Gemini
            | ProviderKind::OpenAiCompatible
            | ProviderKind::ClaudeApi
            | ProviderKind::Ollama
    )
}

fn supports_fast_cli_summary(kind: ProviderKind) -> bool {
    matches!(kind, ProviderKind::ClaudeCode | ProviderKind::CodexCli)
}

fn cli_summary_candidates(kind: ProviderKind) -> &'static [&'static str] {
    match kind {
        ProviderKind::ClaudeCode => &["claude"],
        ProviderKind::CodexCli => &["codex"],
        _ => &[],
    }
}

fn is_cli_summary_ready(p: &ProviderConfig) -> bool {
    p.enabled
        && supports_fast_cli_summary(p.kind)
        && resolve_executable(
            p.executable_path.as_deref(),
            cli_summary_candidates(p.kind),
            &[],
        )
        .is_some()
}

async fn summarize_via_provider_turn(
    state: &AppState,
    provider: &ProviderConfig,
    summary_prompt: &str,
    locale: &str,
) -> Option<String> {
    if !provider.enabled {
        return None;
    }
    if supports_fast_http_summary(provider.kind) {
        if !is_http_provider_ready(provider) {
            return None;
        }
    } else if !is_cli_summary_ready(provider) {
        return None;
    }

    let connector = state.registry.connector_for(provider.kind);
    let model_id = pick_preferred_default_model(provider.kind, &provider.models)
        .or_else(|| provider.default_model.clone());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let ctx = ExecutionContext {
        task_id: "fast-summary".to_string(),
        conversation_id: "fast-summary".to_string(),
        prompt: summary_prompt.to_string(),
        history: Vec::new(),
        model_id,
        project_dir: None,
        execution_mode: ExecutionMode::Plan,
        attachments: Vec::new(),
        mcp_servers: Vec::new(),
        external_session_id: None,
        event_tx: tx,
        cancel_token: tokio_util::sync::CancellationToken::new(),
        permission_broker: Arc::new(PermissionBroker::new()),
        app_handle: None,
        locale: locale.to_string(),
    };
    let timeout_secs = if supports_fast_http_summary(provider.kind) {
        10
    } else {
        14
    };
    let res = tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        connector.run_turn(provider, ctx),
    )
    .await;
    if let Ok(Ok(outcome)) = res {
        let cleaned = strip_markdown_for_speech(&outcome.text);
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
    }
    None
}

async fn summarize_via_warm_agy(
    state: &AppState,
    agy: &ProviderConfig,
    summary_prompt: &str,
) -> Option<String> {
    if !agy.enabled || agy.kind != ProviderKind::AgyCli || !agy.use_acp {
        return None;
    }
    let bin = resolve_executable(agy.executable_path.as_deref(), &["agy", "antigravity"], &[])?;
    let preferred_model = pick_preferred_default_model(ProviderKind::AgyCli, &agy.models)
        .or_else(|| agy.default_model.clone());
    let items = serde_json::json!([{ "type": "text", "text": summary_prompt }]);

    let mut guard = state.voice_recorder.warm_agy.lock().await;
    let _ = ensure_warm_agy_session(&mut guard, &bin, preferred_model.as_deref()).await;
    if let Some(session) = guard.as_mut() {
        let sid = create_isolated_session_on_warm(session, preferred_model.as_deref())
            .await
            .unwrap_or_else(|_| session.session_id.clone());
        if let Ok(summary) = run_items_on_warm_session(session, &sid, None, items, 12, false).await
        {
            let clean = strip_markdown_for_speech(&summary);
            if !clean.is_empty() {
                return Some(clean);
            }
        } else if let Some(mut stale) = guard.take() {
            let _ = stale.child.kill().await;
        }
    }
    None
}

pub async fn generate_fast_summary(
    app: &AppHandle,
    active_provider: Option<&ProviderConfig>,
    summary_prompt: &str,
    locale: &str,
) -> Option<String> {
    let state = app.try_state::<AppState>()?;

    if let Some(prov) = active_provider {
        if is_http_provider_ready(prov) {
            if let Some(summary) =
                summarize_via_provider_turn(&state, prov, summary_prompt, locale).await
            {
                return Some(summary);
            }
        } else if prov.kind == ProviderKind::AgyCli {
            if let Some(summary) = summarize_via_warm_agy(&state, prov, summary_prompt).await {
                return Some(summary);
            }
        } else if is_cli_summary_ready(prov) {
            if let Some(summary) =
                summarize_via_provider_turn(&state, prov, summary_prompt, locale).await
            {
                return Some(summary);
            }
        }
    }

    let providers = state.storage.list_providers().ok()?;
    let active_id = active_provider.map(|p| p.id.as_str());

    for prov in providers
        .iter()
        .filter(|p| Some(p.id.as_str()) != active_id && is_http_provider_ready(p))
    {
        if let Some(summary) =
            summarize_via_provider_turn(&state, prov, summary_prompt, locale).await
        {
            return Some(summary);
        }
    }

    if let Some(agy) = providers.iter().find(|p| {
        Some(p.id.as_str()) != active_id && p.kind == ProviderKind::AgyCli && p.enabled && p.use_acp
    }) {
        if let Some(summary) = summarize_via_warm_agy(&state, agy, summary_prompt).await {
            return Some(summary);
        }
    }

    for prov in providers
        .iter()
        .filter(|p| Some(p.id.as_str()) != active_id && is_cli_summary_ready(p))
    {
        if let Some(summary) =
            summarize_via_provider_turn(&state, prov, summary_prompt, locale).await
        {
            return Some(summary);
        }
    }

    None
}

pub fn summarize_text_for_speech(raw: &str, max_chars: usize) -> String {
    let stripped = strip_markdown_for_speech(raw);
    if stripped.is_empty() {
        return String::new();
    }

    if stripped.chars().count() <= max_chars {
        return stripped;
    }

    let mut sentences = Vec::new();
    let mut cur = String::new();
    for ch in stripped.chars() {
        cur.push(ch);
        if ch == '.' || ch == '!' || ch == '?' {
            let trimmed = cur.trim().to_string();
            if !trimmed.is_empty() {
                sentences.push(trimmed);
            }
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }

    let mut summary = String::new();
    for sentence in sentences {
        let candidate_len = if summary.is_empty() {
            sentence.chars().count()
        } else {
            summary.chars().count() + 1 + sentence.chars().count()
        };
        if candidate_len <= max_chars {
            if !summary.is_empty() {
                summary.push(' ');
            }
            summary.push_str(&sentence);
        } else if summary.is_empty() {
            let mut cutoff = String::new();
            for word in sentence.split_whitespace() {
                if cutoff.chars().count() + word.chars().count() + 4 > max_chars {
                    break;
                }
                if !cutoff.is_empty() {
                    cutoff.push(' ');
                }
                cutoff.push_str(word);
            }
            if !cutoff.is_empty() {
                cutoff.push('.');
            }
            return cutoff;
        } else {
            break;
        }
    }

    if summary.is_empty() {
        stripped.chars().take(max_chars).collect()
    } else {
        summary
    }
}

fn is_http_provider_ready(p: &ProviderConfig) -> bool {
    p.enabled
        && supports_fast_http_summary(p.kind)
        && (!p.requires_api_key || matches!(load_api_key(p), Ok(Some(k)) if !k.is_empty()))
}

pub async fn prepare_speech_summary(
    app: &AppHandle,
    active_provider: Option<&ProviderConfig>,
    raw: &str,
    locale: &str,
) -> String {
    let trimmed_raw = raw.trim();
    if trimmed_raw.is_empty() {
        return String::new();
    }

    let stripped = strip_markdown_for_speech(raw);
    if !stripped.is_empty() && !looks_too_technical_for_raw_speech(raw, &stripped) {
        return naturalize_for_speech(&stripped);
    }

    let resolved_locale = crate::platform::resolve_locale(locale);
    let excerpt: String = raw.chars().take(2200).collect();
    let summary_prompt = format!(
        "Respond ONLY in the user's language ({resolved_locale}). Rewrite this assistant reply as 1 to 2 relaxed, natural spoken sentences (under 38 words total) that sound like a real human talking aloud. Use everyday contractions (I'm, you've, it's, that's), commas for gentle natural pauses, write Avi without a dot, and never read lists verbatim, code, paths, JSON, URLs, or parentheses.\n\nReply:\n{excerpt}"
    );

    if let Some(summary) =
        generate_fast_summary(app, active_provider, &summary_prompt, &resolved_locale).await
    {
        return naturalize_for_speech(&summary);
    }

    naturalize_for_speech(&summarize_text_for_speech(raw, 165))
}

pub fn stop_all_speech() {
    platform::stop_speaking();
}

pub fn is_any_speaking() -> bool {
    platform::is_speaking()
}

pub async fn speak_natural(
    _app: &AppHandle,
    raw_text: &str,
    voice: &VoiceSettings,
) -> AviResult<()> {
    stop_all_speech();
    let clean = naturalize_for_speech(raw_text);
    if clean.trim().is_empty() {
        return Ok(());
    }
    let explicit_os_voice = voice
        .voice_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    platform::speak_text(&clean, voice.rate, explicit_os_voice)
}
