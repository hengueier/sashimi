import { useState } from "react";
import { Pencil, Plus, RefreshCw, ScrollText, Trash2 } from "lucide-react";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { Field } from "@/ui/Field/Field";
import { Input, Textarea } from "@/ui/Input/Input";
import { errorMessage } from "@/lib/ipc";
import type { Snippet } from "@/lib/types";
import {
  useCreateSnippet,
  useDeleteSnippet,
  useSnippets,
  useUpdateSnippet,
} from "./api";
import styles from "./SnippetsPage.module.scss";

export function SnippetsPage() {
  const snippets = useSnippets();
  const createSnippet = useCreateSnippet();
  const updateSnippet = useUpdateSnippet();
  const deleteSnippet = useDeleteSnippet();

  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Snippet | null>(null);
  const [name, setName] = useState("");
  const [command, setCommand] = useState("");
  const [formError, setFormError] = useState<string | null>(null);

  const [deleting, setDeleting] = useState<Snippet | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const saving = createSnippet.isPending || updateSnippet.isPending;

  function openCreate() {
    setEditing(null);
    setName("");
    setCommand("");
    setFormError(null);
    setFormOpen(true);
  }

  function openEdit(snippet: Snippet) {
    setEditing(snippet);
    setName(snippet.name);
    setCommand(snippet.command);
    setFormError(null);
    setFormOpen(true);
  }

  async function submit() {
    setFormError(null);
    try {
      const input = { name, command };
      if (editing) {
        await updateSnippet.mutateAsync({ id: editing.id, input });
      } else {
        await createSnippet.mutateAsync(input);
      }
      setFormOpen(false);
    } catch (err) {
      setFormError(errorMessage(err));
    }
  }

  async function confirmDelete() {
    if (!deleting) return;
    setDeleteError(null);
    try {
      await deleteSnippet.mutateAsync(deleting.id);
      setDeleting(null);
    } catch (err) {
      setDeleteError(errorMessage(err));
    }
  }

  return (
    <section className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Snippets</h1>
          <p className={styles.subtitle}>Comandos salvos para reutilizar no runner.</p>
        </div>
        <Button variant="primary" onClick={openCreate}>
          <Plus size={14} aria-hidden="true" />
          Novo snippet
        </Button>
      </header>

      {snippets.isLoading && <p className={styles.muted}>Carregando snippets...</p>}

      {snippets.isError && (
        <div className={styles.errorBox}>
          <span>Não foi possível listar: {errorMessage(snippets.error)}</span>
          <Button size="sm" onClick={() => void snippets.refetch()}>
            <RefreshCw size={13} aria-hidden="true" />
            Tentar de novo
          </Button>
        </div>
      )}

      {snippets.data && snippets.data.length === 0 && (
        <EmptyState
          icon={ScrollText}
          title="Nenhum snippet salvo"
          description="Salve comandos frequentes para não digitar de novo."
          action={
            <Button variant="primary" onClick={openCreate}>
              <Plus size={14} aria-hidden="true" />
              Criar snippet
            </Button>
          }
        />
      )}

      <div className={styles.list}>
        {snippets.data?.map((snippet) => (
          <article key={snippet.id} className={styles.card}>
            <div className={styles.main}>
              <span className={styles.name}>{snippet.name}</span>
              <code className={styles.command}>{snippet.command}</code>
            </div>
            <div className={styles.actions}>
              <Button size="sm" variant="ghost" onClick={() => openEdit(snippet)}>
                <Pencil size={13} aria-hidden="true" />
                Editar
              </Button>
              <Button
                size="sm"
                variant="ghost"
                aria-label={`Excluir ${snippet.name}`}
                onClick={() => {
                  setDeleteError(null);
                  setDeleting(snippet);
                }}
              >
                <Trash2 size={13} aria-hidden="true" />
              </Button>
            </div>
          </article>
        ))}
      </div>

      <Dialog
        open={formOpen}
        onOpenChange={setFormOpen}
        title={editing ? "Editar snippet" : "Novo snippet"}
        size="sm"
        footer={
          <>
            <Button onClick={() => setFormOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void submit()}
              loading={saving}
              disabled={!name.trim() || !command.trim()}
            >
              Salvar
            </Button>
          </>
        }
      >
        <div className={styles.form}>
          <Field label="Nome" htmlFor="snippet-name">
            <Input
              id="snippet-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="uptime"
            />
          </Field>
          <Field label="Comando" htmlFor="snippet-command">
            <Textarea
              id="snippet-command"
              rows={4}
              value={command}
              onChange={(event) => setCommand(event.target.value)}
              placeholder="uptime -p && df -h"
              className={styles.mono}
              spellCheck={false}
            />
          </Field>
          {formError && <p className={styles.errorText}>{formError}</p>}
        </div>
      </Dialog>

      <Dialog
        open={deleting !== null}
        onOpenChange={(open) => {
          if (!open) setDeleting(null);
        }}
        title="Excluir snippet"
        description={deleting ? `Remover "${deleting.name}"?` : undefined}
        size="sm"
        footer={
          <>
            <Button onClick={() => setDeleting(null)} disabled={deleteSnippet.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmDelete()}
              loading={deleteSnippet.isPending}
            >
              Excluir
            </Button>
          </>
        }
      >
        <p className={styles.muted}>Essa ação não pode ser desfeita.</p>
        {deleteError && <p className={styles.errorText}>{deleteError}</p>}
      </Dialog>
    </section>
  );
}
