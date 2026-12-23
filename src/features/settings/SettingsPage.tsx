import { RefreshCw, ShieldCheck } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { errorMessage } from "@/lib/ipc";
import { useAuditEvents } from "./api";
import styles from "./SettingsPage.module.scss";

export function SettingsPage() {
  const events = useAuditEvents();

  return (
    <section className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Configurações</h1>
          <p className={styles.subtitle}>Preferências e histórico de operações privilegiadas.</p>
        </div>
      </header>

      <section className={styles.section}>
        <header className={styles.sectionHeader}>
          <div>
            <h2 className={styles.sectionTitle}>Auditoria</h2>
            <p className={styles.sectionHint}>
              Ações privilegiadas executadas pelo app, registradas localmente.
            </p>
          </div>
          <Button size="sm" onClick={() => void events.refetch()} loading={events.isFetching}>
            <RefreshCw size={13} aria-hidden="true" />
            Atualizar
          </Button>
        </header>

        {events.isLoading && <p className={styles.muted}>Carregando eventos...</p>}

        {events.isError && (
          <div className={styles.errorBox}>
            <span>Não foi possível listar: {errorMessage(events.error)}</span>
            <Button size="sm" onClick={() => void events.refetch()}>
              Tentar de novo
            </Button>
          </div>
        )}

        {events.data && events.data.length === 0 && (
          <EmptyState
            icon={ShieldCheck}
            title="Nenhuma operação registrada"
            description="Concessões de sudo, agendamentos e outras ações privilegiadas aparecem aqui."
          />
        )}

        {events.data && events.data.length > 0 && (
          <ul className={styles.eventList}>
            {events.data.map((event) => (
              <li key={event.id} className={styles.event}>
                <Badge tone="accent">{event.action}</Badge>
                <span className={styles.target}>{event.target}</span>
                {event.detail && <span className={styles.detail}>{event.detail}</span>}
                <time className={styles.time}>
                  {new Date(event.created_at).toLocaleString("pt-BR")}
                </time>
              </li>
            ))}
          </ul>
        )}
      </section>
    </section>
  );
}
