import type { Host, HostInput, LocalSshKey, Snippet } from "./types";

/**
 * Browser-only stand-in for the Rust inventory commands. Data lives in
 * localStorage so the UI can be exercised without the Tauri shell.
 */

const STORAGE_KEY = "sashimi:demo-hosts";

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

function hash(value: string): number {
  let result = 0;
  for (let index = 0; index < value.length; index += 1) {
    result = (result * 31 + value.charCodeAt(index)) >>> 0;
  }
  return result;
}

function validate(input: HostInput): void {
  if (!input.label.trim()) throw { message: "invalid input: label is required" };
  if (!input.hostname.trim()) throw { message: "invalid input: hostname is required" };
  if (!input.username.trim()) throw { message: "invalid input: username is required" };
  if (!Number.isInteger(input.port) || input.port < 1 || input.port > 65535) {
    throw { message: "invalid input: port must be between 1 and 65535" };
  }
}

const SUDO_OVERRIDES_KEY = "sashimi:demo-sudo-overrides";
const TIMED_SUDO_KEY = "sashimi:demo-timed-sudo";
const REMOTE_JOBS_KEY = "sashimi:demo-remote-jobs";
const SSH_KEYS_KEY = "sashimi:demo-ssh-keys";
const SNIPPETS_KEY = "sashimi:demo-snippets";

function readSnippets(): Snippet[] {
  try {
    return JSON.parse(localStorage.getItem(SNIPPETS_KEY) ?? "[]") as Snippet[];
  } catch {
    return [];
  }
}

const DEFAULT_DEMO_KEYS: LocalSshKey[] = [
  {
    name: "id_ed25519",
    private_path: "~/.ssh/id_ed25519",
    public_path: "~/.ssh/id_ed25519.pub",
    public_key: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDemoSashimiKey demo@sashimi",
    fingerprint: "SHA256:demoEd25519Sashimi",
    comment: "demo@sashimi",
  },
];

function readDemoKeys(): LocalSshKey[] {
  try {
    const raw = localStorage.getItem(SSH_KEYS_KEY);
    return raw ? (JSON.parse(raw) as LocalSshKey[]) : DEFAULT_DEMO_KEYS;
  } catch {
    return DEFAULT_DEMO_KEYS;
  }
}

interface DemoJob {
  id: string;
  name: string;
  command: string;
  runAt: number;
}

function readRemoteJobs(): DemoJob[] {
  try {
    return JSON.parse(localStorage.getItem(REMOTE_JOBS_KEY) ?? "[]") as DemoJob[];
  } catch {
    return [];
  }
}

function readSudoOverrides(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem(SUDO_OVERRIDES_KEY) ?? "{}") as Record<string, boolean>;
  } catch {
    return {};
  }
}

function readTimedSudo(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(TIMED_SUDO_KEY) ?? "{}") as Record<string, number>;
  } catch {
    return {};
  }
}

function sortHosts(hosts: Host[]): Host[] {
  return [...hosts].sort((a, b) => a.label.localeCompare(b.label, "pt-BR", { sensitivity: "base" }));
}

