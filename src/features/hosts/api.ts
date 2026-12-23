import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type {
  Host,
  HostInput,
  SshConfigPreview,
  SystemUsersReport,
  TimedSudoGrant,
} from "@/lib/types";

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

export function useDeleteHosts() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (ids: string[]) => ipc<number>("delete_hosts", { ids }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: hostsKey }),
  });
}

export function useSshConfigPreview(enabled: boolean) {
  return useQuery({
    queryKey: ["ssh-config", "preview"],
    queryFn: () => ipc<SshConfigPreview>("read_ssh_config"),
    enabled,
  });
}

export function useExportSshConfig(enabled: boolean) {
  return useQuery({
    queryKey: ["ssh-config", "export"],
    queryFn: () => ipc<string>("export_ssh_config"),
    enabled,
  });
}

export function useImportHosts() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (inputs: HostInput[]) => {
      const created: Host[] = [];
      for (const input of inputs) {
        created.push(await ipc<Host>("create_host", { input }));
      }
      return created;
    },
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: hostsKey }),
  });
}

export function useSystemUsers(hostId: string) {
  return useQuery({
    queryKey: ["system-users", hostId],
    queryFn: () => ipc<SystemUsersReport>("list_system_users", { id: hostId }),
  });
}

export function useSetUserSudo(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ username, enabled }: { username: string; enabled: boolean }) =>
      ipc<void>("set_user_sudo", { hostId, username, enabled }),
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["system-users", hostId] }),
  });
}

export function useTimedSudo(hostId: string) {
  return useQuery({
    queryKey: ["timed-sudo", hostId],
    queryFn: () => ipc<TimedSudoGrant[]>("list_timed_sudo", { hostId }),
    refetchInterval: 60_000,
  });
}

export function useGrantTimedSudo(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ username, minutes }: { username: string; minutes: number }) =>
      ipc<void>("grant_timed_sudo", { hostId, username, minutes }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["timed-sudo", hostId] });
      void queryClient.invalidateQueries({ queryKey: ["system-users", hostId] });
    },
  });
}

export function useCancelTimedSudo(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (username: string) => ipc<void>("cancel_timed_sudo", { hostId, username }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["timed-sudo", hostId] });
      void queryClient.invalidateQueries({ queryKey: ["system-users", hostId] });
    },
  });
}
