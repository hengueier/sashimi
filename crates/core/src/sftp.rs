//! SFTP file browsing over an authenticated SSH session.

use russh::client;
use russh_sftp::{client::SftpSession, protocol::FileType, protocol::OpenFlags};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{
    error::{CoreError, Result},
    ssh::{authenticate, connect, HostKeyHandler, SshAuth, SshTarget},
};

/// Files larger than this are not opened in the built-in editor.
const MAX_READ_BYTES: u64 = 512 * 1024;

/// One entry of a remote directory listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFile {
    pub name: String,
    pub path: String,
    /// `dir`, `file`, `symlink` or `other`.
    pub kind: String,
    pub size: u64,
}

/// A resolved directory listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteDir {
    pub path: String,
    pub entries: Vec<RemoteFile>,
}

/// Lists a remote directory (`~` resolves to the login user's home).
pub async fn list_dir(target: &SshTarget<'_>, auth: &SshAuth, path: &str) -> Result<RemoteDir> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let entries = sftp
        .read_dir(resolved.clone())
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;

    let mut files: Vec<RemoteFile> = entries
        .map(|entry| RemoteFile {
            name: entry.file_name().to_string(),
            path: entry.path().to_string(),
            kind: match entry.file_type() {
                FileType::Dir => "dir",
                FileType::File => "file",
                FileType::Symlink => "symlink",
                FileType::Other => "other",
            }
            .to_string(),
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

/// Reads a remote text file for editing.
pub async fn read_file(target: &SshTarget<'_>, auth: &SshAuth, path: &str) -> Result<String> {
    let (sftp, _session) = open(target, auth).await?;
    let resolved = resolve_path(&sftp, path).await?;
    let metadata = sftp
        .metadata(&resolved)
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    if metadata.len() > MAX_READ_BYTES {
        return Err(CoreError::Validation(format!(
            "arquivo maior que {} KB; abra com outro cliente",
            MAX_READ_BYTES / 1024
        )));
    }

    let mut file = sftp
        .open(resolved)
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    let mut content = String::new();
    file.read_to_string(&mut content)
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    Ok(content)
}

/// Overwrites a remote text file (creating it if needed).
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
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    file.write_all(content.as_bytes())
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    file.flush()
        .await
        .map_err(|err| CoreError::Sftp(err.to_string()))?;
    Ok(())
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
        .map_err(|err| CoreError::Sftp(err.to_string()))?;

    // The session handle must stay alive while the SFTP channel is in use.
    Ok((sftp, session))
}

async fn resolve_path(sftp: &SftpSession, path: &str) -> Result<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.starts_with('~') {
        let home = sftp
            .canonicalize(".")
            .await
            .map_err(|err| CoreError::Sftp(err.to_string()))?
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
}
