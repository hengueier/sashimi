import { useEffect, useMemo, useState } from "react";
import { Download, KeyRound, Pencil, Plus, RefreshCw, Server, Trash2, Upload } from "lucide-react";
import { Badge } from "@/ui/Badge/Badge";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { EmptyState } from "@/ui/EmptyState/EmptyState";
import { errorMessage } from "@/lib/ipc";
import type { Host } from "@/lib/types";
import { useDeleteHost, useDeleteHosts, useHosts } from "./api";
import { ExportSshConfigDialog } from "./ExportSshConfigDialog";
import { HostDetailPage } from "./HostDetailPage";
import { HostFormDialog } from "./HostFormDialog";
import { ImportSshConfigDialog } from "./ImportSshConfigDialog";
import { StatusPanel } from "./StatusPanel";
import styles from "./HostsPage.module.scss";

export function HostsPage() {
  const hosts = useHosts();
  const deleteHost = useDeleteHost();
  const deleteHosts = useDeleteHosts();
  const [formOpen, setFormOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const [editing, setEditing] = useState<Host | null>(null);
  const [deleting, setDeleting] = useState<Host | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [selectionMode, setSelectionMode] = useState(false);
  const [selectedHostId, setSelectedHostId] = useState<string | null>(null);
  const [batchOpen, setBatchOpen] = useState(false);
  const [batchError, setBatchError] = useState<string | null>(null);

  const data = useMemo(() => hosts.data ?? [], [hosts.data]);

  useEffect(() => {
    setSelected((current) => {
      const valid = new Set(data.map((host) => host.id));
      const next = new Set([...current].filter((id) => valid.has(id)));
      return next.size === current.size ? current : next;
    });
  }, [data]);

  function openCreate() {
    setEditing(null);
    setFormOpen(true);
  }

  function openEdit(host: Host) {
    setEditing(host);
    setFormOpen(true);
  }

  function openDelete(host: Host) {
    setDeleteError(null);
    setDeleting(host);
  }

  async function confirmDelete() {
    if (!deleting) return;
    try {
      await deleteHost.mutateAsync(deleting.id);
      setDeleting(null);
    } catch (error) {
      setDeleteError(errorMessage(error));
    }
  }

  function toggle(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  const count = data.length;
  const allSelected = count > 0 && selected.size === count;
  const someSelected = selected.size > 0 && !allSelected;

  function toggleAll() {
    setSelected(allSelected ? new Set() : new Set(data.map((host) => host.id)));
  }

  function toggleSelectionMode() {
    setSelectionMode((current) => !current);
    setSelected(new Set());
  }

  async function confirmBatchDelete() {
    try {
      await deleteHosts.mutateAsync([...selected]);
      setSelected(new Set());
      setBatchOpen(false);
      setSelectionMode(false);
    } catch (error) {
      setBatchError(errorMessage(error));
    }
  }

  const selectedHost = selectedHostId
    ? data.find((host) => host.id === selectedHostId)
    : undefined;

  if (selectedHost) {
    return <HostDetailPage host={selectedHost} onBack={() => setSelectedHostId(null)} />;
  }

  return (
    <section className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Máquinas</h1>
          <p className={styles.subtitle}>
            {hosts.data
              ? `${count} ${count === 1 ? "máquina registrada" : "máquinas registradas"}`
              : "Inventário de hosts"}
          </p>
        </div>
        <div className={styles.headerActions}>
          <Button onClick={() => setImportOpen(true)}>
            <Download size={14} aria-hidden="true" />
            Importar
          </Button>
          <Button onClick={() => setExportOpen(true)}>
            <Upload size={14} aria-hidden="true" />
            Exportar
          </Button>
          <Button onClick={toggleSelectionMode} disabled={count === 0}>
            {selectionMode ? "Sair da seleção" : "Selecionar"}
          </Button>
          <Button variant="primary" onClick={openCreate}>
            <Plus size={14} aria-hidden="true" />
            Nova máquina
          </Button>
        </div>
      </header>

      {hosts.isError && (
        <div className={styles.error}>
          <span>Não foi possível carregar o inventário: {errorMessage(hosts.error)}</span>
          <Button size="sm" onClick={() => void hosts.refetch()}>
            <RefreshCw size={13} aria-hidden="true" />
            Tentar de novo
          </Button>
        </div>
      )}

      <div className={styles.content}>
        <div className={styles.mainColumn}>
          {hosts.isLoading && <p className={styles.loading}>Carregando inventário...</p>}

          {hosts.data && count === 0 && (
            <EmptyState
              icon={Server}
              title="Nenhuma máquina registrada"
              description="Cadastre o primeiro host para começar a administrar suas máquinas por aqui."
              action={
                <Button variant="primary" onClick={openCreate}>
                  <Plus size={14} aria-hidden="true" />
                  Adicionar máquina
                </Button>
              }
            />
          )}

          {selectionMode && count > 0 && (
            <div className={styles.selectionBar}>
              <span className={styles.selectionCount}>
                {selected.size} {selected.size === 1 ? "selecionada" : "selecionadas"}
              </span>
              <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>
                Limpar seleção
              </Button>
              <Button
                size="sm"
                variant="danger"
                disabled={selected.size === 0}
                onClick={() => {
                  setBatchError(null);
                  setBatchOpen(true);
                }}
              >
                <Trash2 size={13} aria-hidden="true" />
                Excluir
              </Button>
            </div>
          )}

          {hosts.data && count > 0 && (
            <div className={styles.tableWrap}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    {selectionMode && (
                      <th className={styles.checkCell}>
                        <input
                          type="checkbox"
                          className={styles.checkbox}
                          checked={allSelected}
                          ref={(element) => {
                            if (element) {
                              element.indeterminate = someSelected;
                            }
                          }}
                          onChange={toggleAll}
                          aria-label="Selecionar todas as máquinas"
                        />
                      </th>
                    )}
                    <th>Máquina</th>
                    <th>Usuário</th>
                    <th>Autenticação</th>
                    <th>Tags</th>
                    <th>Última conexão</th>
                    <th aria-label="Ações" />
                  </tr>
                </thead>
                <tbody>
                  {hosts.data.map((host) => (
                    <tr key={host.id}>
                      {selectionMode && (
                        <td className={styles.checkCell}>
                          <input
                            type="checkbox"
                            className={styles.checkbox}
                            checked={selected.has(host.id)}
                            onChange={() => toggle(host.id)}
                            aria-label={`Selecionar ${host.label}`}
                          />
                        </td>
                      )}
                      <td>
                        <button
                          type="button"
                          className={styles.hostLink}
                          onClick={() => setSelectedHostId(host.id)}
                        >
                          <span className={styles.hostName}>{host.label}</span>
                          <span className={styles.hostAddress}>
                            {host.hostname}
                            {host.port !== 22 ? `:${host.port}` : ""}
                          </span>
                        </button>
                      </td>
                      <td className={styles.mono}>{host.username}</td>
                      <td>
                        <Badge tone={host.auth_method === "key" ? "accent" : "neutral"}>
                          {host.auth_method === "key" ? (
                            <>
                              <KeyRound size={10} aria-hidden="true" /> chave
                            </>
                          ) : (
                            "senha"
                          )}
                        </Badge>
                      </td>
                      <td>
                        {host.tags.length > 0 ? (
                          <div className={styles.tags}>
                            {host.tags.map((tag) => (
                              <Badge key={tag}>{tag}</Badge>
                            ))}
                          </div>
                        ) : (
                          <span className={styles.muted}>—</span>
                        )}
                      </td>
                      <td className={styles.muted}>
                        {host.last_seen_at
                          ? new Date(host.last_seen_at).toLocaleString("pt-BR")
                          : "nunca"}
                      </td>
                      <td>
                        <div className={styles.actions}>
                          <Button
                            variant="ghost"
                            size="sm"
                            aria-label={`Editar ${host.label}`}
                            onClick={() => openEdit(host)}
                          >
                            <Pencil size={14} aria-hidden="true" />
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            aria-label={`Remover ${host.label}`}
                            onClick={() => openDelete(host)}
                          >
                            <Trash2 size={14} aria-hidden="true" />
                          </Button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
        <StatusPanel hosts={hosts.data ?? []} />
      </div>

      <HostFormDialog open={formOpen} onOpenChange={setFormOpen} host={editing} />

      <ImportSshConfigDialog
        open={importOpen}
        onOpenChange={setImportOpen}
        existingHosts={hosts.data ?? []}
      />

      <ExportSshConfigDialog open={exportOpen} onOpenChange={setExportOpen} />

      <Dialog
        open={deleting !== null}
        onOpenChange={(open) => {
          if (!open) setDeleting(null);
        }}
        title="Remover máquina"
        description="Essa ação remove o host do inventário local."
        size="sm"
        footer={
          <>
            <Button onClick={() => setDeleting(null)} disabled={deleteHost.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmDelete()}
              loading={deleteHost.isPending}
            >
              Remover
            </Button>
          </>
        }
      >
        <p className={styles.confirmText}>
          Tem certeza que deseja remover <strong>{deleting?.label}</strong>?
        </p>
        {deleteError && <p className={styles.dialogError}>{deleteError}</p>}
      </Dialog>

      <Dialog
        open={batchOpen}
        onOpenChange={setBatchOpen}
        title="Excluir máquinas"
        description={`${selected.size} ${selected.size === 1 ? "máquina será removida" : "máquinas serão removidas"} do inventário local.`}
        size="sm"
        footer={
          <>
            <Button onClick={() => setBatchOpen(false)} disabled={deleteHosts.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmBatchDelete()}
              loading={deleteHosts.isPending}
            >
              Excluir {selected.size}
            </Button>
          </>
        }
      >
        <p className={styles.confirmText}>Essa ação não pode ser desfeita.</p>
        {batchError && <p className={styles.dialogError}>{batchError}</p>}
      </Dialog>
    </section>
  );
}
