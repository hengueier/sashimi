import { useState } from "react";
import { AppShell } from "./components/AppShell";
import { HostsPage } from "./features/hosts/HostsPage";
import { KeysPage } from "./features/keys/KeysPage";
import { RunnerPage } from "./features/runner/RunnerPage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { SnippetsPage } from "./features/snippets/SnippetsPage";

type Section = "hosts" | "runner" | "keys" | "snippets" | "settings";

const sections: Section[] = ["hosts", "runner", "keys", "snippets", "settings"];

function App() {
  const [section, setSection] = useState<Section>("hosts");

  return (
    <AppShell
      active={section}
      onNavigate={(id) => {
        if (sections.includes(id as Section)) {
          setSection(id as Section);
        }
      }}
    >
      {section === "hosts" && <HostsPage />}
      {section === "runner" && <RunnerPage />}
      {section === "keys" && <KeysPage />}
      {section === "snippets" && <SnippetsPage />}
      {section === "settings" && <SettingsPage />}
    </AppShell>
  );
}

export default App;
