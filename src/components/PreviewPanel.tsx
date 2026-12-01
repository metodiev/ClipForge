import { useEffect, useState } from "react";

import { categoryLabel, formatBytes, formatRelativeTime } from "../lib/format";
import type { ClipboardEntry, Collection } from "../lib/types";

interface PreviewPanelProps {
  entry: ClipboardEntry | null;
  collections: Collection[];
  membership: number[];
  onCopy: (entry: ClipboardEntry) => void;
  onDelete: (entry: ClipboardEntry) => void;
  onTogglePin: (entry: ClipboardEntry) => void;
  onToggleFavorite: (entry: ClipboardEntry) => void;
  onToggleCollection: (collectionId: number, entry: ClipboardEntry, member: boolean) => void;
}

export function PreviewPanel({
  entry,
  collections,
  membership,
  onCopy,
  onDelete,
  onTogglePin,
  onToggleFavorite,
  onToggleCollection,
}: PreviewPanelProps) {
  const [revealed, setRevealed] = useState(false);

  // Revealing is per-entry: switching selection always re-masks.
  useEffect(() => {
    setRevealed(false);
  }, [entry?.id]);

  if (!entry) {
    return (
      <aside className="hidden w-80 shrink-0 border-l border-slate-200/80 p-4 lg:block dark:border-slate-800">
        <p className="text-[12px] text-slate-400 dark:text-slate-500">
          Select an item to preview its content.
        </p>
      </aside>
    );
  }

  const hidden = entry.is_sensitive && !revealed;
  const meta = [
    categoryLabel(entry.category),
    entry.payload_kind,
    formatBytes(entry.size_bytes),
    formatRelativeTime(entry.last_copied_at),
  ];

  return (
    <aside className="hidden w-80 shrink-0 flex-col border-l border-slate-200/80 dark:border-slate-800 lg:flex">
      <header className="flex items-start justify-between gap-2 border-b border-slate-100 px-4 pt-3 pb-2 dark:border-slate-800">
        <div className="min-w-0">
          <h2 className="text-[13px] font-semibold text-slate-800 dark:text-slate-100">Preview</h2>
          <p className="mt-0.5 truncate text-[11px] text-slate-400 dark:text-slate-500">
            {meta.join(" · ")}
          </p>
        </div>
        <div className="flex shrink-0 gap-1">
          <button
            type="button"
            aria-label={entry.is_pinned ? "Unpin" : "Pin"}
            aria-pressed={entry.is_pinned}
            onClick={() => onTogglePin(entry)}
            className={`rounded p-1 text-xs hover:bg-slate-100 dark:hover:bg-slate-800 ${
              entry.is_pinned ? "text-indigo-600 dark:text-indigo-400" : "text-slate-400"
            }`}
          >
            ⌖
          </button>
          <button
            type="button"
            aria-label={entry.is_favorite ? "Remove favorite" : "Mark favorite"}
            aria-pressed={entry.is_favorite}
            onClick={() => onToggleFavorite(entry)}
            className={`rounded p-1 text-xs hover:bg-slate-100 dark:hover:bg-slate-800 ${
              entry.is_favorite ? "text-amber-500" : "text-slate-400"
            }`}
          >
            ★
          </button>
        </div>
      </header>

      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3">
        {hidden ? (
          <div className="space-y-2 rounded-lg border border-amber-200 bg-amber-50/60 p-3 dark:border-amber-900/60 dark:bg-amber-950/30">
            <p className="text-[12px] text-amber-800 dark:text-amber-300">
              This entry looks like it contains a credential. Its content is masked.
            </p>
            <button
              type="button"
              onClick={() => setRevealed(true)}
              className="rounded-md border border-amber-300 px-2 py-1 text-[11px] text-amber-800 hover:bg-amber-100 dark:border-amber-800 dark:text-amber-300 dark:hover:bg-amber-900/40"
            >
              Reveal content
            </button>
          </div>
        ) : (
          <pre className="selectable rounded-lg border border-slate-200 bg-slate-50/60 p-3 font-mono text-[11px] leading-relaxed break-words whitespace-pre-wrap text-slate-700 dark:border-slate-800 dark:bg-slate-900/50 dark:text-slate-300">
            {entry.content ?? entry.preview}
          </pre>
        )}

        <dl className="mt-3 space-y-1 text-[11px] text-slate-500 dark:text-slate-400">
          <div className="flex justify-between gap-2">
            <dt>Source</dt>
            <dd className="truncate">{entry.source_app_name ?? "Unknown"}</dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt>Copied</dt>
            <dd>{new Date(entry.last_copied_at).toLocaleString()}</dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt>Expires</dt>
            <dd>{entry.expires_at ? new Date(entry.expires_at).toLocaleDateString() : "Never"}</dd>
          </div>
        </dl>

        <section className="mt-4">
          <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
            Collections
          </h3>
          {collections.length === 0 ? (
            <p className="mt-1 text-[11px] text-slate-400 dark:text-slate-500">
              Create a collection in the sidebar to organise entries.
            </p>
          ) : (
            <ul className="mt-1 space-y-1">
              {collections.map((collection) => {
                const member = membership.includes(collection.id);
                return (
                  <li key={collection.id}>
                    <label className="flex cursor-pointer items-center gap-2 rounded px-1 py-0.5 text-[12px] text-slate-600 hover:bg-slate-50 dark:text-slate-400 dark:hover:bg-slate-800/60">
                      <input
                        type="checkbox"
                        checked={member}
                        onChange={() => onToggleCollection(collection.id, entry, member)}
                        className="size-3 accent-indigo-600"
                      />
                      <span className="truncate">{collection.name}</span>
                    </label>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </div>

      <div className="flex gap-2 border-t border-slate-100 p-3 dark:border-slate-800">
        <button
          type="button"
          onClick={() => onCopy(entry)}
          className="flex-1 rounded-lg bg-indigo-600 py-1.5 text-[12px] font-medium text-white hover:bg-indigo-500"
        >
          Copy
        </button>
        <button
          type="button"
          onClick={() => onDelete(entry)}
          className="rounded-lg border border-slate-300 px-3 py-1.5 text-[12px] text-slate-600 hover:bg-slate-50 hover:text-rose-600 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
        >
          Delete
        </button>
      </div>
    </aside>
  );
}
