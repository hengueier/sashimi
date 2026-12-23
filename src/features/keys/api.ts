import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type { ConnectionCheck, LocalSshKey } from "@/lib/types";

const sshKeysKey = ["ssh-keys"] as const;

export function useSshKeys() {
  return useQuery({
    queryKey: sshKeysKey,
    queryFn: () => ipc<LocalSshKey[]>("list_ssh_keys"),
  });
}

export function useGenerateSshKey() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ name, comment }: { name: string; comment: string }) =>
      ipc<LocalSshKey>("generate_ssh_key", { name, comment }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: sshKeysKey }),
  });
}

export function useInstallPublicKey() {
  return useMutation({
    mutationFn: async ({ publicKey, hostIds }: { publicKey: string; hostIds: string[] }) => {
      for (const hostId of hostIds) {
        await ipc<void>("install_public_key", { hostId, publicKey });
      }
    },
  });
}

export function useDeleteSshKey() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => ipc<void>("delete_ssh_key", { name }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: sshKeysKey }),
  });
}

export function useTestKeyOnHost() {
  return useMutation({
    mutationFn: ({ hostId, keyName }: { hostId: string; keyName: string }) =>
      ipc<ConnectionCheck>("test_key_on_host", { hostId, keyName }),
  });
}
