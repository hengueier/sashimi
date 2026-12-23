import { useEffect, useState } from "react";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { Field } from "@/ui/Field/Field";
import { Input } from "@/ui/Input/Input";
import { errorMessage, ipc } from "@/lib/ipc";
import { useExportSshConfig } from "./api";
import styles from "./SshConfigDialogs.module.scss";

interface ExportSshConfigDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function ExportSshConfigDialog({ open, onOpenChange }: ExportSshConfigDialogProps) {
  const exported = useExportSshConfig(open);
  const [path, setPath] = useState("~/.ssh/config.cluster-buddy");
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (open) {
      setFeedback(null);
      setError(null);
    }
  }, [open]);

  const content = exported.data ?? "";
  const ready = exported.data !== undefined;

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(content);
      setFeedback("Conteúdo copiado para a área de transferência.");
      setError(null);
    } catch {
      setError("Não foi possível copiar. Selecione o texto e copie manualmente.");
    }
  }

  async function handleSave() {
    setSaving(true);
    setError(null);
    setFeedback(null);
    try {
      const savedPath = await ipc<string>("save_ssh_config_export", { content, path });
      setFeedback(`Arquivo salvo em ${savedPath}`);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title="Exportar configuração SSH"
      description="Gera blocos Host a partir do inventário."
      footer={
        <>
          <Button onClick={() => onOpenChange(false)}>Fechar</Button>
          <Button onClick={() => void handleCopy()} disabled={!ready}>
            Copiar
          </Button>
          <Button
            variant="primary"
            onClick={() => void handleSave()}
            loading={saving}
            disabled={!ready}
          >
            Salvar arquivo
          </Button>
        </>
      }
    >
      {exported.isLoading && <p className={styles.muted}>Gerando configuração...</p>}

      {exported.isError && (
        <p className={styles.errorText}>
          Não foi possível gerar: {errorMessage(exported.error)}
        </p>
      )}

      {ready && (
        <>
          <textarea
            className={styles.output}
            readOnly
            rows={12}
            value={content}
            spellCheck={false}
            onFocus={(event) => event.currentTarget.select()}
          />

          <Field
            label="Salvar em"
            htmlFor="export-path"
            hint="Use ~ para o diretório home. O arquivo é gravado com permissões 600."
          >
            <Input
              id="export-path"
              value={path}
              onChange={(event) => setPath(event.target.value)}
              className={styles.mono}
            />
          </Field>
        </>
      )}

      {feedback && <p className={styles.feedback}>{feedback}</p>}
      {error && <p className={styles.errorText}>{error}</p>}
    </Dialog>
  );
}
