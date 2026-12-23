//! Reading and writing OpenSSH client configuration (`~/.ssh/config`).
//!
//! Parsing follows OpenSSH semantics for the options we care about:
//! settings are resolved per concrete alias against global directives and
//! every matching `Host` block (prefixes, wildcards, negations), with the
//! first obtained value winning. `Include` is followed by [`parse_file`].
//! `Match` blocks are ignored in this version.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::inventory::Host;

const MAX_INCLUDE_DEPTH: usize = 10;

/// One concrete `Host` alias resolved from an OpenSSH config file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SshConfigEntry {
    pub alias: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    pub identity_files: Vec<String>,
}

/// Parses OpenSSH config text. `Include` directives are ignored because there
/// is no filesystem context; use [`parse_file`] to follow them.
pub fn parse(content: &str) -> Vec<SshConfigEntry> {
    let mut parser = Parser::new(PathBuf::new(), None);
    parser.process(content);
    parser.finish();
    parser.entries()
}

/// Parses an OpenSSH config file, following `Include` directives (globs are
/// supported and relative paths resolve against `~/.ssh`, as in OpenSSH).
pub fn parse_file(
    path: impl AsRef<Path>,
    home: impl AsRef<Path>,
) -> io::Result<Vec<SshConfigEntry>> {
    let path = path.as_ref();
    let home = home.as_ref();
    let content = std::fs::read_to_string(path)?;
    let include_base = path.parent().unwrap_or(home).to_path_buf();
    let mut parser = Parser::new(include_base, Some(home.to_path_buf()));
    parser.process(&content);
    parser.finish();
    Ok(parser.entries())
}

/// Renders inventory hosts as OpenSSH config blocks.
pub fn render(hosts: &[Host]) -> String {
    let mut used = std::collections::HashSet::new();
    let mut output = String::from("# Gerado pelo Cluster Buddy\n");

    for host in hosts {
        let alias = unique_alias(host, &mut used);
        output.push_str(&format!("\nHost {alias}\n"));
        output.push_str(&format!("    HostName {}\n", host.hostname));
        output.push_str(&format!("    User {}\n", host.username));
        if host.port != 22 {
            output.push_str(&format!("    Port {}\n", host.port));
        }
        for identity_file in &host.identity_files {
            output.push_str(&format!("    IdentityFile {identity_file}\n"));
        }
    }

    output
}

#[derive(Debug, Default)]
struct Block {
    patterns: Vec<String>,
    settings: Vec<(String, String)>,
}

impl Block {
    /// OpenSSH matching: a positive pattern must match and no negated pattern
    /// may match.
    fn matches(&self, alias: &str) -> bool {
        let mut matched = false;
        for pattern in &self.patterns {
            if let Some(negated) = pattern.strip_prefix('!') {
                if wildcard_match(negated, alias) {
                    return false;
                }
            } else if wildcard_match(pattern, alias) {
                matched = true;
            }
        }
        matched
    }
}

struct Parser {
    include_base: PathBuf,
    home: Option<PathBuf>,
    globals: Vec<(String, String)>,
    blocks: Vec<Block>,
    current: Option<Block>,
    in_match: bool,
    depth: usize,
}

impl Parser {
    fn new(include_base: PathBuf, home: Option<PathBuf>) -> Self {
        Self {
            include_base,
            home,
            globals: Vec::new(),
            blocks: Vec::new(),
            current: None,
            in_match: false,
            depth: 0,
        }
    }

