export type AuthMethod = "key" | "password";

export interface Host {
  id: string;
  label: string;
  hostname: string;
  port: number;
  username: string;
  auth_method: AuthMethod;
  key_id: string | null;
  identity_file: string | null;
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
  identity_file: string | null;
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
  identity_file: string | null;
}

export interface SshConfigPreview {
  path: string;
  entries: SshConfigEntry[];
}
