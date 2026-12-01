import { invoke } from "@tauri-apps/api/core";

import type { ClipboardEntry, Collection, EntryQuery, Page, Settings } from "./types";

/**
 * The webview runs in a plain browser during `pnpm dev`, where there is no Rust
 * backend. Callers use `backendAvailable` to render an honest empty state
 * instead of failing.
 */
export function backendAvailable(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!backendAvailable()) {
    throw new Error("ClipForge backend is not available outside the desktop app.");
  }
  return invoke<T>(command, args);
}

export function listEntries(query: EntryQuery): Promise<Page> {
  return call<Page>("list_entries", { query });
}

export function getEntry(id: number): Promise<ClipboardEntry> {
  return call<ClipboardEntry>("get_entry", { id });
}

export function copyEntry(id: number): Promise<void> {
  return call<void>("copy_entry", { id });
}

export function deleteEntry(id: number): Promise<void> {
  return call<void>("delete_entry", { id });
}

export function clearHistory(includeProtected = false): Promise<number> {
  return call<number>("clear_history", { includeProtected });
}

export function setPinned(id: number, pinned: boolean): Promise<void> {
  return call<void>("set_pinned", { id, pinned });
}

export function setFavorite(id: number, favorite: boolean): Promise<void> {
  return call<void>("set_favorite", { id, favorite });
}

export function listCollections(): Promise<Collection[]> {
  return call<Collection[]>("list_collections");
}

export function loadSettings(): Promise<Settings> {
  return call<Settings>("get_settings");
}

export function saveSettings(settings: Settings): Promise<void> {
  return call<void>("save_settings", { settings });
}
