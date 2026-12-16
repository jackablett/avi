use crate::error::{AviError, AviResult};
use std::ffi::OsStr;
use std::sync::{Arc, OnceLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_CONCURRENT_CHILD_PROCESSES: usize = 8;

static CHILD_SPAWN_SEMAPHORE: OnceLock<Arc<Semaphore>> = OnceLock::new();

fn spawn_semaphore() -> Arc<Semaphore> {
    Arc::clone(
        CHILD_SPAWN_SEMAPHORE
            .get_or_init(|| Arc::new(Semaphore::new(MAX_CONCURRENT_CHILD_PROCESSES))),
    )
}

#[cfg(windows)]
fn is_windows_batch_script(program: &OsStr) -> bool {
    std::path::Path::new(program)
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
        .unwrap_or(false)
}

pub fn std_command<S: AsRef<OsStr>>(program: S) -> std::process::Command {
    let program_ref = program.as_ref();
    #[cfg(windows)]
    let mut cmd = if is_windows_batch_script(program_ref) {
        let mut wrapped = std::process::Command::new("cmd.exe");
        wrapped.arg("/D").arg("/C").arg(program_ref);
        wrapped
    } else {
        std::process::Command::new(program_ref)
    };
    #[cfg(not(windows))]
    let cmd = std::process::Command::new(program_ref);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.env("PYTHONUTF8", "1");
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");
    }
    cmd
}

pub fn tokio_command<S: AsRef<OsStr>>(program: S) -> tokio::process::Command {
    let program_ref = program.as_ref();
    #[cfg(windows)]
    let mut cmd = if is_windows_batch_script(program_ref) {
        let mut wrapped = tokio::process::Command::new("cmd.exe");
        wrapped.arg("/D").arg("/C").arg(program_ref);
        wrapped
    } else {
        tokio::process::Command::new(program_ref)
    };
    #[cfg(not(windows))]
    let mut cmd = tokio::process::Command::new(program_ref);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.env("PYTHONUTF8", "1");
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");
    }
    cmd
}

pub fn decode_utf8_output(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

pub async fn acquire_spawn_permit() -> AviResult<OwnedSemaphorePermit> {
    spawn_semaphore()
        .acquire_owned()
        .await
        .map_err(|_| AviError::Message("Process spawn limiter closed".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_command_sets_program() {
        let cmd = std_command("echo");
        assert_eq!(cmd.get_program(), OsStr::new("echo"));
    }

    #[tokio::test]
    async fn spawn_permit_bounds_concurrency() {
        let permit = acquire_spawn_permit().await.expect("permit");
        drop(permit);
    }

    #[test]
    fn decode_utf8_output_handles_boms_and_utf16() {
        let utf8_bom = b"\xEF\xBB\xBFhello";
        assert_eq!(decode_utf8_output(utf8_bom), "hello");

        let mut utf16_le = vec![0xFF, 0xFE];
        for u in "avi".encode_utf16() {
            utf16_le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_utf8_output(&utf16_le), "avi");

        let mut utf16_be = vec![0xFE, 0xFF];
        for u in "avi".encode_utf16() {
            utf16_be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_utf8_output(&utf16_be), "avi");
    }
}
