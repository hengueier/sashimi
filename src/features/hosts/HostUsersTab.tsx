import { RefreshCw, Users } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { errorMessage } from "@/lib/ipc";
import type { SystemUser } from "@/lib/types";
import { useSystemUsers } from "./api";
import styles from "./HostUsersTab.module.scss";

export function HostUsersTab({ hostId }: { hostId: string }) {
  const users = useSystemUsers(hostId);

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
            </tr>
          ))}
        </tbody>
      </table>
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
