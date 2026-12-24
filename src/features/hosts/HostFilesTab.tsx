import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ChevronUp,
  Download,
  FilePlus,
  FileText,
  Folder,
  FolderPlus,
  Pencil,
  RefreshCw,
  Trash2,
  Upload,
} from "lucide-react";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { Field } from "@/ui/Field/Field";
import { Input, Textarea } from "@/ui/Input/Input";
import { errorMessage, isTauri } from "@/lib/ipc";
import type { RemoteFile, TransferDirection, TransferProgressEvent } from "@/lib/types";
import {
  useCreateRemoteDir,
  useCreateRemoteFile,
  useDeleteRemotePath,
  useDownloadRemoteFile,
  useRemoteDir,
  useRemoteFileContent,
  useRenameRemotePath,
  useUploadRemoteFile,
  useWriteRemoteFile,
} from "./api";
import styles from "./HostFilesTab.module.scss";

type NameDialog =
  | { kind: "mkdir" }
  | { kind: "newFile" }
  | { kind: "rename"; entry: RemoteFile };

interface TransferState {
  id: string;
  direction: TransferDirection;
  name: string;
  transferred: number;
  total: number;
}

export function HostFilesTab({ hostId }: { hostId: string }) {
  const [path, setPath] = useState("~");
  const dir = useRemoteDir(hostId, path);

  const [editingPath, setEditingPath] = useState<string | null>(null);
  const file = useRemoteFileContent(hostId, editingPath);
  const writeFile = useWriteRemoteFile(hostId);
  const createFile = useCreateRemoteFile(hostId);
  const createDir = useCreateRemoteDir(hostId);
  const renamePath = useRenameRemotePath(hostId);
  const deletePath = useDeleteRemotePath(hostId);
  const uploadFile = useUploadRemoteFile(hostId);
  const downloadFile = useDownloadRemoteFile(hostId);

  const [draft, setDraft] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [nameDialog, setNameDialog] = useState<NameDialog | null>(null);
  const [nameValue, setNameValue] = useState("");
  const [nameError, setNameError] = useState<string | null>(null);

  const [deleting, setDeleting] = useState<RemoteFile | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const [overwrite, setOverwrite] = useState<{
    localPath: string;
    remoteDir: string;
    name: string;
  } | null>(null);
  const [overwriteError, setOverwriteError] = useState<string | null>(null);

  const [transfer, setTransfer] = useState<TransferState | null>(null);

  const listing = dir.data;
  const currentPath = listing?.path ?? path;
  const parent = listing ? parentPath(listing.path) : null;
  const busy = transfer !== null;
  const nameBusy = createDir.isPending || createFile.isPending || renamePath.isPending;

  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = listen<TransferProgressEvent>("sftp-transfer", (event) => {
      const payload = event.payload;
      setTransfer((current) => {
        if (!current || current.id !== payload.transferId) return current;
        return {
          ...current,
          transferred: payload.transferred,
          total: payload.total || current.total,
        };
      });
    });
    return () => {
      void unlisten.then((off) => off());
    };
  }, []);

  function openFile(entry: RemoteFile) {
    setEditingPath(entry.path);
    setDraft(null);
    setSaveError(null);
    setActionError(null);
  }

  function closeEditor() {
    setEditingPath(null);
    setDraft(null);
    setSaveError(null);
  }

  async function saveDraft() {
    if (!editingPath || draft === null) return;
    setSaveError(null);
    try {
      await writeFile.mutateAsync({ path: editingPath, content: draft });
      closeEditor();
    } catch (err) {
      setSaveError(errorMessage(err));
    }
  }

  function openNameDialog(dialog: NameDialog) {
    setActionError(null);
    setNameError(null);
    setNameValue(dialog.kind === "rename" ? dialog.entry.name : "");
    setNameDialog(dialog);
  }

  function closeNameDialog() {
    setNameDialog(null);
    setNameValue("");
    setNameError(null);
  }

  async function submitNameDialog() {
    if (!nameDialog) return;
    const value = nameValue.trim();
    if (!value) {
      setNameError("Informe um nome.");
      return;
    }
    if (value === "." || value === ".." || value.includes("/")) {
      setNameError("Use um nome sem / e diferente de . ou ..");
      return;
    }
    setNameError(null);
    try {
      if (nameDialog.kind === "mkdir") {
        await createDir.mutateAsync({ parentPath: currentPath, name: value });
      } else if (nameDialog.kind === "newFile") {
        const createdPath = await createFile.mutateAsync({
          parentPath: currentPath,
          name: value,
        });
        closeNameDialog();
        openFile({ name: value, path: createdPath, kind: "file", size: 0 });
        return;
      } else {
        await renamePath.mutateAsync({ path: nameDialog.entry.path, newName: value });
      }
      closeNameDialog();
    } catch (err) {
      setNameError(errorMessage(err));
    }
  }

  async function confirmDelete() {
    if (!deleting) return;
    setDeleteError(null);
    try {
      await deletePath.mutateAsync(deleting.path);
      setDeleting(null);
    } catch (err) {
      setDeleteError(errorMessage(err));
    }
  }

  async function uploadFileTo(localPath: string, remoteDir: string, name: string) {
    const transferId = crypto.randomUUID();
    setTransfer({
      id: transferId,
      direction: "upload",
      name,
      transferred: 0,
      total: 0,
    });
    try {
      await uploadFile.mutateAsync({ localPath, remoteDir, transferId });
    } finally {
      setTransfer(null);
    }
  }

  async function startUpload() {
    if (!isTauri() || busy) return;
    setActionError(null);
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: "Escolher arquivo para enviar",
      });
      if (typeof selected !== "string") return;
      const name = fileNameFromPath(selected);
      const existing = listing?.entries.find((entry) => entry.name === name);
      if (existing?.kind === "dir") {
        setActionError("Já existe uma pasta com esse nome.");
        return;
      }
      if (existing) {
        setOverwriteError(null);
        setOverwrite({ localPath: selected, remoteDir: currentPath, name });
        return;
      }
      await uploadFileTo(selected, currentPath, name);
    } catch (err) {
      setActionError(errorMessage(err));
    }
  }

  async function confirmOverwrite() {
    if (!overwrite) return;
    setOverwriteError(null);
    try {
      await uploadFileTo(overwrite.localPath, overwrite.remoteDir, overwrite.name);
      setOverwrite(null);
    } catch (err) {
      setOverwriteError(errorMessage(err));
    }
  }

  async function startDownload(entry: RemoteFile) {
    if (!isTauri() || busy) return;
    setActionError(null);
    try {
      const target = await save({
        defaultPath: entry.name,
        title: "Salvar arquivo como",
      });
      if (typeof target !== "string") return;
      const transferId = crypto.randomUUID();
      setTransfer({
        id: transferId,
        direction: "download",
        name: entry.name,
        transferred: 0,
        total: entry.size,
      });
      try {
        await downloadFile.mutateAsync({
          remotePath: entry.path,
          localPath: target,
          transferId,
        });
      } finally {
        setTransfer(null);
      }
    } catch (err) {
      setActionError(errorMessage(err));
    }
  }

  const nameTitle =
    nameDialog?.kind === "mkdir"
      ? "Nova pasta"
      : nameDialog?.kind === "newFile"
        ? "Novo arquivo"
        : "Renomear";
  const nameLabel =
    nameDialog?.kind === "mkdir"
      ? "Nome da pasta"
      : nameDialog?.kind === "newFile"
        ? "Nome do arquivo"
        : "Novo nome";
  const nameDescription =
    nameDialog?.kind === "rename"
      ? `Renomear "${nameDialog.entry.name}" em ${currentPath}`
      : `Criado em ${currentPath}`;

  return (
    <div className={styles.wrapper}>
      <div className={styles.toolbar}>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => parent && setPath(parent)}
          disabled={!parent || busy}
          title="Subir diretório"
        >
          <ChevronUp size={14} aria-hidden="true" />
          Subir
        </Button>

        <nav className={styles.breadcrumb} aria-label="Caminho">
          {breadcrumbs(currentPath).map((crumb) => (
            <button
              key={crumb.path}
              type="button"
              className={styles.crumb}
              onClick={() => setPath(crumb.path)}
              disabled={busy}
            >
              {crumb.label}
            </button>
          ))}
        </nav>

        <div className={styles.actions}>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => openNameDialog({ kind: "mkdir" })}
            disabled={busy || dir.isLoading}
            title="Criar pasta"
          >
            <FolderPlus size={14} aria-hidden="true" />
            Nova pasta
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => openNameDialog({ kind: "newFile" })}
            disabled={busy || dir.isLoading}
            title="Criar arquivo"
          >
            <FilePlus size={14} aria-hidden="true" />
            Novo arquivo
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void startUpload()}
            disabled={!isTauri() || busy || dir.isLoading}
            title={isTauri() ? "Enviar arquivo" : "Disponível no app desktop"}
          >
            <Upload size={14} aria-hidden="true" />
            Enviar
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void dir.refetch()}
            loading={dir.isFetching}
            disabled={busy}
            aria-label="Atualizar diretório"
            title="Atualizar diretório"
          >
            <RefreshCw size={13} aria-hidden="true" />
          </Button>
        </div>
      </div>

      {transfer && <TransferBanner transfer={transfer} />}

      {actionError && (
        <div className={styles.errorBox}>
          <span>{actionError}</span>
          <Button size="sm" onClick={() => setActionError(null)}>
            Fechar
          </Button>
        </div>
      )}

      {dir.isError && (
        <div className={styles.errorBox}>
          <span>Não foi possível listar: {errorMessage(dir.error)}</span>
          <Button size="sm" onClick={() => void dir.refetch()}>
            Tentar de novo
          </Button>
        </div>
      )}

      {dir.isLoading && <p className={styles.muted}>Listando {path}...</p>}

      {listing && listing.entries.length === 0 && (
        <p className={styles.muted}>Diretório vazio.</p>
      )}

      {listing && listing.entries.length > 0 && (
        <div className={styles.list}>
          {listing.entries.map((entry) => (
            <div key={entry.path} className={styles.row}>
              <button
                type="button"
                className={styles.entry}
                onClick={() => (entry.kind === "dir" ? setPath(entry.path) : openFile(entry))}
              >
                {entry.kind === "dir" ? (
                  <Folder size={14} className={styles.dirIcon} aria-hidden="true" />
                ) : (
                  <FileText size={14} className={styles.fileIcon} aria-hidden="true" />
                )}
                <span className={styles.name} title={entry.name}>
                  {entry.name}
                </span>
                <span className={styles.size}>
                  {entry.kind === "dir" ? "" : formatSize(entry.size)}
                </span>
              </button>
              <div className={styles.rowActions}>
                {entry.kind !== "dir" && (
                  <button
                    type="button"
                    className={styles.iconAction}
                    title={isTauri() ? "Baixar arquivo" : "Disponível no app desktop"}
                    aria-label={`Baixar ${entry.name}`}
                    disabled={!isTauri() || busy}
                    onClick={() => void startDownload(entry)}
                  >
                    <Download size={14} aria-hidden="true" />
                  </button>
                )}
                <button
                  type="button"
                  className={styles.iconAction}
                  title="Renomear"
                  aria-label={`Renomear ${entry.name}`}
                  disabled={busy}
                  onClick={() => openNameDialog({ kind: "rename", entry })}
                >
                  <Pencil size={14} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className={`${styles.iconAction} ${styles.dangerAction}`}
                  title="Excluir"
                  aria-label={`Excluir ${entry.name}`}
                  disabled={busy}
                  onClick={() => {
                    setDeleteError(null);
                    setDeleting(entry);
                  }}
                >
                  <Trash2 size={14} aria-hidden="true" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <Dialog
        open={nameDialog !== null}
        onOpenChange={(open) => {
          if (!open) closeNameDialog();
        }}
        title={nameTitle}
        description={nameDescription}
        size="sm"
        footer={
          <>
            <Button onClick={closeNameDialog} disabled={nameBusy}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void submitNameDialog()}
              loading={nameBusy}
            >
              {nameDialog?.kind === "rename" ? "Renomear" : "Criar"}
            </Button>
          </>
        }
      >
        <Field label={nameLabel} htmlFor="remote-entry-name" error={nameError ?? undefined}>
          <Input
            id="remote-entry-name"
            autoFocus
            value={nameValue}
            invalid={nameError !== null}
            disabled={nameBusy}
            onChange={(event) => setNameValue(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void submitNameDialog();
              }
            }}
          />
        </Field>
      </Dialog>

      <Dialog
        open={deleting !== null}
        onOpenChange={(open) => {
          if (!open && !deletePath.isPending) setDeleting(null);
        }}
        title={deleting?.kind === "dir" ? "Excluir pasta" : "Excluir arquivo"}
        description={
          deleting?.kind === "dir"
            ? `"${deleting?.name}" e todo o conteúdo dentro dela serão excluídos permanentemente.`
            : `"${deleting?.name}" será excluído permanentemente.`
        }
        size="sm"
        footer={
          <>
            <Button onClick={() => setDeleting(null)} disabled={deletePath.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmDelete()}
              loading={deletePath.isPending}
            >
              Excluir
            </Button>
          </>
        }
      >
        {deleteError && <p className={styles.errorText}>{deleteError}</p>}
      </Dialog>

      <Dialog
        open={overwrite !== null}
        onOpenChange={(open) => {
          if (!open && !uploadFile.isPending) setOverwrite(null);
        }}
        title="Substituir arquivo"
        description={
          overwrite
            ? `Já existe "${overwrite.name}" em ${overwrite.remoteDir}. Deseja sobrescrever?`
            : ""
        }
        size="sm"
        footer={
          <>
            <Button onClick={() => setOverwrite(null)} disabled={uploadFile.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              onClick={() => void confirmOverwrite()}
              loading={uploadFile.isPending}
            >
              Substituir
            </Button>
          </>
        }
      >
        {overwriteError && <p className={styles.errorText}>{overwriteError}</p>}
      </Dialog>

      <Dialog
        open={editingPath !== null}
        onOpenChange={(open) => {
          if (!open) closeEditor();
        }}
        title={editingPath ?? ""}
        description="Editor remoto. O arquivo é sobrescrito ao salvar."
        footer={
          <>
            <Button onClick={closeEditor} disabled={writeFile.isPending}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              onClick={() => void saveDraft()}
              loading={writeFile.isPending}
              disabled={draft === null}
            >
              Salvar
            </Button>
          </>
        }
      >
        {file.isLoading && <p className={styles.muted}>Lendo arquivo...</p>}
        {file.isError && <p className={styles.errorText}>{errorMessage(file.error)}</p>}
        {file.data !== undefined && (
          <Textarea
            rows={16}
            value={draft ?? file.data}
            onChange={(event) => setDraft(event.target.value)}
            className={styles.editor}
            spellCheck={false}
          />
        )}
        {saveError && <p className={styles.errorText}>{saveError}</p>}
      </Dialog>
    </div>
  );
}

function TransferBanner({ transfer }: { transfer: TransferState }) {
  const progress = transferPercent(transfer);
  const label = transfer.direction === "upload" ? "Enviando" : "Baixando";
  return (
    <div className={styles.transferBanner} role="status" aria-live="polite">
      <div className={styles.transferMeta}>
        <span>
          {label} <strong>{transfer.name}</strong>
        </span>
        <span className={styles.transferPercent}>{progress}%</span>
      </div>
      <div className={styles.progressTrack}>
        <div className={styles.progressFill} style={{ width: `${progress}%` }} />
      </div>
    </div>
  );
}

function transferPercent(transfer: TransferState): number {
  if (transfer.total <= 0) return 0;
  return Math.min(100, Math.max(0, Math.round((transfer.transferred / transfer.total) * 100)));
}

function breadcrumbs(path: string): { label: string; path: string }[] {
  if (!path.startsWith("/")) {
    return [{ label: path, path }];
  }
  const crumbs = [{ label: "/", path: "/" }];
  let current = "";
  for (const part of path.split("/").filter(Boolean)) {
    current += `/${part}`;
    crumbs.push({ label: part, path: current });
  }
  return crumbs;
}

function parentPath(path: string): string | null {
  if (!path.startsWith("/") || path === "/") return null;
  const trimmed = path.replace(/\/+$/, "");
  const index = trimmed.lastIndexOf("/");
  return index <= 0 ? "/" : trimmed.slice(0, index);
}

function fileNameFromPath(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
