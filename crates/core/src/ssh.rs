//! SSH connectivity checks built on russh.
//!
//! Credentials are never logged: [`SshAuth`] has a redacted `Debug` and the
//! password variant is only forwarded to the SSH session.

use std::{
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use russh::{
    client,
    keys::{
        agent::client::AgentClient, ssh_key::HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate,
    },
    ChannelMsg, Disconnect,
};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use zeroize::Zeroizing;

use crate::error::{CoreError, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30);

/// A machine to connect to, plus the host key we already trust (if any).
#[derive(Debug, Clone, Copy)]
pub struct SshTarget<'a> {
    pub hostname: &'a str,
    pub port: u16,
    pub username: &'a str,
    pub known_host_fingerprint: Option<&'a str>,
}

/// Authentication material for a connection attempt.
#[derive(Clone, Default)]
pub enum SshAuth {
    /// Use the keys loaded in the running ssh-agent.
    #[default]
    Agent,
    /// Try each private key file in order (optionally passphrase protected),
    /// mirroring OpenSSH's additive `IdentityFile`.
    KeyFiles {
        paths: Vec<PathBuf>,
        passphrase: Option<String>,
    },
    /// Use password authentication.
    Password { password: Zeroizing<String> },
}

impl fmt::Debug for SshAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SshAuth::Agent => f.write_str("SshAuth::Agent"),
            SshAuth::KeyFiles { paths, passphrase } => f
                .debug_struct("SshAuth::KeyFiles")
                .field("paths", paths)
                .field("passphrase", &passphrase.as_ref().map(|_| "<redacted>"))
                .finish(),
            SshAuth::Password { .. } => f.write_str("SshAuth::Password(<redacted>)"),
        }
    }
}

/// Result of a successful connectivity check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionCheck {
    pub host_key_fingerprint: String,
    pub latency_ms: u64,
}

/// Which stream a remote command wrote to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandStream {
    Stdout,
    Stderr,
}

/// Final state of a remote command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub exit_code: Option<u32>,
    pub duration_ms: u64,
}

/// Opens an SSH session, authenticates and reports latency plus the server's
/// host key fingerprint. Host keys are trusted on first use and must match
/// `target.known_host_fingerprint` afterwards.
pub async fn check_connection(target: &SshTarget<'_>, auth: &SshAuth) -> Result<ConnectionCheck> {
    let started = Instant::now();
    let operation = async {
        let (mut session, host_key_fingerprint) = connect(target, Some(INACTIVITY_TIMEOUT)).await?;
        authenticate(&mut session, target, auth).await?;
        let _ = session
            .disconnect(Disconnect::ByApplication, "", "pt-BR")
            .await;

        Ok(ConnectionCheck {
            host_key_fingerprint,
            latency_ms: started.elapsed().as_millis() as u64,
        })
    };

    match tokio::time::timeout(CONNECT_TIMEOUT, operation).await {
        Ok(result) => result,
        Err(_) => Err(CoreError::Ssh(format!(
            "tempo esgotado ao conectar em {}",
            target.hostname
        ))),
    }
}

