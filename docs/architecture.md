# Architecture

## Overview

**avi.** separates native desktop orchestration from the React user interface using Tauri v2 and Tokio.

```text
+-----------------------------------------------------------------------------+
|                           React 19 + TypeScript UI                          |
|  ?window=orb | ?window=canvas | ?window=command | ?window=settings | ?onb   |
+-----------------------------------------------------------------------------+
                       |  Tauri IPC Commands & Events  |
+-----------------------------------------------------------------------------+
|                              Rust Core (desktop/)                           |
|  commands.rs -> Orchestrator (60Hz loop) + ConnectorRegistry + MCP Server   |
|              -> Storage (SQLite WAL)     + SecretStore (OS Keyring)         |
+-----------------------------------------------------------------------------+
|                        Platform Abstraction (platform/)                     |
|         macos.rs (AppKit/CG/Vision) | windows.rs (Win32) | linux.rs         |
+-----------------------------------------------------------------------------+
```

## Five-Window Companion Design

1. **Orb Window (`orb`)**: A `156x156` transparent, shadowless, non-activating, click-through overlay that tracks pointer position cleanly across monitors and spaces, with idle breathing/bobbing, velocity-aware eye direction, hover/click docking into the command window hero slot, and hidden state until onboarding completes.
2. **Universal Screen Canvas (`canvas`)**: A display-sized transparent overlay sitting above normal application windows. Click-through by default, it renders tapered comet trails, AI callouts, spotlights, arrows, and draggable generative UI cards (`avi_render_ui`), and adapts borders dynamically to notches and display corner radii. Activating Draw mode (`Option+Shift+A` / `Alt+Shift+A`) captures interactive annotations and attaches them to prompts.
3. **Floating Command Interface (`command`)**: Summoned via global shortcut (`Option+Space` / `Alt+Space`) and dismissed with `Escape`. Features streaming Markdown, collapsed live thought/tool steps, live token readout, searchable SQLite chat history drawer, seasonal pixel accessories on the center mascot, project directory selector, speech mode toggle, and interactive approval dialogs.
4. **Settings Window (`settings`)**: Floating layered settings window structured across four sections (`General`, `Companion & UI`, `AI Engines & MCP`, `Voice & Trust`) with OS-native blur/vibrancy, accent customization, dynamic provider/model refresh, voice filtering, privacy gates, audit log inspection, and full app reset.
5. **Onboarding Window (`onboarding`)**: Five-step setup flow (`Welcome`, `Companion`, `Engine`, `Permissions`, `Ready`) that probes installed CLI agents dynamically, requests OS permissions, and morphs the completion orb smoothly out to the user's cursor on finish.

## Platform Layer (`desktop/src/platform/`)

- **macOS (`macos.rs`)**: Uses `objc2`, `objc2-app-kit`, `CoreGraphics`, and Apple Vision (`VNRecognizeTextRequest`) for cursor tracking (`NSEvent::mouseLocation`), multi-monitor `NSScreen` visible/safe-area metrics, `NSWindow` overlay/blur styling, `CGWindowListCopyWindowInfo` window discovery, `CGPreflightScreenCaptureAccess` / `AXIsProcessTrusted`, Keychain storage, and `say`.
- **Windows (`windows.rs`)**: Uses Win32 `GetCursorPos`, layered click-through `HWND_TOPMOST` overlays, Credential Manager, UIA/PowerShell window helpers (spawned with `CREATE_NO_WINDOW`), and `System.Speech`.
- **Linux (`linux.rs`)**: Uses Tauri cursor passthrough (`set_ignore_cursor_events`), monitor bounds, `wl-clipboard`/`xclip`/`xsel`, `grim`/`scrot`, and `spd-say`/`espeak`.
- **Process Runner (`process.rs`)**: Centralizes all `std::process::Command` and `tokio::process::Command` spawning with Windows `CREATE_NO_WINDOW`, `kill_on_drop(true)`, and a bounded concurrency semaphore.

## Loopback MCP Server & Persistence

- **Desktop MCP (`desktop_mcp/`)**: Loopback JSON-RPC server (`avi-desktop`) providing AI agents with runtime UI rendering (`avi_render_ui`), screen drawing/roaming, dynamic settings read/write (`avi_get_settings`, `avi_update_settings` with secret/safety guards), browser/app navigation (`avi_open_url`, `avi_focus_app`, `avi_switch_tab`, `avi_press_key`), and OCR/window inspection (`avi_inspect_screen`).
- **Safety Engine (`safety/`)**: Modular path, shell, and network guards enforced across desktop actions and MCP tool calls.
- **SQLite (`storage.rs`)**: Stores settings, discovered provider models, searchable chat threads (`conversations`), messages, tool calls, MCP servers, and the privacy audit log in `avi.db` using WAL mode.
- **OS Keyring (`secrets.rs`)**: Stores all API keys exclusively via native credential backends under service `com.jackablett.avi`.
