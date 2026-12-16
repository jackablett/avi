---
name: avi-companion-dev
description: Development workflow, architecture invariants, formatting standards, and verification checklist for working on avi. (Rust + Tauri v2 + React 19).
---

# avi. Companion Development Skill

Follow these repository invariants whenever building UI, Rust backend commands, MCP tools, or provider connectors in **avi.**.

## Repository Map

- **Frontend (`app/`, imported via `@/*`)**:
    - `app/api/`: IPC client (`client.ts`), TypeScript domain models (`types.ts`), and Vitest tests (`types.test.ts`).
    - `app/shared/`: Accent derivation (`accent.ts`), `cn(...)` class merger (`cn.ts`), shortcut platform formatters (`shortcuts.ts`), seasonal pixel accessories (`seasonal-accessories.ts`), procedural Web Audio chimes (`sounds.ts`), and Tauri event subscriptions (`tauri-events.ts`).
    - `app/hooks/`: `useAviSettings`, `useCommandStream`, `useTheme`, `useVoiceMode`.
    - `app/ui/controls/`: Shared primitive components (`button`, `badge`, `typography`, `input`, `select-menu`, `switch`, `slider`, `section-card`, `shortcut-keycaps`, `alert-dialog`, `accent-picker`).
    - `app/ui/components/`: `AviOrb`, `AviSplash`, `MorphOrbSlot`, `UpdateDialog`, `MarkdownMessage`, `PermissionList`, `ProviderBadge`, plus modular `generative/` (`chart-blocks`, `content-blocks`, `html-block`, `block-renderer`, `tone`) and `generative-card.tsx`.
    - `app/ui/canvas/`: `trail-geometry.ts`, `canvas-annotations.tsx`, `draw-toolbar.tsx`.
    - `app/ui/command/`: `command-header.tsx`, `empty-stage.tsx`, `command-dialogs.tsx`, `composer-bar.tsx`, `history-drawer.tsx`, `message-feed.tsx`.
    - `app/ui/settings/` & `app/ui/onboarding/`: `general-section.tsx`, `cursor-section.tsx`, `integrations-section.tsx`, `privacy-section.tsx`, `providers-section.tsx`, `voice-shortcuts-section.tsx`, `onboarding-steps.tsx`.
    - `app/windows/`: Five dedicated windows (`orb`, `canvas`, `command`, `settings`, `onboarding`) with synchronous pre-paint styling via `public/theme-boot.js`.
- **Desktop Core (`desktop/`)**:
    - `desktop/src/commands.rs`: Tauri IPC command handlers (`apply_and_save_settings`, onboarding launch/reset, shortcuts, voice, chat CRUD/FTS search, update checks).
    - `desktop/src/orchestrator.rs`: 60Hz cursor tracking loop, bezel/docking/roaming physics, trail generation, canvas hit rects, smooth Bezier pointer automation, and action pulse rings.
    - `desktop/src/desktop_mcp/`: Modular loopback MCP server (`mod.rs`, `schemas.rs`, `settings_patch.rs`, `generative_ui.rs`).
    - `desktop/src/safety/`: Modular trust & safety engine (`mod.rs`, `paths.rs`, `shell.rs`, `network.rs`).
    - `desktop/src/updater.rs`: Dynamic GitHub Releases semver check and cross-platform installer launcher.
    - `desktop/src/providers/`: `AiConnector` implementations (`agy.rs`, `claude.rs`, `custom_cli.rs`, `gemini.rs`, `openai_compat.rs`, `mcp.rs`) + `build_global_system_prompt`.
    - `desktop/src/platform/`: OS-isolated implementations in `macos.rs`, `windows.rs`, and `linux.rs` behind `platform/mod.rs`.

## Mandatory Rules

1. Run Prettier (`tabWidth: 4`) via `npm run format` and Rust formatting via `cd desktop && cargo fmt`.
2. Write zero code comments and zero Unicode em dashes (`U+2014`).
3. Never use `any` or `unknown` in TypeScript; prefer `@/*` path aliases over deep `../` imports.
4. Compose all UI using primitives from `@/ui/controls/` and `cn(...)` from `@/shared/cn`.
5. Keep all AI models, versions, voices, locales, shortcuts, and prompts dynamically resolved at runtime with zero static catalogs or hardcoded credentials.
6. Keep components and Rust modules small and single-purpose, passing `cargo clippy --all-targets -- -D warnings`.
7. Gate cursor companion and canvas cursor trails on `settings.onboarding_completed && settings.cursor_companion.enabled` and keep pre-paint theme caching instant via `public/theme-boot.js`.
8. Before finishing any change, verify cleanly:

```bash
npm run format:check
npm run lint
npm test
npm run build
cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
