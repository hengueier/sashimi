import type { ReactNode } from "react";
import {
  FolderOpen,
  KeyRound,
  ScrollText,
  Server,
  Settings,
  TerminalSquare,
  type LucideIcon,
} from "lucide-react";
import { isTauri } from "@/lib/ipc";
import styles from "./AppShell.module.scss";

interface NavItem {
  id: string;
  label: string;
  icon: LucideIcon;
  enabled: boolean;
}

const navItems: NavItem[] = [
  { id: "hosts", label: "Máquinas", icon: Server, enabled: true },
  { id: "runner", label: "Execuções", icon: TerminalSquare, enabled: true },
  { id: "keys", label: "Chaves SSH", icon: KeyRound, enabled: false },
  { id: "files", label: "Arquivos", icon: FolderOpen, enabled: false },
  { id: "snippets", label: "Snippets", icon: ScrollText, enabled: false },
  { id: "settings", label: "Configurações", icon: Settings, enabled: false },
];

interface AppShellProps {
  active: string;
  onNavigate: (id: string) => void;
  children: ReactNode;
}

export function AppShell({ active, onNavigate, children }: AppShellProps) {
  return (
    <div className={styles.shell}>
      <aside className={styles.sidebar}>
        <div className={styles.brand}>
          <svg className={styles.brandMark} viewBox="0 0 1024 1024" aria-hidden="true">
            <rect width="1024" height="1024" rx="224" className={styles.brandMarkBg} />
            <g className={styles.brandMarkEdges} strokeWidth="44" strokeLinecap="round">
              <line x1="512" y1="312" x2="316" y2="628" />
              <line x1="512" y1="312" x2="708" y2="628" />
              <line x1="316" y1="628" x2="708" y2="628" />
            </g>
            <g className={styles.brandMarkNodes}>
              <circle cx="512" cy="312" r="92" />
              <circle cx="316" cy="628" r="92" />
              <circle cx="708" cy="628" r="92" />
            </g>
          </svg>
          <span>Cluster Buddy</span>
        </div>

        <nav className={styles.nav} aria-label="Seções">
          {navItems.map(({ id, label, icon: Icon, enabled }) => (
            <button
              key={id}
              type="button"
              className={`${styles.navItem} ${id === active ? styles.navItemActive : ""}`}
              disabled={!enabled}
              title={enabled ? undefined : "Em breve"}
              onClick={() => {
                if (enabled) onNavigate(id);
              }}
            >
              <Icon size={15} aria-hidden="true" />
              <span>{label}</span>
              {!enabled && <span className={styles.soon}>em breve</span>}
            </button>
          ))}
        </nav>

        <div className={styles.footer}>
          <span className={styles.version}>v0.1.0</span>
          {!isTauri() && <span className={styles.demo}>modo demo</span>}
        </div>
      </aside>

      <main className={styles.main}>{children}</main>
    </div>
  );
}
