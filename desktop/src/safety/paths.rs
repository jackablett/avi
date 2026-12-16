use super::TrustVerdict;
use std::path::{Component, Path, PathBuf};

pub(super) fn to_slash(raw: &str) -> String {
    raw.trim().replace('\\', "/")
}

fn is_abs_slash(s: &str) -> bool {
    s.starts_with('/')
        || (s.len() >= 3
            && s.as_bytes()[0].is_ascii_alphabetic()
            && s.as_bytes()[1] == b':'
            && s.as_bytes()[2] == b'/')
}

pub(super) fn normalize_path_str(raw: &str, home: &Path) -> String {
    let s = to_slash(raw);
    let h = to_slash(&home.to_string_lossy());
    let joined = if s == "~" {
        PathBuf::from(&h)
    } else if let Some(rest) = s.strip_prefix("~/") {
        PathBuf::from(&h).join(rest)
    } else if is_abs_slash(&s) {
        PathBuf::from(&s)
    } else {
        PathBuf::from(&h).join(&s)
    };

    let mut stack: Vec<String> = Vec::new();
    let mut has_root = false;
    for comp in joined.components() {
        match comp {
            Component::Prefix(p) => stack.push(p.as_os_str().to_string_lossy().replace('\\', "/")),
            Component::RootDir => has_root = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = stack.last() {
                    if !last.ends_with(':') {
                        stack.pop();
                    }
                }
            }
            Component::Normal(part) => stack.push(part.to_string_lossy().into_owned()),
        }
    }

    let built = if has_root {
        if let Some(first) = stack.first() {
            if first.ends_with(':') {
                format!("{first}/{}", stack[1..].join("/"))
            } else {
                format!("/{}", stack.join("/"))
            }
        } else {
            "/".to_string()
        }
    } else {
        stack.join("/")
    };
    if built.len() > 1 {
        built.trim_end_matches('/').to_string()
    } else {
        built
    }
}

fn real_of_path(abs: &str) -> String {
    let candidate = Path::new(abs);
    if let Ok(canon) = std::fs::canonicalize(candidate) {
        return to_slash(&canon.to_string_lossy());
    }
    let mut rest: Vec<String> = Vec::new();
    let mut cur = candidate.to_path_buf();
    for _ in 0..64 {
        if let Ok(meta) = std::fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                if let Ok(target) = std::fs::read_link(&cur) {
                    let resolved = if target.is_absolute() {
                        target
                    } else {
                        cur.parent().unwrap_or(Path::new("/")).join(target)
                    };
                    let mut out =
                        PathBuf::from(real_of_path(&to_slash(&resolved.to_string_lossy())));
                    for seg in &rest {
                        out.push(seg);
                    }
                    return to_slash(&out.to_string_lossy());
                }
            }
            if let Ok(canon) = std::fs::canonicalize(&cur) {
                let mut out = canon;
                for seg in &rest {
                    out.push(seg);
                }
                return to_slash(&out.to_string_lossy());
            }
        }
        let Some(parent) = cur.parent() else {
            break;
        };
        if let Some(name) = cur.file_name() {
            rest.insert(0, name.to_string_lossy().into_owned());
        }
        cur = parent.to_path_buf();
    }
    abs.to_string()
}

fn both_paths(raw: &str, home: &Path) -> Vec<String> {
    let abs = normalize_path_str(raw, home);
    let real = real_of_path(&abs);
    if real == abs {
        vec![abs]
    } else {
        vec![abs, real]
    }
}

fn rel_to_home(abs: &str, home: &Path) -> String {
    let h = to_slash(&home.to_string_lossy())
        .trim_end_matches('/')
        .to_string();
    if abs == h {
        String::new()
    } else if let Some(rest) = abs.strip_prefix(&format!("{h}/")) {
        rest.to_string()
    } else {
        abs.to_string()
    }
}

fn contains_segment(lower_path: &str, seg: &str) -> bool {
    lower_path == seg
        || lower_path.starts_with(&format!("{seg}/"))
        || lower_path.contains(&format!("/{seg}/"))
        || lower_path.ends_with(&format!("/{seg}"))
}

pub(super) fn matches_secret_path(path_str: &str, home: &Path) -> bool {
    let rel = rel_to_home(path_str, home).to_ascii_lowercase();
    let abs = path_str.to_ascii_lowercase();
    let base = Path::new(&abs)
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    const SECRET_SEGMENTS: &[&str] = &[
        ".ssh",
        ".gnupg",
        ".aws",
        ".azure",
        ".kube/config",
        ".docker/config.json",
        ".netrc",
        ".npmrc",
        ".pypirc",
        ".git-credentials",
        ".config/gh",
        ".config/gcloud",
        ".gg/auth.json",
        ".tauri",
        "library/keychains",
        "library/cookies",
        ".bash_history",
        ".zsh_history",
        ".fish_history",
        ".zsh_sessions",
        ".local/share/keyrings",
        ".local/share/kwalletd",
        ".password-store",
        ".pki",
    ];
    for pat in SECRET_SEGMENTS {
        if contains_segment(&rel, pat) || contains_segment(&abs, pat) {
            return true;
        }
    }

    if base == ".env" || base.starts_with(".env.") {
        return true;
    }
    if base.starts_with("id_rsa")
        || base.starts_with("id_ed25519")
        || base.starts_with("id_ecdsa")
        || base.starts_with("id_dsa")
    {
        return true;
    }
    const SECRET_EXTS: &[&str] = &[".pem", ".p12", ".pfx", ".key", ".keystore", ".jks"];
    if SECRET_EXTS.iter().any(|ext| base.ends_with(ext)) {
        return true;
    }
    if abs.contains("/appdata/roaming/microsoft/credentials")
        || abs.contains("/appdata/roaming/microsoft/protect")
        || abs.contains("/appdata/roaming/microsoft/crypto")
        || abs.contains("/appdata/local/microsoft/credentials")
        || abs.contains("cookies.sqlite")
        || abs.contains("logins.json")
        || abs.contains("key4.db")
        || abs.contains("cert9.db")
        || abs.ends_with("/login data")
        || abs.ends_with("/web data")
        || abs.ends_with("/cookies")
    {
        return true;
    }
    false
}

