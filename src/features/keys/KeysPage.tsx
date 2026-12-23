import { useMemo, useState } from "react";
import { Copy, KeyRound, Plus, RefreshCw, Server } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { Field } from "@/ui/Field/Field";
import { Input } from "@/ui/Input/Input";
import { errorMessage } from "@/lib/ipc";
import { useHosts } from "@/features/hosts/api";
import type { LocalSshKey } from "@/lib/types";
import { useGenerateSshKey, useInstallPublicKey, useSshKeys } from "./api";
import styles from "./KeysPage.module.scss";

export function KeysPage() {
  const keys = useSshKeys();
  const hosts = useHosts();
  const generate = useGenerateSshKey();
  const install = useInstallPublicKey();

  const [generateOpen, setGenerateOpen] = useState(false);
  const [name, setName] = useState("");
  const [comment, setComment] = useState("");
  const [generateError, setGenerateError] = useState<string | null>(null);

  const [installing, setInstalling] = useState<LocalSshKey | null>(null);
  const [hostIds, setHostIds] = useState<ReadonlySet<string>>(new Set());
  const [installError, setInstallError] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);

  const hostList = useMemo(() => hosts.data ?? [], [hosts.data]);

  function openGenerate() {
    setName("");
    setComment("");
    setGenerateError(null);
    setGenerateOpen(true);
  }

  function openInstall(key: LocalSshKey) {
    setInstalling(key);
    setHostIds(new Set());
    setInstallError(null);
  }

  function toggleHost(id: string) {
    setHostIds((current) => {
      const next = new Set(current);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  async function submitGenerate() {
    setGenerateError(null);
    try {
      await generate.mutateAsync({ name: name.trim(), comment: comment.trim() });
      setFeedback(`Chave ${name.trim()} criada em ~/.ssh.`);
      setGenerateOpen(false);
    } catch (err) {
      setGenerateError(errorMessage(err));
    }
  }

  async function submitInstall() {
    if (!installing) return;
    setInstallError(null);
    try {
      await install.mutateAsync({ publicKey: installing.public_key, hostIds: [...hostIds] });
      setFeedback(`Chave ${installing.name} instalada em ${hostIds.size} máquina(s).`);
      setInstalling(null);
    } catch (err) {
      setInstallError(errorMessage(err));
    }
  }

  async function copy(key: LocalSshKey) {
    try {
      await navigator.clipboard.writeText(key.public_key);
      setFeedback(`Chave pública de ${key.name} copiada.`);
    } catch {
      setFeedback("Não foi possível copiar a chave.");
    }
  }

  return (
    <section className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Chaves SSH</h1>
          <p className={styles.subtitle}>Chaves locais em ~/.ssh e instalação nos hosts.</p>
        </div>
        <Button variant="primary" onClick={openGenerate}>
          <Plus size={14} aria-hidden="true" />
          Gerar chave
        </Button>
      </header>

      {feedback && <p className={styles.feedback}>{feedback}</p>}

      {keys.isLoading && <p className={styles.muted}>Lendo ~/.ssh...</p>}

      {keys.isError && (
        <div className={styles.errorBox}>
          <span>Não foi possível listar as chaves: {errorMessage(keys.error)}</span>
          <Button size="sm" onClick={() => void keys.refetch()}>
            <RefreshCw size={13} aria-hidden="true" />
            Tentar de novo
          </Button>
        </div>
      )}

      {keys.data && keys.data.length === 0 && (
        <EmptyState
          icon={KeyRound}
          title="Nenhuma chave em ~/.ssh"
          description="Gere uma chave ed25519 ou copie uma existente para ~/.ssh."
          action={
            <Button variant="primary" onClick={openGenerate}>
              <Plus size={14} aria-hidden="true" />
              Gerar chave
            </Button>
          }
        />
      )}

      <div className={styles.list}>
        {keys.data?.map((key) => (
          <article key={key.name} className={styles.keyCard}>
            <span className={styles.keyIcon}>
              <KeyRound size={16} aria-hidden="true" />
            </span>
            <div className={styles.keyMain}>
              <div className={styles.keyTitle}>
                <span className={styles.keyName}>{key.name}</span>
                {key.comment && <Badge>{key.comment}</Badge>}
              </div>
              <span className={styles.fingerprint}>{key.fingerprint}</span>
              <span className={styles.publicKey}>{key.public_key}</span>
            </div>
            <div className={styles.actions}>
              <Button size="sm" variant="ghost" onClick={() => void copy(key)}>
                <Copy size={13} aria-hidden="true" />
                Copiar
              </Button>
              <Button size="sm" onClick={() => openInstall(key)}>
                <Server size={13} aria-hidden="true" />
                Instalar
              </Button>
            </div>
          </article>
        ))}
      </div>

      <Dialog
        open={generateOpen}
        onOpenChange={setGenerateOpen}
        title="Gerar chave SSH"
        description="Cria um par ed25519 em ~/.ssh, sem passphrase."
        size="sm"
        footer={
          <>
            <Button onClick={() => setGenerateOpen(false)} disabled={generate.isPending}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void submitGenerate()}
              loading={generate.isPending}
              disabled={!name.trim()}
            >
              Gerar
            </Button>
          </>
        }
      >
        <div className={styles.form}>
          <Field label="Nome do arquivo" htmlFor="key-name" hint="Ex.: id_ed25519_sashimi">
            <Input
              id="key-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="id_ed25519_sashimi"
              className={styles.mono}
            />
          </Field>
          <Field label="Comentário" htmlFor="key-comment" hint="Vai no final da chave pública.">
            <Input
              id="key-comment"
              value={comment}
              onChange={(event) => setComment(event.target.value)}
              placeholder="sashimi@meu-pc"
            />
          </Field>
          {generateError && <p className={styles.errorText}>{generateError}</p>}
        </div>
      </Dialog>

      <Dialog
        open={installing !== null}
        onOpenChange={(open) => {
          if (!open) setInstalling(null);
        }}
        title={`Instalar ${installing?.name ?? ""}`}
        description="Adiciona a chave pública ao ~/.ssh/authorized_keys das máquinas."
        footer={
          <>
            <Button onClick={() => setInstalling(null)} disabled={install.isPending}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void submitInstall()}
              loading={install.isPending}
              disabled={hostIds.size === 0}
            >
              Instalar em {hostIds.size}
            </Button>
          </>
        }
      >
        <div className={styles.hostPicker}>
          {hostList.map((host) => (
            <label key={host.id} className={styles.hostOption}>
              <input
                type="checkbox"
                className={styles.checkbox}
                checked={hostIds.has(host.id)}
                onChange={() => toggleHost(host.id)}
              />
              <span>{host.label}</span>
              <span className={styles.hostAddress}>{host.hostname}</span>
            </label>
          ))}
          {hostList.length === 0 && <p className={styles.muted}>Nenhuma máquina registrada.</p>}
        </div>
        {installError && <p className={styles.errorText}>{installError}</p>}
      </Dialog>
    </section>
  );
}
