use super::paths::{check_read_path, check_write_path, normalize_path_str, to_slash};
use super::{TrustLevel, TrustVerdict};
use std::path::{Path, PathBuf};

struct CmdPart {
    text: String,
    pipe_in: bool,
}

fn split_compound_command(cmd: &str) -> Option<Vec<CmdPart>> {
    let mut parts: Vec<(Option<CmdPart>, bool)> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<char> = cmd.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            cur.push(c);
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' && i + 1 < chars.len() {
                i += 1;
                cur.push(chars[i]);
            }
            i += 1;
            continue;
        }
        if c == '\\' && i + 1 < chars.len() {
            cur.push(c);
            i += 1;
            cur.push(chars[i]);
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
            cur.push(c);
            i += 1;
            continue;
        }
        if c == '&'
            && ((i > 0 && (chars[i - 1] == '>' || chars[i - 1] == '<'))
                || (chars.get(i + 1) == Some(&'>') && i > 0 && chars[i - 1] != '&'))
        {
            cur.push(c);
            i += 1;
            continue;
        }
        if c == ';' || c == '\n' || c == '|' || c == '&' {
            if !cur.trim().is_empty() {
                parts.push((
                    Some(CmdPart {
                        text: cur.trim().to_string(),
                        pipe_in: false,
                    }),
                    false,
                ));
            }
            cur.clear();
            if (c == '|' || c == '&') && chars.get(i + 1) == Some(&c) {
                i += 1;
            } else if c == '|' {
                parts.push((None, true));
            }
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }

    if quote.is_some() {
        return None;
    }
    if !cur.trim().is_empty() {
        parts.push((
            Some(CmdPart {
                text: cur.trim().to_string(),
                pipe_in: false,
            }),
            false,
        ));
    }

    let mut out = Vec::new();
    let mut next_pipe_in = false;
    for (maybe_part, is_pipe) in parts {
        if is_pipe {
            next_pipe_in = true;
            continue;
        }
        if let Some(mut part) = maybe_part {
            part.pipe_in = next_pipe_in;
            next_pipe_in = false;
            out.push(part);
        }
    }
    Some(out)
}

fn split_shell_words(segment: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;
    let chars: Vec<char> = segment.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' && i + 1 < chars.len() {
                i += 1;
                cur.push(chars[i]);
            } else {
                cur.push(c);
            }
            has_token = true;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            if has_token {
                out.push(std::mem::take(&mut cur));
                has_token = false;
            }
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
            has_token = true;
            i += 1;
            continue;
        }
        if c == '\\' && i + 1 < chars.len() {
            i += 1;
            cur.push(chars[i]);
            has_token = true;
            i += 1;
            continue;
        }
        cur.push(c);
        has_token = true;
        i += 1;
    }
    if has_token {
        out.push(cur);
    }
    out
}

