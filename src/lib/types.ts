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

export interface ConnectionCheck {
  host_key_fingerprint: string;
  latency_ms: number;
}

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

export interface TimedSudoGrant {
  username: string;
  active: boolean;
  remaining_seconds: number;
  expires_at: string | null;
}

export interface RemoteJob {
  id: string;
  name: string;
  command: string;
  calendar: string;
  active: boolean;
  next_run: string | null;
  last_result: string | null;
}

export interface LocalSshKey {
  name: string;
  private_path: string;
  public_path: string;
  public_key: string;
  fingerprint: string;
  comment: string;
}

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

export interface AuditEvent {
  id: string;
  action: string;
  target: string;
  detail: string | null;
  created_at: string;
}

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

export type TransferDirection = "upload" | "download";

export interface TransferProgressEvent {
  transferId: string;
  direction: TransferDirection;
  transferred: number;
  total: number;
}
