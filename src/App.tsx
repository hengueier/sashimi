import { AppShell } from "./components/AppShell";
import { HostsPage } from "./features/hosts/HostsPage";

function App() {
  return (
    <AppShell>
      <HostsPage />
    </AppShell>
  );
}

export default App;
