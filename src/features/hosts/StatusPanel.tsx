import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { RotateCw, Settings } from "lucide-react";
import { Button } from "@/ui/Button/Button";
import { errorMessage, ipc } from "@/lib/ipc";
import type { ConnectionCheck, Host } from "@/lib/types";
import { hostsKey } from "./api";
import styles from "./StatusPanel.module.scss";

type HostStatus =
  | { state: "unknown" }
  | { state: "checking" }
  | { state: "online"; latencyMs: number }
  | { state: "offline"; error: string };

const CONCURRENCY = 4;
const REFRESH_INTERVAL_MS = 30_000;

interface StatusPanelProps {
  hosts: Host[];
  onConfigure: (hostId: string) => void;
}

export function StatusPanel({ hosts, onConfigure }: StatusPanelProps) {
  const queryClient = useQueryClient();
  const [statuses, setStatuses] = useState<Record<string, HostStatus>>({});
  const [running, setRunning] = useState(false);
  const runningRef = useRef(false);

  const update = useCallback((id: string, status: HostStatus) => {
    setStatuses((current) => ({ ...current, [id]: status }));
  }, []);

  const checkHost = useCallback(
    async (host: Host) => {
      update(host.id, { state: "checking" });
      try {
        const check = await ipc<ConnectionCheck>("check_host", { id: host.id });
        update(host.id, { state: "online", latencyMs: check.latency_ms });
      } catch (error) {
        update(host.id, { state: "offline", error: errorMessage(error) });
      }
    },
    [update],
  );

  const checkAll = useCallback(async () => {
    if (runningRef.current || hosts.length === 0) return;
    runningRef.current = true;
    setRunning(true);

    const queue = [...hosts];
    const workers = Array.from({ length: Math.min(CONCURRENCY, queue.length) }, async () => {
      for (let host = queue.shift(); host; host = queue.shift()) {
        await checkHost(host);
      }
    });

    try {
      await Promise.all(workers);
    } finally {
      runningRef.current = false;
      setRunning(false);
      void queryClient.invalidateQueries({ queryKey: hostsKey });
    }
  }, [hosts, checkHost, queryClient]);

  // Keep the interval callback pointing at the latest closure.
  const checkAllRef = useRef(checkAll);
  useEffect(() => {
    checkAllRef.current = checkAll;
  }, [checkAll]);

  const hostIdsKey = useMemo(() => hosts.map((host) => host.id).join(","), [hosts]);

  // Check on entry and refresh every 30s while the list is mounted.
  useEffect(() => {
    if (!hostIdsKey) return;
    void checkAllRef.current();
    const timer = window.setInterval(() => {
      void checkAllRef.current();
    }, REFRESH_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [hostIdsKey]);

  async function recheck(host: Host) {
    await checkHost(host);
    void queryClient.invalidateQueries({ queryKey: hostsKey });
  }

  const summary = useMemo(() => {
    const values = Object.values(statuses);
    return {
      online: values.filter((status) => status.state === "online").length,
      offline: values.filter((status) => status.state === "offline").length,
      checking: values.filter((status) => status.state === "checking").length,
    };
  }, [statuses]);

  return (
    <aside className={styles.panel} aria-label="Status das máquinas">
      <header className={styles.header}>
        <div>
          <h2 className={styles.title}>Status</h2>
          <p className={styles.summary}>
            {hosts.length} máquinas
            {summary.online > 0 ? ` · ${summary.online} online` : ""}
            {summary.offline > 0 ? ` · ${summary.offline} offline` : ""}
            {summary.checking > 0 ? ` · ${summary.checking} verificando` : ""}
          </p>
        </div>
        <Button
          size="sm"
          onClick={() => void checkAll()}
          loading={running}
          disabled={hosts.length === 0}
        >
          Verificar
        </Button>
      </header>

      <div className={styles.list}>
        {hosts.length === 0 && <p className={styles.empty}>Nenhuma máquina registrada.</p>}
        {hosts.map((host) => {
          const status: HostStatus = statuses[host.id] ?? { state: "unknown" };
          return (
            <div key={host.id} className={styles.item}>
              <span className={`${styles.dot} ${styles[status.state]}`} aria-hidden="true" />
              <div className={styles.info}>
                <span className={styles.label}>{host.label}</span>
                <span
                  className={styles.meta}
                  title={status.state === "offline" ? status.error : undefined}
                >
                  {status.state === "online"
                    ? `online · ${status.latencyMs} ms`
                    : status.state === "offline"
                      ? "offline"
                      : status.state === "checking"
                        ? "verificando..."
                        : "desconhecido"}
                </span>
              </div>
              <button
                type="button"
                className={styles.recheck}
                title={status.state === "offline" ? status.error : "Verificar novamente"}
                aria-label={`Verificar ${host.label}`}
                onClick={() => void recheck(host)}
                disabled={status.state === "checking"}
              >
                <RotateCw size={13} aria-hidden="true" />
              </button>
              <button
                type="button"
                className={styles.recheck}
                title="Configurar máquina"
                aria-label={`Configurar ${host.label}`}
                onClick={() => onConfigure(host.id)}
              >
                <Settings size={13} aria-hidden="true" />
              </button>
            </div>
          );
        })}
      </div>
    </aside>
  );
}