pub(super) fn matches_private_os_container(path_str: &str, home: &Path) -> bool {
    let rel = rel_to_home(path_str, home).to_ascii_lowercase();
    let abs = path_str.to_ascii_lowercase();
    const PRIVATE_SEGMENTS: &[&str] = &[
        "library/containers",
        "library/group containers",
        "library/application support/com.apple.tcc",
        "library/mail",
        "library/messages",
        "library/safari",
        "library/calendars",
        "library/photos",
        "library/accounts",
        "pictures/photos library.photoslibrary",
        "music/music",
        "music/itunes",
        "appdata/local/packages",
    ];
    PRIVATE_SEGMENTS
        .iter()
        .any(|pat| contains_segment(&rel, pat) || contains_segment(&abs, pat))
}

pub(super) fn matches_protected_write_path(path_str: &str, home: &Path) -> bool {
    let rel = rel_to_home(path_str, home).to_ascii_lowercase();
    let abs = path_str.to_ascii_lowercase();
    const NO_WRITE: &[&str] = &[
        ".zshrc",
        ".zprofile",
        ".zshenv",
        ".zlogin",
        ".bashrc",
        ".bash_profile",
        ".bash_login",
        ".bash_logout",
        ".profile",
        ".login",
        ".inputrc",
        ".config/fish",
        "library/launchagents",
        "library/launchdaemons",
        "library/startupitems",
        "library/preferences",
        "library/keychains",
        "library/application support/com.apple",
        ".gitconfig",
        ".ssh",
        ".gg",
        ".tauri",
        "crontab",
        ".config/autostart",
        ".config/autostart-scripts",
        ".config/systemd",
        ".config/environment.d",
        ".local/share/systemd",
        ".local/share/dbus-1",
        ".local/share/applications",
        ".xprofile",
        ".xinitrc",
        ".xsession",
        ".xsessionrc",
        ".pam_environment",
    ];
    if NO_WRITE
        .iter()
        .any(|pat| contains_segment(&rel, pat) || contains_segment(&abs, pat))
    {
        return true;
    }
    if abs.contains(".app/") || abs.ends_with(".app") || abs.ends_with(".desktop") {
        return true;
    }
    if abs.contains("/start menu/programs/startup")
        || abs.starts_with("c:/windows")
        || abs.starts_with("c:/program files")
        || abs.starts_with("c:/programdata")
    {
        return true;
    }
    false
}

pub fn check_read_path(raw: &str, home: &Path, recursive: bool) -> TrustVerdict {
    let paths = both_paths(raw, home);
    if paths.iter().any(|p| matches_secret_path(p, home)) {
        return TrustVerdict::block(format!("{raw} holds passwords or keys, so it is blocked."));
    }
    if paths.iter().any(|p| matches_private_os_container(p, home)) {
        return TrustVerdict::block(format!(
            "{raw} belongs to private application data and triggers OS privacy dialogs."
        ));
    }
    let home_slash = to_slash(&home.to_string_lossy())
        .trim_end_matches('/')
        .to_string();
    if recursive {
        for p in &paths {
            let low = p.to_ascii_lowercase();
            let home_low = home_slash.to_ascii_lowercase();
            if p == &home_slash
                || p == "/"
                || p == &format!("{home_slash}/Library")
                || low == format!("{home_low}/appdata")
                || p == "/Users"
                || p == "/Volumes"
                || p == "/home"
            {
                return TrustVerdict::block(format!(
                    "Recursive search across {raw} reaches into protected OS data."
                ));
            }
        }
    }
    TrustVerdict::safe()
}

pub fn check_write_path(raw: &str, home: &Path) -> TrustVerdict {
    let paths = both_paths(raw, home);
    if paths
        .iter()
        .any(|p| matches_secret_path(p, home) || matches_protected_write_path(p, home))
    {
        return TrustVerdict::block(format!(
            "{raw} is a protected key, preference, or startup location."
        ));
    }
    const SYSTEM_ROOTS: &[&str] = &[
        "/System",
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/private/etc",
        "/private/var",
        "/Library",
        "/Applications",
        "/opt",
        "/cores",
    ];
    for p in &paths {
        if SYSTEM_ROOTS
            .iter()
            .any(|root| p == root || p.starts_with(&format!("{root}/")))
        {
            return TrustVerdict::block(format!("{raw} is a system path and cannot be modified."));
        }
    }
    let home_slash = to_slash(&home.to_string_lossy())
        .trim_end_matches('/')
        .to_string();
    let real_home = real_of_path(&home_slash);
    let inside = paths.iter().all(|p| {
        p.starts_with(&format!("{home_slash}/"))
            || p.starts_with(&format!("{real_home}/"))
            || p.starts_with("/tmp/")
            || p.starts_with("/private/tmp/")
    });
    if !inside {
        return TrustVerdict::block(format!(
            "Writes are restricted inside your home folder, not {raw}."
        ));
    }
    if Path::new(&paths[0]).exists() {
        return TrustVerdict::ask(format!("Overwrite existing file {raw}?"), false);
    }
    TrustVerdict::safe()
}
