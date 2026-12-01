import { useState } from "react";

import { CATEGORY_LABELS } from "../lib/format";
import type { Collection, HistoryStats } from "../lib/types";
import type { View } from "../lib/view";

interface SidebarProps {
  view: View;
  stats: HistoryStats | null;
  collections: Collection[];
  onSelect: (view: View) => void;
  onCreateCollection: (name: string) => Promise<void>;
  onDeleteCollection: (collection: Collection) => void;
  onOpenSettings: () => void;
}

const CATEGORIES = ["text", "code", "url", "image", "files", "email", "other"] as const;

function isActive(current: View, candidate: View): boolean {
  if (current.kind !== candidate.kind) {
    return false;
  }
  if (current.kind === "category" && candidate.kind === "category") {
    return current.category === candidate.category;
  }
  if (current.kind === "collection" && candidate.kind === "collection") {
    return current.id === candidate.id;
  }
  return true;
}

function Row({
  label,
  count,
  active,
  onClick,
  glyph,
  indent,
}: {
  label: string;
  count?: number;
  active: boolean;
  onClick: () => void;
  glyph?: string;
  indent?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      className={`flex w-full items-center gap-2 rounded-lg py-1.5 pr-2 text-left text-[13px] transition-colors ${
        indent ? "pl-6" : "pl-2.5"
      } ${
        active
          ? "bg-indigo-600/10 font-medium text-indigo-700 dark:text-indigo-300"
          : "text-slate-600 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:bg-slate-800/60"
      }`}
    >
      {glyph ? (
        <span aria-hidden className="w-3.5 shrink-0 text-center text-[11px] opacity-70">
          {glyph}
        </span>
      ) : null}
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {count !== undefined && count > 0 ? (
        <span className="shrink-0 text-[11px] tabular-nums text-slate-400 dark:text-slate-500">
          {count}
        </span>
      ) : null}
    </button>
  );
}

export function Sidebar({
  view,
  stats,
  collections,
  onSelect,
  onCreateCollection,
  onDeleteCollection,
  onOpenSettings,
}: SidebarProps) {
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const categoryCount = (category: string): number | undefined =>
    stats?.by_category.find((entry) => entry.category === category)?.count;

  const submit = async () => {
    const trimmed = name.trim();
    if (!trimmed) {
      return;
    }
    try {
      await onCreateCollection(trimmed);
      setName("");
      setCreating(false);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-slate-200/80 bg-slate-50/70 px-3 py-4 dark:border-slate-800 dark:bg-slate-950/60">
      <div className="mb-6 flex items-center gap-2 px-2">
        <div
          aria-hidden
          className="grid size-8 place-items-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
        >
          CF
        </div>
        <div className="min-w-0">
          <p className="truncate text-sm font-semibold text-slate-900 dark:text-slate-100">
            ClipForge
          </p>
          <p className="text-[11px] text-slate-500 dark:text-slate-400">
            {stats ? `${stats.total.toLocaleString()} items` : "Clipboard history"}
          </p>
        </div>
      </div>

      <nav aria-label="Views" className="space-y-1">
        <Row
          label="All items"
          glyph="▤"
          count={stats?.total}
          active={isActive(view, { kind: "all" })}
          onClick={() => onSelect({ kind: "all" })}
        />
        <Row
          label="Pinned"
          glyph="⌖"
          count={stats?.pinned}
          active={isActive(view, { kind: "pinned" })}
          onClick={() => onSelect({ kind: "pinned" })}
        />
        <Row
          label="Favorites"
          glyph="★"
          count={stats?.favorites}
          active={isActive(view, { kind: "favorites" })}
          onClick={() => onSelect({ kind: "favorites" })}
        />
        <Row
          label="Sensitive"
          glyph="⚠"
          count={stats?.sensitive}
          active={isActive(view, { kind: "sensitive" })}
          onClick={() => onSelect({ kind: "sensitive" })}
        />
      </nav>

      <p className="mt-6 mb-1 px-2.5 text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
        Categories
      </p>
      <nav aria-label="Categories" className="space-y-0.5">
        {CATEGORIES.map((category) => (
          <Row
            key={category}
            label={CATEGORY_LABELS[category]}
            count={categoryCount(category)}
            indent
            active={isActive(view, { kind: "category", category })}
            onClick={() => onSelect({ kind: "category", category })}
          />
        ))}
      </nav>

      <div className="mt-6 mb-1 flex items-center justify-between px-2.5">
        <span className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
          Collections
        </span>
        <button
          type="button"
          aria-label="New collection"
          title="New collection"
          onClick={() => setCreating((value) => !value)}
          className="rounded px-1 text-slate-400 hover:bg-slate-200/70 hover:text-slate-600 dark:hover:bg-slate-800"
        >
          +
        </button>
      </div>

      {creating ? (
        <form
          className="mb-1 px-1"
          onSubmit={(event) => {
            event.preventDefault();
            void submit();
          }}
        >
          <input
            autoFocus
            value={name}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setCreating(false);
                setName("");
                setError(null);
              }
            }}
            placeholder="Collection name"
            aria-label="Collection name"
            className="w-full rounded-md border border-slate-300 bg-white px-2 py-1 text-[12px] text-slate-800 outline-none focus:border-indigo-400 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
          />
          <button
            type="submit"
            className="mt-1 w-full rounded-md bg-indigo-600 py-1 text-[11px] font-medium text-white hover:bg-indigo-500"
          >
            Create collection
          </button>
          {error ? (
            <p role="alert" className="mt-1 text-[11px] text-rose-600 dark:text-rose-400">
              {error}
            </p>
          ) : null}
        </form>
      ) : null}

      <div className="min-h-0 flex-1 space-y-0.5 overflow-y-auto">
        {collections.length === 0 ? (
          <p className="px-2.5 py-1 text-[12px] text-slate-400 dark:text-slate-500">
            No collections yet
          </p>
        ) : (
          collections.map((collection) => (
            <div key={collection.id} className="group flex items-center">
              <div className="min-w-0 flex-1">
                <Row
                  label={collection.name}
                  count={collection.entry_count}
                  active={isActive(view, { kind: "collection", id: collection.id })}
                  onClick={() => onSelect({ kind: "collection", id: collection.id })}
                />
              </div>
              <button
                type="button"
                aria-label={`Delete collection ${collection.name}`}
                title="Delete collection"
                onClick={() => onDeleteCollection(collection)}
                className="invisible rounded px-1 text-[11px] text-slate-400 hover:text-rose-600 group-hover:visible"
              >
                ✕
              </button>
            </div>
          ))
        )}
      </div>

      <button
        type="button"
        onClick={onOpenSettings}
        className="mt-2 flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[13px] text-slate-600 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:bg-slate-800/60"
      >
        <span aria-hidden className="w-4 text-center">
          ⚙
        </span>
        Settings
      </button>
    </aside>
  );
}
