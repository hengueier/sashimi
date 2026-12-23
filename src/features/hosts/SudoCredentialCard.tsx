import { useEffect, useState } from "react";
import { KeyRound, Trash2 } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { Field } from "@/ui/Field/Field";
import { Input } from "@/ui/Input/Input";
import { errorMessage, ipc } from "@/lib/ipc";
import styles from "./SudoCredentialCard.module.scss";

interface SudoCredentialCardProps {
  hostId: string;
}

export function SudoCredentialCard({ hostId }: SudoCredentialCardProps) {
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [open, setOpen] = useState(false);
  const [password, setPassword] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setConfigured(null);
    setError(null);
    ipc<boolean>("has_sudo_password", { id: hostId })
      .then((value) => {
        if (active) setConfigured(value);
      })
      .catch((err) => {
        if (active) {
          setConfigured(false);
          setError(errorMessage(err));
        }
      });
    return () => {
      active = false;
    };
  }, [hostId]);

  async function save() {
    if (!password) return;
    setSaving(true);
    setError(null);
    try {
      await ipc<void>("set_sudo_password", { id: hostId, password });
      setPassword("");
      setConfigured(true);
      setOpen(false);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  async function clear() {
    setError(null);
    try {
      await ipc<void>("clear_sudo_password", { id: hostId });
      setConfigured(false);
    } catch (err) {
      setError(errorMessage(err));
    }
  }

  return (
    <div className={styles.card}>
      <div className={styles.info}>
        <span className={styles.label}>
          <KeyRound size={12} aria-hidden="true" />
          Credencial sudo
        </span>
        <span className={styles.status}>
          {configured === null
            ? "verificando..."
            : configured
              ? "Senha armazenada no keyring do sistema"
              : "Nenhuma senha configurada"}
        </span>
        {error && <span className={styles.error}>{error}</span>}
      </div>

      <div className={styles.actions}>
        <Badge tone={configured ? "accent" : "neutral"}>
          {configured ? "configurada" : "ausente"}
        </Badge>
        <Button
          size="sm"
          onClick={() => {
            setPassword("");
            setError(null);
            setOpen(true);
          }}
        >
          Configurar
        </Button>
        {configured && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void clear()}
            aria-label="Remover senha sudo"
          >
            <Trash2 size={13} aria-hidden="true" />
          </Button>
        )}
      </div>

      <Dialog
        open={open}
        onOpenChange={setOpen}
        title="Credencial sudo"
        description="Senha usada para operações privilegiadas nesta máquina."
        size="sm"
        footer={
          <>
            <Button onClick={() => setOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void save()}
              loading={saving}
              disabled={!password}
            >
              Salvar
            </Button>
          </>
        }
      >
        <Field
          label="Senha"
          htmlFor="sudo-password"
          hint="Armazenada apenas no keyring do sistema, nunca no banco."
        >
          <Input
            id="sudo-password"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoFocus
          />
        </Field>
        {error && <p className={styles.error}>{error}</p>}
      </Dialog>
    </div>
  );
}
