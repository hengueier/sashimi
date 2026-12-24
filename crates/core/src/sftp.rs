use std::path::Path;

use russh::client;
use russh_sftp::{client::SftpSession, protocol::FileType, protocol::OpenFlags};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{
    error::{CoreError, Result},
    ssh::{authenticate, connect, HostKeyHandler, SshAuth, SshTarget},
};

const MAX_READ_BYTES: u64 = 512 * 1024;
const TRANSFER_CHUNK_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFile {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteDir {
    pub path: String,
    pub entries: Vec<RemoteFile>,
}

pub async fn list_dir(target: &SshTarget<'_>, auth: &SshAuth, path: &str) -> Result<RemoteDir> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let entries = sftp.read_dir(resolved.clone()).await.map_err(sftp_error)?;

    let mut files: Vec<RemoteFile> = entries
        .map(|entry| RemoteFile {
            name: entry.file_name().to_string(),
            path: entry.path().to_string(),
            kind: file_kind(entry.file_type()).to_string(),
            size: entry.metadata().len(),
        })
        .collect();

    files.sort_by(|a, b| {
        (a.kind != "dir", a.name.to_lowercase()).cmp(&(b.kind != "dir", b.name.to_lowercase()))
    });

    Ok(RemoteDir {
        path: resolved,
        entries: files,
    })
}

pub async fn read_file(target: &SshTarget<'_>, auth: &SshAuth, path: &str) -> Result<String> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let metadata = sftp.metadata(&resolved).await.map_err(sftp_error)?;
    if metadata.len() > MAX_READ_BYTES {
        return Err(CoreError::Validation(format!(
            "arquivo maior que {} KB; abra com outro cliente",
            MAX_READ_BYTES / 1024
        )));
    }

    let mut file = sftp.open(resolved).await.map_err(sftp_error)?;
    let mut content = String::new();
    file.read_to_string(&mut content)
        .await
        .map_err(sftp_error)?;
    Ok(content)
}

pub async fn write_file(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    path: &str,
    content: &str,
) -> Result<()> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let mut file = sftp
        .open_with_flags(
            resolved,
            OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
        )
        .await
        .map_err(sftp_error)?;
    file.write_all(content.as_bytes())
        .await
        .map_err(sftp_error)?;
    file.flush().await.map_err(sftp_error)?;
    file.close().await.map_err(CoreError::Io)?;
    Ok(())
}

pub async fn create_file(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    parent: &str,
    name: &str,
) -> Result<String> {
    validate_entry_name(name)?;
    let (sftp, _session) = open(target, auth).await?;
    let resolved_parent = resolve_path(&sftp, parent).await?;
    let path = join_remote(&resolved_parent, name);
    let file = sftp
        .open_with_flags(
            &path,
            OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE,
        )
        .await
        .map_err(sftp_error)?;
    file.close().await.map_err(CoreError::Io)?;
    Ok(path)
}

pub async fn create_dir(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    parent: &str,
    name: &str,
) -> Result<String> {
    validate_entry_name(name)?;
    let (sftp, _session) = open(target, auth).await?;
    let resolved_parent = resolve_path(&sftp, parent).await?;
    let path = join_remote(&resolved_parent, name);
    if sftp.try_exists(&path).await.map_err(sftp_error)? {
        return Err(CoreError::Validation(format!("já existe: {name}")));
    }
    sftp.create_dir(&path).await.map_err(sftp_error)?;
    Ok(path)
}

pub async fn rename_path(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    path: &str,
    new_name: &str,
) -> Result<String> {
    validate_entry_name(new_name)?;
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let (parent, current_name) = split_parent(&resolved)?;
    if current_name == new_name {
        return Ok(resolved);
    }
    let destination = join_remote(parent, new_name);
    if sftp.try_exists(&destination).await.map_err(sftp_error)? {
        return Err(CoreError::Validation(format!(
            "destino já existe: {new_name}"
        )));
    }
    sftp.rename(&resolved, &destination)
        .await
        .map_err(sftp_error)?;
    Ok(destination)
}

