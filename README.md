<div align="center">

<img src="docs/avi-buddy.gif" alt="avi. pixel buddy" width="96" height="96" />

# avi.

**Always within reach.**

A lightweight desktop AI companion that follows your cursor, talks naturally, draws helpful cards on screen, and connects to the AI tools you already have.

Created by **Jack Ablett**.

[Download Latest Release](https://github.com/jackablett/avi./releases)

</div>

---

## Preview

### Annotation & Drawing Mode

Sketch freehand notes, highlight regions, point with arrows, drop spotlight rings, and pair live screen annotations with interactive Generative UI cards, then send the annotated frame straight to `avi.` in one click.

![avi. live annotation and drawing mode with freehand ink, highlight box, arrow pointer, spotlight ring, text callout, and active drawing toolbar](docs/screenshots/annotation-mode.png)

### Command Bar & Chat

Summon `avi.` from anywhere with a global shortcut to inspect files, run local AI engines, and stream syntax-highlighted answers with workspace context.

![avi. main chat and command bar in dark mode](docs/screenshots/main-chat.png)

### Settings & Appearance

Customize theme matching, accent color, default workspace, cursor companion behavior, AI engines, and built-in auto-updates.

![avi. settings window showing theme, accent color, workspace, and update controls](docs/screenshots/settings.png)

---

## What It Does

- **Follows Your Cursor**: A small pixel orb sits beside your pointer across screens and apps, morphs into a chat bar when summoned, and fades away when you don't need it.
- **Draws & Answers on Screen**: Sketch over any window to ask questions about what you're looking at, or let Avi pop up interactive cards, checklists, tables, and charts.
- **Speaks & Listens Naturally**: Press one shortcut to talk hands-free anywhere without opening a window, with concise spoken replies and subtle UI chimes.
- **Works With Your AI Setup**: Automatically detects local CLI tools (**Google Antigravity CLI**, **Codex CLI**, **Claude Code**) and supports **OpenAI**, **Google Gemini**, **Claude**, **Ollama**, and **MCP servers**.
- **Built for macOS, Windows & Linux**: Native cursor tracking, click-through overlays, silent background process execution (no console window flashes on Windows), and OS-native credential storage on every platform.
- **Built-In Auto Updates**: Checks GitHub Releases automatically and lets you update straight from the app or Settings.

---

## Quick Setup

### Download an Installer

Grab the latest release from the [Releases page](https://github.com/jackablett/avi./releases). Automated release builds are published for all supported platforms:

| Platform              | Architecture | Artifacts             |
| --------------------- | ------------ | --------------------- |
| macOS (Apple Silicon) | `aarch64`    | `.dmg`, `.app`        |
| macOS (Intel)         | `x86_64`     | `.dmg`, `.app`        |
| Linux                 | `x86_64`     | `.AppImage`, `.deb`   |
| Windows               | `x86_64`     | `.msi`, `.exe` (NSIS) |

On macOS, if Gatekeeper blocks opening an unnotarized browser download after dragging `avi.app` into **Applications**, run once in Terminal:

```bash
xattr -cr /Applications/avi.app
```

### Run From Source

Make sure you have **Node.js 22+** and **Rust** installed, then run:

```bash
git clone https://github.com/jackablett/avi..git avi
cd avi
npm install
npm run tauri dev
```

To run the frontend alone in the browser during UI development:

```bash
npm run dev
```

To run typechecks, tests, formatting checks, and Rust checks locally:

```bash
npm run lint
npm test
npm run format:check
cargo check --manifest-path desktop/Cargo.toml
```

To build a release installer locally:

```bash
npm run tauri build
```

Generated installers appear under `desktop/target/release/bundle/`.

---

## Shortcuts

All shortcuts can be customized in **Settings**.

| Action                        | macOS                | Windows / Linux   |
| ----------------------------- | -------------------- | ----------------- |
| Open or close command bar     | `Option + Space`     | `Alt + Space`     |
| Draw on screen                | `Option + Shift + A` | `Alt + Shift + A` |
| Show or hide cursor orb       | `Option + Shift + O` | `Alt + Shift + O` |
| Talk hands-free (Speech Mode) | `Option + Shift + V` | `Alt + Shift + V` |

---

## Privacy

API keys stay in your operating system's credential store (`Keychain` on macOS, `Credential Manager` on Windows, `Secret Service` on Linux), chats are saved locally on your device, and screen capture only happens when you ask for it.

---

## More Docs

- [Architecture Overview](docs/architecture.md)
- [AI Providers & Connectors](docs/providers.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

MIT License · Jack Ablett
