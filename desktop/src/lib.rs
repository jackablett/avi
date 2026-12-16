pub mod commands;
pub mod desktop_mcp;
pub mod error;
pub mod models;
pub mod orchestrator;
pub mod platform;
pub mod process;
pub mod providers;
pub mod runner;
pub mod safety;
pub mod secrets;
pub mod storage;
pub mod updater;
pub mod voice;

use commands::{
    annotate_desktop_window, cancel_task, capture_clipboard_context, capture_screen_context,
    check_app_updates, check_os_permissions, clear_all_conversations, clear_canvas_annotations,
    clear_provider_secret, complete_onboarding, complete_screen_annotation, copy_to_clipboard,
    delete_conversation, delete_mcp_server, delete_provider, discover_provider_models,
    dismiss_generative_card, dock_orb, execute_ui_action, get_active_display, get_app_update_state,
    get_canvas_snapshot, get_conversation_messages, get_orb_snapshot, get_settings,
    get_speech_mode, hide_command_window, hide_quick_chat, install_app_update, list_active_tasks,
    list_audit_log, list_conversations, list_desktop_windows, list_displays, list_mcp_servers,
    list_providers, list_system_voices, open_onboarding_window, open_privacy_settings,
    open_settings_window, probe_provider, push_canvas_annotation, push_generative_card,
    rename_conversation, request_os_permission, reset_app, resolve_permission, return_orb,
    roam_orb, run_prompt, save_mcp_server, save_provider, save_settings, search_conversations,
    set_canvas_interactive, set_orb_state, set_speech_mode, show_command_window, show_quick_chat,
    speak_response, start_voice_capture, steer_active_run, stop_speaking, stop_voice_capture,
    test_mcp_server, toggle_orb, toggle_quick_chat, transcribe_audio_wav, undock_orb,
    update_canvas_hit_rects, update_generative_card, AppState,
};
use orchestrator::Orchestrator;
use providers::{ConnectorRegistry, PermissionBroker};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use storage::Storage;
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("avi.db");
            let storage = Arc::new(Storage::open(db_path)?);
            let settings = storage.load_settings().unwrap_or_else(|err| {
                tracing::warn!("Settings load failed during setup, using defaults: {err}");
                models::AppSettings::default()
            });
            let orchestrator = Arc::new(Orchestrator::new(settings.clone()));
            let registry = Arc::new(ConnectorRegistry::new());
            let permission_broker = Arc::new(PermissionBroker::new());
            let speech_mode = Arc::new(AtomicBool::new(false));
            let desktop_mcp_url = Arc::new(Mutex::new(None));

            app.manage(AppState {
                storage,
                registry,
                orchestrator: Arc::clone(&orchestrator),
                permission_broker,
                active_tasks: Arc::new(Mutex::new(HashMap::new())),
                speech_mode: Arc::clone(&speech_mode),
                speech_menu_item: Mutex::new(None),
                voice_recorder: Arc::new(voice::VoiceRecorderState::new()),
                desktop_mcp_url: Arc::clone(&desktop_mcp_url),
                pending_update: Mutex::new(None),
            });

            let app_for_mcp = app.handle().clone();
            let mcp_url_slot = Arc::clone(&desktop_mcp_url);
            tauri::async_runtime::spawn(async move {
                match desktop_mcp::start_loopback_mcp_server(app_for_mcp).await {
                    Ok(url) => {
                        if let Ok(mut guard) = mcp_url_slot.lock() {
                            *guard = Some(url);
                        }
                    }
                    Err(err) => {
                        tracing::warn!("Loopback MCP server failed to start: {err}");
                    }
                }
            });

            let show_dock = settings.show_dock_icon;
            let initial_theme = settings.theme;
            let show_orb = settings.onboarding_completed && settings.cursor_companion.enabled;
            let app_handle = app.handle().clone();
            let _ = app.run_on_main_thread(move || {
                platform::set_dock_visibility(&app_handle, show_dock);
                platform::apply_window_theme(&app_handle, initial_theme);
                if let Some(orb_win) = app_handle.get_webview_window("orb") {
                    platform::configure_orb_window(&orb_win);
                    if show_orb {
                        let _ = orb_win.show();
                    } else {
                        let _ = orb_win.hide();
                    }
                }
                if let Some(canvas_win) = app_handle.get_webview_window("canvas") {
                    platform::configure_canvas_window(&canvas_win, false);
                }
                if let Some(cmd_win) = app_handle.get_webview_window("command") {
                    platform::configure_command_window(&cmd_win);
                }
                if let Some(settings_win) = app_handle.get_webview_window("settings") {
                    platform::configure_surface_window(&settings_win);
                }
                if let Some(onb_win) = app_handle.get_webview_window("onboarding") {
                    platform::configure_surface_window(&onb_win);
                }
                if let Some(quick_win) = app_handle.get_webview_window("quick-chat") {
                    let _ = quick_win.set_always_on_top(true);
                    let _ = quick_win.hide();
                }
            });

            if let Some(settings_win) = app.get_webview_window("settings") {
                let settings_clone = settings_win.clone();
                settings_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = settings_clone.hide();
                    }
                });
            }

            if let Some(cmd_win) = app.get_webview_window("command") {
                let cmd_clone = cmd_win.clone();
                cmd_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = cmd_clone.hide();
                    }
                });
            }

            if let Some(quick_win) = app.get_webview_window("quick-chat") {
                let quick_clone = quick_win.clone();
                quick_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = quick_clone.hide();
                    }
                });
            }

            if let Some(onb_win) = app.get_webview_window("onboarding") {
                let onb_clone = onb_win.clone();
                onb_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = onb_clone.hide();
                    }
                });
            }

            let open_item = MenuItem::with_id(app, "open", "Open avi.", true, None::<&str>)?;
            let speech_item = CheckMenuItem::with_id(
                app,
                "speech_mode",
                "Speech Mode",
                true,
                false,
                None::<&str>,
            )?;
            let annotate_item =
                MenuItem::with_id(app, "annotate", "Draw on Screen", true, None::<&str>)?;
            let toggle_orb_item = MenuItem::with_id(
                app,
                "toggle_orb",
                "Toggle Cursor Companion",
                true,
                None::<&str>,
            )?;
            let clear_item = MenuItem::with_id(
                app,
                "clear_canvas",
                "Clear Screen Drawings",
                true,
                None::<&str>,
            )?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit avi.", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &speech_item,
                    &annotate_item,
                    &toggle_orb_item,
                    &clear_item,
                    &sep,
                    &settings_item,
                    &quit_item,
                ],
            )?;

            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut guard) = state.speech_menu_item.lock() {
                    *guard = Some(speech_item.clone());
                }
            }

            let _ = commands::register_shortcuts(app.handle(), &settings);
            orchestrator.start_loop(app.handle().clone());

            if settings.onboarding_completed {
                commands::toggle_command_window(app.handle(), Some(true));
            } else {
                commands::open_onboarding_window(app.handle().clone());
            }

            let app_for_warmup = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Some(state) = app_for_warmup.try_state::<AppState>() {
                    if let Ok(providers) = state.storage.list_providers() {
                        let mut updated_any = false;
                        for mut cfg in providers {
                            if !cfg.enabled || !cfg.models.is_empty() {
                                continue;
                            }
                            if cfg.category != crate::models::ConnectorCategory::LocalCliAgent {
                                continue;
                            }
                            let connector = state.registry.connector_for(cfg.kind);
                            if let Ok(models) = connector.discover_models(&cfg).await {
                                if !models.is_empty() {
                                    cfg.models = models;
                                    if cfg.default_model.is_none() {
                                        cfg.default_model =
                                            crate::providers::pick_preferred_default_model(
                                                cfg.kind,
                                                &cfg.models,
                                            );
                                    }
                                    cfg.updated_at = chrono::Utc::now().to_rfc3339();
                                    let _ = state.storage.upsert_provider(&cfg);
                                    updated_any = true;
                                    if let Ok(mut s) = state.storage.load_settings() {
                                        if s.active_provider_id == cfg.id
                                            && s.active_model_id.is_none()
                                        {
                                            s.active_model_id = cfg.default_model.clone();
                                            let _ = state.storage.save_settings(&s);
                                            let _ =
                                                app_for_warmup.emit("avi://settings-updated", &s);
                                        }
                                    }
                                }
                            }
                        }
                        if updated_any {
                            let _ = app_for_warmup.emit("avi://providers-updated", ());
                        }
                    }
                }
            });

            updater::spawn_periodic_update_checker(app.handle().clone());

            let tray_icon = Image::from_bytes(include_bytes!("../icons/tray.png"))
                .ok()
                .or_else(|| app.default_window_icon().cloned());

            if let Some(tray_icon) = tray_icon {
                #[cfg(target_os = "macos")]
                let mut tray_builder = TrayIconBuilder::new()
                    .icon_templated(tray_icon)
                    .tooltip("avi. Always within reach.")
                    .menu(&menu);

                #[cfg(not(target_os = "macos"))]
                let mut tray_builder = TrayIconBuilder::new()
                    .icon(tray_icon)
                    .tooltip("avi. Always within reach.")
                    .menu(&menu);

                tray_builder = tray_builder
                    .on_menu_event(move |app, event| match event.id.as_ref() {
                        "open" => commands::toggle_command_window(app, Some(true)),
                        "speech_mode" => {
                            if let Some(state) = app.try_state::<AppState>() {
                                let next = !state.speech_mode.load(Ordering::Relaxed);
                                commands::apply_speech_mode(app, &state, next);
                            }
                        }
                        "annotate" => {
                            if let Some(state) = app.try_state::<AppState>() {
                                let active = state.orchestrator.canvas_snapshot().interactive;
                                state.orchestrator.set_canvas_interactive(app, !active);
                            }
                        }
                        "toggle_orb" => {
                            if let Some(state) = app.try_state::<AppState>() {
                                state.orchestrator.toggle_orb_visible(app);
                            }
                        }
                        "clear_canvas" => {
                            if let Some(state) = app.try_state::<AppState>() {
                                state.orchestrator.clear_annotations(app);
                            }
                        }
                        "settings" => {
                            if let Some(win) = app.get_webview_window("settings") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            commands::toggle_command_window(tray.app_handle(), None);
                        }
                    });

                if let Err(err) = tray_builder.build(app) {
                    tracing::warn!("Tray icon unavailable on this session: {err}");
                }
            } else {
                tracing::warn!("Tray icon asset missing; continuing without tray icon");
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            list_providers,
            save_provider,
            delete_provider,
            clear_provider_secret,
            probe_provider,
            discover_provider_models,
            list_conversations,
            search_conversations,
            rename_conversation,
            get_conversation_messages,
            delete_conversation,
            clear_all_conversations,
            list_mcp_servers,
            save_mcp_server,
            test_mcp_server,
            delete_mcp_server,
            run_prompt,
            cancel_task,
            steer_active_run,
            resolve_permission,
            list_active_tasks,
            get_orb_snapshot,
            get_canvas_snapshot,
            toggle_orb,
            roam_orb,
            return_orb,
            dock_orb,
            undock_orb,
            set_orb_state,
            set_canvas_interactive,
            push_canvas_annotation,
            clear_canvas_annotations,
            update_canvas_hit_rects,
            push_generative_card,
            update_generative_card,
            dismiss_generative_card,
            execute_ui_action,
            annotate_desktop_window,
            list_desktop_windows,
            list_displays,
            get_active_display,
            check_os_permissions,
            request_os_permission,
            open_privacy_settings,
            capture_clipboard_context,
            copy_to_clipboard,
            capture_screen_context,
            speak_response,
            stop_speaking,
            start_voice_capture,
            stop_voice_capture,
            list_system_voices,
            get_speech_mode,
            set_speech_mode,
            transcribe_audio_wav,
            list_audit_log,
            show_command_window,
            complete_screen_annotation,
            hide_command_window,
            toggle_quick_chat,
            show_quick_chat,
            hide_quick_chat,
            open_settings_window,
            open_onboarding_window,
            complete_onboarding,
            reset_app,
            get_app_update_state,
            check_app_updates,
            install_app_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building avi application")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        let onboarded = state
                            .storage
                            .load_settings()
                            .map(|s| s.onboarding_completed)
                            .unwrap_or(true);
                        if !onboarded {
                            commands::open_onboarding_window(app_handle.clone());
                        } else {
                            commands::toggle_command_window(app_handle, Some(true));
                        }
                    } else {
                        commands::toggle_command_window(app_handle, Some(true));
                    }
                }
            }
            let _ = (&app_handle, &event);
        });
}
