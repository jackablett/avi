use crate::error::{AviError, AviResult};
use crate::models::{
    AppSettings, AuditLogEntry, ChatMessage, ConnectorCategory, ConversationSummary,
    McpServerConfig, MessageRole, ProviderConfig, ProviderKind,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use uuid::Uuid;

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(db_path: PathBuf) -> AviResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -8000;",
        )?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.migrate()?;
        storage.seed_default_providers()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> AviResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;",
        )?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.migrate()?;
        storage.seed_default_providers()?;
        Ok(storage)
    }

    fn migrate(&self) -> AviResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let current_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

        if current_version < 1 {
            let tx = conn.transaction()?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                ) STRICT;
                CREATE TABLE IF NOT EXISTS providers (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    category TEXT NOT NULL,
                    enabled INTEGER NOT NULL DEFAULT 1,
                    config_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                ) STRICT;
                CREATE TABLE IF NOT EXISTS conversations (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    provider_id TEXT NOT NULL,
                    model_id TEXT,
                    project_dir TEXT,
                    external_session_id TEXT,
                    updated_at TEXT NOT NULL
                ) STRICT;
                CREATE TABLE IF NOT EXISTS messages (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                    role TEXT NOT NULL,
                    content TEXT NOT NULL,
                    thinking TEXT,
                    provider_id TEXT,
                    model_id TEXT,
                    tools_json TEXT NOT NULL DEFAULT '[]',
                    attachments_json TEXT NOT NULL DEFAULT '[]',
                    usage_json TEXT,
                    created_at TEXT NOT NULL
                ) STRICT;
                CREATE TABLE IF NOT EXISTS mcp_servers (
                    id TEXT PRIMARY KEY,
                    config_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                ) STRICT;
                CREATE TABLE IF NOT EXISTS audit_log (
                    id TEXT PRIMARY KEY,
                    category TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    detail TEXT,
                    created_at TEXT NOT NULL
                ) STRICT;
                CREATE INDEX IF NOT EXISTS idx_providers_kind ON providers(kind);
                CREATE INDEX IF NOT EXISTS idx_conversations_updated ON conversations(updated_at DESC);
                CREATE INDEX IF NOT EXISTS idx_messages_conversation_created ON messages(conversation_id, created_at ASC);
                CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_log(created_at DESC);
                PRAGMA user_version = 1;",
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    fn seed_default_providers(&self) -> AviResult<()> {
        let existing = self.list_providers()?;
        let now = Utc::now().to_rfc3339();
        let agy_installed = crate::providers::resolve_executable(None, &["agy"], &[]).is_some();
        let codex_installed = crate::providers::resolve_executable(None, &["codex"], &[]).is_some();
        let claude_installed =
            crate::providers::resolve_executable(None, &["claude"], &[]).is_some();
        let ollama_installed =
            crate::providers::resolve_executable(None, &["ollama"], &[]).is_some();
        let has_openai_key = crate::secrets::SecretStore::has_secret("provider:openai");
        let has_claude_key = crate::secrets::SecretStore::has_secret("provider:claude-api");
        let has_gemini_key = crate::secrets::SecretStore::has_secret("provider:gemini");

        let defaults = vec![
            ProviderConfig {
                id: "agy-cli".to_string(),
                name: "Google Antigravity CLI".to_string(),
                kind: ProviderKind::AgyCli,
                category: ConnectorCategory::LocalCliAgent,
                enabled: agy_installed,
                base_url: None,
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: true,
                sandbox: false,
                requires_api_key: false,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "codex-cli".to_string(),
                name: "OpenAI Codex CLI".to_string(),
                kind: ProviderKind::CodexCli,
                category: ConnectorCategory::LocalCliAgent,
                enabled: codex_installed,
                base_url: None,
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: false,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "claude-code".to_string(),
                name: "Claude Code CLI".to_string(),
                kind: ProviderKind::ClaudeCode,
                category: ConnectorCategory::LocalCliAgent,
                enabled: claude_installed,
                base_url: None,
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: false,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "openai".to_string(),
                name: "OpenAI".to_string(),
                kind: ProviderKind::OpenAi,
                category: ConnectorCategory::ApiProvider,
                enabled: has_openai_key,
                base_url: Some("https://api.openai.com/v1".to_string()),
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: true,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "claude-api".to_string(),
                name: "Anthropic Claude".to_string(),
                kind: ProviderKind::ClaudeApi,
                category: ConnectorCategory::ApiProvider,
                enabled: has_claude_key,
                base_url: Some("https://api.anthropic.com".to_string()),
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: true,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "gemini".to_string(),
                name: "Google Gemini".to_string(),
                kind: ProviderKind::Gemini,
                category: ConnectorCategory::ApiProvider,
                enabled: has_gemini_key,
                base_url: Some("https://generativelanguage.googleapis.com/v1beta".to_string()),
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: true,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ProviderConfig {
                id: "ollama".to_string(),
                name: "Ollama (Local)".to_string(),
                kind: ProviderKind::Ollama,
                category: ConnectorCategory::ApiProvider,
                enabled: ollama_installed,
                base_url: Some("http://127.0.0.1:11434".to_string()),
                executable_path: None,
                default_model: None,
                models: Vec::new(),
                extra_args: Vec::new(),
                custom_headers: HashMap::new(),
                env_vars: HashMap::new(),
                use_acp: false,
                sandbox: false,
                requires_api_key: false,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
        ];
        for provider in defaults {
            if !existing.iter().any(|p| p.id == provider.id) {
                self.upsert_provider(&provider)?;
            }
        }
        Ok(())
    }

    pub fn load_settings(&self) -> AviResult<AppSettings> {
        let raw: Option<String> = {
            let conn = self
                .conn
                .lock()
                .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?
        };
        match raw {
            Some(json) => match serde_json::from_str::<AppSettings>(&json) {
                Ok(parsed) => Ok(parsed),
                Err(err) => {
                    tracing::warn!(
                        "Failed to deserialize app settings, resetting to defaults: {err}"
                    );
                    let defaults = AppSettings::default();
                    let _ = self.save_settings(&defaults);
                    Ok(defaults)
                }
            },
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn list_providers(&self) -> AviResult<Vec<ProviderConfig>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt =
            conn.prepare("SELECT config_json FROM providers ORDER BY updated_at ASC, name ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            let json = row?;
            match serde_json::from_str::<ProviderConfig>(&json) {
                Ok(provider) => out.push(provider),
                Err(err) => {
                    tracing::warn!("Skipping corrupt provider row: {err}");
                }
            }
        }
        Ok(out)
    }

    pub fn get_provider(&self, id: &str) -> AviResult<Option<ProviderConfig>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT config_json FROM providers WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn upsert_provider(&self, config: &ProviderConfig) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let json = serde_json::to_string(config)?;
        let kind = serde_json::to_string(&config.kind)?;
        let category = serde_json::to_string(&config.category)?;
        conn.execute(
            "INSERT INTO providers (id, name, kind, category, enabled, config_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                category = excluded.category,
                enabled = excluded.enabled,
                config_json = excluded.config_json,
                updated_at = excluded.updated_at",
            params![
                config.id,
                config.name,
                kind,
                category,
                i32::from(config.enabled),
                json,
                config.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn delete_provider(&self, id: &str) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        conn.execute("DELETE FROM providers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn create_conversation(
        &self,
        id: &str,
        title: &str,
        provider_id: &str,
        model_id: Option<&str>,
        project_dir: Option<&str>,
    ) -> AviResult<ConversationSummary> {
        let now = Utc::now().to_rfc3339();
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO conversations (id, title, provider_id, model_id, project_dir, external_session_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
            params![id, title, provider_id, model_id, project_dir, now],
        )?;
        Ok(ConversationSummary {
            id: id.to_string(),
            title: title.to_string(),
            provider_id: provider_id.to_string(),
            model_id: model_id.map(str::to_string),
            project_dir: project_dir.map(str::to_string),
            external_session_id: None,
            updated_at: now,
            message_count: 0,
        })
    }

    pub fn get_conversation(&self, id: &str) -> AviResult<Option<ConversationSummary>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let row = conn
            .query_row(
                "SELECT c.id, c.title, c.provider_id, c.model_id, c.project_dir, c.external_session_id, c.updated_at,
                        (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id)
                 FROM conversations c WHERE c.id = ?1",
                params![id],
                |row| {
                    Ok(ConversationSummary {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        provider_id: row.get(2)?,
                        model_id: row.get(3)?,
                        project_dir: row.get(4)?,
                        external_session_id: row.get(5)?,
                        updated_at: row.get(6)?,
                        message_count: row.get::<_, u32>(7)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_conversations(&self, limit: u32) -> AviResult<Vec<ConversationSummary>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT c.id, c.title, c.provider_id, c.model_id, c.project_dir, c.external_session_id, c.updated_at,
                    (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id)
             FROM conversations c
             ORDER BY c.updated_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(ConversationSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                provider_id: row.get(2)?,
                model_id: row.get(3)?,
                project_dir: row.get(4)?,
                external_session_id: row.get(5)?,
                updated_at: row.get(6)?,
                message_count: row.get::<_, u32>(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn search_conversations(
        &self,
        query: &str,
        limit: u32,
    ) -> AviResult<Vec<ConversationSummary>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.list_conversations(limit);
        }
        let mut escaped = String::with_capacity(trimmed.len());
        for ch in trimmed.chars() {
            match ch {
                '\\' | '%' | '_' => {
                    escaped.push('\\');
                    escaped.push(ch);
                }
                _ => escaped.push(ch),
            }
        }
        let pattern = format!("%{escaped}%");
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT c.id, c.title, c.provider_id, c.model_id, c.project_dir, c.external_session_id, c.updated_at,
                    (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id)
             FROM conversations c
             WHERE c.title LIKE ?1 ESCAPE '\\' COLLATE NOCASE
                OR EXISTS (
                    SELECT 1 FROM messages m
                    WHERE m.conversation_id = c.id
                      AND m.content LIKE ?1 ESCAPE '\\' COLLATE NOCASE
                )
             ORDER BY (c.title LIKE ?1 ESCAPE '\\' COLLATE NOCASE) DESC, c.updated_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], |row| {
            Ok(ConversationSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                provider_id: row.get(2)?,
                model_id: row.get(3)?,
                project_dir: row.get(4)?,
                external_session_id: row.get(5)?,
                updated_at: row.get(6)?,
                message_count: row.get::<_, u32>(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> AviResult<()> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(AviError::Message("Chat name cannot be empty".to_string()));
        }
        self.update_conversation_session(id, None, Some(trimmed))
    }

    pub fn update_conversation_session(
        &self,
        id: &str,
        external_session_id: Option<&str>,
        title: Option<&str>,
    ) -> AviResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        if let Some(ext) = external_session_id {
            conn.execute(
                "UPDATE conversations SET external_session_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, ext, now],
            )?;
        }
        if let Some(t) = title {
            conn.execute(
                "UPDATE conversations SET title = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, t, now],
            )?;
        }
        Ok(())
    }

    pub fn delete_conversation(&self, id: &str) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        conn.execute("DELETE FROM conversations WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_all_conversations(&self) -> AviResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM messages", [])?;
        tx.execute("DELETE FROM conversations", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn append_message(&self, msg: &ChatMessage) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let role = match msg.role {
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::System => "system",
        };
        let tools_json = serde_json::to_string(&msg.tools)?;
        let attachments_json = serde_json::to_string(&msg.attachments)?;
        let usage_json = msg.usage.as_ref().map(serde_json::to_string).transpose()?;
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, content, thinking, provider_id, model_id, tools_json, attachments_json, usage_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                msg.id,
                msg.conversation_id,
                role,
                msg.content,
                msg.thinking,
                msg.provider_id,
                msg.model_id,
                tools_json,
                attachments_json,
                usage_json,
                msg.created_at
            ],
        )?;
        conn.execute(
            "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
            params![msg.conversation_id, msg.created_at],
        )?;
        Ok(())
    }

    pub fn get_messages(&self, conversation_id: &str) -> AviResult<Vec<ChatMessage>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, thinking, provider_id, model_id, tools_json, attachments_json, usage_json, created_at
             FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], |row| {
            let role_str: String = row.get(2)?;
            let role = match role_str.as_str() {
                "user" => MessageRole::User,
                "assistant" => MessageRole::Assistant,
                _ => MessageRole::System,
            };
            let tools_raw: String = row.get(7)?;
            let attach_raw: String = row.get(8)?;
            let usage_raw: Option<String> = row.get(9)?;
            Ok(ChatMessage {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role,
                content: row.get(3)?,
                thinking: row.get(4)?,
                provider_id: row.get(5)?,
                model_id: row.get(6)?,
                tools: serde_json::from_str(&tools_raw).unwrap_or_default(),
                attachments: serde_json::from_str(&attach_raw).unwrap_or_default(),
                usage: usage_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok()),
                created_at: row.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_mcp_servers(&self) -> AviResult<Vec<McpServerConfig>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt =
            conn.prepare("SELECT config_json FROM mcp_servers ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            let json = row?;
            match serde_json::from_str::<McpServerConfig>(&json) {
                Ok(server) => out.push(server),
                Err(err) => {
                    tracing::warn!("Skipping corrupt MCP server row: {err}");
                }
            }
        }
        Ok(out)
    }

    pub fn upsert_mcp_server(&self, server: &McpServerConfig) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let json = serde_json::to_string(server)?;
        conn.execute(
            "INSERT INTO mcp_servers (id, config_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET config_json = excluded.config_json, updated_at = excluded.updated_at",
            params![server.id, json, server.updated_at],
        )?;
        Ok(())
    }

    pub fn delete_mcp_server(&self, id: &str) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        conn.execute("DELETE FROM mcp_servers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn record_audit(
        &self,
        category: &str,
        summary: &str,
        detail: Option<&str>,
    ) -> AviResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO audit_log (id, category, summary, detail, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, category, summary, detail, now],
        )?;
        Ok(())
    }

    pub fn list_audit_log(&self, limit: u32) -> AviResult<Vec<AuditLogEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, category, summary, detail, created_at FROM audit_log ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(AuditLogEntry {
                id: row.get(0)?,
                category: row.get(1)?,
                summary: row.get(2)?,
                detail: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn reset_all_data(&self) -> AviResult<AppSettings> {
        {
            let mut conn = self
                .conn
                .lock()
                .map_err(|_| AviError::Message("Storage lock poisoned".to_string()))?;
            let tx = conn.transaction()?;
            tx.execute_batch(
                "DELETE FROM messages;
                 DELETE FROM conversations;
                 DELETE FROM mcp_servers;
                 DELETE FROM audit_log;
                 DELETE FROM providers;
                 DELETE FROM settings;",
            )?;
            tx.commit()?;
        }
        self.seed_default_providers()?;
        let defaults = AppSettings::default();
        self.save_settings(&defaults)?;
        Ok(defaults)
    }
}
