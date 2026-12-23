import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Play, Square, TerminalSquare } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { Field } from "@/ui/Field/Field";
import { Select, Textarea } from "@/ui/Input/Input";
import { errorMessage, ipc, isTauri } from "@/lib/ipc";
import { useHosts } from "@/features/hosts/api";
import { useSnippets } from "@/features/snippets/api";
import styles from "./RunnerPage.module.scss";

type StreamKind = "stdout" | "stderr";

type RunEvent =
  | { type: "started"; runId: string; total: number }
  | { type: "hostStarted"; runId: string; hostId: string; label: string }
  | { type: "hostOutput"; runId: string; hostId: string; stream: StreamKind; chunk: string }
  | {
      type: "hostFinished";
      runId: string;
      hostId: string;
      exitCode: number | null;
      durationMs: number;
      error: string | null;
    }
  | { type: "finished"; runId: string };

type RunStatus = "pending" | "running" | "done" | "error";

interface HostRun {
  label: string;
  status: RunStatus;
  chunks: { stream: StreamKind; text: string }[];
  exitCode: number | null;
  durationMs: number | null;
  error: string | null;
}

function emptyRun(label: string): HostRun {
  return {
    label,
    status: "pending",
    chunks: [],
    exitCode: null,
    durationMs: null,
    error: null,
  };
}

