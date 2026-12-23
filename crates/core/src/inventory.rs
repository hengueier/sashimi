use std::{
    path::Path,
    str::FromStr,
    sync::{Mutex, MutexGuard},
};

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{CoreError, Result};

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_host_identity.sql")),
    (
        3,
        include_str!("../migrations/0003_host_identity_files.sql"),
    ),
    (4, include_str!("../migrations/0004_audit_events.sql")),
    (5, include_str!("../migrations/0005_snippets.sql")),
];

const HOST_COLUMNS: &str = "id, label, hostname, port, username, auth_method, key_id, tags, \
                           notes, host_key_fingerprint, last_seen_at, created_at, updated_at, \
                           identity_files";

/// How the SSH connection to a host authenticates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthMethod {
    #[default]
    Key,
    Password,
}

impl AuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            AuthMethod::Key => "key",
            AuthMethod::Password => "password",
        }
    }
}

impl FromStr for AuthMethod {
    type Err = CoreError;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "key" => Ok(Self::Key),
            "password" => Ok(Self::Password),
            other => Err(CoreError::Validation(format!(
                "unknown auth method: {other}"
            ))),
        }
    }
}

/// A machine registered in the inventory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Host {
    pub id: String,
    pub label: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_id: Option<String>,
    pub identity_files: Vec<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub host_key_fingerprint: Option<String>,
    pub last_seen_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Data accepted when creating or updating a host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostInput {
    pub label: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_id: Option<String>,
    pub identity_files: Vec<String>,
    pub tags: Vec<String>,
    pub notes: String,
}

impl Default for HostInput {
    fn default() -> Self {
        Self {
            label: String::new(),
            hostname: String::new(),
            port: 22,
            username: String::new(),
            auth_method: AuthMethod::default(),
            key_id: None,
            identity_files: Vec::new(),
            tags: Vec::new(),
            notes: String::new(),
        }
    }
}

/// An entry in the local audit trail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub id: String,
    pub action: String,
    pub target: String,
    pub detail: Option<String>,
    pub created_at: String,
}

/// A saved command snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    pub command: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Data accepted when creating or updating a snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetInput {
    pub name: String,
    pub command: String,
}

/// SQLite-backed host inventory.
pub struct Inventory {
    conn: Mutex<Connection>,
}

