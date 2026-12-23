import { useState } from "react";
import { CalendarClock, FileText, Play, Plus, RefreshCw, Trash2 } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { Field } from "@/ui/Field/Field";
import { Input, Textarea } from "@/ui/Input/Input";
import { errorMessage } from "@/lib/ipc";
import type { RemoteJob } from "@/lib/types";
import {
  useCancelRemoteJob,
  useCreateRemoteJob,
  useRemoteJobLogs,
  useRemoteJobs,
  useRunRemoteJobNow,
} from "./api";
import styles from "./HostSchedulesTab.module.scss";

const PRESETS = [5, 15, 60];

export function HostSchedulesTab({ hostId }: { hostId: string }) {
  const jobs = useRemoteJobs(hostId);
  const createJob = useCreateRemoteJob(hostId);
  const cancelJob = useCancelRemoteJob(hostId);
  const runNow = useRunRemoteJobNow(hostId);

  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState("");
  const [command, setCommand] = useState("");
  const [runAt, setRunAt] = useState(() => localInput(new Date(Date.now() + 10 * 60_000)));
  const [formError, setFormError] = useState<string | null>(null);

  const [cancelling, setCancelling] = useState<RemoteJob | null>(null);
  const [cancelError, setCancelError] = useState<string | null>(null);
  const [logsJob, setLogsJob] = useState<RemoteJob | null>(null);
  const logs = useRemoteJobLogs(hostId, logsJob?.id ?? null);
  const [actionError, setActionError] = useState<string | null>(null);

  function openCreate() {
    setFormError(null);
    setName("");
    setCommand("");
    setRunAt(localInput(new Date(Date.now() + 10 * 60_000)));
    setCreateOpen(true);
  }

  async function submitCreate() {
    setFormError(null);
    const epoch = Math.floor(new Date(runAt).getTime() / 1000);
    if (!Number.isFinite(epoch)) {
      setFormError("Data inválida.");
      return;
    }
    try {
      await createJob.mutateAsync({ name: name.trim() || "job", command, runAt: epoch });
      setCreateOpen(false);
    } catch (err) {
      setFormError(errorMessage(err));
    }
  }

  async function confirmCancel() {
    if (!cancelling) return;
    setCancelError(null);
    try {
      await cancelJob.mutateAsync(cancelling.id);
      setCancelling(null);
    } catch (err) {
      setCancelError(errorMessage(err));
    }
  }

  return (
    <div className={styles.wrapper}>
      <div className={styles.toolbar}>
        <p className={styles.hint}>
          Executa na máquina remota via systemd, mesmo com o app fechado.
        </p>
        <Button variant="primary" size="sm" onClick={openCreate}>
          <Plus size={14} aria-hidden="true" />
          Agendar comando
        </Button>
      </div>

      {actionError && <p className={styles.errorText}>{actionError}</p>}

      {jobs.isLoading && <p className={styles.muted}>Carregando agendamentos...</p>}

      {jobs.isError && (
        <div className={styles.errorBox}>
          <span>Não foi possível listar: {errorMessage(jobs.error)}</span>
          <Button size="sm" onClick={() => void jobs.refetch()}>
            <RefreshCw size={13} aria-hidden="true" />
            Tentar de novo
          </Button>
        </div>
      )}

      {jobs.data && jobs.data.length === 0 && (
        <EmptyState
          icon={CalendarClock}
          title="Nenhum agendamento"
          description="Agende um comando pontual para rodar nesta máquina."
          action={
            <Button variant="primary" onClick={openCreate}>
              <Plus size={14} aria-hidden="true" />
              Agendar comando
            </Button>
          }
        />
      )}

      {jobs.data && jobs.data.length > 0 && (
        <table className={styles.table}>
          <thead>
            <tr>
              <th>Nome</th>
              <th>Agendado</th>
              <th>Comando</th>
              <th>Status</th>
              <th aria-label="Ações" />
            </tr>
          </thead>
          <tbody>
            {jobs.data.map((job) => (
              <tr key={job.id}>
                <td>{job.name || job.id.slice(0, 8)}</td>
                <td className={styles.mono}>{job.next_run ?? (job.calendar || "—")}</td>
                <td>
                  <span className={styles.command} title={job.command}>
                    {job.command || "—"}
                  </span>
                </td>
                <td>
                  <Badge tone={job.active ? "accent" : "neutral"}>
                    {job.active ? "ativo" : "inativo"}
                  </Badge>
                </td>
                <td>
                  <div className={styles.actions}>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="Ver logs"
                      aria-label={`Ver logs de ${job.name}`}
                      onClick={() => setLogsJob(job)}
                    >
                      <FileText size={13} aria-hidden="true" />
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="Rodar agora"
                      aria-label={`Rodar ${job.name} agora`}
                      disabled={runNow.isPending}
                      onClick={() =>
                        runNow.mutate(job.id, {
                          onError: (err) => setActionError(errorMessage(err)),
                        })
                      }
                    >
                      <Play size={13} aria-hidden="true" />
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="Cancelar agendamento"
                      aria-label={`Cancelar ${job.name}`}
                      onClick={() => {
                        setCancelError(null);
                        setCancelling(job);
                      }}
                    >
                      <Trash2 size={13} aria-hidden="true" />
                    </Button>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <Dialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        title="Agendar comando"
        description="Execução pontual na máquina, com o usuário administrador do host."
        footer={
          <>
            <Button onClick={() => setCreateOpen(false)} disabled={createJob.isPending}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void submitCreate()}
              loading={createJob.isPending}
              disabled={!command.trim()}
            >
              Agendar
            </Button>
          </>
        }
      >
        <div className={styles.form}>
          <Field label="Nome" htmlFor="job-name">
            <Input
              id="job-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="backup diário"
            />
          </Field>

          <Field label="Comando" htmlFor="job-command" hint="Executado como o usuário SSH do host.">
            <Textarea
              id="job-command"
              rows={4}
              value={command}
              onChange={(event) => setCommand(event.target.value)}
              placeholder="rsync -a /dados /backup && echo ok"
              className={styles.mono}
              spellCheck={false}
            />
          </Field>

          <Field label="Quando" htmlFor="job-when">
            <Input
              id="job-when"
              type="datetime-local"
              value={runAt}
              onChange={(event) => setRunAt(event.target.value)}
            />
          </Field>

          <div className={styles.presets}>
            {PRESETS.map((minutes) => (
              <button
                key={minutes}
                type="button"
                className={styles.preset}
                onClick={() => setRunAt(localInput(new Date(Date.now() + minutes * 60_000)))}
              >
                em {minutes} min
              </button>
            ))}
            <button
              type="button"
              className={styles.preset}
              onClick={() => {
                const date = new Date();
                date.setDate(date.getDate() + 1);
                date.setHours(3, 0, 0, 0);
                setRunAt(localInput(date));
              }}
            >
              amanhã 03:00
            </button>
          </div>

          <p className={styles.dialogText}>
            Comandos que precisam de privilégio só funcionam com <span className={styles.mono}>sudo -n</span> (NOPASSWD).
          </p>

          {formError && <p className={styles.errorText}>{formError}</p>}
        </div>
      </Dialog>

      <Dialog
        open={cancelling !== null}
        onOpenChange={(open) => {
          if (!open) setCancelling(null);
        }}
        title="Cancelar agendamento"
        description={cancelling ? `${cancelling.name || cancelling.id} não rodará mais.` : undefined}
        size="sm"
        footer={
          <>
            <Button onClick={() => setCancelling(null)} disabled={cancelJob.isPending}>
              Voltar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmCancel()}
              loading={cancelJob.isPending}
            >
              Cancelar agendamento
            </Button>
          </>
        }
      >
        <p className={styles.dialogText}>
          As units do systemd e o script do job serão removidos da máquina.
        </p>
        {cancelError && <p className={styles.errorText}>{cancelError}</p>}
      </Dialog>

      <Dialog
        open={logsJob !== null}
        onOpenChange={(open) => {
          if (!open) setLogsJob(null);
        }}
        title={`Logs · ${logsJob?.name || logsJob?.id || ""}`}
        size="md"
        footer={<Button onClick={() => setLogsJob(null)}>Fechar</Button>}
      >
        {logs.isLoading && <p className={styles.muted}>Carregando logs...</p>}
        {logs.isError && <p className={styles.errorText}>{errorMessage(logs.error)}</p>}
        {logs.data !== undefined && (
          <pre className={styles.logs}>{logs.data.trim() || "Sem logs ainda."}</pre>
        )}
      </Dialog>
    </div>
  );
}

function localInput(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}