    fn process(&mut self, content: &str) {
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let (key, value) = split_directive(line);
            let value = unquote(value);

            match key.to_ascii_lowercase().as_str() {
                "host" => {
                    self.finish_block();
                    self.in_match = false;
                    self.current = Some(Block {
                        patterns: value.split_whitespace().map(str::to_string).collect(),
                        settings: Vec::new(),
                    });
                }
                "match" => {
                    // Conditional blocks are not modeled; ignore their settings.
                    self.finish_block();
                    self.in_match = true;
                }
                "include" => {
                    if !self.in_match {
                        self.include(value);
                    }
                }
                option => {
                    if self.in_match {
                        continue;
                    }
                    let setting = (option.to_string(), value.to_string());
                    match self.current.as_mut() {
                        Some(block) => block.settings.push(setting),
                        None => self.globals.push(setting),
                    }
                }
            }
        }
    }

    fn finish(&mut self) {
        self.finish_block();
    }

    fn finish_block(&mut self) {
        if let Some(block) = self.current.take() {
            if !block.patterns.is_empty() {
                self.blocks.push(block);
            }
        }
    }

    fn include(&mut self, pattern: &str) {
        if self.depth >= MAX_INCLUDE_DEPTH {
            return;
        }
        let Some(home) = self.home.clone() else {
            return;
        };

        for path in include_paths(&self.include_base, &home, pattern) {
            if let Ok(content) = std::fs::read_to_string(&path) {
                self.depth += 1;
                self.process(&content);
                self.depth -= 1;
            }
        }
    }

    fn entries(&self) -> Vec<SshConfigEntry> {
        let mut aliases: Vec<&str> = Vec::new();
        for block in &self.blocks {
            for pattern in &block.patterns {
                if is_concrete(pattern) && !aliases.contains(&pattern.as_str()) {
                    aliases.push(pattern);
                }
            }
        }
        aliases
            .into_iter()
            .map(|alias| self.resolve(alias))
            .collect()
    }

    fn resolve(&self, alias: &str) -> SshConfigEntry {
        let mut hostname = None;
        let mut user = None;
        let mut port = None;
        let mut identity_files: Vec<String> = Vec::new();

        let mut apply = |key: &str, value: &str| match key {
            "hostname" if hostname.is_none() => hostname = Some(expand_tokens(value, alias)),
            "user" if user.is_none() => user = Some(value.to_string()),
            "port" if port.is_none() => {
                port = value.parse::<u16>().ok().filter(|port| *port > 0);
            }
            // IdentityFile is additive in OpenSSH: every matching value is
            // tried in order, so we collect instead of taking the first.
            "identityfile" if !identity_files.iter().any(|existing| existing == value) => {
                identity_files.push(value.to_string());
            }
            _ => {}
        };

        for (key, value) in &self.globals {
            apply(key, value);
        }
        for block in &self.blocks {
            if block.matches(alias) {
                for (key, value) in &block.settings {
                    apply(key, value);
                }
            }
        }

        SshConfigEntry {
            alias: alias.to_string(),
            hostname,
            user,
            port,
            identity_files,
        }
    }
}

