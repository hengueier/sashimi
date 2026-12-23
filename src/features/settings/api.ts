import { useQuery } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type { AuditEvent } from "@/lib/types";

export function useAuditEvents(limit = 100) {
  return useQuery({
    queryKey: ["audit-events", limit],
    queryFn: () => ipc<AuditEvent[]>("list_audit_events", { limit }),
  });
}