fn is_env_assign(tok: &str) -> bool {
    let Some(eq) = tok.find('=') else {
        return false;
    };
    if eq == 0 {
        return false;
    }
    let name = &tok[..eq];
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn unwrap_program(words: &[String]) -> (String, Vec<String>, bool) {
    const WRAPPERS: &[&str] = &[
        "command",
        "builtin",
        "exec",
        "nohup",
        "time",
        "nice",
        "caffeinate",
        "env",
        "xargs",
        "stdbuf",
    ];
    let mut i = 0;
    let mut assigns = false;
    while i < words.len() && is_env_assign(&words[i]) {
        assigns = true;
        i += 1;
    }
    while i < words.len() {
        let base = to_slash(&words[i])
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if WRAPPERS.contains(&base.as_str()) {
            i += 1;
            while i < words.len() && words[i].starts_with('-') {
                i += 1;
            }
            while i < words.len() && is_env_assign(&words[i]) {
                assigns = true;
                i += 1;
            }
        } else {
            break;
        }
    }
    let name = words
        .get(i)
        .map(|w| {
            to_slash(w)
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim_end_matches(".exe")
                .trim_end_matches(".cmd")
                .trim_end_matches(".bat")
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    let args = if i < words.len() {
        words[i + 1..].to_vec()
    } else {
        Vec::new()
    };
    (name, args, assigns)
}

fn blocked_program_reason(name: &str) -> Option<&'static str> {
    match name {
        "sudo" | "doas" | "pkexec" | "runas" => Some("requires elevated administrator privileges"),
        "su" => Some("switches system user"),
        "mkfs" | "newfs_apfs" | "newfs_hfs" | "wipefs" => Some("erases disks"),
        "fdisk" | "gpt" | "diskpart" => Some("modifies disk partitions"),
        "csrutil" | "spctl" => Some("modifies system security enforcement"),
        "nvram" | "bless" | "bcdedit" => Some("modifies boot or firmware settings"),
        "shutdown" | "reboot" | "halt" => Some("powers off or restarts the computer"),
        "launchctl" | "crontab" | "schtasks" | "at" | "batch" | "systemd-run" => {
            Some("installs background scheduled services")
        }
        "tccutil" => Some("resets OS privacy permissions"),
        "systemsetup" | "dscl" | "sysadminctl" | "passwd" | "setx" => {
            Some("modifies system configuration or user accounts")
        }
        "chflags" | "kextload" | "takeown" | "sc" | "netsh" => {
            Some("changes protected OS flags, services, or firewall")
        }
        "srm" | "shred" | "vssadmin" | "wbadmin" | "cipher" => Some("destroys files or backups"),
        "fsck" | "mount" | "umount" => Some("operates on raw filesystems"),
        "kwallet-query" | "secret-tool" => Some("reads stored system secrets"),
        _ => None,
    }
}

pub(super) fn is_shell_binary(name: &str) -> bool {
    matches!(
        name,
        "powershell"
            | "pwsh"
            | "cmd"
            | "sh"
            | "bash"
            | "zsh"
            | "fish"
            | "dash"
            | "ksh"
            | "csh"
            | "tcsh"
            | "python"
            | "python3"
            | "node"
            | "perl"
            | "ruby"
            | "php"
            | "osascript"
            | "swift"
            | "deno"
            | "bun"
            | "lua"
    )
}

fn has_read_only_side_effect(name: &str, args: &[String]) -> Option<&'static str> {
    let plain: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let has_flag = |pred: &dyn Fn(&str) -> bool| args.iter().any(|a| pred(a));
    match name {
        "sort"
            if has_flag(&|a| {
                a == "-o" || a.starts_with("-o") || a == "--output" || a.starts_with("--output=")
            }) =>
        {
            Some("`sort -o` writes to a file.")
        }
        "uniq" if plain.len() >= 2 => Some("`uniq` with two paths writes a file."),
        "tree" if has_flag(&|a| a.starts_with("-o")) => Some("`tree -o` writes to a file."),
        "fd" if has_flag(&|a| a == "-x" || a == "-X" || a.starts_with("--exec")) => {
            Some("`fd -x/-X` executes commands.")
        }
        "rg" | "ag"
            if has_flag(&|a| a.starts_with("--pre") || a.starts_with("--pager") || a == "-z") =>
        {
            Some("Runs external preprocessor commands.")
        }
        "sysctl" if has_flag(&|a| a == "-w") || plain.iter().any(|a| a.contains('=')) => {
            Some("`sysctl` modifies kernel settings.")
        }
        "git"
            if has_flag(&|a| {
                a.starts_with("--output")
                    || a.starts_with("--ext-diff")
                    || a.starts_with("--textconv")
            }) =>
        {
            Some("`git` option executes an external diff or writes output.")
        }
        _ => None,
    }
}

fn is_read_only_command(name: &str, args: &[String], joined_lower: &str, assigns: bool) -> bool {
    const READ_ONLY: &[&str] = &[
        "ls",
        "cd",
        "pwd",
        "date",
        "cal",
        "whoami",
        "id",
        "uname",
        "sw_vers",
        "hostname",
        "uptime",
        "which",
        "type",
        "whereis",
        "echo",
        "printf",
        "cat",
        "head",
        "tail",
        "less",
        "more",
        "wc",
        "file",
        "stat",
        "du",
        "df",
        "tree",
        "basename",
        "dirname",
        "realpath",
        "readlink",
        "grep",
        "egrep",
        "fgrep",
        "rg",
        "ag",
        "find",
        "fd",
        "mdfind",
        "mdls",
        "locate",
        "sort",
        "uniq",
        "cut",
        "tr",
        "column",
        "jq",
        "diff",
        "cmp",
        "ps",
        "pgrep",
        "top",
        "vm_stat",
        "system_profiler",
        "ioreg",
        "pmset",
        "defaults",
        "networksetup",
        "scutil",
        "ifconfig",
        "arch",
        "nproc",
        "env",
        "printenv",
        "true",
        "false",
        "test",
        "seq",
        "expr",
        "bc",
        "md5",
        "shasum",
        "cksum",
        "xxd",
        "od",
        "man",
        "tldr",
    ];
    if assigns || has_read_only_side_effect(name, args).is_some() {
        return false;
    }
    if name == "find"
        && (joined_lower.contains(" -delete")
            || joined_lower.contains(" -exec")
            || joined_lower.contains(" -ok")
            || joined_lower.contains(" -fprint"))
    {
        return false;
    }
    if READ_ONLY.contains(&name) {
        return true;
    }
    match name {
        "git" => {
            let sub = args
                .iter()
                .find(|a| !a.starts_with('-'))
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                sub.as_str(),
                "status" | "rev-parse" | "ls-files" | "shortlog" | "describe" | "log"
            ) || (sub == "branch"
                && !args
                    .iter()
                    .any(|a| a == "-D" || a == "-d" || a == "-m" || a == "-M" || a == "--delete"))
                || (sub == "tag" && !args.iter().any(|a| a == "-d" || a == "-a" || a == "-f"))
                || (sub == "remote"
                    && (args.len() <= 2 || args.get(1).map(|s| s.as_str()) == Some("show")))
        }
        "npm" => {
            let sub = args
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                sub.as_str(),
                "ls" | "list"
                    | "view"
                    | "info"
                    | "outdated"
                    | "audit"
                    | "--version"
                    | "-v"
                    | "root"
                    | "prefix"
                    | "why"
            )
        }
        "cargo" => {
            let sub = args
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                sub.as_str(),
                "--version" | "-v" | "tree" | "metadata" | "search" | "check" | "test"
            )
        }
        "brew" => {
            let sub = args
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                sub.as_str(),
                "list" | "ls" | "info" | "search" | "outdated" | "deps" | "--version"
            )
        }
        "pip" | "pip3" => {
            let sub = args
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                sub.as_str(),
                "list" | "show" | "freeze" | "--version" | "search"
            )
        }
        "node" | "python" | "python3" | "ruby" | "rustc" | "java" => {
            args.len() == 1 && matches!(args[0].as_str(), "-v" | "-V" | "--version")
        }
        _ => false,
    }
}

