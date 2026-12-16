use crate::error::{AviError, AviResult};
use keyring::Entry;

const SERVICE_NAME: &str = "com.jackablett.avi";

pub struct SecretStore;

impl SecretStore {
    fn entry(key_name: &str) -> AviResult<Entry> {
        Entry::new(SERVICE_NAME, key_name)
            .map_err(|e| AviError::Message(format!("Keyring init failed: {e}")))
    }

    pub fn set_secret(key_name: &str, value: &str) -> AviResult<()> {
        let entry = Self::entry(key_name)?;
        if value.trim().is_empty() {
            let _ = entry.delete_credential();
            return Ok(());
        }
        entry
            .set_password(value.trim())
            .map_err(|e| AviError::Message(format!("Failed to save secret in OS keychain: {e}")))
    }

    pub fn get_secret(key_name: &str) -> AviResult<Option<String>> {
        let entry = Self::entry(key_name)?;
        match entry.get_password() {
            Ok(secret) if !secret.is_empty() => Ok(Some(secret)),
            Ok(_) => Ok(None),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AviError::Message(format!(
                "Failed to read OS keychain: {e}"
            ))),
        }
    }

    pub fn has_secret(key_name: &str) -> bool {
        Self::get_secret(key_name).ok().flatten().is_some()
    }

    pub fn delete_secret(key_name: &str) -> AviResult<()> {
        let entry = Self::entry(key_name)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AviError::Message(format!(
                "Failed to delete secret from OS keychain: {e}"
            ))),
        }
    }

    pub fn is_available() -> bool {
        Self::entry("avi-health-probe").is_ok()
    }

    pub fn redact_secrets(input: &str, secrets: &[&str]) -> String {
        let mut redacted = input.to_string();
        for secret in secrets {
            let trimmed = secret.trim();
            if trimmed.len() >= 6 {
                redacted = redacted.replace(trimmed, "[REDACTED]");
            }
        }
        redacted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_non_trivial_secrets() {
        let out = SecretStore::redact_secrets(
            "failed auth with sk-1234567890abcdef in header",
            &["sk-1234567890abcdef", "short"],
        );
        assert_eq!(out, "failed auth with [REDACTED] in header");
    }
}
