use super::paths::to_slash;
use super::shell::is_shell_binary;
use super::TrustVerdict;
use std::net::IpAddr;

pub fn is_private_ip(host: &str) -> bool {
    let cleaned = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split('%')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if let Ok(ip) = cleaned.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                let o = v4.octets();
                o[0] == 0
                    || o[0] == 10
                    || o[0] == 127
                    || (o[0] == 100 && (64..=127).contains(&o[1]))
                    || (o[0] == 169 && o[1] == 254)
                    || (o[0] == 172 && (16..=31).contains(&o[1]))
                    || (o[0] == 192 && o[1] == 168)
                    || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                    || o[0] >= 224
            }
            IpAddr::V6(v6) => {
                if let Some(v4) = v6.to_ipv4_mapped() {
                    return is_private_ip(&v4.to_string());
                }
                let segs = v6.segments();
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (segs[0] & 0xfe00) == 0xfc00
                    || (segs[0] & 0xffc0) == 0xfe80
                    || (segs[0] & 0xff00) == 0xff00
            }
        };
    }
    false
}

pub fn check_url(raw: &str) -> TrustVerdict {
    let Ok(url) = reqwest::Url::parse(raw.trim()) else {
        return TrustVerdict::block("That is not a valid URL.");
    };
    if url.scheme() != "http" && url.scheme() != "https" {
        return TrustVerdict::block("Only http and https URLs are permitted.");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return TrustVerdict::block("URLs with embedded credentials are blocked.");
    }
    let Some(host) = url.host_str() else {
        return TrustVerdict::block("URL is missing a host.");
    };
    let low_host = host.to_ascii_lowercase();
    if low_host == "localhost"
        || low_host.ends_with(".local")
        || low_host.ends_with(".internal")
        || is_private_ip(&low_host)
    {
        return TrustVerdict::block(format!(
            "{host} resolves to this device or a private network."
        ));
    }
    TrustVerdict::safe()
}

pub fn check_link(raw: &str) -> TrustVerdict {
    let Ok(url) = reqwest::Url::parse(raw.trim()) else {
        return TrustVerdict::block("That is not a valid link.");
    };
    if url.scheme() == "mailto" {
        return TrustVerdict::safe();
    }
    if url.scheme() != "http" && url.scheme() != "https" {
        return TrustVerdict::block("Only http, https, and mailto links can open.");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return TrustVerdict::block("Links with embedded credentials are blocked.");
    }
    TrustVerdict::safe()
}

pub fn check_mcp_server(
    name: &str,
    transport: &str,
    command: Option<&str>,
    args: &[String],
    url: Option<&str>,
) -> TrustVerdict {
    let valid_name = !name.is_empty()
        && name.len() <= 32
        && name.bytes().enumerate().all(|(i, b)| {
            if i == 0 {
                b.is_ascii_alphanumeric()
            } else {
                b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
            }
        });
    if !valid_name {
        return TrustVerdict::block(
            "MCP server name must be 1 to 32 alphanumeric, hyphen, or underscore characters.",
        );
    }

    if transport == "http" {
        let Some(raw_url) = url.map(str::trim).filter(|s| !s.is_empty()) else {
            return TrustVerdict::block("HTTP MCP server requires a valid URL.");
        };
        let Ok(parsed) = reqwest::Url::parse(raw_url) else {
            return TrustVerdict::block("Invalid MCP server URL.");
        };
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return TrustVerdict::block("MCP URLs must not contain embedded passwords.");
        }
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        let is_local = host == "localhost" || host == "127.0.0.1" || host == "::1";
        if parsed.scheme() != "https" && !(parsed.scheme() == "http" && is_local) {
            return TrustVerdict::block(
                "Remote MCP servers require HTTPS (plain HTTP is allowed only on localhost).",
            );
        }
        if !is_local
            && (host.ends_with(".local") || host.ends_with(".internal") || is_private_ip(&host))
        {
            return TrustVerdict::block("LAN MCP servers outside localhost are blocked.");
        }
        return TrustVerdict::ask(format!("Connect HTTP MCP server {raw_url}"), true);
    }

    let Some(cmd) = command.map(str::trim).filter(|s| !s.is_empty()) else {
        return TrustVerdict::block("Stdio MCP server requires a command.");
    };
    let all: Vec<String> = std::iter::once(cmd.to_string())
        .chain(args.iter().cloned())
        .collect();
    if all.iter().any(|a| {
        a.chars()
            .any(|c| matches!(c, ';' | '&' | '|' | '`' | '$' | '<' | '>' | '\n' | '\r'))
    }) {
        return TrustVerdict::block("MCP command and arguments cannot contain shell operators.");
    }
    let prog = to_slash(cmd)
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(".exe")
        .trim_end_matches(".cmd")
        .trim_end_matches(".bat")
        .to_ascii_lowercase();
    if is_shell_binary(&prog)
        || matches!(
            prog.as_str(),
            "curl"
                | "wget"
                | "sudo"
                | "su"
                | "doas"
                | "env"
                | "xargs"
                | "eval"
                | "exec"
                | "open"
                | "rm"
        )
    {
        return TrustVerdict::block(format!(
            "`{prog}` is not allowed as an MCP entrypoint. Use the MCP binary, `npx`, or `uvx`."
        ));
    }
    if args.iter().any(|a| {
        matches!(
            a.to_ascii_lowercase().as_str(),
            "-c" | "-e" | "--eval" | "-p" | "--print"
        )
    }) {
        return TrustVerdict::block("Inline evaluation flags in MCP arguments are blocked.");
    }
    TrustVerdict::ask(format!("Register MCP stdio command `{cmd}`"), true)
}