export function RunnerPage() {
  const hosts = useHosts();
  const snippets = useSnippets();
  const [command, setCommand] = useState("");
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [, setRunId] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [hostRuns, setHostRuns] = useState<Record<string, HostRun>>({});
  const [order, setOrder] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const runIdRef = useRef<string | null>(null);

  const data = useMemo(() => hosts.data ?? [], [hosts.data]);
  const count = data.length;
  const allSelected = count > 0 && selected.size === count;
  const canRun = isTauri() && command.trim().length > 0 && selected.size > 0 && !running;

  useEffect(() => {
    setSelected((current) => {
      const valid = new Set(data.map((host) => host.id));
      const next = new Set([...current].filter((id) => valid.has(id)));
      return next.size === current.size ? current : next;
    });
  }, [data]);

  useEffect(() => {
    const unlisten = listen<RunEvent>("command-run", (event) => {
      const payload = event.payload;
      if (payload.runId !== runIdRef.current) return;

      switch (payload.type) {
        case "started":
          break;
        case "finished":
          setRunning(false);
          setCancelling(false);
          break;
        case "hostStarted":
          setHostRuns((current) => ({
            ...current,
            [payload.hostId]: {
              ...(current[payload.hostId] ?? emptyRun(payload.label)),
              status: "running",
            },
          }));
          break;
        case "hostOutput":
          setHostRuns((current) => {
            const existing = current[payload.hostId];
            if (!existing) return current;
            return {
              ...current,
              [payload.hostId]: {
                ...existing,
                chunks: [...existing.chunks, { stream: payload.stream, text: payload.chunk }],
              },
            };
          });
          break;
        case "hostFinished":
          setHostRuns((current) => {
            const existing = current[payload.hostId];
            if (!existing) return current;
            return {
              ...current,
              [payload.hostId]: {
                ...existing,
                status: payload.error ? "error" : "done",
                exitCode: payload.exitCode,
                durationMs: payload.durationMs,
                error: payload.error,
              },
            };
          });
          break;
      }
    });

    return () => {
      void unlisten.then((off) => off());
    };
  }, []);

  function toggle(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  function toggleAll() {
    setSelected(allSelected ? new Set() : new Set(data.map((host) => host.id)));
  }

  async function start() {
    if (!canRun) return;

    const chosen = data.filter((host) => selected.has(host.id));
    const initial: Record<string, HostRun> = {};
    for (const host of chosen) {
      initial[host.id] = emptyRun(host.label);
    }

    // The id is generated here so events can't arrive before we know it.
    const id = crypto.randomUUID();
    runIdRef.current = id;
    setRunId(id);
    setHostRuns(initial);
    setOrder(chosen.map((host) => host.id));
    setError(null);
    setRunning(true);
    setCancelling(false);

    try {
      await ipc<string>("start_command_run", {
        runId: id,
        hostIds: chosen.map((host) => host.id),
        command,
      });
    } catch (err) {
      runIdRef.current = null;
      setRunId(null);
      setRunning(false);
      setError(errorMessage(err));
    }
  }

  async function cancel() {
    const id = runIdRef.current;
    if (!id) return;
    setCancelling(true);
    try {
      await ipc<void>("cancel_command_run", { runId: id });
    } catch (err) {
      setError(errorMessage(err));
      setCancelling(false);
    }
  }

  return (
    <section className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Execuções</h1>
          <p className={styles.subtitle}>Rode um comando em uma ou várias máquinas.</p>
        </div>
      </header>

      {!isTauri() && (
        <div className={styles.notice}>Modo demo: execuções reais só funcionam no app desktop.</div>
      )}

      <div className={styles.layout}>
        <div className={styles.formCard}>
          {snippets.data && snippets.data.length > 0 && (
            <Field label="Snippet" htmlFor="runner-snippet">
              <Select
                id="runner-snippet"
                value=""
                onChange={(event) => {
                  const snippet = snippets.data?.find((item) => item.id === event.target.value);
                  if (snippet) setCommand(snippet.command);
                }}
              >
                <option value="">Carregar comando salvo...</option>
                {snippets.data.map((snippet) => (
                  <option key={snippet.id} value={snippet.id}>
                    {snippet.name}
                  </option>
                ))}
              </Select>
            </Field>
          )}

          <Field
            label="Comando"
            htmlFor="runner-command"
            hint="Executado via shell remoto do usuário SSH."
          >
            <Textarea
              id="runner-command"
              rows={4}
              value={command}
              onChange={(event) => setCommand(event.target.value)}
              placeholder="uptime && df -h"
              className={styles.mono}
              spellCheck={false}
            />
          </Field>

          <div className={styles.picker}>
            <div className={styles.pickerHeader}>
              <span className={styles.pickerTitle}>
                Máquinas ({selected.size}/{count})
              </span>
              <Button size="sm" variant="ghost" onClick={toggleAll} disabled={count === 0}>
                {allSelected ? "Limpar" : "Todas"}
              </Button>
            </div>
            <div className={styles.hostList}>
              {data.map((host) => (
                <label key={host.id} className={styles.hostOption}>
                  <input
                    type="checkbox"
                    className={styles.checkbox}
                    checked={selected.has(host.id)}
                    onChange={() => toggle(host.id)}
                  />
                  <span className={styles.hostLabel}>{host.label}</span>
                  <span className={styles.hostAddress}>{host.hostname}</span>
                </label>
              ))}
              {count === 0 && <p className={styles.pickerEmpty}>Nenhuma máquina registrada.</p>}
            </div>
          </div>

          {error && <p className={styles.error}>{error}</p>}

          <div className={styles.actions}>
            {running ? (
              <Button
                variant="danger"
                onClick={() => void cancel()}
                loading={cancelling}
                disabled={cancelling}
              >
                <Square size={13} aria-hidden="true" />
                Cancelar
              </Button>
            ) : (
              <Button variant="primary" onClick={() => void start()} disabled={!canRun}>
                <Play size={13} aria-hidden="true" />
                Executar
              </Button>
            )}
          </div>
        </div>

        <div className={styles.results}>
          {order.length === 0 ? (
            <EmptyState
              icon={TerminalSquare}
              title="Nenhuma execução ainda"
              description="Selecione as máquinas, escreva um comando e clique em executar."
            />
          ) : (
            order.map((id) => <HostResult key={id} run={hostRuns[id]} />)
          )}
        </div>
      </div>
    </section>
  );
}

function HostResult({ run }: { run: HostRun | undefined }) {
  if (!run) return null;

  const statusLabel =
    run.status === "pending"
      ? "na fila"
      : run.status === "running"
        ? "executando"
        : run.status === "error"
          ? "erro"
          : "concluído";
  const tone: "neutral" | "accent" | "danger" | "warning" =
    run.status === "error"
      ? "danger"
      : run.status === "done"
        ? run.exitCode === 0
          ? "accent"
          : "warning"
        : "neutral";
  const dotClass = {
    pending: styles.statusPending,
    running: styles.statusRunning,
    done: styles.statusDone,
    error: styles.statusError,
  }[run.status];

  return (
    <article className={styles.result}>
      <header className={styles.resultHeader}>
        <span className={`${styles.dot} ${dotClass}`} aria-hidden="true" />
        <strong className={styles.resultLabel}>{run.label}</strong>
        <Badge tone={tone}>{statusLabel}</Badge>
        {run.exitCode !== null && (
          <Badge tone={run.exitCode === 0 ? "accent" : "danger"}>exit {run.exitCode}</Badge>
        )}
        {run.durationMs !== null && (
          <span className={styles.duration}>{(run.durationMs / 1000).toFixed(2)}s</span>
        )}
      </header>
      {run.error && <p className={styles.resultError}>{run.error}</p>}
      <pre className={styles.output}>
        {run.chunks.length === 0 ? (
          <span className={styles.emptyOutput}>sem saída</span>
        ) : (
          run.chunks.map((chunk, index) => (
            <span
              key={index}
              className={chunk.stream === "stderr" ? styles.stderr : undefined}
            >
              {chunk.text}
            </span>
          ))
        )}
      </pre>
    </article>
  );
}
