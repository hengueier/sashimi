import { invoke } from "@tauri-apps/api/core";
import { mockInvoke } from "./mockInventory";

/** True when the UI is running inside the Tauri shell (not a plain browser). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Typed IPC entry point. Outside Tauri (browser preview) it falls back to an
 * in-memory/localStorage mock so the UI stays developable with `npm run dev`.
 */
export async function ipc<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    return mockInvoke<T>(command, args);
  }
  return invoke<T>(command, args);
}

/** Normalizes errors coming from Rust (CommandError) or the mock layer. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Erro inesperado";
}
