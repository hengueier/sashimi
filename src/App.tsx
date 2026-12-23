import { useState } from "react";
import { AppShell } from "./components/AppShell";
import { HostsPage } from "./features/hosts/HostsPage";
import { RunnerPage } from "./features/runner/RunnerPage";

type Section = "hosts" | "runner";

function App() {
  const [section, setSection] = useState<Section>("hosts");

  return (
    <AppShell
      active={section}
      onNavigate={(id) => {
        if (id === "hosts" || id === "runner") {
          setSection(id);
        }
      }}
    >
      {section === "hosts" ? <HostsPage /> : <RunnerPage />}
    </AppShell>
  );
}

export default App;
