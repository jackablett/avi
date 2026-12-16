# Contributing to avi.

Thank you for helping improve **avi.** (created by Jack Ablett).

## Development Setup

### Prerequisites

- Rust stable toolchain (`rustup update stable`, MSRV `1.85`)
- Node.js 22+ and npm
- Platform dependencies for Tauri v2:
    - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
    - **Linux**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libdbus-1-dev`
    - **Windows**: Microsoft Visual Studio C++ Build Tools and WebView2
- Optional CLI agents: Google Antigravity CLI (`agy`), OpenAI Codex CLI (`codex`), or Claude Code (`claude`)

### Running Locally

```bash
npm install
npm run tauri dev
```

### Formatting & Validation

All frontend, JSON, CSS, Markdown, and YAML files use Prettier with `tabWidth: 4` (`.prettierrc.json`). All Rust files use `rustfmt` with `tab_spaces = 4` (`desktop/rustfmt.toml`).

```bash
npm run format
cd desktop && cargo fmt
```

Run all checks before opening a pull request:

```bash
npm run format:check
npm run lint
npm test
npm run build
cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Pull Request Guidelines

- Follow all conventions in [AGENTS.md](./AGENTS.md).
- Reuse shared UI primitives from `app/ui/controls/` with `cn(...)` from `app/shared/cn.ts`.
- Add unit or integration tests for new connectors, MCP tools, platform helpers, or state transitions.
- Document any OS-specific behavior or permission requirements in `docs/architecture.md`.
- Never commit API keys, tokens, `.env` files, or local SQLite database files.
