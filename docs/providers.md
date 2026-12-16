# Provider & Connector Integration

All AI backends implement the `AiConnector` trait defined in `desktop/src/providers/mod.rs`:

```rust
#[async_trait]
pub trait AiConnector: Send + Sync {
    fn capabilities(&self, config: &ProviderConfig) -> ProviderCapabilities;
    async fn probe(&self, config: &ProviderConfig) -> AviResult<ProviderHealth>;
    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>>;
    async fn run_turn(&self, config: &ProviderConfig, ctx: ExecutionContext) -> AviResult<TurnOutcome>;
}
```

## Connector Categories

### 1. Local CLI Agents

- **Google Antigravity CLI (`agy.rs`)**: Flagship connector.
    - Auto-detects `agy` on `PATH` and standard binary locations across macOS, Windows, and Linux.
    - **Primary Transport (ACP)**: Spawns `agy acp --stdio` and communicates via JSON-RPC 2.0 (`initialize`, `session/new`, `session/set_model`, `session/set_mode`, `session/prompt`, `session/cancel`).
    - Streams `agent_message_chunk`, `agent_thought_chunk`, `tool_call`, `tool_call_update`, and `usage_update` notifications without duplicate emission.
    - Routes `session/request_permission` prompts through `PermissionBroker` to the Avi UI for explicit confirmation.
    - **Fallback Transport**: Spawns `agy --print=<prompt> --output-format stream-json` when ACP is unavailable.
    - Dynamically discovers available models from `session/new` (`models.availableModels`) and `agy models`.
- **OpenAI Codex CLI (`custom_cli.rs`)**: Reads live available models from `~/.codex/models_cache.json` / CLI probes and streams turns using structured command execution.
- **Claude Code & Custom CLI (`custom_cli.rs`)**: Structured argument execution with `{prompt}`, `{model}`, and `{cwd}` token replacement with zero shell interpolation. All CLI agents and stdio MCP servers spawn through `desktop/src/process.rs` with Windows `CREATE_NO_WINDOW`, `kill_on_drop(true)`, and bounded concurrency.

### 2. AI API Providers

- **OpenAI & OpenAI-Compatible (`openai_compat.rs`)**: Discovers models dynamically from `/v1/models` (or `/api/tags` for Ollama) and streams Server-Sent Events from `/v1/chat/completions` with vision and tool-calling support.
- **Google Gemini (`gemini.rs`)**: Discovers `generateContent` models from `/v1beta/models` and streams responses via `:streamGenerateContent?alt=sse`.
- **Claude API (`claude.rs`)**: Discovers models dynamically from `/v1/models` and streams responses via `/v1/messages`.

### 3. External Tools & MCP Servers (`mcp.rs`)

- Supports **stdio** MCP servers (`initialize` -> `notifications/initialized` -> `tools/list`) and **Streamable HTTP** MCP servers.
- Built-in **avi-desktop** loopback MCP server is automatically wired for companion UI, screen annotation, browser/app orchestration, and safe runtime settings updates.

## Global Prompt Identity & Language Adaptation

All connectors prepend `build_global_system_prompt` (`desktop/src/providers/mod.rs`), which injects `avi.` identity, active provider and runtime model name, host OS/architecture, detected system locale (`platform::detect_system_locale()`), active workspace directory, and companion MCP tool guidance.
