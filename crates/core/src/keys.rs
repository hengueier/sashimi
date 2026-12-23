//! Local SSH key management: listing, generating and reading keys in `~/.ssh`.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// A key pair present in the user's `~/.ssh` directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalSshKey {
    pub name: String,
    pub private_path: String,
    pub public_path: String,
    pub public_key: String,
    pub fingerprint: String,
    pub comment: String,
}

/// Validates and normalizes an OpenSSH public key line.
pub fn normalize_public_key(public_key: &str) -> Result<String> {
    let parsed = russh::keys::PublicKey::from_openssh(public_key.trim())
        .map_err(|err| CoreError::Validation(format!("chave pública inválida: {err}")))?;
    parsed
        .to_openssh()
        .map_err(|err| CoreError::Validation(format!("falha ao normalizar chave pública: {err}")))
}

/// Lists `*.pub` keys that have a matching private key, sorted by name.
pub fn list_keys(ssh_dir: &Path) -> Result<Vec<LocalSshKey>> {
    let entries = match std::fs::read_dir(ssh_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };

    let mut keys = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("pub") {
            continue;
        }
        let private_path = path.with_extension("");
        if !private_path.exists() {
            continue;
        }
        if let Ok(key) = read_key(&private_path) {
            keys.push(key);
        }
    }

    keys.sort_by_key(|key| key.name.to_lowercase());
    Ok(keys)
}

/// Reads a key pair given its private key path.
pub fn read_key(private_path: &Path) -> Result<LocalSshKey> {
    let name = private_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CoreError::Validation("caminho de chave inválido".into()))?
        .to_string();

    let public_path = public_path(private_path);
    let public_key = std::fs::read_to_string(&public_path)?;
    let parsed = russh::keys::PublicKey::from_openssh(public_key.trim())
        .map_err(|err| CoreError::Validation(format!("chave pública inválida: {err}")))?;

    Ok(LocalSshKey {
        name,
        private_path: private_path.display().to_string(),
        public_path: public_path.display().to_string(),
        public_key: parsed.to_openssh().map_err(|err| {
            CoreError::Validation(format!("falha ao normalizar chave pública: {err}"))
        })?,
        fingerprint: parsed
            .fingerprint(russh::keys::ssh_key::HashAlg::Sha256)
            .to_string(),
        comment: parsed.comment().to_string(),
    })
}

/// Generates a new ed25519 key pair with `ssh-keygen` (no passphrase).
pub fn generate_key(ssh_dir: &Path, name: &str, comment: &str) -> Result<LocalSshKey> {
    if !is_valid_key_name(name) {
        return Err(CoreError::Validation(
            "nome deve casar [A-Za-z0-9._-] e não começar com '.'".into(),
        ));
    }

    std::fs::create_dir_all(ssh_dir)?;
    let private_path = ssh_dir.join(name);
    let public_path = public_path(&private_path);
    if private_path.exists() || public_path.exists() {
        return Err(CoreError::Validation(format!(
            "já existe uma chave chamada {name}"
        )));
    }

    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", comment])
        .arg("-f")
        .arg(&private_path)
        .status()?;

    if !status.success() {
        let _ = std::fs::remove_file(&private_path);
        let _ = std::fs::remove_file(&public_path);
        return Err(CoreError::Command(format!("ssh-keygen falhou ({status})")));
    }

    read_key(&private_path)
}

/// Deletes a key pair (private and public files) from `~/.ssh`.
pub fn delete_key(ssh_dir: &Path, name: &str) -> Result<()> {
    if !is_valid_key_name(name) {
        return Err(CoreError::Validation(
            "nome deve casar [A-Za-z0-9._-] e não começar com '.'".into(),
        ));
    }

    let private_path = ssh_dir.join(name);
    let public_path = public_path(&private_path);
    let mut removed = false;

    for path in [&private_path, &public_path] {
        match std::fs::remove_file(path) {
            Ok(()) => removed = true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }

    if removed {
        Ok(())
    } else {
        Err(CoreError::NotFound(name.to_string()))
    }
}

fn public_path(private_path: &Path) -> PathBuf {
    let mut path = private_path.as_os_str().to_os_string();
    path.push(".pub");
    PathBuf::from(path)
}

/// Rules for key file names inside `~/.ssh`.
pub fn is_valid_key_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn generates_lists_and_reads_keys() {
        let dir = std::env::temp_dir().join(format!("sashimi-keys-{}", Uuid::new_v4()));

        let created = generate_key(&dir, "id_test", "sashimi@test").unwrap();
        assert_eq!(created.name, "id_test");
        assert!(created.fingerprint.starts_with("SHA256:"));
        assert_eq!(created.comment, "sashimi@test");

        let keys = list_keys(&dir).unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0], created);

        assert!(matches!(
            generate_key(&dir, "id_test", ""),
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            generate_key(&dir, "../evil", ""),
            Err(CoreError::Validation(_))
        ));

        delete_key(&dir, "id_test").unwrap();
        assert_eq!(list_keys(&dir).unwrap(), Vec::new());
        assert!(matches!(
            delete_key(&dir, "id_test"),
            Err(CoreError::NotFound(_))
        ));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_directory_lists_empty() {
        let dir = std::env::temp_dir().join(format!("sashimi-missing-{}", Uuid::new_v4()));
        assert_eq!(list_keys(&dir).unwrap(), Vec::new());
    }
}
