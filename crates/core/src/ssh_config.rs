//! Reading and writing OpenSSH client configuration (`~/.ssh/config`).
//!
//! `Include` directives are intentionally not followed in this version: parsing
//! only sees the main file.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::inventory::Host;

/// One concrete `Host` alias parsed from an OpenSSH config file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SshConfigEntry {
    pub alias: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    pub identity_file: Option<String>,
}

/// Parses OpenSSH client config into one entry per concrete alias.
///
/// Wildcard aliases (`Host *`, `Host web?`, negations) are skipped, global
/// directives before the first `Host` block are ignored, and repeated aliases
/// keep the first occurrence.
pub fn parse(content: &str) -> Vec<SshConfigEntry> {
    let mut entries: Vec<SshConfigEntry> = Vec::new();
    let mut block: Vec<SshConfigEntry> = Vec::new();

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let (key, value) = split_directive(line);
        let value = unquote(value);

        if key.eq_ignore_ascii_case("host") {
            entries.append(&mut block);
            for alias in value.split_whitespace() {
                if alias.starts_with('!') || alias.contains('*') || alias.contains('?') {
                    continue;
                }
                block.push(SshConfigEntry {
                    alias: alias.to_string(),
                    hostname: None,
                    user: None,
                    port: None,
                    identity_file: None,
                });
            }
            continue;
        }

        if key.eq_ignore_ascii_case("match") {
            // `Match` opens a conditional block we don't model; ignore it.
            entries.append(&mut block);
            continue;
        }

        if block.is_empty() {
            continue;
        }

        match key.to_ascii_lowercase().as_str() {
            "hostname" => block.iter_mut().for_each(|entry| {
                entry.hostname = Some(value.to_string());
            }),
            "user" => block.iter_mut().for_each(|entry| {
                entry.user = Some(value.to_string());
            }),
            "port" => {
                if let Ok(port) = value.parse::<u16>() {
                    if port > 0 {
                        block.iter_mut().for_each(|entry| entry.port = Some(port));
                    }
                }
            }
            "identityfile" => block
                .iter_mut()
                .filter(|entry| entry.identity_file.is_none())
                .for_each(|entry| entry.identity_file = Some(value.to_string())),
            _ => {}
        }
    }

    entries.append(&mut block);

    let mut seen = HashSet::new();
    entries.retain(|entry| seen.insert(entry.alias.clone()));
    entries
}

/// Renders inventory hosts as OpenSSH config blocks.
pub fn render(hosts: &[Host]) -> String {
    let mut used = HashSet::new();
    let mut output = String::from("# Gerado pelo Cluster Buddy\n");

    for host in hosts {
        let alias = unique_alias(host, &mut used);
        output.push_str(&format!("\nHost {alias}\n"));
        output.push_str(&format!("    HostName {}\n", host.hostname));
        output.push_str(&format!("    User {}\n", host.username));
        if host.port != 22 {
            output.push_str(&format!("    Port {}\n", host.port));
        }
        if let Some(identity_file) = &host.identity_file {
            output.push_str(&format!("    IdentityFile {identity_file}\n"));
        }
    }

    output
}

fn split_directive(line: &str) -> (&str, &str) {
    match line.find(|c: char| c.is_whitespace() || c == '=') {
        Some(index) => {
            let key = &line[..index];
            let value = line[index..]
                .trim_start_matches(|c: char| c.is_whitespace() || c == '=')
                .trim();
            (key, value)
        }
        None => (line, ""),
    }
}

fn unquote(value: &str) -> &str {
    let value = value.trim();
    if let Some(stripped) = value.strip_prefix('"') {
        if let Some(inner) = stripped.strip_suffix('"') {
            return inner;
        }
    }
    value
}

fn unique_alias(host: &Host, used: &mut HashSet<String>) -> String {
    let base = slug(if host.label.trim().is_empty() {
        &host.hostname
    } else {
        &host.label
    });

    let mut alias = base.clone();
    let mut suffix = 2;
    while !used.insert(alias.clone()) {
        alias = format!("{base}-{suffix}");
        suffix += 1;
    }
    alias
}

