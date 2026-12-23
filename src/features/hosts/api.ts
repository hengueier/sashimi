import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type { Host, HostInput } from "@/lib/types";

export const hostsKey = ["hosts"] as const;

export function useHosts() {
  return useQuery({
    queryKey: hostsKey,
    queryFn: () => ipc<Host[]>("list_hosts"),
  });
}

export function useCreateHost() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: HostInput) => ipc<Host>("create_host", { input }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: hostsKey }),
  });
}

export function useUpdateHost() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: HostInput }) =>
      ipc<Host>("update_host", { id, input }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: hostsKey }),
  });
}

export function useDeleteHost() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => ipc<void>("delete_host", { id }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: hostsKey }),
  });
}
