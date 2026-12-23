import { useState } from "react";
import { ChevronUp, FileText, Folder, RefreshCw } from "lucide-react";
import { Button } from "@/ui/Button/Button";
import { Dialog } from "@/ui/Dialog/Dialog";
import { Textarea } from "@/ui/Input/Input";
import { errorMessage } from "@/lib/ipc";
import type { RemoteFile } from "@/lib/types";
import { useRemoteDir, useRemoteFileContent, useWriteRemoteFile } from "./api";
import styles from "./HostFilesTab.module.scss";

export function HostFilesTab({ hostId }: { hostId: string }) {
  const [path, setPath] = useState("~");
  const dir = useRemoteDir(hostId, path);

  const [editingPath, setEditingPath] = useState<string | null>(null);
  const file = useRemoteFileContent(hostId, editingPath);
  const writeFile = useWriteRemoteFile(hostId);
  const [draft, setDraft] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);

  const listing = dir.data;
  const parent = listing ? parentPath(listing.path) : null;

  function openFile(entry: RemoteFile) {
    setEditingPath(entry.path);
    setDraft(null);
    setSaveError(null);
  }

  function closeEditor() {
    setEditingPath(null);
    setDraft(null);
    setSaveError(null);
  }

  async function save() {
    if (!editingPath || draft === null) return;
    setSaveError(null);
    try {
      await writeFile.mutateAsync({ path: editingPath, content: draft });
      closeEditor();
    } catch (err) {
      setSaveError(errorMessage(err));
    }
  }

  return (
    <div className={styles.wrapper}>
      <div className={styles.toolbar}>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => parent && setPath(parent)}
          disabled={!parent}
          title="Subir diretório"
        >
          <ChevronUp size={14} aria-hidden="true" />
          Subir
        </Button>

        <nav className={styles.breadcrumb} aria-label="Caminho">
          {breadcrumbs(listing?.path ?? path).map((crumb) => (
            <button
              key={crumb.path}
              type="button"
              className={styles.crumb}
              onClick={() => setPath(crumb.path)}
            >
              {crumb.label}
            </button>
          ))}
        </nav>

        <Button
          size="sm"
          variant="ghost"
          onClick={() => void dir.refetch()}
          loading={dir.isFetching}
          aria-label="Atualizar diretório"
        >
          <RefreshCw size={13} aria-hidden="true" />
        </Button>
      </div>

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
            <button
              key={entry.path}
              type="button"
              className={styles.row}
              onClick={() => (entry.kind === "dir" ? setPath(entry.path) : openFile(entry))}
            >
              {entry.kind === "dir" ? (
                <Folder size={14} className={styles.dirIcon} aria-hidden="true" />
              ) : (
                <FileText size={14} className={styles.fileIcon} aria-hidden="true" />
              )}
              <span className={styles.name}>{entry.name}</span>
              <span className={styles.size}>
                {entry.kind === "dir" ? "" : formatSize(entry.size)}
              </span>
            </button>
          ))}
        </div>
      )}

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
              onClick={() => void save()}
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

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
