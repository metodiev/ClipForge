import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { EntryList } from "./components/EntryList";
import { MonitorBanner } from "./components/MonitorBanner";
import { PreviewPanel } from "./components/PreviewPanel";
import { SearchBar } from "./components/SearchBar";
import { SettingsDialog } from "./components/SettingsDialog";
import { Sidebar } from "./components/Sidebar";
import { Toast, type ToastMessage } from "./components/Toast";
import { useEntryFeed } from "./hooks/useEntryFeed";
import {
  HISTORY_CHANGED_EVENT,
  addToCollection,
  backendAvailable,
  clearHistory,
  collectionsForEntry,
  copyEntry,
  createCollection,
  deleteCollection,
  deleteEntry,
  historyStats,
  listCollections,
  monitorStatus,
  removeFromCollection,
  setFavorite,
  setMonitoring,
  setPinned,
} from "./lib/backend";
import { clampSelection, moveSelection } from "./lib/feed";
import type { ClipboardEntry, Collection, HistoryStats, MonitorStatus, Theme } from "./lib/types";
import { emptyMessage, viewTitle, type View } from "./lib/view";

function initialTheme(): Theme {
  if (typeof localStorage === "undefined") return "system";
  const stored = localStorage.getItem("clipforge.theme");
  return stored === "light" || stored === "dark" ? stored : "system";
}

const isTyping = (target: EventTarget | null): boolean => {
  const element = target as HTMLElement | null;
  if (!element) return false;
  const tag = element.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || element.isContentEditable;
};

