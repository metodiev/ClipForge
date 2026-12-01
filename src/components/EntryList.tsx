import { categoryLabel, displayPreview, formatRelativeTime } from "../lib/format";
import type { ClipboardEntry } from "../lib/types";

interface EntryListProps {
  entries: ClipboardEntry[];
  selectedId: number | null;
  onSelect: (entry: ClipboardEntry) => void;
  onTogglePin: (entry: ClipboardEntry) => void;
  onToggleFavorite: (entry: ClipboardEntry) => void;
  emptyMessage: string;
  hasMore: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
}

export function EntryList({
  entries,
  selectedId,
  onSelect,
  onTogglePin,
  onToggleFavorite,
  emptyMessage,
  hasMore,
  loadingMore,
  onLoadMore,
}: EntryListProps) {
  if (entries.length === 0) {
    return (
      <div className="grid flex-1 place-items-center px-6 text-center">
        <div>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">Nothing here yet</p>
          <p className="mt-1 text-[12px] text-slate-400 dark:text-slate-500">{emptyMessage}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 overflow-y-auto">
      <ul role="list" className="divide-y divide-slate-100 dark:divide-slate-800/70">
        {entries.map((entry) => {
          const selected = entry.id === selectedId;
          return (
            <li key={entry.id}>
              <div
                role="button"
                tabIndex={0}
                onClick={() => onSelect(entry)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    onSelect(entry);
                  }
                }}
                aria-pressed={selected}
                className={`group flex cursor-default items-start gap-3 px-4 py-3 outline-none transition-colors focus-visible:ring-2 focus-visible:ring-indigo-500/40 ${
                  selected
                    ? "bg-indigo-50/80 dark:bg-indigo-950/30"
                    : "hover:bg-slate-50 dark:hover:bg-slate-900/60"
                }`}
              >
                <span className="mt-0.5 rounded-md bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-500 dark:bg-slate-800 dark:text-slate-400">
                  {categoryLabel(entry.category)}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] text-slate-800 dark:text-slate-200">
                    {displayPreview(entry.preview, entry.is_sensitive)}
                  </p>
                  <p className="mt-1 flex items-center gap-2 text-[11px] text-slate-400 dark:text-slate-500">
                    <span>{formatRelativeTime(entry.last_copied_at)}</span>
                    {entry.source_app_name ? <span>· {entry.source_app_name}</span> : null}
                    {entry.is_sensitive ? (
                      <span className="text-amber-600 dark:text-amber-400">· sensitive</span>
                    ) : null}
                  </p>
                </div>
                <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100">
                  <button
                    type="button"
                    aria-label={entry.is_pinned ? "Unpin entry" : "Pin entry"}
                    aria-pressed={entry.is_pinned}
                    onClick={(event) => {
                      event.stopPropagation();
                      onTogglePin(entry);
                    }}
                    className={`rounded p-1 text-xs hover:bg-slate-200/70 dark:hover:bg-slate-700/60 ${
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
                    className={`rounded p-1 text-xs hover:bg-slate-200/70 dark:hover:bg-slate-700/60 ${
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
      ) : null}
    </div>
  );
}
