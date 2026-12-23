import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type { Snippet, SnippetInput } from "@/lib/types";

export const snippetsKey = ["snippets"] as const;

export function useSnippets() {
  return useQuery({
    queryKey: snippetsKey,
    queryFn: () => ipc<Snippet[]>("list_snippets"),
  });
}

export function useCreateSnippet() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: SnippetInput) => ipc<Snippet>("create_snippet", { input }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: snippetsKey }),
  });
}

export function useUpdateSnippet() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: SnippetInput }) =>
      ipc<Snippet>("update_snippet", { id, input }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: snippetsKey }),
  });
}

export function useDeleteSnippet() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => ipc<void>("delete_snippet", { id }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: snippetsKey }),
  });
}
