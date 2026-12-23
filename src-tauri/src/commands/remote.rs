use cluster_buddy_core::{
    inventory::Host,
    ssh::{self, CommandStream},
};
use tauri::AppHandle;
use tokio::sync::watch;
use zeroize::Zeroizing;

use super::{
    ssh::{build_auth, build_target},
    CommandError,
};

/// Captured output of a remote command.
#[derive(Debug, Default)]
pub(crate) struct RemoteOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<u32>,
}

/// Runs a command on the host and collects its output.
pub(crate) async fn run(
    app: &AppHandle,
    host: &Host,
    command: &str,
    stdin: Option<&[u8]>,
) -> Result<RemoteOutput, CommandError> {
    let auth = build_auth(app, host)?;
    let target = build_target(host);
    // Keep the sender alive so `cancel.changed()` never resolves during the run.
    let (_cancel_tx, mut cancel) = watch::channel(false);
    let mut output = RemoteOutput::default();

    let result = ssh::exec_command_streaming(
        &target,
        &auth,
        command,
        stdin,
        &mut cancel,
        |stream, data| match stream {
            CommandStream::Stdout => output.stdout.push_str(&String::from_utf8_lossy(data)),
            CommandStream::Stderr => output.stderr.push_str(&String::from_utf8_lossy(data)),
        },
    )
    .await?;

    output.exit_code = result.exit_code;
    Ok(output)
}

/// Password line consumed by `sudo -S` (never placed in argv).
pub(crate) fn sudo_stdin(password: &str) -> Zeroizing<Vec<u8>> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(password.len() + 1));
    bytes.extend_from_slice(password.as_bytes());
    bytes.push(b'\n');
    bytes
}

/// Quotes a value for a POSIX shell single-quoted string.
pub(crate) fn shell_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r#"'\''"#))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_shell_values() {
        assert_eq!(shell_single_quote("simple"), "'simple'");
        assert_eq!(shell_single_quote("it's"), r#"'it'\''s'"#);
    }

    #[test]
    fn builds_sudo_stdin() {
        assert_eq!(&*sudo_stdin("secret"), b"secret\n");
    }
}
