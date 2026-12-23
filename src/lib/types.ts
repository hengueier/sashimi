export type AuthMethod = "key" | "password";

export interface Host {
  id: string;
  label: string;
  hostname: string;
  port: number;
  username: string;
  auth_method: AuthMethod;
  key_id: string | null;
  identity_files: string[];
  tags: string[];
  notes: string;
  host_key_fingerprint: string | null;
  last_seen_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface HostInput {
  label: string;
  hostname: string;
  port: number;
  username: string;
  auth_method: AuthMethod;
  key_id: string | null;
  identity_files: string[];
  tags: string[];
  notes: string;
}

/** Result of a successful SSH connectivity check. */
export interface ConnectionCheck {
  host_key_fingerprint: string;
  latency_ms: number;
}

/** One `Host` alias parsed from the user's OpenSSH config. */
export interface SshConfigEntry {
  alias: string;
  hostname: string | null;
  user: string | null;
  port: number | null;
  identity_files: string[];
}

export interface SshConfigPreview {
  path: string;
  entries: SshConfigEntry[];
}

/** A human account on a remote machine, with its sudo capabilities. */
export interface SystemUser {
  name: string;
  uid: number;
  gid: number;
  shell: string;
  groups: string[];
  in_sudo_group: boolean;
  sudo_allowed: boolean | null;
  sudo_nopasswd: boolean;
  sudo_detail: string | null;
}

export interface SystemUsersReport {
  users: SystemUser[];
  sudo_status_error: string | null;
}

/** Sudo grant that expires through a systemd timer on the host. */
export interface TimedSudoGrant {
  username: string;
  active: boolean;
  remaining_seconds: number;
  expires_at: string | null;
}

/** One-off command scheduled on a host through a systemd timer. */
export interface RemoteJob {
  id: string;
  name: string;
  command: string;
  calendar: string;
  active: boolean;
  next_run: string | null;
  last_result: string | null;
}

/** A key pair available in the user's ~/.ssh. */
export interface LocalSshKey {
  name: string;
  private_path: string;
  public_path: string;
  public_key: string;
  fingerprint: string;
  comment: string;
}

/** A saved command snippet. */
export interface Snippet {
  id: string;
  name: string;
  command: string;
  created_at: string;
  updated_at: string;
}

export interface SnippetInput {
  name: string;
  command: string;
}

/** A privileged operation recorded in the local audit trail. */
export interface AuditEvent {
  id: string;
  action: string;
  target: string;
  detail: string | null;
  created_at: string;
}

/** One entry of a remote directory listing. */
export interface RemoteFile {
  name: string;
  path: string;
  kind: string;
  size: number;
}

export interface RemoteDir {
  path: string;
  entries: RemoteFile[];
}
