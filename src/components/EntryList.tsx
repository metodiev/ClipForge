import { useEffect, useRef } from "react";

import { displayPreview, formatRelativeTime } from "../lib/format";
import { groupByDay } from "../lib/feed";
import type { ClipboardEntry } from "../lib/types";
import { categoryLabel } from "../lib/format";

interface EntryListProps {
  entries: ClipboardEntry[];
  selectedId: number | null;
  onSelect: (entry: ClipboardEntry) => void;
  onActivate: (entry: ClipboardEntry) => void;
  onTogglePin: (entry: ClipboardEntry) => void;
  onToggleFavorite: (entry: ClipboardEntry) => void;
  emptyMessage: string;
  hasMore: boolean;
  loadingMore: boolean;
  loading: boolean;
  onLoadMore: () => void;
}

export function EntryList({
  entries,
  selectedId,
  onSelect,
  onActivate,
  onTogglePin,
  onToggleFavorite,
  emptyMessage,
  hasMore,
  loadingMore,
  loading,
  onLoadMore,
}: EntryListProps) {
  const sentinel = useRef<HTMLDivElement | null>(null);
  const loadingRef = useRef(loadingMore);
  loadingRef.current = loadingMore;
  const hasMoreRef = useRef(hasMore);
  hasMoreRef.current = hasMore;
  const loadMoreRef = useRef(onLoadMore);
  loadMoreRef.current = onLoadMore;

  // Infinite scroll. IntersectionObserver is absent in jsdom and older
  // webviews, so the "Load more" button below remains the fallback.
  useEffect(() => {
    const node = sentinel.current;
    if (!node || typeof IntersectionObserver === "undefined") {
      return;
    }
    const observer = new IntersectionObserver(
      (records) => {
        if (records.some((record) => record.isIntersecting) && hasMoreRef.current && !loadingRef.current) {
          loadMoreRef.current();
        }
      },
      { rootMargin: "200px" },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [entries.length, hasMore]);

  if (entries.length === 0) {
    return (
      <div className="grid flex-1 place-items-center px-6 text-center">
        <div>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">
            {loading ? "Loading…" : "Nothing here yet"}
          </p>
          {loading ? null : (
            <p className="mt-1 max-w-sm text-[12px] text-slate-400 dark:text-slate-500">
              {emptyMessage}
            </p>
          )}
        </div>
      </div>
    );
  }

  const groups = groupByDay(entries);

  return (
    <div className="flex-1 overflow-y-auto" data-testid="entry-list">
      <ul role="list" aria-label="Clipboard history">
        {groups.map((group) => (
          <li key={group.day}>
            <p className="sticky top-0 z-10 bg-white/95 px-4 py-1.5 text-[11px] font-semibold tracking-wide text-slate-400 uppercase backdrop-blur dark:bg-slate-900/95 dark:text-slate-500">
              {group.label}
            </p>
            <ul role="list">
              {group.entries.map((entry) => {
                const selected = entry.id === selectedId;
                return (
                  <li key={entry.id}>
                    <div
                      role="button"
                      tabIndex={0}
                      aria-pressed={selected}
                      aria-label={`${categoryLabel(entry.category)}: ${displayPreview(entry.preview, entry.is_sensitive)}`}
                      data-entry-id={entry.id}
                      onClick={() => onSelect(entry)}
                      onDoubleClick={() => onActivate(entry)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") {
                          event.preventDefault();
                          onActivate(entry);
                        }
                      }}
                      className={`group flex cursor-default items-start gap-3 border-l-2 px-4 py-2.5 outline-none transition-colors ${
                        selected
                          ? "border-indigo-500 bg-indigo-50/80 dark:bg-indigo-950/40"
                          : "border-transparent hover:bg-slate-50 dark:hover:bg-slate-900/60"
                      }`}
                    >
                      <span className="mt-0.5 shrink-0 rounded-md bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-500 dark:bg-slate-800 dark:text-slate-400">
                        {categoryLabel(entry.category)}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p
                          className={`truncate text-[13px] ${
                            entry.is_sensitive
                              ? "text-slate-400 italic dark:text-slate-500"
                              : "text-slate-800 dark:text-slate-200"
                          }`}
                        >
                          {displayPreview(entry.preview, entry.is_sensitive)}
                        </p>
                        <p className="mt-0.5 flex items-center gap-1.5 text-[11px] text-slate-400 dark:text-slate-500">
                          <span>{formatRelativeTime(entry.last_copied_at)}</span>
                          {entry.source_app_name ? <span>· {entry.source_app_name}</span> : null}
                          {entry.is_sensitive ? (
                            <span className="text-amber-600 dark:text-amber-400">· sensitive</span>
                          ) : null}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-0.5">
                        {entry.is_pinned ? (
                          <span aria-label="Pinned" className="px-1 text-[11px] text-indigo-600 dark:text-indigo-400">
                            ⌖
                          </span>
                        ) : null}
                        {entry.is_favorite ? (
                          <span aria-label="Favorite" className="px-1 text-[11px] text-amber-500">
                            ★
                          </span>
                        ) : null}
                        <button
                          type="button"
                          aria-label={entry.is_pinned ? "Unpin entry" : "Pin entry"}
                          aria-pressed={entry.is_pinned}
                          onClick={(event) => {
                            event.stopPropagation();
                            onTogglePin(entry);
                          }}
                          className={`invisible rounded p-1 text-xs group-hover:visible hover:bg-slate-200/70 focus-visible:visible dark:hover:bg-slate-700/60 ${
                            entry.is_pinned ? "text-indigo-600 dark:text-indigo-400" : "text-slate-400"
                          }`}
                        >
                          ⌖
                        </button>
                        <button
                          type="button"
                          aria-label={entry.is_favorite ? "Remove favorite" : "Mark favorite"}
                          aria-pressed={entry.is_favorite}
                          onClick={(event) => {
                            event.stopPropagation();
                            onToggleFavorite(entry);
                          }}
                          className={`invisible rounded p-1 text-xs group-hover:visible hover:bg-slate-200/70 focus-visible:visible dark:hover:bg-slate-700/60 ${
                            entry.is_favorite ? "text-amber-500" : "text-slate-400"
                          }`}
                        >
                          ★
                        </button>
                      </div>
                    </div>
                  </li>
                );
              })}
            </ul>
          </li>
        ))}
      </ul>
      <div ref={sentinel} aria-hidden className="h-px" />
      {hasMore ? (
        <div className="p-3">
          <button
            type="button"
            onClick={onLoadMore}
            disabled={loadingMore}
            className="w-full rounded-lg border border-slate-200 py-1.5 text-[12px] text-slate-600 hover:bg-slate-50 disabled:opacity-60 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-900"
          >
            {loadingMore ? "Loading…" : "Load more"}
          </button>
        </div>
      ) : (
        <p className="py-3 text-center text-[11px] text-slate-300 dark:text-slate-600">
          {entries.length} items
        </p>
      )}
    </div>
  );
}