pub async fn delete_path(target: &SshTarget<'_>, auth: &SshAuth, path: &str) -> Result<()> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    ensure_deletable(&resolved)?;
    let metadata = sftp.symlink_metadata(&resolved).await.map_err(sftp_error)?;
    if metadata.file_type().is_dir() {
        Box::pin(remove_dir_recursive(&sftp, &resolved)).await
    } else {
        sftp.remove_file(&resolved).await.map_err(sftp_error)
    }
}

pub async fn upload_file<F>(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    remote_dir: &str,
    local_path: &Path,
    mut report: F,
) -> Result<String>
where
    F: FnMut(u64, u64) + Send,
{
    let metadata = tokio::fs::metadata(local_path).await?;
    if !metadata.is_file() {
        return Err(CoreError::Validation("arquivo local inválido".into()));
    }
    let name = local_path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::Validation("nome de arquivo local inválido".into()))?;
    validate_entry_name(name)?;

    let total = metadata.len();
    let (sftp, _session) = open(target, auth).await?;
    let resolved_dir = resolve_path(&sftp, remote_dir).await?;
    let remote_path = join_remote(&resolved_dir, name);
    let mut local_file = tokio::fs::File::open(local_path).await?;
    let mut remote_file = sftp
        .open_with_flags(
            &remote_path,
            OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
        )
        .await
        .map_err(sftp_error)?;

    report(0, total);
    let mut buffer = vec![0u8; TRANSFER_CHUNK_SIZE];
    let mut transferred = 0_u64;
    loop {
        let read = local_file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        remote_file
            .write_all(&buffer[..read])
            .await
            .map_err(CoreError::Io)?;
        transferred += read as u64;
        report(transferred, total);
    }
    remote_file.flush().await.map_err(CoreError::Io)?;
    remote_file.close().await.map_err(CoreError::Io)?;
    report(transferred, total);
    Ok(remote_path)
}

pub async fn download_file<F>(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    remote_path: &str,
    local_path: &Path,
    mut report: F,
) -> Result<u64>
where
    F: FnMut(u64, u64) + Send,
{
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, remote_path).await?;
    let metadata = sftp.symlink_metadata(&resolved).await.map_err(sftp_error)?;
    if metadata.file_type().is_dir() {
        return Err(CoreError::Validation(
            "não é possível baixar um diretório".into(),
        ));
    }

    let total = metadata.len();
    let mut remote_file = sftp.open(&resolved).await.map_err(sftp_error)?;
    let mut local_file = tokio::fs::File::create(local_path).await?;
    report(0, total);

    let copy_result: Result<u64> = async {
        let mut buffer = vec![0u8; TRANSFER_CHUNK_SIZE];
        let mut transferred = 0_u64;
        loop {
            let read = remote_file.read(&mut buffer).await.map_err(CoreError::Io)?;
            if read == 0 {
                break;
            }
            local_file.write_all(&buffer[..read]).await?;
            transferred += read as u64;
            report(transferred, total);
        }
        local_file.flush().await?;
        Ok(transferred)
    }
    .await;

    match copy_result {
        Ok(transferred) => {
            drop(local_file);
            let _ = remote_file.close().await;
            report(transferred, total);
            Ok(transferred)
        }
        Err(error) => {
            drop(local_file);
            let _ = tokio::fs::remove_file(local_path).await;
            Err(error)
        }
    }
}

async fn remove_dir_recursive(sftp: &SftpSession, path: &str) -> Result<()> {
    let entries: Vec<_> = sftp.read_dir(path).await.map_err(sftp_error)?.collect();
    for entry in entries {
        let child_path = entry.path().to_string();
        if entry.file_type().is_dir() {
            Box::pin(remove_dir_recursive(sftp, &child_path)).await?;
        } else {
            sftp.remove_file(&child_path).await.map_err(sftp_error)?;
        }
    }
    sftp.remove_dir(path).await.map_err(sftp_error)
}

fn validate_entry_name(name: &str) -> Result<()> {
    if name.trim().is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\0')
    {
        return Err(CoreError::Validation("nome inválido".into()));
    }
    Ok(())
}

fn ensure_deletable(path: &str) -> Result<()> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.split('/').any(|part| part == "..")
    {
        return Err(CoreError::Validation("caminho protegido".into()));
    }
    Ok(())
}

