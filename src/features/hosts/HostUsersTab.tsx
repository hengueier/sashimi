import { useState } from "react";
import { Clock3, RefreshCw, Users } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { Field } from "@/ui/Field/Field";
import { Input } from "@/ui/Input/Input";
import { errorMessage } from "@/lib/ipc";
import type { SystemUser, TimedSudoGrant } from "@/lib/types";
import {
  useCancelTimedSudo,
  useGrantTimedSudo,
  useSetUserSudo,
  useSystemUsers,
  useTimedSudo,
} from "./api";
import styles from "./HostUsersTab.module.scss";

const PRESETS = [15, 60, 480, 1440];
const MAX_MINUTES = 43_200;

export function HostUsersTab({ hostId, hostUsername }: { hostId: string; hostUsername: string }) {
  const users = useSystemUsers(hostId);
  const timed = useTimedSudo(hostId);
  const setSudo = useSetUserSudo(hostId);
  const grantTimed = useGrantTimedSudo(hostId);
  const cancelTimed = useCancelTimedSudo(hostId);

  const [pending, setPending] = useState<{ user: SystemUser; enabled: boolean } | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [timedUser, setTimedUser] = useState<SystemUser | null>(null);
  const [timedMinutes, setTimedMinutes] = useState(60);
  const [timedError, setTimedError] = useState<string | null>(null);

  function grantFor(username: string): TimedSudoGrant | undefined {
    return timed.data?.find((grant) => grant.username === username);
  }

  function openAction(user: SystemUser, enabled: boolean) {
    setActionError(null);
    setPending({ user, enabled });
  }

  async function confirmAction() {
    if (!pending) return;
    setActionError(null);
    try {
      await setSudo.mutateAsync({ username: pending.user.name, enabled: pending.enabled });
      setPending(null);
    } catch (err) {
      setActionError(errorMessage(err));
    }
  }

  function openTimed(user: SystemUser) {
    const grant = grantFor(user.name);
    setTimedError(null);
    setTimedMinutes(grant ? Math.max(1, Math.ceil(grant.remaining_seconds / 60)) : 60);
    setTimedUser(user);
  }

  async function confirmTimedGrant() {
    if (!timedUser) return;
    setTimedError(null);
    try {
      await grantTimed.mutateAsync({ username: timedUser.name, minutes: timedMinutes });
      setTimedUser(null);
    } catch (err) {
      setTimedError(errorMessage(err));
    }
  }

  async function confirmTimedCancel() {
    if (!timedUser) return;
    setTimedError(null);
    try {
      await cancelTimed.mutateAsync(timedUser.name);
      setTimedUser(null);
    } catch (err) {
      setTimedError(errorMessage(err));
    }
  }

  if (users.isLoading) {
    return <p className={styles.muted}>Consultando usuários...</p>;
  }

  if (users.isError) {
    return (
      <div className={styles.errorBox}>
        <span>Não foi possível consultar: {errorMessage(users.error)}</span>
        <Button size="sm" onClick={() => void users.refetch()}>
          <RefreshCw size={13} aria-hidden="true" />
          Tentar de novo
        </Button>
      </div>
    );
  }

  if (!users.data) return null;

  if (users.data.users.length === 0) {
    return (
      <EmptyState
        icon={Users}
        title="Nenhum usuário humano"
        description="Nenhuma conta com UID >= 1000 e shell de login foi encontrada."
      />
    );
  }

  const activeGrant = timedUser ? grantFor(timedUser.name) : undefined;

  return (
    <div className={styles.wrapper}>
      {users.data.sudo_status_error && (
        <div className={styles.warning}>
          <span>Status de sudo indisponível: {users.data.sudo_status_error}</span>
          <Button size="sm" onClick={() => void users.refetch()}>
            Tentar de novo
          </Button>
        </div>
      )}

      <table className={styles.table}>
        <thead>
          <tr>
            <th>Usuário</th>
            <th>UID</th>
            <th>Grupos</th>
            <th>Sudo</th>
            <th aria-label="Ações" />
          </tr>
        </thead>
        <tbody>
          {users.data.users.map((user) => {
            const grant = grantFor(user.name);
            return (
              <tr key={user.name}>
                <td>
                  <span className={styles.userName}>{user.name}</span>
                  <span className={styles.shell}>{user.shell}</span>
                </td>
                <td className={styles.mono}>{user.uid}</td>
                <td>
                  <div className={styles.groups}>
                    {user.groups.map((group) => (
                      <Badge
                        key={group}
                        tone={group === "sudo" || group === "wheel" ? "accent" : "neutral"}
                      >
                        {group}
                      </Badge>
                    ))}
                  </div>
                </td>
                <td>
                  <div className={styles.sudoCell}>
                    {sudoBadge(user)}
                    {grant && (
                      <Badge tone="warning">
                        temporário · {formatRemaining(grant.remaining_seconds)}
                      </Badge>
                    )}
                  </div>
                </td>
                <td>
                  <div className={styles.rowActions}>
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`Conceder sudo por tempo a ${user.name}`}
                      title="Conceder por tempo"
                      onClick={() => openTimed(user)}
                    >
                      <Clock3 size={13} aria-hidden="true" />
                    </Button>
                    {user.sudo_allowed === true || user.in_sudo_group ? (
                      <Button size="sm" variant="ghost" onClick={() => openAction(user, false)}>
                        Revogar
                      </Button>
                    ) : (
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() => openAction(user, true)}
                      >
                        Conceder
                      </Button>
                    )}
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>

      <Dialog
        open={pending !== null}
        onOpenChange={(open) => {
          if (!open) setPending(null);
        }}
        title={pending?.enabled ? "Conceder sudo" : "Revogar sudo"}
        description={
          pending
            ? `${pending.enabled ? "Adicionar" : "Remover"} ${pending.user.name} ${
                pending.enabled ? "ao" : "do"
              } grupo sudo?`
            : undefined
        }
        size="sm"
        footer={
          <>
            <Button onClick={() => setPending(null)} disabled={setSudo.isPending}>
              Cancelar
            </Button>
            <Button
              variant={pending?.enabled ? "primary" : "danger"}
              onClick={() => void confirmAction()}
              loading={setSudo.isPending}
            >
              {pending?.enabled ? "Conceder" : "Revogar"}
            </Button>
          </>
        }
      >
        <p className={styles.dialogText}>
          A alteração vale para novas sessões; sessões já abertas mantêm a permissão até o próximo
          login.
        </p>
        {pending && pending.user.name === hostUsername && (
          <p className={styles.dialogWarning}>
            Atenção: esta é a conta usada pelo app para conectar. Revogar o sudo dela impede novas
            operações privilegiadas nesta máquina.
          </p>
        )}
        {actionError && <p className={styles.dialogError}>{actionError}</p>}
      </Dialog>

      <Dialog
        open={timedUser !== null}
        onOpenChange={(open) => {
          if (!open) setTimedUser(null);
        }}
        title="Sudo por tempo"
        description={timedUser ? `Concessão temporária para ${timedUser.name}.` : undefined}
        size="sm"
        footer={
          <>
            {activeGrant && (
              <Button
                variant="danger"
                onClick={() => void confirmTimedCancel()}
                loading={cancelTimed.isPending}
              >
                Revogar agora
              </Button>
            )}
            <Button onClick={() => setTimedUser(null)} disabled={grantTimed.isPending}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void confirmTimedGrant()}
              loading={grantTimed.isPending}
            >
              Conceder
            </Button>
          </>
        }
      >
        <div className={styles.presets}>
          {PRESETS.map((minutes) => (
            <button
              key={minutes}
              type="button"
              className={`${styles.preset} ${timedMinutes === minutes ? styles.presetActive : ""}`}
              onClick={() => setTimedMinutes(minutes)}
            >
              {formatPreset(minutes)}
            </button>
          ))}
        </div>

        <Field
          label="Minutos"
          htmlFor="timed-minutes"
          hint={`Entre 1 e ${MAX_MINUTES} (30 dias). O timer é persistente no host.`}
        >
          <Input
            id="timed-minutes"
            type="number"
            min={1}
            max={MAX_MINUTES}
            value={timedMinutes}
            onChange={(event) => setTimedMinutes(Number(event.target.value))}
            className={styles.mono}
          />
        </Field>

        {activeGrant && (
          <p className={styles.dialogWarning}>
            Já existe um timer: expira em {formatRemaining(activeGrant.remaining_seconds)}. Conceder
            de novo reinicia o prazo.
          </p>
        )}
        {!activeGrant && timedUser && (
          <p className={styles.dialogText}>
            O usuário recebe sudo agora e um timer do systemd revoga automaticamente, mesmo com o
            app fechado ou após reboot.
          </p>
        )}
        {timedError && <p className={styles.dialogError}>{timedError}</p>}
      </Dialog>
    </div>
  );
}

function sudoBadge(user: SystemUser) {
  if (user.sudo_allowed === true) {
    return (
      <span title={user.sudo_detail ?? undefined}>
        <Badge tone="accent">{user.sudo_nopasswd ? "sudo (nopasswd)" : "sudo"}</Badge>
      </span>
    );
  }
  if (user.sudo_allowed === false) {
    return <Badge>sem sudo</Badge>;
  }
  return <Badge tone="warning">desconhecido</Badge>;
}

function formatRemaining(seconds: number): string {
  if (seconds <= 0) return "expirado";
  const minutes = Math.ceil(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest === 0 ? `${hours}h` : `${hours}h ${String(rest).padStart(2, "0")}m`;
}

function formatPreset(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  return `${minutes / 60} h`;
}