/// Streams the output of a remote command. Chunks are handed to `on_chunk` as
/// they arrive; `cancel` is checked between messages and aborts the channel.
/// When `stdin` is provided it is written to the command and the stream is
/// closed afterwards (used for `sudo -S`, so passwords never reach argv).
pub async fn exec_command_streaming<F>(
    target: &SshTarget<'_>,
    auth: &SshAuth,
    command: &str,
    stdin: Option<&[u8]>,
    cancel: &mut watch::Receiver<bool>,
    mut on_chunk: F,
) -> Result<CommandResult>
where
    F: FnMut(CommandStream, &[u8]),
{
    let started = Instant::now();
    let (mut session, _) = connect(target, None).await?;
    authenticate(&mut session, target, auth).await?;

    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|err| CoreError::Ssh(err.to_string()))?;
    channel
        .exec(true, command)
        .await
        .map_err(|err| CoreError::Ssh(err.to_string()))?;

    if let Some(stdin) = stdin {
        channel
            .data_bytes(stdin.to_vec())
            .await
            .map_err(|err| CoreError::Ssh(err.to_string()))?;
        channel
            .eof()
            .await
            .map_err(|err| CoreError::Ssh(err.to_string()))?;
    }

    let mut exit_code = None;
    loop {
        tokio::select! {
            message = channel.wait() => {
                let Some(message) = message else { break };
                match message {
                    ChannelMsg::Data { data } => on_chunk(CommandStream::Stdout, &data),
                    ChannelMsg::ExtendedData { data, ext: 1 } => {
                        on_chunk(CommandStream::Stderr, &data);
                    }
                    ChannelMsg::ExitStatus { exit_status } => exit_code = Some(exit_status),
                    _ => {}
                }
            }
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    let _ = session
                        .disconnect(Disconnect::ByApplication, "cancelada", "pt-BR")
                        .await;
                    return Err(CoreError::Ssh("execução cancelada".into()));
                }
            }
        }
    }

    let _ = session
        .disconnect(Disconnect::ByApplication, "", "pt-BR")
        .await;

    Ok(CommandResult {
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub(crate) async fn connect(
    target: &SshTarget<'_>,
    inactivity_timeout: Option<Duration>,
) -> Result<(client::Handle<HostKeyHandler>, String)> {
    let observed = Arc::new(Mutex::new(None::<String>));
    let handler = HostKeyHandler {
        known: target.known_host_fingerprint.map(str::to_string),
        observed: Arc::clone(&observed),
    };
    let mut config = client::Config::default();
    config.inactivity_timeout = inactivity_timeout;
    let config = Arc::new(config);

    match client::connect(config, (target.hostname, target.port), handler).await {
        Ok(session) => Ok((session, take_observed(&observed).unwrap_or_default())),
        Err(err) => {
            if let (Some(expected), Some(actual)) =
                (target.known_host_fingerprint, take_observed(&observed))
            {
                if expected != actual {
                    return Err(CoreError::HostKeyMismatch {
                        host: target.hostname.to_string(),
                        expected: expected.to_string(),
                        actual,
                    });
                }
            }
            Err(CoreError::Ssh(format!(
                "conexão com {} falhou: {err}",
                target.hostname
            )))
        }
    }
}

pub(crate) async fn authenticate(
    session: &mut client::Handle<HostKeyHandler>,
    target: &SshTarget<'_>,
    auth: &SshAuth,
) -> Result<()> {
    match auth {
        SshAuth::Agent => authenticate_agent(session, target).await,
        SshAuth::KeyFiles { paths, passphrase } => {
            let hash_alg = session
                .best_supported_rsa_hash()
                .await
                .map_err(|err| CoreError::Ssh(err.to_string()))?
                .flatten();
            let mut load_errors: Vec<String> = Vec::new();
            let mut attempted = false;

            for path in paths {
                let key = match russh::keys::load_secret_key(path, passphrase.as_deref()) {
                    Ok(key) => key,
                    Err(err) => {
                        load_errors
                            .push(format!("falha ao carregar chave {}: {err}", path.display()));
                        continue;
                    }
                };

                attempted = true;
                match session
                    .authenticate_publickey(
                        target.username,
                        PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                    )
                    .await
                {
                    Ok(result) if result.success() => return Ok(()),
                    Ok(_) => {}
                    Err(err) => load_errors.push(format!(
                        "falha na autenticação com {}: {err}",
                        path.display()
                    )),
                }
            }

            if attempted {
                Err(authentication_failed(target))
            } else {
                Err(CoreError::Ssh(load_errors.join("; ")))
            }
        }
        SshAuth::Password { password } => {
            let result = session
                .authenticate_password(target.username, password.as_str())
                .await
                .map_err(|err| CoreError::Ssh(format!("falha na autenticação: {err}")))?;
            if result.success() {
                Ok(())
            } else {
                Err(authentication_failed(target))
            }
        }
    }
}

async fn authenticate_agent(
    session: &mut client::Handle<HostKeyHandler>,
    target: &SshTarget<'_>,
) -> Result<()> {
    let mut agent = AgentClient::connect_env()
        .await
        .map_err(|err| CoreError::Ssh(format!("ssh-agent indisponível: {err}")))?;
    let identities = agent
        .request_identities()
        .await
        .map_err(|err| CoreError::Ssh(format!("falha ao consultar o ssh-agent: {err}")))?;

    if identities.is_empty() {
        return Err(CoreError::Ssh(
            "o ssh-agent não tem chaves carregadas".to_string(),
        ));
    }

    for identity in identities {
        let key = identity.public_key().into_owned();
        if let Ok(result) = session
            .authenticate_publickey_with(target.username, key, None, &mut agent)
            .await
        {
            if result.success() {
                return Ok(());
            }
        }
    }

    Err(authentication_failed(target))
}

fn authentication_failed(target: &SshTarget<'_>) -> CoreError {
    CoreError::AuthenticationFailed {
        user: target.username.to_string(),
        host: target.hostname.to_string(),
    }
}

fn take_observed(observed: &Mutex<Option<String>>) -> Option<String> {
    observed.lock().ok().and_then(|mut guard| guard.take())
}

fn fingerprint_of(key: &PublicKeyOrCertificate) -> String {
    match key {
        PublicKeyOrCertificate::PublicKey { key, .. } => {
            key.fingerprint(HashAlg::Sha256).to_string()
        }
        PublicKeyOrCertificate::Certificate(certificate) => certificate
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string(),
    }
}

pub(crate) struct HostKeyHandler {
    known: Option<String>,
    observed: Arc<Mutex<Option<String>>>,
}

impl client::Handler for HostKeyHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let fingerprint = fingerprint_of(server_public_key);
        if let Ok(mut guard) = self.observed.lock() {
            *guard = Some(fingerprint.clone());
        }
        Ok(self
            .known
            .as_deref()
            .is_none_or(|known| known == fingerprint))
    }
}