fn check_single_command_part(part: &CmdPart, home: &Path, cwd: &Path) -> TrustVerdict {
    let words = split_shell_words(&part.text);
    let (name, args, assigns) = unwrap_program(&words);
    if name.is_empty() {
        return TrustVerdict::safe();
    }
    if let Some(reason) = blocked_program_reason(&name) {
        return TrustVerdict::block(format!("`{name}` {reason}."));
    }

    let joined_lower = args.join(" ").to_ascii_lowercase();
    if name == "diskutil"
        && (joined_lower.contains("erase")
            || joined_lower.contains("partition")
            || joined_lower.contains("zero")
            || joined_lower.contains("reformat")
            || joined_lower.contains("unmount")
            || joined_lower.contains("eject"))
    {
        return TrustVerdict::block("`diskutil` would erase or unmount a disk.");
    }
    if name == "dd" && joined_lower.contains("of=") {
        return TrustVerdict::block("`dd` writing directly to a file or device is blocked.");
    }
    if name == "security"
        && (joined_lower.contains("password")
            || joined_lower.contains("dump-keychain")
            || joined_lower.contains("export")
            || joined_lower.contains("delete-keychain")
            || joined_lower.contains("authorizationdb"))
    {
        return TrustVerdict::block("`security` would read or alter Keychain credentials.");
    }
    if name == "reg"
        && ["delete", "add", "import", "restore", "load", "copy"]
            .iter()
            .any(|v| joined_lower.starts_with(v))
    {
        return TrustVerdict::block("`reg` would modify the Windows registry.");
    }
    if name == "systemctl"
        && [
            "enable", "disable", "start", "stop", "restart", "kill", "mask", "reboot", "poweroff",
            "halt",
        ]
        .iter()
        .any(|v| joined_lower.contains(v))
    {
        return TrustVerdict::block("`systemctl` modifies system background services.");
    }
    if part.pipe_in && is_shell_binary(&name) {
        return TrustVerdict::block(format!("Piping directly into `{name}` is blocked."));
    }
    if (name == "killall" || name == "pkill")
        && [
            "windowserver",
            "loginwindow",
            "launchd",
            "kernel_task",
            "finder",
            "dock",
            "systemuiserver",
            "coreaudiod",
        ]
        .iter()
        .any(|sys| joined_lower.contains(sys))
    {
        return TrustVerdict::block("Stopping critical OS processes is blocked.");
    }
    if name == "kill" && args.iter().any(|a| a == "1" || a == "-1") {
        return TrustVerdict::block("`kill` targeting init or all processes is blocked.");
    }

    let resolve_arg = |a: &str| -> String {
        if a.starts_with('-') || a.starts_with('~') || a.starts_with('$') || a.contains("://") {
            a.to_string()
        } else {
            to_slash(&cwd.join(a).to_string_lossy())
        }
    };

    if matches!(name.as_str(), "rm" | "rmdir" | "unlink" | "trash") {
        let recursive = args.iter().any(|a| {
            (a.starts_with('-') && (a.contains('r') || a.contains('R'))) || a == "--recursive"
        });
        let targets: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
        let home_slash = to_slash(&home.to_string_lossy())
            .trim_end_matches('/')
            .to_string();
        for t in &targets {
            let trimmed = t.trim_end_matches('/');
            if trimmed == ".." || trimmed == "." || trimmed == "*" || trimmed == "~" {
                return TrustVerdict::block("Broad deletion target is blocked.");
            }
            let abs = normalize_path_str(&resolve_arg(t), home);
            if abs == "/"
                || abs == home_slash
                || abs == format!("{home_slash}/Desktop")
                || abs == format!("{home_slash}/Documents")
                || abs == format!("{home_slash}/Downloads")
                || abs == format!("{home_slash}/Library")
                || Path::new(&abs).parent() == Some(Path::new("/"))
            {
                return TrustVerdict::block(format!("Deleting {t} recursively is blocked."));
            }
            if recursive && t.contains('*') {
                return TrustVerdict::block("Recursive wildcard deletion is blocked.");
            }
        }
        return TrustVerdict::ask(
            if recursive {
                "Deletes directories and all contents."
            } else {
                "Deletes file(s)."
            },
            true,
        );
    }

    if (name == "chmod" || name == "chown")
        && args.iter().any(|a| a.starts_with('-') && a.contains('R'))
    {
        let home_slash = to_slash(&home.to_string_lossy())
            .trim_end_matches('/')
            .to_string();
        for t in args.iter().filter(|a| !a.starts_with('-')).skip(1) {
            let abs = normalize_path_str(&resolve_arg(t), home);
            if abs == "/" || abs == home_slash {
                return TrustVerdict::block("Recursive permission change on root/home is blocked.");
            }
        }
    }

    if name == "git"
        && (joined_lower.contains("push")
            && (joined_lower.contains(" --force")
                || joined_lower.contains(" -f")
                || joined_lower.contains(" --force-with-lease"))
            || joined_lower.contains("reset --hard")
            || joined_lower.contains("clean -fd"))
    {
        return TrustVerdict::ask("Destructive Git history or working-tree operation.", true);
    }

    for arg in &args {
        if arg.contains("://") || (arg.starts_with('-') && !arg.contains('=')) {
            continue;
        }
        let target = arg.split('=').next_back().unwrap_or(arg);
        if target.contains('/') || target.starts_with('~') || target.starts_with('.') {
            let resolved = resolve_arg(target);
            let check = check_read_path(
                &resolved,
                home,
                matches!(name.as_str(), "find" | "fd" | "rg" | "ag" | "tree" | "du"),
            );
            if check.level == TrustLevel::Block {
                return check;
            }
        }
    }

    if matches!(
        name.as_str(),
        "cp" | "mv" | "touch" | "mkdir" | "ln" | "install"
    ) {
        for arg in args.iter().filter(|a| !a.starts_with('-')) {
            let check = check_write_path(&resolve_arg(arg), home);
            if check.level == TrustLevel::Block {
                return check;
            }
        }
    }

    if is_read_only_command(&name, &args, &joined_lower, assigns) {
        return TrustVerdict::safe();
    }

    TrustVerdict::ask(
        format!("Run `{}`", part.text.chars().take(80).collect::<String>()),
        false,
    )
}