fn include_paths(base: &Path, home: &Path, pattern: &str) -> Vec<PathBuf> {
    let resolved = if pattern == "~" {
        home.to_path_buf()
    } else if let Some(rest) = pattern.strip_prefix("~/") {
        home.join(rest)
    } else {
        base.join(pattern)
    };

    match glob::glob(&resolved.to_string_lossy()) {
        Ok(paths) => paths.filter_map(std::result::Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

/// Case-insensitive match supporting `*` and `?`, like OpenSSH host patterns.
fn wildcard_match(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let value: Vec<char> = value.to_lowercase().chars().collect();
    matches_chars(&pattern, &value)
}

fn matches_chars(pattern: &[char], value: &[char]) -> bool {
    match pattern.split_first() {
        None => value.is_empty(),
        Some(('*', rest)) => {
            let rest = skip_stars(rest);
            if rest.is_empty() {
                return true;
            }
            (0..=value.len()).any(|index| matches_chars(rest, &value[index..]))
        }
        Some(('?', rest)) => !value.is_empty() && matches_chars(rest, &value[1..]),
        Some((expected, rest)) => {
            value.first() == Some(expected) && matches_chars(rest, &value[1..])
        }
    }
}

fn skip_stars(mut pattern: &[char]) -> &[char] {
    while pattern.first() == Some(&'*') {
        pattern = &pattern[1..];
    }
    pattern
}

fn is_concrete(pattern: &str) -> bool {
    !pattern.is_empty()
        && !pattern.starts_with('!')
        && !pattern
            .chars()
            .any(|ch| matches!(ch, '*' | '?' | '[' | ']'))
}

/// Expands the `%h` (matched alias) and `%%` tokens in `HostName` values.
fn expand_tokens(value: &str, alias: &str) -> String {
    let mut output = String::new();
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            match chars.peek() {
                Some('h') => {
                    chars.next();
                    output.push_str(alias);
                }
                Some('%') => {
                    chars.next();
                    output.push('%');
                }
                _ => output.push('%'),
            }
        } else {
            output.push(ch);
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

fn unique_alias(host: &Host, used: &mut std::collections::HashSet<String>) -> String {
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
            identity_files: Vec::new(),
            tags: Vec::new(),
            notes: String::new(),
            host_key_fingerprint: None,
            last_seen_at: None,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn parses_hosts_with_multiple_aliases_and_values() {
        let config = r#"
# unrelated global directives are ignored
Compression yes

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
            entries[0].identity_files,
            vec!["~/.ssh/id_ed25519".to_string()]
        );
        assert_eq!(entries[1].alias, "web-01.local");
        assert_eq!(entries[1].hostname.as_deref(), Some("10.0.0.10"));
        assert_eq!(entries[2].alias, "db01");
        assert_eq!(entries[2].hostname.as_deref(), Some("10.0.0.20"));
        assert_eq!(entries[2].user.as_deref(), Some("admin"));
        assert_eq!(entries[2].port, None);
    }

    #[test]
    fn global_defaults_win_when_declared_first() {
        // OpenSSH resolves top to bottom: the first obtained value wins, so a
        // global Port beats a later Host-specific one (why people put `Host *`
        // defaults at the bottom of the file).
        let config = "Port 2200\n\nHost web\n    Port 2222\n";

        let entries = parse(config);

        assert_eq!(entries[0].port, Some(2200));
    }

    #[test]
    fn applies_prefix_blocks_to_concrete_hosts() {
        let config = r#"
Host prod-*
    User deploy
    IdentityFile ~/.ssh/prod_key

Host prod-web
    HostName 10.0.0.1

Host prod-db
    HostName 10.0.0.2
    User postgres

Host staging-*
    IdentityFile ~/.ssh/staging_key

Host staging-web
    HostName 10.0.1.1
"#;

        let entries = parse(config);
        let find = |alias: &str| entries.iter().find(|entry| entry.alias == alias).unwrap();

        assert_eq!(find("prod-web").user.as_deref(), Some("deploy"));
        assert_eq!(find("prod-web").identity_files, vec!["~/.ssh/prod_key"]);
        // First value wins: the prefix block above shadows the specific User.
        assert_eq!(find("prod-db").user.as_deref(), Some("deploy"));
        assert_eq!(find("prod-db").identity_files, vec!["~/.ssh/prod_key"]);
        assert_eq!(
            find("staging-web").identity_files,
            vec!["~/.ssh/staging_key"]
        );
        assert_eq!(find("staging-web").user, None);
    }

    #[test]
    fn accumulates_multiple_identity_files_in_order() {
        // IdentityFile is additive in OpenSSH: every matching key is tried in
        // order, unlike User/Port where the first value wins.
        let config = r#"
Host srv-*
    IdentityFile ~/.ssh/private

Host srv-web
    IdentityFile ~/.ssh/id_ed25519
    IdentityFile ~/.ssh/private

Host srv-db
    IdentityFile ~/.ssh/db_key
"#;

        let entries = parse(config);
        let find = |alias: &str| entries.iter().find(|entry| entry.alias == alias).unwrap();

        assert_eq!(
            find("srv-web").identity_files,
            vec!["~/.ssh/private", "~/.ssh/id_ed25519"]
        );
        assert_eq!(
            find("srv-db").identity_files,
            vec!["~/.ssh/private", "~/.ssh/db_key"]
        );
    }

    #[test]
    fn first_obtained_value_wins() {
        let config = r#"
Host web
    User alice

Host *
    User bob
    Port 2200

Host db
    HostName 10.0.0.30
"#;

        let entries = parse(config);
        let find = |alias: &str| entries.iter().find(|entry| entry.alias == alias).unwrap();

        assert_eq!(find("web").user.as_deref(), Some("alice"));
        assert_eq!(find("web").port, Some(2200));
        assert_eq!(find("db").user.as_deref(), Some("bob"));
    }

    #[test]
    fn respects_negated_patterns() {
        let config = r#"
Host prod-* !prod-db
    User deploy

Host prod-web
    HostName 10.0.0.1

Host prod-db
    HostName 10.0.0.2
"#;

        let entries = parse(config);
        let find = |alias: &str| entries.iter().find(|entry| entry.alias == alias).unwrap();

        assert_eq!(find("prod-web").user.as_deref(), Some("deploy"));
        assert_eq!(find("prod-db").user, None);
    }

    #[test]
    fn expands_hostname_tokens() {
        let config = "Host web-01\n    HostName %h.example.com\n";

        let entries = parse(config);

        assert_eq!(entries[0].hostname.as_deref(), Some("web-01.example.com"));
    }

    #[test]
    fn ignores_match_blocks_and_invalid_ports() {
        let config = r#"
Host real
    Port not-a-number
    HostName 10.0.0.40

Match host real
    User should-not-apply
"#;

        let entries = parse(config);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].alias, "real");
        assert_eq!(entries[0].port, None);
        assert_eq!(entries[0].hostname.as_deref(), Some("10.0.0.40"));
        assert_eq!(entries[0].user, None);
    }

    #[test]
    fn dedupes_repeated_aliases() {
        let config = "Host a\n  HostName 1.1.1.1\nHost a\n  HostName 2.2.2.2\n";

        let entries = parse(config);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hostname.as_deref(), Some("1.1.1.1"));
    }

    #[test]
    fn follows_includes_from_files() {
        let root = std::env::temp_dir().join(format!("cluster-buddy-ssh-{}", uuid::Uuid::new_v4()));
        let home = root.join("home");
        let ssh_dir = home.join(".ssh");
        let conf_dir = ssh_dir.join("config.d");
        std::fs::create_dir_all(&conf_dir).unwrap();

        std::fs::write(
            ssh_dir.join("config"),
            "Include config.d/*.conf\n\nHost main\n    HostName 10.0.0.1\n",
        )
        .unwrap();
        std::fs::write(
            conf_dir.join("10-prod.conf"),
            "Host prod-*\n    User deploy\n    IdentityFile ~/.ssh/prod_key\n\nHost prod-web\n    HostName 10.0.0.5\n",
        )
        .unwrap();
        std::fs::write(conf_dir.join("20-global.conf"), "Host *\n    Port 2222\n").unwrap();

        let entries = parse_file(ssh_dir.join("config"), &home).unwrap();
        let find = |alias: &str| entries.iter().find(|entry| entry.alias == alias).unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(find("main").port, Some(2222));
        assert_eq!(find("prod-web").user.as_deref(), Some("deploy"));
        assert_eq!(find("prod-web").identity_files, vec!["~/.ssh/prod_key"]);
        assert_eq!(find("prod-web").port, Some(2222));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn renders_inventory_as_ssh_config() {
        let mut hosts = vec![
            host("web-01", "10.0.0.10", "deploy", 22),
            host("web-01", "10.0.0.11", "deploy", 2222),
        ];
        hosts[0].identity_files = vec!["~/.ssh/id_ed25519".to_string()];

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