fn slug(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "host".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::AuthMethod;

    fn host(label: &str, hostname: &str, username: &str, port: u16) -> Host {
        Host {
            id: format!("id-{label}"),
            label: label.to_string(),
            hostname: hostname.to_string(),
            port,
            username: username.to_string(),
            auth_method: AuthMethod::Key,
            key_id: None,
            identity_file: None,
            tags: Vec::new(),
            notes: String::new(),
            host_key_fingerprint: None,
            last_seen_at: None,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn parses_hosts_with_global_defaults() {
        let config = r#"
# global defaults are ignored
User root

Host web-01 web-01.local
    HostName 10.0.0.10
    User deploy
    Port 2222
    IdentityFile "~/.ssh/id_ed25519"

Host db01
    HostName=10.0.0.20
    User=admin

Host *
    User ignored
"#;

        let entries = parse(config);

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].alias, "web-01");
        assert_eq!(entries[0].hostname.as_deref(), Some("10.0.0.10"));
        assert_eq!(entries[0].user.as_deref(), Some("deploy"));
        assert_eq!(entries[0].port, Some(2222));
        assert_eq!(
            entries[0].identity_file.as_deref(),
            Some("~/.ssh/id_ed25519")
        );
        assert_eq!(entries[1].alias, "web-01.local");
        assert_eq!(entries[1].hostname.as_deref(), Some("10.0.0.10"));
        assert_eq!(entries[2].alias, "db01");
        assert_eq!(entries[2].hostname.as_deref(), Some("10.0.0.20"));
        assert_eq!(entries[2].user.as_deref(), Some("admin"));
        assert_eq!(entries[2].port, None);
    }

    #[test]
    fn skips_wildcards_negations_and_invalid_ports() {
        let config = r#"
Host * !prod
    User nobody
Host web?
    HostName 10.0.0.30
Host real
    Port not-a-number
    HostName 10.0.0.40
"#;

        let entries = parse(config);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].alias, "real");
        assert_eq!(entries[0].port, None);
        assert_eq!(entries[0].hostname.as_deref(), Some("10.0.0.40"));
    }

    #[test]
    fn dedupes_repeated_aliases() {
        let config = "Host a\n  HostName 1.1.1.1\nHost a\n  HostName 2.2.2.2\n";

        let entries = parse(config);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hostname.as_deref(), Some("1.1.1.1"));
    }

    #[test]
    fn renders_inventory_as_ssh_config() {
        let mut hosts = vec![
            host("web-01", "10.0.0.10", "deploy", 22),
            host("web-01", "10.0.0.11", "deploy", 2222),
        ];
        hosts[0].identity_file = Some("~/.ssh/id_ed25519".to_string());

        let rendered = render(&hosts);

        assert!(rendered.contains("Host web-01\n    HostName 10.0.0.10\n    User deploy\n"));
        assert!(rendered.contains("    IdentityFile ~/.ssh/id_ed25519\n"));
        assert!(rendered.contains("Host web-01-2\n"));
        assert!(rendered.contains("    HostName 10.0.0.11\n"));
        assert!(rendered.contains("    Port 2222\n"));
        assert!(!rendered.contains("    Port 22\n"));
    }

    #[test]
    fn roundtrips_render_and_parse() {
        let hosts = vec![
            host("web-01", "10.0.0.10", "deploy", 22),
            host("db-01", "10.0.0.20", "postgres", 2222),
        ];

        let entries = parse(&render(&hosts));

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].alias, "web-01");
        assert_eq!(entries[0].hostname.as_deref(), Some("10.0.0.10"));
        assert_eq!(entries[1].alias, "db-01");
        assert_eq!(entries[1].port, Some(2222));
    }

    #[test]
    fn slug_falls_back_when_label_has_no_ascii() {
        assert_eq!(slug("Máquina São Paulo"), "m-quina-s-o-paulo");
        assert_eq!(slug("日本語"), "host");
        assert_eq!(slug(""), "host");
    }
}