pub fn classify_command(cmd: &str, home: &Path, start_dir: Option<&Path>) -> TrustVerdict {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return TrustVerdict::block("Command is empty.");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains(":(){") || lower.contains(": () {") {
        return TrustVerdict::block("Fork bomb detected.");
    }
    if (lower.contains("curl ") || lower.contains("wget "))
        && (lower.contains("| sh")
            || lower.contains("|sh")
            || lower.contains("| bash")
            || lower.contains("|bash")
            || lower.contains("| zsh")
            || lower.contains("|zsh"))
    {
        return TrustVerdict::block(
            "Downloading and piping a script straight to a shell is blocked.",
        );
    }
    if lower.contains("base64 -d") && (lower.contains("| sh") || lower.contains("| bash")) {
        return TrustVerdict::block("Decoding and executing an inline payload is blocked.");
    }

    let Some(parts) = split_compound_command(trimmed) else {
        return TrustVerdict::ask("Unbalanced quotes in command.", true);
    };

    let mut cwd = start_dir.unwrap_or(home).to_path_buf();
    let mut final_level = TrustLevel::Safe;
    let mut final_reason = String::new();
    let mut any_always_ask = false;

    for part in parts {
        let verdict = check_single_command_part(&part, home, &cwd);
        if verdict.level == TrustLevel::Block {
            return verdict;
        }
        let words = split_shell_words(&part.text);
        if words.first().map(|s| s.as_str()) == Some("cd") {
            if let Some(dest) = words.get(1) {
                let norm = normalize_path_str(dest, home);
                cwd = PathBuf::from(norm);
            } else {
                cwd = home.to_path_buf();
            }
        }
        if verdict.level == TrustLevel::Ask {
            if final_level == TrustLevel::Safe {
                final_level = TrustLevel::Ask;
                final_reason = verdict.reason;
            }
            any_always_ask = any_always_ask || verdict.always_ask;
        }
    }

    if final_level == TrustLevel::Safe && (trimmed.contains("$(") || trimmed.contains('`')) {
        return TrustVerdict::ask("Command uses shell substitution.", false);
    }

    TrustVerdict {
        level: final_level,
        reason: final_reason,
        always_ask: any_always_ask,
    }
}
