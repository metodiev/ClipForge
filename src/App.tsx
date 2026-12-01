import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { EntryList } from "./components/EntryList";
import { MonitorBanner } from "./components/MonitorBanner";
import { PreviewPanel } from "./components/PreviewPanel";
import { SearchBar } from "./components/SearchBar";
import { Sidebar, type View } from "./components/Sidebar";
import {
  HISTORY_CHANGED_EVENT,
  backendAvailable,
  clearHistory,
  copyEntry,
  deleteEntry,
  listCollections,
  listEntries,
  monitorStatus,
  setFavorite,
  setMonitoring,
  setPinned,
} from "./lib/backend";
import type { ClipboardEntry, Collection, EntryCursor, EntryQuery, MonitorStatus } from "./lib/types";

const PAGE_SIZE = 50;
type ThemeChoice = "system" | "light" | "dark";

function initialTheme(): ThemeChoice {
  const stored = typeof localStorage === "undefined" ? null : localStorage.getItem("clipforge.theme");
  return stored === "light" || stored === "dark" ? stored : "system";
}

function buildQuery(view: View, text: string, cursor?: EntryCursor): EntryQuery {
  const query: EntryQuery = {
    limit: PAGE_SIZE,
    include_sensitive: true,
    pinned_only: view.kind === "pinned",
    favorites_only: view.kind === "favorites",
  };
  if (view.kind === "category") {
    query.category = view.category;
  }
  const trimmed = text.trim();
  if (trimmed) {
    query.text = trimmed;
  }
  if (cursor) {
    query.cursor = cursor;
  }
  return query;
}

function emptyMessage(view: View, searching: boolean): string {
  if (searching) {
    return "No entries match this search.";
  }
  if (!backendAvailable()) {
    return "Run `pnpm tauri dev` to start the desktop app and capture clipboard content.";
  }
  switch (view.kind) {
    case "pinned":
      return "Pin an entry to keep it at hand.";
    case "favorites":
      return "Mark entries as favorites to find them quickly.";
    case "category":
      return "Nothing captured in this category yet.";
    default:
      return "Copy something and it will appear here.";
  }
}

