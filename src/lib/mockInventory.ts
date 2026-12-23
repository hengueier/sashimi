import type { Host, HostInput } from "./types";

/**
 * Browser-only stand-in for the Rust inventory commands. Data lives in
 * localStorage so the UI can be exercised without the Tauri shell.
 */

const STORAGE_KEY = "cluster-buddy:demo-hosts";

function readHosts(): Host[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as Host[]) : [];
  } catch {
    return [];
  }
}

function writeHosts(hosts: Host[]): void {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(hosts));
}

function timestamp(): string {
  return new Date().toISOString();
}

function validate(input: HostInput): void {
  if (!input.label.trim()) throw { message: "invalid input: label is required" };
  if (!input.hostname.trim()) throw { message: "invalid input: hostname is required" };
  if (!input.username.trim()) throw { message: "invalid input: username is required" };
  if (!Number.isInteger(input.port) || input.port < 1 || input.port > 65535) {
    throw { message: "invalid input: port must be between 1 and 65535" };
  }
}

function sortHosts(hosts: Host[]): Host[] {
  return [...hosts].sort((a, b) => a.label.localeCompare(b.label, "pt-BR", { sensitivity: "base" }));
}

export async function mockInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const hosts = readHosts();

  switch (command) {
    case "list_hosts":
      return sortHosts(hosts) as T;

    case "get_host": {
      const host = hosts.find((item) => item.id === args?.id);
      if (!host) throw { message: `host not found: ${String(args?.id)}` };
      return host as T;
    }

    case "create_host": {
      const input = args?.input as HostInput;
      validate(input);
      const now = timestamp();
      const host: Host = {
        ...input,
        id: crypto.randomUUID(),
        host_key_fingerprint: null,
        last_seen_at: null,
        created_at: now,
        updated_at: now,
      };
      writeHosts([...hosts, host]);
      return host as T;
    }

    case "update_host": {
      const input = args?.input as HostInput;
      validate(input);
      const index = hosts.findIndex((item) => item.id === args?.id);
      if (index === -1) throw { message: `host not found: ${String(args?.id)}` };
      const updated: Host = {
        ...hosts[index],
        ...input,
        updated_at: timestamp(),
      };
      hosts[index] = updated;
      writeHosts(hosts);
      return updated as T;
    }

    case "delete_host": {
      const remaining = hosts.filter((item) => item.id !== args?.id);
      if (remaining.length === hosts.length) {
        throw { message: `host not found: ${String(args?.id)}` };
      }
      writeHosts(remaining);
      return undefined as T;
    }

    default:
      throw { message: `comando não suportado no modo demo: ${command}` };
  }
}
