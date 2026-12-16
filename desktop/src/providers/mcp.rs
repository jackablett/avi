use crate::error::{AviError, AviResult};
use crate::models::{McpServerConfig, McpToolInfo, McpTransport};
use crate::providers::http_shared::build_client;
use crate::providers::resolve_executable;
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::time::{timeout, Duration};

pub async fn discover_mcp_tools(server: &McpServerConfig) -> AviResult<Vec<McpToolInfo>> {
    match server.transport {
        McpTransport::Stdio => discover_stdio_tools(server).await,
        McpTransport::Http => discover_http_tools(server).await,
    }
}

async fn discover_stdio_tools(server: &McpServerConfig) -> AviResult<Vec<McpToolInfo>> {
    let command = server
        .command
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AviError::Provider("MCP stdio command is required".to_string()))?;
    let binary = resolve_executable(Some(command), &[command], &[])
        .ok_or_else(|| AviError::NotFound(format!("MCP executable not found: {command}")))?;

    let _spawn_permit = crate::process::acquire_spawn_permit().await?;
    let mut cmd = crate::process::tokio_command(binary);
    cmd.args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &server.env_vars {
        cmd.env(k, v);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| AviError::Provider(format!("Failed to spawn MCP server: {e}")))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| AviError::Provider("Missing MCP stdin".to_string()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AviError::Provider("Missing MCP stdout".to_string()))?;
    let mut reader = BufReader::new(stdout);

    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "avi", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let mut init_bytes = serde_json::to_vec(&init)?;
    init_bytes.push(b'\n');
    stdin.write_all(&init_bytes).await?;
    stdin.flush().await?;

    let _ = read_id(&mut reader, 1).await?;

    let initialized = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let mut notif_bytes = serde_json::to_vec(&initialized)?;
    notif_bytes.push(b'\n');
    stdin.write_all(&notif_bytes).await?;

    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });
    let mut list_bytes = serde_json::to_vec(&list_req)?;
    list_bytes.push(b'\n');
    stdin.write_all(&list_bytes).await?;
    stdin.flush().await?;

    let resp = read_id(&mut reader, 2).await?;
    let _ = child.kill().await;
    Ok(parse_tools_list(&resp))
}

async fn discover_http_tools(server: &McpServerConfig) -> AviResult<Vec<McpToolInfo>> {
    let url = server
        .url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AviError::Provider("MCP HTTP URL is required".to_string()))?;

    let client = build_client()?;
    let init_resp = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "avi", "version": env!("CARGO_PKG_VERSION") }
            }
        }))
        .send()
        .await?;

    let session_header = init_resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let mut req = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream");
    if let Some(sid) = session_header {
        req = req.header("mcp-session-id", sid);
    }

    let list_resp = req
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        }))
        .send()
        .await?;

    let text = list_resp.text().await?;
    if let Ok(val) = serde_json::from_str::<Value>(&text) {
        return Ok(parse_tools_list(&val));
    }
    for line in text.lines() {
        if let Some(payload) = line.strip_prefix("data:") {
            if let Ok(val) = serde_json::from_str::<Value>(payload.trim()) {
                let tools = parse_tools_list(&val);
                if !tools.is_empty() {
                    return Ok(tools);
                }
            }
        }
    }
    Ok(Vec::new())
}

async fn read_id(reader: &mut BufReader<tokio::process::ChildStdout>, id: i64) -> AviResult<Value> {
    let fut = async {
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line).await?;
            if n == 0 {
                return Err(AviError::Provider(
                    "MCP server closed connection".to_string(),
                ));
            }
            if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                if val.get("id").and_then(Value::as_i64) == Some(id) {
                    return Ok(val);
                }
            }
        }
    };
    timeout(Duration::from_secs(10), fut)
        .await
        .map_err(|_| AviError::Provider("Timed out waiting for MCP response".to_string()))?
}

fn parse_tools_list(val: &Value) -> Vec<McpToolInfo> {
    val.pointer("/result/tools")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    Some(McpToolInfo {
                        name: t.get("name")?.as_str()?.to_string(),
                        description: t
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        input_schema: t.get("inputSchema").cloned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}
