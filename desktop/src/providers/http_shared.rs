use crate::error::{AviError, AviResult};
use crate::models::{HealthLevel, ProviderConfig, ProviderHealth};
use crate::providers::AiConnector;
use crate::secrets::SecretStore;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use reqwest::{Client, Response};
use serde_json::Value;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub fn build_client() -> AviResult<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(AviError::Http)
}

pub fn load_api_key(config: &ProviderConfig) -> AviResult<Option<String>> {
    let key_name = format!("provider:{}", config.id);
    SecretStore::get_secret(&key_name)
}

pub fn build_headers(config: &ProviderConfig) -> AviResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    for (k, v) in &config.custom_headers {
        let name = HeaderName::from_bytes(k.as_bytes())
            .map_err(|e| AviError::Provider(format!("Invalid header name {k}: {e}")))?;
        let val = HeaderValue::from_str(v)
            .map_err(|e| AviError::Provider(format!("Invalid header value for {k}: {e}")))?;
        headers.insert(name, val);
    }
    Ok(headers)
}

pub fn trim_base_url(raw: Option<&str>, default_url: &str) -> String {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_url)
        .trim_end_matches('/')
        .to_string()
}

pub async fn ensure_success(resp: Response) -> AviResult<Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.chars().take(280).collect());

    if status.as_u16() == 401 || status.as_u16() == 403 {
        Err(AviError::AuthRequired(format!(
            "HTTP {}: {}",
            status.as_u16(),
            detail
        )))
    } else {
        Err(AviError::Provider(format!(
            "HTTP {}: {}",
            status.as_u16(),
            detail
        )))
    }
}

pub async fn stream_sse<F>(
    resp: Response,
    cancel_token: &CancellationToken,
    mut on_data: F,
) -> AviResult<()>
where
    F: FnMut(&str) -> AviResult<()>,
{
    let mut stream = resp.bytes_stream();
    let mut buffer = String::new();

    loop {
        let chunk = tokio::select! {
            _ = cancel_token.cancelled() => return Err(AviError::Cancelled),
            next = stream.next() => next,
        };
        let Some(item) = chunk else {
            break;
        };
        let bytes = item?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim_end_matches('\r').to_string();
            buffer.drain(..=pos);
            if let Some(payload) = line.strip_prefix("data:") {
                let data = payload.trim();
                if data == "[DONE]" {
                    return Ok(());
                }
                if !data.is_empty() {
                    on_data(data)?;
                }
            }
        }
    }

    if let Some(payload) = buffer.trim().strip_prefix("data:") {
        let data = payload.trim();
        if !data.is_empty() && data != "[DONE]" {
            on_data(data)?;
        }
    }

    Ok(())
}

pub async fn probe_api_provider(
    connector: &dyn AiConnector,
    config: &ProviderConfig,
    missing_key_message: &str,
    endpoint: String,
) -> AviResult<ProviderHealth> {
    if config.requires_api_key && load_api_key(config)?.is_none() {
        return Ok(ProviderHealth {
            level: HealthLevel::MissingApiKey,
            message: missing_key_message.to_string(),
            version: None,
            resolved_path: Some(endpoint),
            auth_methods: vec!["API key".to_string()],
        });
    }
    match connector.discover_models(config).await {
        Ok(models) => Ok(ProviderHealth {
            level: HealthLevel::Ready,
            message: format!("Connected ({} models available)", models.len()),
            version: None,
            resolved_path: Some(endpoint),
            auth_methods: Vec::new(),
        }),
        Err(AviError::AuthRequired(msg)) => Ok(ProviderHealth {
            level: HealthLevel::AuthRequired,
            message: msg,
            version: None,
            resolved_path: Some(endpoint),
            auth_methods: vec!["API key".to_string()],
        }),
        Err(e) => Ok(ProviderHealth {
            level: HealthLevel::Unavailable,
            message: e.to_string(),
            version: None,
            resolved_path: Some(endpoint),
            auth_methods: Vec::new(),
        }),
    }
}
