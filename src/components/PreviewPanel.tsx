import { useState } from "react";

import { categoryLabel, formatBytes, formatRelativeTime } from "../lib/format";
import type { ClipboardEntry } from "../lib/types";

interface PreviewPanelProps {
  entry: ClipboardEntry | null;
  onCopy: (entry: ClipboardEntry) => void;
  onDelete: (entry: ClipboardEntry) => void;
}

export function PreviewPanel({ entry, onCopy, onDelete }: PreviewPanelProps) {
  const [revealed, setRevealed] = useState(false);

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
    <aside className="hidden w-80 shrink-0 flex-col border-l border-slate-200/80 p-4 lg:flex dark:border-slate-800">
      <header className="flex items-start justify-between gap-2">
        <div>
          <h2 className="text-[13px] font-semibold text-slate-800 dark:text-slate-100">Preview</h2>
          <p className="mt-1 text-[11px] text-slate-400 dark:text-slate-500">{meta.join(" · ")}</p>
        </div>
        {entry.is_sensitive ? (
          <span className="rounded bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-400">
            sensitive
          </span>
        ) : null}
      </header>

      <div className="mt-3 min-h-0 flex-1 overflow-y-auto rounded-lg border border-slate-200 bg-slate-50/60 p-3 dark:border-slate-800 dark:bg-slate-900/50">
        {hidden ? (
          <div className="space-y-2">
            <p className="text-[12px] text-slate-500 dark:text-slate-400">
              This entry looks like it contains a credential. Its content is masked.
            </p>
            <button
              type="button"
              onClick={() => setRevealed(true)}
              className="rounded-md border border-slate-300 px-2 py-1 text-[11px] text-slate-600 hover:bg-white dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
            >
              Reveal content
            </button>
          </div>
        ) : (
          <pre className="selectable font-mono text-[11px] leading-relaxed break-words whitespace-pre-wrap text-slate-700 dark:text-slate-300">
            {entry.content ?? entry.preview}
          </pre>
        )}
      </div>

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

      <div className="mt-3 flex gap-2">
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
          className="rounded-lg border border-slate-300 px-3 py-1.5 text-[12px] text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
        >
          Delete
        </button>
      </div>
    </aside>
  );
}