impl Inventory {
    /// Opens (creating if needed) the inventory database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        Self::from_connection(Connection::open(path)?)
    }

    /// Opens an ephemeral inventory, useful for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        migrate(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(Into::into)
    }

    pub fn list_hosts(&self) -> Result<Vec<Host>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(&format!(
            "SELECT {HOST_COLUMNS} FROM hosts ORDER BY label COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([], row_to_host)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }

    pub fn get_host(&self, id: &str) -> Result<Host> {
        let conn = self.lock()?;
        self.get(&conn, id)
    }

    pub fn create_host(&self, input: HostInput) -> Result<Host> {
        let input = normalized(input);
        validate(&input)?;
        let id = Uuid::new_v4().to_string();
        let tags = serde_json::to_string(&input.tags)?;
        let identity_files = serde_json::to_string(&input.identity_files)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO hosts (id, label, hostname, port, username, auth_method, key_id, tags, notes, identity_files) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                &id,
                input.label,
                input.hostname,
                input.port,
                input.username,
                input.auth_method.as_str(),
                input.key_id,
                tags,
                input.notes,
                identity_files,
            ],
        )?;
        self.get(&conn, &id)
    }

    pub fn update_host(&self, id: &str, input: HostInput) -> Result<Host> {
        let input = normalized(input);
        validate(&input)?;
        let tags = serde_json::to_string(&input.tags)?;
        let identity_files = serde_json::to_string(&input.identity_files)?;
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE hosts SET label = ?1, hostname = ?2, port = ?3, username = ?4, \
             auth_method = ?5, key_id = ?6, tags = ?7, notes = ?8, identity_files = ?9, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?10",
            params![
                input.label,
                input.hostname,
                input.port,
                input.username,
                input.auth_method.as_str(),
                input.key_id,
                tags,
                input.notes,
                identity_files,
                id,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound(id.to_string()));
        }
        self.get(&conn, id)
    }

    pub fn delete_host(&self, id: &str) -> Result<()> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM hosts WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(CoreError::NotFound(id.to_string()));
        }
        Ok(())
    }

    /// Deletes several hosts at once. Returns how many rows were removed;
    /// unknown ids are ignored.
    pub fn delete_hosts(&self, ids: &[String]) -> Result<usize> {
        if ids.is_empty() {
            return Ok(0);
        }
        let conn = self.lock()?;
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!("DELETE FROM hosts WHERE id IN ({placeholders})");
        let changed = conn.execute(&sql, rusqlite::params_from_iter(ids))?;
        Ok(changed)
    }

    /// Pins the host key on first contact and records the last successful connection.
    pub fn record_connection(&self, id: &str, host_key_fingerprint: &str) -> Result<()> {
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE hosts SET host_key_fingerprint = COALESCE(host_key_fingerprint, ?1), \
             last_seen_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![host_key_fingerprint, id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound(id.to_string()));
        }
        Ok(())
    }

    /// Appends an entry to the local audit trail.
    pub fn record_audit_event(
        &self,
        action: &str,
        target: &str,
        detail: Option<&str>,
    ) -> Result<AuditEvent> {
        let id = Uuid::new_v4().to_string();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO audit_events (id, action, target, detail) VALUES (?1, ?2, ?3, ?4)",
            params![&id, action, target, detail],
        )?;
        conn.query_row(
            "SELECT id, action, target, detail, created_at FROM audit_events WHERE id = ?1",
            [&id],
            |row| {
                Ok(AuditEvent {
                    id: row.get("id")?,
                    action: row.get("action")?,
                    target: row.get("target")?,
                    detail: row.get("detail")?,
                    created_at: row.get("created_at")?,
                })
            },
        )
        .map_err(Into::into)
    }

    /// Returns the most recent audit events, newest first.
    pub fn list_audit_events(&self, limit: u32) -> Result<Vec<AuditEvent>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, action, target, detail, created_at FROM audit_events \
             ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |row| {
            Ok(AuditEvent {
                id: row.get("id")?,
                action: row.get("action")?,
                target: row.get("target")?,
                detail: row.get("detail")?,
                created_at: row.get("created_at")?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }

    pub fn list_snippets(&self) -> Result<Vec<Snippet>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, command, created_at, updated_at FROM snippets \
             ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], row_to_snippet)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }

    pub fn create_snippet(&self, input: SnippetInput) -> Result<Snippet> {
        let input = normalized_snippet(input)?;
        let id = Uuid::new_v4().to_string();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO snippets (id, name, command) VALUES (?1, ?2, ?3)",
            params![&id, input.name, input.command],
        )?;
        get_snippet(&conn, &id)
    }

    pub fn update_snippet(&self, id: &str, input: SnippetInput) -> Result<Snippet> {
        let input = normalized_snippet(input)?;
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE snippets SET name = ?1, command = ?2, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3",
            params![input.name, input.command, id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound(id.to_string()));
        }
        get_snippet(&conn, id)
    }

    pub fn delete_snippet(&self, id: &str) -> Result<()> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM snippets WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(CoreError::NotFound(id.to_string()));
        }
        Ok(())
    }

    fn get(&self, conn: &Connection, id: &str) -> Result<Host> {
        conn.query_row(
            &format!("SELECT {HOST_COLUMNS} FROM hosts WHERE id = ?1"),
            [id],
            row_to_host,
        )
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound(id.to_string()),
            other => CoreError::Database(other),
        })
    }
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (target, sql) in MIGRATIONS {
        if *target > version {
            conn.execute_batch(sql)?;
            conn.pragma_update(None, "user_version", *target)?;
        }
    }
    Ok(())
}

fn normalized(mut input: HostInput) -> HostInput {
    input.label = input.label.trim().to_string();
    input.hostname = input.hostname.trim().to_string();
    input.username = input.username.trim().to_string();
    input.notes = input.notes.trim().to_string();
    input.key_id = input.key_id.filter(|key| !key.trim().is_empty());
    input.identity_files = normalize_paths(input.identity_files);
    input.tags = input
        .tags
        .into_iter()
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .collect();
    input
}

fn normalize_paths(paths: Vec<String>) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();
    for path in paths {
        let path = path.trim().to_string();
        if !path.is_empty() && !normalized.contains(&path) {
            normalized.push(path);
        }
    }
    normalized
}

fn normalized_snippet(mut input: SnippetInput) -> Result<SnippetInput> {
    input.name = input.name.trim().to_string();
    input.command = input.command.trim().to_string();
    if input.name.is_empty() {
        return Err(CoreError::Validation("name is required".into()));
    }
    if input.command.is_empty() {
        return Err(CoreError::Validation("command is required".into()));
    }
    Ok(input)
}

fn get_snippet(conn: &Connection, id: &str) -> Result<Snippet> {
    conn.query_row(
        "SELECT id, name, command, created_at, updated_at FROM snippets WHERE id = ?1",
        [id],
        row_to_snippet,
    )
    .map_err(|err| match err {
        rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound(id.to_string()),
        other => CoreError::Database(other),
    })
}

