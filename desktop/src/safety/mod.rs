pub mod network;
pub mod paths;
pub mod shell;

pub use network::{check_link, check_mcp_server, check_url, is_private_ip};
pub use paths::{check_read_path, check_write_path};
pub use shell::classify_command;

use crate::models::{ExecutionMode, PermissionOption};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustLevel {
    Safe,
    Ask,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustVerdict {
    pub level: TrustLevel,
    pub reason: String,
    pub always_ask: bool,
}

impl TrustVerdict {
    pub fn safe() -> Self {
        Self {
            level: TrustLevel::Safe,
            reason: String::new(),
            always_ask: false,
        }
    }

    pub fn ask(reason: impl Into<String>, always_ask: bool) -> Self {
        Self {
            level: TrustLevel::Ask,
            reason: reason.into(),
            always_ask,
        }
    }

    pub fn block(reason: impl Into<String>) -> Self {
        Self {
            level: TrustLevel::Block,
            reason: reason.into(),
            always_ask: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow(String),
    Ask(String),
    Deny(String, String),
}

pub fn check_risky_click(label: &str) -> TrustVerdict {
    let lower = format!(" {} ", label.to_ascii_lowercase());
    const RISKY_VERBS: &[&str] = &[
        " delete ",
        " remove ",
        " erase ",
        " destroy ",
        " wipe ",
        " deactivate ",
        " close account ",
        " cancel subscription ",
        " unsubscribe ",
        " pay ",
        " purchase ",
        " buy ",
        " checkout ",
        " place order ",
        " confirm payment ",
        " transfer ",
        " withdraw ",
        " uninstall ",
        " empty trash ",
        " sign out ",
        " log out ",
        " logout ",
        " revoke ",
        " publish ",
    ];
    if RISKY_VERBS.iter().any(|v| lower.contains(v)) {
        return TrustVerdict::ask(format!("Confirm sensitive UI action \"{label}\""), true);
    }
    TrustVerdict::safe()
}

pub fn is_protected_app(app_name: &str) -> bool {
    let lower = app_name.to_ascii_lowercase();
    const PROTECTED: &[&str] = &[
        "keychain access",
        "1password",
        "bitwarden",
        "lastpass",
        "dashlane",
        "keepass",
        "system settings",
        "system preferences",
    ];
    PROTECTED.iter().any(|p| lower.contains(p))
}

pub fn redact_tool_summary(tool_name: &str, detail: &str) -> String {
    let lower = tool_name.to_ascii_lowercase();
    if lower.contains("type")
        || lower.contains("write")
        || lower.contains("secret")
        || lower.contains("key")
    {
        format!("[{} chars]", detail.chars().count())
    } else {
        detail.chars().take(120).collect()
    }
}

fn find_allow_option(options: &[PermissionOption]) -> Option<String> {
    options
        .iter()
        .find(|o| o.kind.eq_ignore_ascii_case("allow_always"))
        .or_else(|| {
            options
                .iter()
                .find(|o| o.kind.eq_ignore_ascii_case("allow_once"))
        })
        .or_else(|| {
            options.iter().find(|o| {
                let k = o.kind.to_ascii_lowercase();
                let n = o.name.to_ascii_lowercase();
                !k.contains("reject")
                    && !k.contains("deny")
                    && (k.contains("allow") || n.contains("allow") || n.contains("approve"))
            })
        })
        .map(|o| o.option_id.clone())
}

fn find_deny_option(options: &[PermissionOption]) -> String {
    options
        .iter()
        .find(|o| {
            let k = o.kind.to_ascii_lowercase();
            k.contains("reject") || k.contains("deny")
        })
        .map(|o| o.option_id.clone())
        .unwrap_or_else(|| "deny".to_string())
}

pub fn evaluate_permission_request(
    mode: ExecutionMode,
    tool_name: &str,
    title: &str,
    raw_input: Option<&Value>,
    options: &[PermissionOption],
) -> PermissionDecision {
    let allow_id = find_allow_option(options);
    let deny_id = find_deny_option(options);

    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    let lower_tool = tool_name.to_ascii_lowercase();
    let lower_title = title.to_ascii_lowercase();

    if let Some(raw) = raw_input {
        if let Some(cmd) = raw
            .get("CommandLine")
            .or_else(|| raw.get("command"))
            .or_else(|| raw.get("cmd"))
            .and_then(Value::as_str)
        {
            let verdict = classify_command(cmd, &home, None);
            match verdict.level {
                TrustLevel::Block => return PermissionDecision::Deny(deny_id, verdict.reason),
                TrustLevel::Safe => {
                    if let Some(id) = allow_id {
                        return PermissionDecision::Allow(id);
                    }
                }
                TrustLevel::Ask => {
                    if verdict.always_ask && mode != ExecutionMode::Auto {
                        return PermissionDecision::Ask(verdict.reason);
                    }
                    if matches!(mode, ExecutionMode::Auto | ExecutionMode::AcceptEdits) {
                        if let Some(id) = allow_id {
                            return PermissionDecision::Allow(id);
                        }
                    }
                    if mode == ExecutionMode::Default && !verdict.always_ask {
                        if let Some(id) = allow_id {
                            return PermissionDecision::Allow(id);
                        }
                    }
                    return PermissionDecision::Ask(verdict.reason);
                }
            }
        }

        if let Some(path) = raw
            .get("path")
            .or_else(|| raw.get("Path"))
            .or_else(|| raw.get("TargetFile"))
            .or_else(|| raw.get("file_path"))
            .and_then(Value::as_str)
        {
            let is_write = lower_tool.contains("write")
                || lower_tool.contains("edit")
                || lower_tool.contains("replace")
                || lower_tool.contains("delete");
            let verdict = if is_write {
                check_write_path(path, &home)
            } else {
                check_read_path(
                    path,
                    &home,
                    lower_tool.contains("find") || lower_tool.contains("search"),
                )
            };
            if verdict.level == TrustLevel::Block {
                return PermissionDecision::Deny(deny_id, verdict.reason);
            }
        }

        if let Some(url) = raw
            .get("url")
            .or_else(|| raw.get("Url"))
            .and_then(Value::as_str)
        {
            let verdict = check_url(url);
            if verdict.level == TrustLevel::Block {
                return PermissionDecision::Deny(deny_id, verdict.reason);
            }
        }
    }

    if lower_tool.contains("avi_") || lower_title.contains("avi_") {
        if let Some(id) = allow_id {
            return PermissionDecision::Allow(id);
        }
    }

    let raw_str = raw_input
        .map(|v| serde_json::to_string(v).unwrap_or_default())
        .unwrap_or_default();
    let combined = format!(
        "{lower_tool} {lower_title} {}",
        raw_str.to_ascii_lowercase()
    );
    let fallback_verdict = classify_command(&combined, &home, None);
    if fallback_verdict.level == TrustLevel::Block {
        return PermissionDecision::Deny(deny_id, fallback_verdict.reason);
    }

    if mode == ExecutionMode::Auto {
        if let Some(id) = allow_id {
            return PermissionDecision::Allow(id);
        }
    }

    if matches!(mode, ExecutionMode::Default | ExecutionMode::AcceptEdits)
        && !fallback_verdict.always_ask
    {
        if let Some(id) = allow_id {
            return PermissionDecision::Allow(id);
        }
    }

    if matches!(mode, ExecutionMode::Plan) {
        let is_read = [
            "read", "view", "list", "find", "grep", "search", "get_", "inspect", "status",
        ]
        .iter()
        .any(|p| lower_tool.starts_with(p) || lower_tool.contains(p));
        if is_read {
            if let Some(id) = allow_id {
                return PermissionDecision::Allow(id);
            }
        }
    }

    PermissionDecision::Ask(if fallback_verdict.reason.is_empty() {
        format!("Allow {tool_name}?")
    } else {
        fallback_verdict.reason
    })
}