export default function App() {
  const available = backendAvailable();
  const [view, setView] = useState<View>({ kind: "all" });
  const [search, setSearch] = useState("");
  const [debouncedSearch, setDebouncedSearch] = useState("");
  const [entries, setEntries] = useState<ClipboardEntry[]>([]);
  const [cursor, setCursor] = useState<EntryCursor | null>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [collections, setCollections] = useState<Collection[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeChoice>(initialTheme);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [status, setStatus] = useState<MonitorStatus | null>(null);
  const [refreshToken, setRefreshToken] = useState(0);
  const [togglingMonitor, setTogglingMonitor] = useState(false);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const requestToken = useRef(0);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedSearch(search), 150);
    return () => window.clearTimeout(timer);
  }, [search]);

  useEffect(() => {
    const root = document.documentElement;
    const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    root.classList.toggle("dark", theme === "dark" || (theme === "system" && prefersDark));
    localStorage.setItem("clipforge.theme", theme);
  }, [theme]);

  const query = useMemo(
    () => buildQuery(view, debouncedSearch),
    [view, debouncedSearch],
  );

  useEffect(() => {
    if (!available) {
      setEntries([]);
      setCursor(null);
      return;
    }
    const token = ++requestToken.current;
    setLoading(true);
    setError(null);
    listEntries(query)
      .then((page) => {
        if (token !== requestToken.current) return;
        setEntries(page.entries);
        setCursor(page.next_cursor);
        setSelectedId((current) =>
          current !== null && page.entries.some((entry) => entry.id === current)
            ? current
            : (page.entries[0]?.id ?? null),
        );
      })
      .catch((cause: unknown) => {
        if (token !== requestToken.current) return;
        setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (token === requestToken.current) setLoading(false);
      });
  }, [available, query, refreshToken]);

  useEffect(() => {
    if (!available) return;
    listCollections()
      .then(setCollections)
      .catch(() => setCollections([]));
  }, [available]);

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
        // The window may be closing; nothing to recover.
      });
    return () => {
      cancelled = true;
      dispose?.();
    };
  }, [available]);

  useEffect(() => {
    if (!available) return;
    monitorStatus()
      .then(setStatus)
      .catch(() => setStatus(null));
  }, [available, refreshToken]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const modifier = event.metaKey || event.ctrlKey;
      if (modifier && event.key.toLowerCase() === "f") {
        event.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
      if (event.key === "Escape") {
        setSearch((current) => (current ? "" : current));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const replaceEntry = useCallback((updated: ClipboardEntry) => {
    setEntries((current) =>
      current.map((entry) => (entry.id === updated.id ? updated : entry)),
    );
  }, []);

  const handleTogglePin = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      const next = { ...entry, is_pinned: !entry.is_pinned };
      replaceEntry(next);
      setPinned(entry.id, next.is_pinned).catch((cause: unknown) => {
        replaceEntry(entry);
        setError(cause instanceof Error ? cause.message : String(cause));
      });
    },
    [available, replaceEntry],
  );

  const handleToggleFavorite = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      const next = { ...entry, is_favorite: !entry.is_favorite };
      replaceEntry(next);
      setFavorite(entry.id, next.is_favorite).catch((cause: unknown) => {
        replaceEntry(entry);
        setError(cause instanceof Error ? cause.message : String(cause));
      });
    },
    [available, replaceEntry],
  );

  const handleCopy = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      copyEntry(entry.id)
        .then(() => {
          const now = Date.now();
          setEntries((current) =>
            current.map((item) =>
              item.id === entry.id ? { ...item, last_copied_at: now } : item,
            ),
          );
        })
        .catch((cause: unknown) =>
          setError(cause instanceof Error ? cause.message : String(cause)),
        );
    },
    [available],
  );

  const handleDelete = useCallback(
    (entry: ClipboardEntry) => {
      if (!available) return;
      deleteEntry(entry.id)
        .then(() => {
          setEntries((current) => current.filter((item) => item.id !== entry.id));
          setSelectedId((current) => (current === entry.id ? null : current));
        })
        .catch((cause: unknown) =>
          setError(cause instanceof Error ? cause.message : String(cause)),
        );
    },
    [available],
  );

  const handleLoadMore = useCallback(() => {
    if (!available || !cursor || loadingMore) return;
    setLoadingMore(true);
    listEntries(buildQuery(view, debouncedSearch, cursor))
      .then((page) => {
        setEntries((current) => {
          const known = new Set(current.map((entry) => entry.id));
          return [...current, ...page.entries.filter((entry) => !known.has(entry.id))];
        });
        setCursor(page.next_cursor);
      })
      .catch((cause: unknown) =>
        setError(cause instanceof Error ? cause.message : String(cause)),
      )
      .finally(() => setLoadingMore(false));
  }, [available, cursor, debouncedSearch, loadingMore, view]);

  const handleClearHistory = useCallback(() => {
    if (!available) return;
    if (!window.confirm("Clear clipboard history? Pinned and favorite items are kept.")) return;
    clearHistory(false)
      .then(() => {
        setEntries((current) => current.filter((entry) => entry.is_pinned || entry.is_favorite));
        setCursor(null);
      })
      .catch((cause: unknown) =>
        setError(cause instanceof Error ? cause.message : String(cause)),
      );
  }, [available]);

  const handleToggleMonitoring = useCallback(() => {
    if (!available || !status || togglingMonitor) return;
    setTogglingMonitor(true);
    setMonitoring(status.paused)
      .then(setStatus)
      .catch((cause: unknown) =>
        setError(cause instanceof Error ? cause.message : String(cause)),
      )
      .finally(() => setTogglingMonitor(false));
  }, [available, status, togglingMonitor]);

  const selectedEntry = entries.find((entry) => entry.id === selectedId) ?? null;

  return (
    <div className="flex h-full bg-white text-slate-900 dark:bg-slate-900 dark:text-slate-100">
      <Sidebar
        view={view}
        collections={collections}
        onSelect={(next) => {
          setView(next);
          setSelectedId(null);
        }}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <main className="flex min-w-0 flex-1 flex-col">
        {!available ? (
          <div className="border-b border-amber-200 bg-amber-50 px-4 py-2 text-[12px] text-amber-800 dark:border-amber-900/60 dark:bg-amber-950/40 dark:text-amber-300">
            Preview mode: the Rust backend only runs in the desktop app (`pnpm tauri dev`).
          </div>
        ) : null}

        {available && status ? (
          <MonitorBanner
            status={status}
            onToggle={handleToggleMonitoring}
            busy={togglingMonitor}
          />
        ) : null}

        <div className="flex items-center justify-between px-4 pt-3">
          <h1 className="text-[13px] font-semibold">
            {view.kind === "all" ? "All items" : view.kind === "pinned" ? "Pinned" : view.kind === "favorites" ? "Favorites" : "Category"}
          </h1>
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
          loading={loading}
          inputRef={searchRef}
        />

        {error ? (
          <div className="mx-4 mt-2 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-[12px] text-rose-700 dark:border-rose-900/60 dark:bg-rose-950/40 dark:text-rose-300">
            {error}
          </div>
        ) : null}

        <div className="flex min-h-0 flex-1">
          <EntryList
            entries={entries}
            selectedId={selectedId}
            onSelect={(entry) => setSelectedId(entry.id)}
            onTogglePin={handleTogglePin}
            onToggleFavorite={handleToggleFavorite}
            emptyMessage={emptyMessage(view, Boolean(debouncedSearch.trim()))}
            hasMore={cursor !== null}
            loadingMore={loadingMore}
            onLoadMore={handleLoadMore}
          />
          <PreviewPanel
            entry={selectedEntry}
            onCopy={handleCopy}
            onDelete={handleDelete}
          />
        </div>
      </main>

      {settingsOpen ? (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Settings"
          className="fixed inset-0 z-50 grid place-items-center bg-slate-900/40 p-6"
          onClick={() => setSettingsOpen(false)}
        >
          <div
            className="w-full max-w-sm rounded-xl bg-white p-5 shadow-xl dark:bg-slate-900"
            onClick={(event) => event.stopPropagation()}
          >
            <h2 className="text-sm font-semibold">Appearance</h2>
            <p className="mt-1 text-[12px] text-slate-500 dark:text-slate-400">
              Theme applies immediately and is remembered locally.
            </p>
            <div className="mt-3 grid grid-cols-3 gap-2">
              {(["system", "light", "dark"] as const).map((choice) => (
                <button
                  key={choice}
                  type="button"
                  onClick={() => setTheme(choice)}
                  aria-pressed={theme === choice}
                  className={`rounded-lg border px-2 py-1.5 text-[12px] capitalize ${
                    theme === choice
                      ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/40 dark:text-indigo-300"
                      : "border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                  }`}
                >
                  {choice}
                </button>
              ))}
            </div>
            <p className="mt-4 text-[11px] text-slate-400 dark:text-slate-500">
              History capacity, retention, exclusions and shortcuts are configurable in the
              desktop app (Phase 3–5).
            </p>
            <button
              type="button"
              onClick={() => setSettingsOpen(false)}
              className="mt-4 w-full rounded-lg bg-slate-900 py-1.5 text-[12px] font-medium text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 dark:hover:bg-white"
            >
              Close
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