export default function App() {
  const available = backendAvailable();

  const [view, setView] = useState<View>({ kind: "all" });
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [stats, setStats] = useState<HistoryStats | null>(null);
  const [collections, setCollections] = useState<Collection[]>([]);
  const [membership, setMembership] = useState<number[]>([]);
  const [status, setStatus] = useState<MonitorStatus | null>(null);
  const [theme, setTheme] = useState<Theme>(initialTheme);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [refreshToken, setRefreshToken] = useState(0);
  const [togglingMonitor, setTogglingMonitor] = useState(false);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const toastId = useRef(0);

  const feed = useEntryFeed({ view, search, enabled: available, refreshToken });
  const { entries } = feed;

  const notify = useCallback((text: string, tone: ToastMessage["tone"] = "info") => {
    toastId.current += 1;
    setToast({ id: toastId.current, text, tone });
  }, []);

  const fail = useCallback(
    (cause: unknown) => notify(cause instanceof Error ? cause.message : String(cause), "error"),
    [notify],
  );

  const reloadMeta = useCallback(() => {
    if (!available) return;
    historyStats()
      .then(setStats)
      .catch(() => setStats(null));
    listCollections()
      .then(setCollections)
      .catch(() => setCollections([]));
    monitorStatus()
      .then(setStatus)
      .catch(() => setStatus(null));
  }, [available]);

  useEffect(() => {
    reloadMeta();
  }, [reloadMeta, refreshToken]);

  useEffect(() => {
    if (!available) return;
    let dispose: (() => void) | undefined;
    let cancelled = false;
    listen(HISTORY_CHANGED_EVENT, () => setRefreshToken((token) => token + 1))
      .then((unlisten) => {
        if (cancelled) {
          unlisten();
        } else {
          dispose = unlisten;
        }
      })
      .catch(() => {
        /* the window may be closing */
      });
    return () => {
      cancelled = true;
      dispose?.();
    };
  }, [available]);

  useEffect(() => {
    const root = document.documentElement;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () =>
      root.classList.toggle("dark", theme === "dark" || (theme === "system" && media.matches));
    apply();
    media.addEventListener("change", apply);
    try {
      localStorage.setItem("clipforge.theme", theme);
    } catch {
      /* storage can be unavailable in restricted webviews */
    }
    return () => media.removeEventListener("change", apply);
  }, [theme]);

  // The selection is derived rather than synchronised in an effect: that keeps
  // a valid row selected on the very first render (no flash of "nothing
  // selected") and automatically repairs the selection after a delete or a view
  // change.
  const effectiveSelectedId = useMemo(
    () => clampSelection(entries, selectedId),
    [entries, selectedId],
  );

  // Reveal the selected row when navigating with the keyboard.
  useEffect(() => {
    if (effectiveSelectedId === null) return;
    const node = document.querySelector<HTMLElement>(`[data-entry-id="${effectiveSelectedId}"]`);
    node?.scrollIntoView({ block: "nearest" });
  }, [effectiveSelectedId]);

  const selectedEntry = useMemo(
    () => entries.find((entry) => entry.id === effectiveSelectedId) ?? null,
    [entries, effectiveSelectedId],
  );

  useEffect(() => {
    if (!available || !selectedEntry) {
      setMembership([]);
      return;
    }
    let cancelled = false;
    collectionsForEntry(selectedEntry.id)
      .then((ids) => {
        if (!cancelled) setMembership(ids);
      })
      .catch(() => {
        if (!cancelled) setMembership([]);
      });
    return () => {
      cancelled = true;
    };
  }, [available, selectedEntry?.id]);

  const handleTogglePin = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      const next = { ...entry, is_pinned: !entry.is_pinned };
      feed.replace(next);
      setPinned(entry.id, next.is_pinned)
        .then(reloadMeta)
        .catch((cause) => {
          feed.replace(entry);
          fail(cause);
        });
    },
    [available, feed, reloadMeta, fail],
  );

  const handleToggleFavorite = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      const next = { ...entry, is_favorite: !entry.is_favorite };
      feed.replace(next);
      setFavorite(entry.id, next.is_favorite)
        .then(reloadMeta)
        .catch((cause) => {
          feed.replace(entry);
          fail(cause);
        });
    },
    [available, feed, reloadMeta, fail],
  );

  const handleCopy = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      copyEntry(entry.id)
        .then(() => {
          feed.replace({ ...entry, last_copied_at: Date.now() });
          notify("Copied to clipboard");
        })
        .catch(fail);
    },
    [available, feed, notify, fail],
  );

  const handleDelete = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      deleteEntry(entry.id)
        .then(() => {
          feed.remove(entry.id);
          reloadMeta();
          notify("Entry deleted");
        })
        .catch(fail);
    },
    [available, feed, reloadMeta, notify, fail],
  );

  const handleClearHistory = useCallback(() => {
    if (!available) return;
    if (!window.confirm("Clear clipboard history? Pinned and favorite items are kept.")) return;
    clearHistory(false)
      .then((removed) => {
        feed.retain((entry) => entry.is_pinned || entry.is_favorite);
        reloadMeta();
        notify(removed === 0 ? "Nothing to clear" : `Cleared ${removed} entries`);
      })
      .catch(fail);
  }, [available, feed, reloadMeta, notify, fail]);

  const handleToggleMonitoring = useCallback(() => {
    if (!available || !status || togglingMonitor) return;
    setTogglingMonitor(true);
    setMonitoring(status.paused)
      .then((next) => {
        setStatus(next);
        notify(next.paused ? "Capture paused" : "Capture resumed");
      })
      .catch(fail)
      .finally(() => setTogglingMonitor(false));
  }, [available, status, togglingMonitor, notify, fail]);

  const handleToggleCollection = useCallback(
    (collectionId: number, entry: ClipboardEntry, member: boolean) => {
      if (!available) return;
      const action = member
        ? removeFromCollection(collectionId, entry.id)
        : addToCollection(collectionId, entry.id);
      setMembership((current) =>
        member ? current.filter((id) => id !== collectionId) : [...current, collectionId],
      );
      action
        .then(() => {
          listCollections().then(setCollections).catch(() => undefined);
        })
        .catch((cause) => {
          setMembership((current) =>
            member ? [...current, collectionId] : current.filter((id) => id !== collectionId),
          );
          fail(cause);
        });
    },
    [available, fail],
  );

  const handleCreateCollection = useCallback(
    async (name: string) => {
      const created = await createCollection(name);
      setCollections((current) => [...current, created].sort((a, b) => a.name.localeCompare(b.name)));
      notify(`Created “${created.name}”`);
    },
    [notify],
  );

  const handleDeleteCollection = useCallback(
    (collection: Collection) => {
      if (!window.confirm(`Delete the collection “${collection.name}”? Entries are kept.`)) return;
      deleteCollection(collection.id)
        .then(() => {
          setCollections((current) => current.filter((item) => item.id !== collection.id));
          if (view.kind === "collection" && view.id === collection.id) {
            setView({ kind: "all" });
          }
          notify(`Deleted “${collection.name}”`);
        })
        .catch(fail);
    },
    [view, notify, fail],
  );

  // Global keyboard shortcuts, disabled while typing in a field.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const modifier = event.metaKey || event.ctrlKey;
      if (modifier && event.key.toLowerCase() === "f") {
        event.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
        return;
      }
      if (event.key === "Escape") {
        if (settingsOpen) {
          setSettingsOpen(false);
        } else if (search) {
          setSearch("");
        }
        return;
      }
      if (isTyping(event.target) || modifier) {
        return;
      }
      switch (event.key) {
        case "ArrowDown":
          event.preventDefault();
          setSelectedId(moveSelection(entries, effectiveSelectedId, 1));
          break;
        case "ArrowUp":
          event.preventDefault();
          setSelectedId(moveSelection(entries, effectiveSelectedId, -1));
          break;
        case "Enter":
          if (selectedEntry) {
            event.preventDefault();
            handleCopy(selectedEntry);
          }
          break;
        case "Delete":
        case "Backspace":
          if (selectedEntry) {
            event.preventDefault();
            handleDelete(selectedEntry);
          }
          break;
        case "/":
          event.preventDefault();
          searchRef.current?.focus();
          break;
        case "p":
        case "P":
          if (selectedEntry) {
            event.preventDefault();
            handleTogglePin(selectedEntry);
          }
          break;
        case "f":
        case "F":
          if (selectedEntry) {
            event.preventDefault();
            handleToggleFavorite(selectedEntry);
          }
          break;
        default:
          break;
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    entries,
    effectiveSelectedId,
    selectedEntry,
    search,
    settingsOpen,
    handleCopy,
    handleDelete,
    handleTogglePin,
    handleToggleFavorite,
  ]);

  const collectionName =
    view.kind === "collection"
      ? collections.find((collection) => collection.id === view.id)?.name
      : undefined;

  return (
    <div className="flex h-full bg-white text-slate-900 dark:bg-slate-900 dark:text-slate-100">
      <Sidebar
        view={view}
        stats={stats}
        collections={collections}
        onSelect={(next) => {
          setView(next);
          setSelectedId(null);
        }}
        onCreateCollection={handleCreateCollection}
        onDeleteCollection={handleDeleteCollection}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <main className="flex min-w-0 flex-1 flex-col">
        {!available ? (
          <div className="border-b border-amber-200 bg-amber-50 px-4 py-2 text-[12px] text-amber-800 dark:border-amber-900/60 dark:bg-amber-950/40 dark:text-amber-300">
            Preview mode: the Rust backend only runs in the desktop app (`pnpm tauri dev`).
          </div>
        ) : null}

        {available && status ? (
          <MonitorBanner status={status} onToggle={handleToggleMonitoring} busy={togglingMonitor} />
        ) : null}

        {feed.error ? (
          <div
            role="alert"
            className="border-b border-rose-200 bg-rose-50 px-4 py-2 text-[12px] text-rose-700 dark:border-rose-900/60 dark:bg-rose-950/40 dark:text-rose-300"
          >
            {feed.error}
          </div>
        ) : null}

        <div className="flex items-center justify-between px-4 pt-3">
          <h1 className="text-[13px] font-semibold">{viewTitle(view, collectionName)}</h1>
          <div className="flex items-center gap-3">
            {available ? (
              <button
                type="button"
                onClick={handleToggleMonitoring}
                disabled={!status || togglingMonitor}
                className="text-[11px] text-slate-500 hover:text-indigo-600 disabled:opacity-50 dark:text-slate-400"
              >
                {status?.paused ? "Resume capture" : "Pause capture"}
              </button>
            ) : null}
            <button
              type="button"
              onClick={handleClearHistory}
              disabled={!available}
              className="text-[11px] text-slate-400 hover:text-rose-600 disabled:opacity-50"
            >
              Clear history
            </button>
          </div>
        </div>

        <SearchBar
          value={search}
          onChange={setSearch}
          resultCount={entries.length}
          loading={feed.loading}
          inputRef={searchRef}
        />

        <div className="flex min-h-0 flex-1">
          <EntryList
            entries={entries}
            selectedId={effectiveSelectedId}
            onSelect={(entry) => setSelectedId(entry.id)}
            onActivate={handleCopy}
            onTogglePin={handleTogglePin}
            onToggleFavorite={handleToggleFavorite}
            emptyMessage={emptyMessage(view, Boolean(search.trim()), available)}
            hasMore={feed.hasMore}
            loadingMore={feed.loadingMore}
            loading={feed.loading}
            onLoadMore={feed.loadMore}
          />
          <PreviewPanel
            entry={selectedEntry}
            collections={collections}
            membership={membership}
            onCopy={handleCopy}
            onDelete={handleDelete}
            onTogglePin={handleTogglePin}
            onToggleFavorite={handleToggleFavorite}
            onToggleCollection={handleToggleCollection}
          />
        </div>
      </main>

      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        theme={theme}
        onThemeChange={setTheme}
        onSaved={(_settings, warnings) => {
          reloadMeta();
          feed.refresh();
          if (warnings.length > 0) {
            // Persisted, but the OS refused something (usually the shortcut).
            notify(warnings.join(" "), "error");
          } else {
            notify("Settings saved");
          }
        }}
      />

      <Toast message={toast} onDismiss={() => setToast(null)} />
    </div>
  );
}
