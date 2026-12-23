import { useState, type ReactNode } from "react";
import { CalendarClock, ChevronLeft, KeyRound, Users } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import type { Host } from "@/lib/types";
import { SudoCredentialCard } from "./SudoCredentialCard";
import styles from "./HostDetailPage.module.scss";

type Tab = "overview" | "users" | "schedules";

const tabs: { id: Tab; label: string }[] = [
  { id: "overview", label: "Visão geral" },
  { id: "users", label: "Usuários" },
  { id: "schedules", label: "Agendamentos" },
];

interface HostDetailPageProps {
  host: Host;
  onBack: () => void;
}

export function HostDetailPage({ host, onBack }: HostDetailPageProps) {
  const [tab, setTab] = useState<Tab>("overview");

  return (
    <section className={styles.page}>
      <nav className={styles.breadcrumb} aria-label="Navegação">
        <button type="button" className={styles.back} onClick={onBack}>
          <ChevronLeft size={14} aria-hidden="true" />
          Máquinas
        </button>
        <span className={styles.separator}>/</span>
        <span className={styles.current}>{host.label}</span>
      </nav>

      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>{host.label}</h1>
          <p className={styles.address}>
            {host.hostname}
            {host.port !== 22 ? `:${host.port}` : ""}
          </p>
        </div>
        <div className={styles.badges}>
          <Badge>{host.username}</Badge>
          <Badge tone="accent">
            {host.auth_method === "key" ? (
              <>
                <KeyRound size={10} aria-hidden="true" /> chave
              </>
            ) : (
              "senha"
            )}
          </Badge>
          {host.tags.map((tag) => (
            <Badge key={tag}>{tag}</Badge>
          ))}
        </div>
      </header>

      <div className={styles.tabs} role="tablist" aria-label="Seções da máquina">
        {tabs.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`${styles.tab} ${tab === id ? styles.tabActive : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "overview" && (
        <div className={styles.panel}>
          <dl className={styles.grid}>
            <Field label="Host" value={<span className={styles.mono}>{host.hostname}</span>} />
            <Field label="Porta" value={<span className={styles.mono}>{host.port}</span>} />
            <Field
              label="Usuário SSH"
              value={<span className={styles.mono}>{host.username}</span>}
            />
            <Field
              label="Autenticação"
              value={host.auth_method === "key" ? "Chave SSH" : "Senha"}
            />
            <Field
              label="Chaves"
              value={
                host.identity_files.length > 0 ? (
                  <span className={styles.mono}>{host.identity_files.join(", ")}</span>
                ) : (
                  "ssh-agent"
                )
              }
            />
            <Field
              label="Host key"
              value={
                host.host_key_fingerprint ? (
                  <span className={styles.mono}>{host.host_key_fingerprint}</span>
                ) : (
                  "não verificada"
                )
              }
            />
            <Field
              label="Última conexão"
              value={
                host.last_seen_at
                  ? new Date(host.last_seen_at).toLocaleString("pt-BR")
                  : "nunca"
              }
            />
            <Field label="Cadastrada em" value={new Date(host.created_at).toLocaleString("pt-BR")} />
          </dl>

          <SudoCredentialCard hostId={host.id} />

          {host.notes && (
            <div className={styles.notes}>
              <span className={styles.fieldLabel}>Observações</span>
              <p className={styles.notesText}>{host.notes}</p>
            </div>
          )}
        </div>
      )}

      {tab === "users" && (
        <div className={styles.panel}>
          <EmptyState
            icon={Users}
            title="Gestão de usuários"
            description="Listar usuários, ativar/desativar sudo e conceder sudo por tempo."
          />
        </div>
      )}

      {tab === "schedules" && (
        <div className={styles.panel}>
          <EmptyState
            icon={CalendarClock}
            title="Agendamentos"
            description="Comandos agendados executam na máquina remota, mesmo com o app fechado."
          />
        </div>
      )}
    </section>
  );
}

function Field({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className={styles.field}>
      <dt className={styles.fieldLabel}>{label}</dt>
      <dd className={styles.fieldValue}>{value}</dd>
    </div>
  );
}
