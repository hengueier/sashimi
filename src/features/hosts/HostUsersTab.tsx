import { useState } from "react";
import { RefreshCw, Users } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { errorMessage } from "@/lib/ipc";
import type { SystemUser } from "@/lib/types";
import { useSetUserSudo, useSystemUsers } from "./api";
import styles from "./HostUsersTab.module.scss";

export function HostUsersTab({ hostId, hostUsername }: { hostId: string; hostUsername: string }) {
  const users = useSystemUsers(hostId);
  const setSudo = useSetUserSudo(hostId);
  const [pending, setPending] = useState<{ user: SystemUser; enabled: boolean } | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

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
          {users.data.users.map((user) => (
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
              <td>{sudoBadge(user)}</td>
              <td>
                <div className={styles.rowActions}>
                  {user.sudo_allowed === true || user.in_sudo_group ? (
                    <Button size="sm" variant="ghost" onClick={() => openAction(user, false)}>
                      Revogar
                    </Button>
                  ) : (
                    <Button size="sm" variant="secondary" onClick={() => openAction(user, true)}>
                      Conceder
                    </Button>
                  )}
                </div>
              </td>
            </tr>
          ))}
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
