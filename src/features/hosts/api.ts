import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type {
  Host,
  HostInput,
  RemoteDir,
  RemoteJob,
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

export function useRemoteJobs(hostId: string) {
  return useQuery({
    queryKey: ["remote-jobs", hostId],
    queryFn: () => ipc<RemoteJob[]>("list_remote_jobs", { hostId }),
  });
}

export function useCreateRemoteJob(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      name,
      command,
      runAt,
    }: {
      name: string;
      command: string;
      runAt: number;
    }) => ipc<string>("create_remote_job", { hostId, name, command, runAt }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ["remote-jobs", hostId] }),
  });
}

export function useCancelRemoteJob(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (jobId: string) => ipc<void>("cancel_remote_job", { hostId, jobId }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ["remote-jobs", hostId] }),
  });
}

export function useRunRemoteJobNow(hostId: string) {
  return useMutation({
    mutationFn: (jobId: string) => ipc<void>("run_remote_job_now", { hostId, jobId }),
  });
}

export function useRemoteJobLogs(hostId: string, jobId: string | null) {
  return useQuery({
    queryKey: ["remote-job-logs", hostId, jobId],
    queryFn: () => ipc<string>("remote_job_logs", { hostId, jobId }),
    enabled: jobId !== null,
  });
}

export function useRemoteDir(hostId: string, path: string) {
  return useQuery({
    queryKey: ["remote-dir", hostId, path],
    queryFn: () => ipc<RemoteDir>("list_remote_dir", { hostId, path }),
  });
}

export function useRemoteFileContent(hostId: string, path: string | null) {
  return useQuery({
    queryKey: ["remote-file", hostId, path],
    queryFn: () => ipc<string>("read_remote_file", { hostId, path }),
    enabled: path !== null,
  });
}

export function useWriteRemoteFile(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ path, content }: { path: string; content: string }) =>
      ipc<void>("write_remote_file", { hostId, path, content }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ["remote-file", hostId] }),
  });
}

function invalidateRemoteDir(queryClient: ReturnType<typeof useQueryClient>, hostId: string) {
  void queryClient.invalidateQueries({ queryKey: ["remote-dir", hostId] });
}

export function useCreateRemoteFile(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ parentPath, name }: { parentPath: string; name: string }) =>
      ipc<string>("create_remote_file", { hostId, parentPath, name }),
    onSuccess: () => invalidateRemoteDir(queryClient, hostId),
  });
}

export function useCreateRemoteDir(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ parentPath, name }: { parentPath: string; name: string }) =>
      ipc<string>("create_remote_dir", { hostId, parentPath, name }),
    onSuccess: () => invalidateRemoteDir(queryClient, hostId),
  });
}

export function useRenameRemotePath(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ path, newName }: { path: string; newName: string }) =>
      ipc<string>("rename_remote_path", { hostId, path, newName }),
    onSuccess: () => {
      invalidateRemoteDir(queryClient, hostId);
      void queryClient.invalidateQueries({ queryKey: ["remote-file", hostId] });
    },
  });
}

export function useDeleteRemotePath(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (path: string) => ipc<void>("delete_remote_path", { hostId, path }),
    onSuccess: () => {
      invalidateRemoteDir(queryClient, hostId);
      void queryClient.invalidateQueries({ queryKey: ["remote-file", hostId] });
    },
  });
}

export function useUploadRemoteFile(hostId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      localPath,
      remoteDir,
      transferId,
    }: {
      localPath: string;
      remoteDir: string;
      transferId: string;
    }) => ipc<string>("upload_remote_file", { hostId, localPath, remoteDir, transferId }),
    onSuccess: () => invalidateRemoteDir(queryClient, hostId),
  });
}

export function useDownloadRemoteFile(hostId: string) {
  return useMutation({
    mutationFn: ({
      remotePath,
      localPath,
      transferId,
    }: {
      remotePath: string;
      localPath: string;
      transferId: string;
    }) => ipc<number>("download_remote_file", { hostId, remotePath, localPath, transferId }),
  });
}