fn row_to_snippet(row: &Row<'_>) -> rusqlite::Result<Snippet> {
    Ok(Snippet {
        id: row.get("id")?,
        name: row.get("name")?,
        command: row.get("command")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn validate(input: &HostInput) -> Result<()> {
    if input.label.is_empty() {
        return Err(CoreError::Validation("label is required".into()));
    }
    if input.hostname.is_empty() {
        return Err(CoreError::Validation("hostname is required".into()));
    }
    if input.username.is_empty() {
        return Err(CoreError::Validation("username is required".into()));
    }
    if input.port == 0 {
        return Err(CoreError::Validation(
            "port must be between 1 and 65535".into(),
        ));
    }
    Ok(())
}

fn row_to_host(row: &Row<'_>) -> rusqlite::Result<Host> {
    let port_raw: i64 = row.get("port")?;
    let port = u16::try_from(port_raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Integer, Box::new(err))
    })?;

    let auth_raw: String = row.get("auth_method")?;
    let auth_method = AuthMethod::from_str(&auth_raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(err))
    })?;

    let tags_raw: String = row.get("tags")?;
    let tags: Vec<String> = serde_json::from_str(&tags_raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(err))
    })?;

    let identity_files_raw: String = row.get("identity_files")?;
    let identity_files: Vec<String> = serde_json::from_str(&identity_files_raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(13, rusqlite::types::Type::Text, Box::new(err))
    })?;

    Ok(Host {
        id: row.get("id")?,
        label: row.get("label")?,
        hostname: row.get("hostname")?,
        port,
        username: row.get("username")?,
        auth_method,
        key_id: row.get("key_id")?,
        identity_files,
        tags,
        notes: row.get("notes")?,
        host_key_fingerprint: row.get("host_key_fingerprint")?,
        last_seen_at: row.get("last_seen_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> HostInput {
        HostInput {
            label: "  web-01 ".into(),
            hostname: " 10.0.0.10 ".into(),
            username: "admin".into(),
            identity_files: vec![
                " ~/.ssh/id_ed25519 ".into(),
                "~/.ssh/id_ed25519".into(),
                "".into(),
                "~/.ssh/backup".into(),
            ],
            tags: vec![" web ".into(), "".into(), "prod".into()],
            notes: " máquina de produção ".into(),
            ..HostInput::default()
        }
    }

    #[test]
    fn creates_and_lists_hosts() {
        let inventory = Inventory::open_in_memory().unwrap();
        let host = inventory.create_host(sample()).unwrap();

        assert_eq!(host.label, "web-01");
        assert_eq!(host.hostname, "10.0.0.10");
        assert_eq!(host.port, 22);
        assert_eq!(host.tags, vec!["web", "prod"]);
        assert_eq!(host.notes, "máquina de produção");
        assert_eq!(
            host.identity_files,
            vec!["~/.ssh/id_ed25519", "~/.ssh/backup"]
        );
        assert_eq!(host.auth_method, AuthMethod::Key);
        assert!(!host.id.is_empty());

        let hosts = inventory.list_hosts().unwrap();
        assert_eq!(hosts, vec![host]);
    }

    #[test]
    fn gets_host_by_id() {
        let inventory = Inventory::open_in_memory().unwrap();
        let host = inventory.create_host(sample()).unwrap();

        assert_eq!(inventory.get_host(&host.id).unwrap(), host);
    }

    #[test]
    fn updates_host() {
        let inventory = Inventory::open_in_memory().unwrap();
        let host = inventory.create_host(sample()).unwrap();

        let updated = inventory
            .update_host(
                &host.id,
                HostInput {
                    label: "db-01".into(),
                    hostname: "10.0.0.20".into(),
                    port: 2222,
                    username: "postgres".into(),
                    auth_method: AuthMethod::Password,
                    tags: vec!["db".into()],
                    ..HostInput::default()
                },
            )
            .unwrap();

        assert_eq!(updated.id, host.id);
        assert_eq!(updated.label, "db-01");
        assert_eq!(updated.port, 2222);
        assert_eq!(updated.auth_method, AuthMethod::Password);
        assert_eq!(updated.tags, vec!["db"]);
        assert_eq!(updated.created_at, host.created_at);
    }

    #[test]
    fn deletes_host() {
        let inventory = Inventory::open_in_memory().unwrap();
        let host = inventory.create_host(sample()).unwrap();

        inventory.delete_host(&host.id).unwrap();

        assert!(inventory.list_hosts().unwrap().is_empty());
        assert!(matches!(
            inventory.get_host(&host.id),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            inventory.delete_host(&host.id),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn rejects_invalid_input() {
        let inventory = Inventory::open_in_memory().unwrap();

        for invalid in [
            HostInput {
                label: " ".into(),
                ..sample()
            },
            HostInput {
                hostname: "".into(),
                ..sample()
            },
            HostInput {
                username: "".into(),
                ..sample()
            },
            HostInput {
                port: 0,
                ..sample()
            },
        ] {
            assert!(matches!(
                inventory.create_host(invalid),
                Err(CoreError::Validation(_))
            ));
        }
    }

    #[test]
    fn deletes_hosts_in_batch() {
        let inventory = Inventory::open_in_memory().unwrap();
        let a = inventory.create_host(sample()).unwrap();
        let b = inventory
            .create_host(HostInput {
                label: "db-01".into(),
                hostname: "10.0.0.11".into(),
                ..sample()
            })
            .unwrap();
        let c = inventory
            .create_host(HostInput {
                label: "cache-01".into(),
                hostname: "10.0.0.12".into(),
                ..sample()
            })
            .unwrap();

        let deleted = inventory
            .delete_hosts(&[a.id.clone(), c.id.clone(), "missing".into()])
            .unwrap();

        assert_eq!(deleted, 2);
        let remaining = inventory.list_hosts().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, b.id);
        assert_eq!(inventory.delete_hosts(&[]).unwrap(), 0);
    }

    #[test]
    fn records_connection_and_pins_first_fingerprint() {
        let inventory = Inventory::open_in_memory().unwrap();
        let host = inventory.create_host(sample()).unwrap();
        assert!(host.host_key_fingerprint.is_none());

        inventory.record_connection(&host.id, "SHA256:aaa").unwrap();
        let pinned = inventory.get_host(&host.id).unwrap();
        assert_eq!(pinned.host_key_fingerprint.as_deref(), Some("SHA256:aaa"));
        assert!(pinned.last_seen_at.is_some());

        // A later fingerprint never overwrites the pinned one.
        inventory.record_connection(&host.id, "SHA256:bbb").unwrap();
        let still_pinned = inventory.get_host(&host.id).unwrap();
        assert_eq!(
            still_pinned.host_key_fingerprint.as_deref(),
            Some("SHA256:aaa")
        );

        assert!(matches!(
            inventory.record_connection("missing", "SHA256:ccc"),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn records_and_lists_audit_events() {
        let inventory = Inventory::open_in_memory().unwrap();

        let first = inventory
            .record_audit_event("grant-sudo", "web@10.0.0.1", Some("via gpasswd"))
            .unwrap();
        assert_eq!(first.action, "grant-sudo");
        assert_eq!(first.target, "web@10.0.0.1");
        assert_eq!(first.detail.as_deref(), Some("via gpasswd"));
        assert!(!first.created_at.is_empty());

        inventory
            .record_audit_event("revoke-sudo", "web@10.0.0.1", None)
            .unwrap();

        let events = inventory.list_audit_events(10).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].action, "revoke-sudo");
        assert_eq!(inventory.list_audit_events(1).unwrap().len(), 1);
    }

    #[test]
    fn manages_snippets() {
        let inventory = Inventory::open_in_memory().unwrap();

        let created = inventory
            .create_snippet(SnippetInput {
                name: " uptime ".into(),
                command: " uptime -p ".into(),
            })
            .unwrap();
        assert_eq!(created.name, "uptime");
        assert_eq!(created.command, "uptime -p");
        assert_eq!(inventory.list_snippets().unwrap(), vec![created.clone()]);

        let updated = inventory
            .update_snippet(
                &created.id,
                SnippetInput {
                    name: "disk".into(),
                    command: "df -h".into(),
                },
            )
            .unwrap();
        assert_eq!(updated.name, "disk");
        assert_eq!(updated.command, "df -h");

        inventory.delete_snippet(&created.id).unwrap();
        assert!(inventory.list_snippets().unwrap().is_empty());
        assert!(matches!(
            inventory.delete_snippet(&created.id),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            inventory.create_snippet(SnippetInput {
                name: " ".into(),
                command: "x".into()
            }),
            Err(CoreError::Validation(_))
        ));
    }

    #[test]
    fn persists_across_reopen() {
        let dir = std::env::temp_dir().join(format!("sashimi-test-{}", Uuid::new_v4()));
        let db_path = dir.join("inventory.db");

        {
            let inventory = Inventory::open(&db_path).unwrap();
            inventory.create_host(sample()).unwrap();
        }

        {
            let inventory = Inventory::open(&db_path).unwrap();
            assert_eq!(inventory.list_hosts().unwrap().len(), 1);
        }

        std::fs::remove_dir_all(dir).unwrap();
    }
}
