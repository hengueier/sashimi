import { useState, type ReactNode } from "react";
import {
  FolderOpen,
  KeyRound,
  ScrollText,
  Server,
  Settings,
  TerminalSquare,
  type LucideIcon,
} from "lucide-react";
import markUrl from "@/assets/sashimi-mark.svg";
import { isTauri } from "@/lib/ipc";
import { applyTheme, getStoredTheme, themes, type ThemeId } from "@/lib/themes";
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
  const [theme, setTheme] = useState<ThemeId>(() => getStoredTheme());

  return (
    <div className={styles.shell}>
      <aside className={styles.sidebar}>
        <div className={styles.brand}>
          <img src={markUrl} className={styles.brandMark} alt="" aria-hidden="true" />
          <span>Sashimi</span>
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
          <div className={styles.footerMeta}>
            <span className={styles.version}>v0.1.0</span>
            {!isTauri() && <span className={styles.demo}>modo demo</span>}
          </div>
          <select
            className={styles.themeSelect}
            value={theme}
            onChange={(event) => {
              const id = event.target.value as ThemeId;
              setTheme(id);
              applyTheme(id);
            }}
            aria-label="Tema"
          >
            {themes.map(({ id, label, mode }) => (
              <option key={id} value={id}>
                {label} · {mode === "dark" ? "escuro" : "claro"}
              </option>
            ))}
          </select>
        </div>
      </aside>

      <main className={styles.main}>{children}</main>
    </div>
  );
}
