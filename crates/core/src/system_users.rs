//! Parsing of Unix account data gathered over SSH (`getent passwd|group`,
//! `sudo -l -U`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A human account on a remote machine, with its sudo capabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemUser {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub shell: String,
    pub groups: Vec<String>,
    pub in_sudo_group: bool,
    /// `None` when the sudo listing could not be checked.
    pub sudo_allowed: Option<bool>,
    pub sudo_nopasswd: bool,
    pub sudo_detail: Option<String>,
}

/// Joins `getent passwd` and `getent group` output into human users
/// (UID >= 1000 with a login shell).
pub fn parse_users(passwd: &str, groups: &str) -> Vec<SystemUser> {
    let (group_by_gid, memberships) = group_memberships(groups);
    let mut users = Vec::new();

    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 {
            continue;
        }
        let (Ok(uid), Ok(gid)) = (fields[2].parse::<u32>(), fields[3].parse::<u32>()) else {
            continue;
        };
        let shell = fields[6];
        if uid < 1000 || !is_login_shell(shell) {
            continue;
        }

        let mut user_groups: Vec<String> = Vec::new();
        if let Some(primary) = group_by_gid.get(&gid) {
            user_groups.push(primary.clone());
        }
        if let Some(extra) = memberships.get(fields[0]) {
            for group in extra {
                if !user_groups.contains(group) {
                    user_groups.push(group.clone());
                }
            }
        }
        let in_sudo_group = user_groups
            .iter()
            .any(|group| group == "sudo" || group == "wheel");

        users.push(SystemUser {
            name: fields[0].to_string(),
            uid,
            gid,
            shell: shell.to_string(),
            groups: user_groups,
            in_sudo_group,
            sudo_allowed: None,
            sudo_nopasswd: false,
            sudo_detail: None,
        });
    }

    users
}

/// Merges `sudo -l -U <user>` output into the users. The listing is expected
/// in the `## <user>` section format produced by the remote script.
pub fn apply_sudo_status(users: &mut [SystemUser], listing: &str) {
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;

    for line in listing.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            if let Some(section) = current.take() {
                sections.push(section);
            }
            current = Some((name.trim().to_string(), String::new()));
        } else if let Some((_, text)) = current.as_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    if let Some(section) = current {
        sections.push(section);
    }

    for (name, text) in sections {
        let Some(user) = users.iter_mut().find(|user| user.name == name) else {
            continue;
        };
        let lower = text.to_lowercase();
        user.sudo_allowed = if lower.contains("not allowed to run sudo") {
            Some(false)
        } else if lower.contains("may run the following commands") {
            Some(true)
        } else {
            None
        };
        user.sudo_nopasswd = text.contains("NOPASSWD:");
        let detail = text.trim();
        user.sudo_detail = if detail.is_empty() {
            None
        } else {
            Some(truncate(detail, 500))
        };
    }
}

fn group_memberships(groups: &str) -> (HashMap<u32, String>, HashMap<String, Vec<String>>) {
    let mut by_gid: HashMap<u32, String> = HashMap::new();
    let mut by_user: HashMap<String, Vec<String>> = HashMap::new();

    for line in groups.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 4 {
            continue;
        }
        let name = fields[0];
        if let Ok(gid) = fields[2].parse::<u32>() {
            by_gid.insert(gid, name.to_string());
        }
        for member in fields[3].split(',').filter(|member| !member.is_empty()) {
            by_user
                .entry(member.to_string())
                .or_default()
                .push(name.to_string());
        }
    }

    (by_gid, by_user)
}

fn is_login_shell(shell: &str) -> bool {
    !shell.is_empty() && !shell.ends_with("nologin") && !shell.ends_with("false")
}

/// Conservative check for a Unix login name (useradd rules), used before
/// interpolating a user into privileged commands.
pub fn is_valid_username(name: &str) -> bool {
    if name.is_empty() || name.len() > 32 {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first == '_') {
        return false;
    }
    let mut previous_dash = false;
    for ch in chars {
        if ch == '-' {
            if previous_dash {
                return false;
            }
            previous_dash = true;
        } else {
            previous_dash = false;
        }
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-') {
            return false;
        }
    }
    true
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut truncated: String = value.chars().take(max).collect();
        truncated.push('…');
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "\
root:x:0:0:root:/root:/bin/bash
daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin
debian:x:1000:1000:Debian:/home/debian:/bin/bash
web:x:1001:1001::/home/web:/bin/zsh
git:x:1002:1002::/home/git:/usr/bin/git-shell
locked:x:1003:1003::/home/locked:/usr/sbin/nologin
";

    const GROUP: &str = "\
root:x:0:
sudo:x:27:debian,ops
debian:x:1000:
web:x:1001:
ops:x:1002:web
";

    #[test]
    fn lists_human_users_with_login_shells() {
        let users = parse_users(PASSWD, GROUP);
        let names: Vec<&str> = users.iter().map(|user| user.name.as_str()).collect();

        assert_eq!(names, vec!["debian", "web", "git"]);
    }

    #[test]
    fn merges_primary_and_supplementary_groups() {
        let users = parse_users(PASSWD, GROUP);
        let find = |name: &str| users.iter().find(|user| user.name == name).unwrap();

        assert_eq!(find("debian").groups, vec!["debian", "sudo"]);
        assert!(find("debian").in_sudo_group);
        assert_eq!(find("web").groups, vec!["web", "ops"]);
        assert!(!find("web").in_sudo_group);
    }

    #[test]
    fn applies_sudo_listing() {
        let mut users = parse_users(PASSWD, GROUP);
        let listing = "\
## debian
Matching Defaults entries for debian on host:
    env_reset

User debian may run the following commands on host:
    (ALL : ALL) ALL
## web
User web is not allowed to run sudo on host.
## git
User git may run the following commands on host:
    (root) NOPASSWD: /usr/bin/git
";

        apply_sudo_status(&mut users, listing);

        let find = |name: &str| users.iter().find(|user| user.name == name).unwrap();
        assert_eq!(find("debian").sudo_allowed, Some(true));
        assert!(!find("debian").sudo_nopasswd);
        assert_eq!(find("web").sudo_allowed, Some(false));
        assert_eq!(find("git").sudo_allowed, Some(true));
        assert!(find("git").sudo_nopasswd);
        assert!(find("git").sudo_detail.is_some());
    }

    #[test]
    fn leaves_unknown_when_listing_is_missing() {
        let mut users = parse_users(PASSWD, GROUP);

        apply_sudo_status(&mut users, "## debian\nerro inesperado\n");

        let debian = users.iter().find(|user| user.name == "debian").unwrap();
        assert_eq!(debian.sudo_allowed, None);
    }

    #[test]
    fn validates_unix_usernames() {
        for valid in ["debian", "web", "git", "_svc", "user-1"] {
            assert!(is_valid_username(valid), "{valid} should be valid");
        }
        for invalid in ["", "Root", "1user", "a b", "it's", "user--x", "a;b"] {
            assert!(!is_valid_username(invalid), "{invalid} should be invalid");
        }
        assert!(!is_valid_username(&"x".repeat(33)));
    }
}
