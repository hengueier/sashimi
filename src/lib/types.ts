export type AuthMethod = "key" | "password";

export interface Host {
  id: string;
  label: string;
  hostname: string;
  port: number;
  username: string;
  auth_method: AuthMethod;
  key_id: string | null;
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
  tags: string[];
  notes: string;
}