function renderSshConfig(hosts: Host[]): string {
  const used = new Set<string>();
  let output = "# Gerado pelo Sashimi (demo)\n";

  for (const host of hosts) {
    const base =
      (host.label || host.hostname)
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-+|-+$/g, "") || "host";
    let alias = base;
    let suffix = 2;
    while (used.has(alias)) {
      alias = `${base}-${suffix}`;
      suffix += 1;
    }
    used.add(alias);

    output += `\nHost ${alias}\n    HostName ${host.hostname}\n    User ${host.username}\n`;
    if (host.port !== 22) {
      output += `    Port ${host.port}\n`;
    }
  }

  return output;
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

    case "delete_hosts": {
      const ids = new Set((args?.ids as string[] | undefined) ?? []);
      const remaining = hosts.filter((item) => !ids.has(item.id));
      writeHosts(remaining);
      return (hosts.length - remaining.length) as T;
    }

    case "read_ssh_config":
      return {
        path: "~/.ssh/config (demo no navegador)",
        entries: [
          {
            alias: "web-demo",
            hostname: "192.168.0.10",
            user: "deploy",
            port: 22,
            identity_files: ["~/.ssh/id_ed25519"],
          },
          {
            alias: "db-demo",
            hostname: "192.168.0.20",
            user: "admin",
            port: 2222,
            identity_files: [],
          },
        ],
      } as T;

    case "export_ssh_config":
      return renderSshConfig(hosts) as T;

    case "save_ssh_config_export":
      return String(args?.path ?? "") as T;

    case "check_host": {
      const host = hosts.find((item) => item.id === args?.id);
      if (!host) throw { message: `host not found: ${String(args?.id)}` };
      const seed = hash(host.id);
      await new Promise((resolve) => setTimeout(resolve, 250 + (seed % 450)));
      if (seed % 7 === 0) {
        throw { message: "demo: conexão recusada" };
      }
      return {
        host_key_fingerprint: `SHA256:demo-${host.id.slice(0, 8)}`,
        latency_ms: 20 + (seed % 120),
      } as T;
    }

    case "has_sudo_password":
      return (localStorage.getItem(`sashimi:demo-sudo:${String(args?.id)}`) !== null) as T;

    case "set_sudo_password":
      localStorage.setItem(`sashimi:demo-sudo:${String(args?.id)}`, "demo");
      return undefined as T;

    case "clear_sudo_password":
      localStorage.removeItem(`sashimi:demo-sudo:${String(args?.id)}`);
      return undefined as T;

    case "has_ssh_password":
      return (localStorage.getItem(`sashimi:demo-ssh-pass:${String(args?.id)}`) !== null) as T;

    case "set_ssh_password":
      localStorage.setItem(`sashimi:demo-ssh-pass:${String(args?.id)}`, "demo");
      return undefined as T;

    case "clear_ssh_password":
      localStorage.removeItem(`sashimi:demo-ssh-pass:${String(args?.id)}`);
      return undefined as T;

    case "list_system_users": {
      const overrides = readSudoOverrides();
      const users = [
          {
            name: "debian",
            uid: 1000,
            gid: 1000,
            shell: "/bin/bash",
            groups: ["debian", "sudo"],
            in_sudo_group: true,
            sudo_allowed: true,
            sudo_nopasswd: false,
            sudo_detail: "User debian may run the following commands on host:\n    (ALL : ALL) ALL",
          },
          {
            name: "web",
            uid: 1001,
            gid: 1001,
            shell: "/bin/zsh",
            groups: ["web"],
            in_sudo_group: false,
            sudo_allowed: false,
            sudo_nopasswd: false,
            sudo_detail: null,
          },
          {
            name: "git",
            uid: 1002,
            gid: 1002,
            shell: "/usr/bin/git-shell",
            groups: ["git"],
            in_sudo_group: false,
            sudo_allowed: true,
            sudo_nopasswd: true,
            sudo_detail: "User git may run the following commands on host:\n    (root) NOPASSWD: /usr/bin/git",
          },
        ].map((user) => {
          const override = overrides[user.name];
          return override === undefined
            ? user
            : { ...user, sudo_allowed: override, in_sudo_group: override };
        });

      return { users, sudo_status_error: null } as T;
    }

    case "set_user_sudo": {
      const overrides = readSudoOverrides();
      overrides[String(args?.username)] = Boolean(args?.enabled);
      localStorage.setItem(SUDO_OVERRIDES_KEY, JSON.stringify(overrides));
      return undefined as T;
    }

    case "list_timed_sudo": {
      const now = Date.now();
      const grants = Object.entries(readTimedSudo())
        .filter(([, expiresAt]) => expiresAt > now)
        .map(([username, expiresAt]) => ({
          username,
          active: true,
          remaining_seconds: Math.round((expiresAt - now) / 1000),
          expires_at: new Date(expiresAt).toISOString(),
        }));
      return grants as T;
    }

    case "grant_timed_sudo": {
      const stored = readTimedSudo();
      stored[String(args?.username)] = Date.now() + Number(args?.minutes ?? 0) * 60_000;
      localStorage.setItem(TIMED_SUDO_KEY, JSON.stringify(stored));
      return undefined as T;
    }

    case "cancel_timed_sudo": {
      const stored = readTimedSudo();
      delete stored[String(args?.username)];
      localStorage.setItem(TIMED_SUDO_KEY, JSON.stringify(stored));
      return undefined as T;
    }

    case "list_remote_jobs": {
      const jobs = readRemoteJobs().map((job) => ({
        id: job.id,
        name: job.name,
        command: job.command,
        calendar: new Date(job.runAt * 1000).toLocaleString("pt-BR"),
        active: true,
        next_run: new Date(job.runAt * 1000).toLocaleString("pt-BR"),
        last_result: null,
      }));
      return jobs as T;
    }

    case "create_remote_job": {
      const jobs = readRemoteJobs();
      const id = crypto.randomUUID();
      jobs.push({
        id,
        name: String(args?.name ?? "job"),
        command: String(args?.command ?? ""),
        runAt: Number(args?.runAt ?? 0),
      });
      localStorage.setItem(REMOTE_JOBS_KEY, JSON.stringify(jobs));
      return id as T;
    }

    case "cancel_remote_job": {
      const jobs = readRemoteJobs().filter((job) => job.id !== String(args?.jobId));
      localStorage.setItem(REMOTE_JOBS_KEY, JSON.stringify(jobs));
      return undefined as T;
    }

    case "run_remote_job_now":
      return undefined as T;

    case "remote_job_logs":
      return "demo: log do job no navegador\n$ comando executado\nok" as T;

    case "list_ssh_keys":
      return readDemoKeys() as T;

    case "generate_ssh_key": {
      const name = String(args?.name ?? "");
      const comment = String(args?.comment ?? "");
      const keys = readDemoKeys();
      if (keys.some((key) => key.name === name)) {
        throw { message: `já existe uma chave chamada ${name}` };
      }
      const key: LocalSshKey = {
        name,
        private_path: `~/.ssh/${name}`,
        public_path: `~/.ssh/${name}.pub`,
        public_key: `ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDemo${name} ${comment}`,
        fingerprint: `SHA256:demo-${name}`,
        comment,
      };
      localStorage.setItem(SSH_KEYS_KEY, JSON.stringify([...keys, key]));
      return key as T;
    }

    case "install_public_key":
      return undefined as T;

    case "delete_ssh_key": {
      const name = String(args?.name ?? "");
      const keys = readDemoKeys();
      const remaining = keys.filter((key) => key.name !== name);
      if (remaining.length === keys.length) {
        throw { message: `chave não encontrada: ${name}` };
      }
      localStorage.setItem(SSH_KEYS_KEY, JSON.stringify(remaining));
      return undefined as T;
    }

    case "test_key_on_host":
      return { host_key_fingerprint: "SHA256:demo", latency_ms: 42 } as T;

    case "list_snippets":
      return readSnippets() as T;

    case "create_snippet": {
      const input = args?.input as { name: string; command: string };
      const now = timestamp();
      const snippet: Snippet = {
        id: crypto.randomUUID(),
        name: input.name,
        command: input.command,
        created_at: now,
        updated_at: now,
      };
      localStorage.setItem(SNIPPETS_KEY, JSON.stringify([...readSnippets(), snippet]));
      return snippet as T;
    }

    case "update_snippet": {
      const input = args?.input as { name: string; command: string };
      const snippets = readSnippets();
      const index = snippets.findIndex((snippet) => snippet.id === args?.id);
      if (index === -1) throw { message: `snippet not found: ${String(args?.id)}` };
      const updated: Snippet = {
        ...snippets[index],
        ...input,
        updated_at: timestamp(),
      };
      snippets[index] = updated;
      localStorage.setItem(SNIPPETS_KEY, JSON.stringify(snippets));
      return updated as T;
    }

    case "delete_snippet": {
      const snippets = readSnippets();
      const remaining = snippets.filter((snippet) => snippet.id !== args?.id);
      localStorage.setItem(SNIPPETS_KEY, JSON.stringify(remaining));
      return undefined as T;
    }

    case "list_remote_dir": {
      const path = String(args?.path ?? "~");
      const base = path === "~" ? "/home/debian" : path.replace(/\/$/, "");
      return {
        path: base,
        entries: [
          { name: "logs", path: `${base}/logs`, kind: "dir", size: 4096 },
          { name: "app.conf", path: `${base}/app.conf`, kind: "file", size: 1024 },
          { name: "backup.tar.gz", path: `${base}/backup.tar.gz`, kind: "file", size: 1048576 },
        ],
      } as T;
    }

    case "read_remote_file":
      return "# demo\nport=2222\nuser=debian\n" as T;

    case "write_remote_file":
      return undefined as T;

    case "list_audit_events":
      return [
        {
          id: "demo-audit-1",
          action: "grant-sudo",
          target: "debian@192.168.0.10",
          detail: "host=web-demo",
          created_at: new Date().toISOString(),
        },
        {
          id: "demo-audit-2",
          action: "schedule-job",
          target: "job-demo@192.168.0.10",
          detail: "host=web-demo run_at=1800000000",
          created_at: new Date(Date.now() - 3_600_000).toISOString(),
        },
      ] as T;

    default:
      throw { message: `comando não suportado no modo demo: ${command}` };
  }
}