fn split_parent(path: &str) -> Result<(&str, &str)> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err(CoreError::Validation(
            "não é possível renomear este caminho".into(),
        ));
    }
    match trimmed.rsplit_once('/') {
        Some(("", name)) => Ok(("/", name)),
        Some((parent, name)) => Ok((parent, name)),
        None => Ok(("", trimmed)),
    }
}

fn join_remote(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        return name.to_string();
    }
    if parent == "/" {
        return format!("/{name}");
    }
    format!("{}/{}", parent.trim_end_matches('/'), name)
}

fn file_kind(kind: FileType) -> &'static str {
    match kind {
        FileType::Dir => "dir",
        FileType::File => "file",
        FileType::Symlink => "symlink",
        FileType::Other => "other",
    }
}

async fn open(
    target: &SshTarget<'_>,
    auth: &SshAuth,
) -> Result<(SftpSession, client::Handle<HostKeyHandler>)> {
    let (mut session, _) = connect(target, None).await?;
    authenticate(&mut session, target, auth).await?;

    let channel = session
        .channel_open_session()
        .await
        .map_err(|err| CoreError::Ssh(err.to_string()))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|err| CoreError::Ssh(err.to_string()))?;

    let sftp = SftpSession::new(channel.into_stream())
        .await
        .map_err(sftp_error)?;

    Ok((sftp, session))
}

async fn resolve_path(sftp: &SftpSession, path: &str) -> Result<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.starts_with('~') {
        let home = sftp
            .canonicalize(".")
            .await
            .map_err(sftp_error)?
            .to_string();
        return Ok(resolve_with_home(&home, trimmed));
    }
    Ok(trimmed.to_string())
}

fn resolve_with_home(home: &str, path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "~" {
        return home.to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return format!("{}/{}", home.trim_end_matches('/'), rest);
    }
    trimmed.to_string()
}

fn sftp_error(error: impl std::fmt::Display) -> CoreError {
    CoreError::Sftp(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_home_relative_paths() {
        assert_eq!(resolve_with_home("/home/debian", "~"), "/home/debian");
        assert_eq!(resolve_with_home("/home/debian/", "~"), "/home/debian/");
        assert_eq!(
            resolve_with_home("/home/debian", "~/logs/app.log"),
            "/home/debian/logs/app.log"
        );
        assert_eq!(resolve_with_home("/home/debian", "/etc/ssh"), "/etc/ssh");
        assert_eq!(resolve_with_home("/home/debian", "rel/path"), "rel/path");
    }

    #[test]
    fn validates_entry_names() {
        assert!(validate_entry_name("app.conf").is_ok());
        assert!(validate_entry_name("backup 2026").is_ok());
        assert!(validate_entry_name("").is_err());
        assert!(validate_entry_name("   ").is_err());
        assert!(validate_entry_name(".").is_err());
        assert!(validate_entry_name("..").is_err());
        assert!(validate_entry_name("a/b").is_err());
        assert!(validate_entry_name("a\0b").is_err());
    }

    #[test]
    fn joins_remote_paths() {
        assert_eq!(join_remote("/home/debian", "logs"), "/home/debian/logs");
        assert_eq!(join_remote("/", "etc"), "/etc");
        assert_eq!(join_remote("/home/debian/", "logs"), "/home/debian/logs");
        assert_eq!(join_remote("", "logs"), "logs");
    }

    #[test]
    fn splits_parent_paths() {
        assert_eq!(
            split_parent("/home/debian/app.conf").unwrap(),
            ("/home/debian", "app.conf")
        );
        assert_eq!(split_parent("/etc").unwrap(), ("/", "etc"));
        assert_eq!(split_parent("app.conf").unwrap(), ("", "app.conf"));
        assert!(split_parent("/").is_err());
        assert!(split_parent("..").is_err());
    }

    #[test]
    fn protects_root_and_parent_paths_from_deletion() {
        assert!(ensure_deletable("/etc/app.conf").is_ok());
        assert!(ensure_deletable("/").is_err());
        assert!(ensure_deletable("//").is_err());
        assert!(ensure_deletable(".").is_err());
        assert!(ensure_deletable("..").is_err());
        assert!(ensure_deletable("/home/../etc").is_err());
    }
}
