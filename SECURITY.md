# Security Policy

## Local-First Privacy Model

**avi.** is designed to keep credentials, conversations, and desktop context on your device:

- **Credential Storage**: API keys are stored in the native OS credential store (`Keychain` on macOS, `Credential Manager` on Windows, `Secret Service` on Linux) via `keyring` under service `com.jackablett.avi`. Secrets are never stored in SQLite or returned to the webview frontend.
- **Explicit Context Capture**: Screen captures, screen annotations, and clipboard contents are only read when explicitly triggered by the user.
- **Hardened Subprocess Execution**: All CLI agents, platform helpers, and stdio MCP servers launch through a centralized process helper (`desktop/src/process.rs`) using structured executable paths and argument arrays (zero shell string interpolation), `kill_on_drop(true)` cleanup, bounded concurrency, and Windows `CREATE_NO_WINDOW` to prevent console flashes.
- **Agent Approval & Auto-Approve Controls**: Interactive permission requests from `agy acp` (`session/request_permission`) support both explicit UI approval and configurable auto-approve for smooth hands-free workflows, while path, shell, and network safety guards remain enforced in `desktop/src/safety/`.
- **Audit Visibility**: Sensitive actions, credential updates, context captures, and executions are logged locally in SQLite and viewable in Settings under **Privacy and permissions**.

## Reporting a Vulnerability

If you discover a security vulnerability in **avi.**, please open a private security advisory on GitHub or contact Jack Ablett directly rather than filing a public issue with exploit details.
