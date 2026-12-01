import { CATEGORY_LABELS } from "../lib/format";
import type { Category, Collection } from "../lib/types";

export type View =
  | { kind: "all" }
  | { kind: "pinned" }
  | { kind: "favorites" }
  | { kind: "category"; category: Category };

interface SidebarProps {
  view: View;
  collections: Collection[];
  onSelect: (view: View) => void;
  onOpenSettings: () => void;
}

const PRIMARY_ITEMS: { label: string; view: View; glyph: string }[] = [
  { label: "All items", view: { kind: "all" }, glyph: "▤" },
  { label: "Pinned", view: { kind: "pinned" }, glyph: "⌖" },
  { label: "Favorites", view: { kind: "favorites" }, glyph: "★" },
];

const CATEGORIES: Category[] = ["text", "code", "url", "image", "files", "email", "other"];

function isActive(current: View, candidate: View): boolean {
  if (current.kind !== candidate.kind) {
    return false;
  }
  if (current.kind === "category" && candidate.kind === "category") {
    return current.category === candidate.category;
  }
  return true;
}

export function Sidebar({ view, collections, onSelect, onOpenSettings }: SidebarProps) {
  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-slate-200/80 bg-slate-50/70 px-3 py-4 dark:border-slate-800 dark:bg-slate-950/60">
      <div className="mb-6 flex items-center gap-2 px-2">
        <div
          aria-hidden
          className="grid size-8 place-items-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
        >
          CF
        </div>
        <div>
          <p className="text-sm font-semibold text-slate-900 dark:text-slate-100">ClipForge</p>
          <p className="text-[11px] text-slate-500 dark:text-slate-400">Clipboard history</p>
        </div>
      </div>

      <nav aria-label="Views" className="space-y-1">
        {PRIMARY_ITEMS.map((item) => (
          <button
            key={item.label}
            type="button"
            onClick={() => onSelect(item.view)}
            aria-current={isActive(view, item.view) ? "page" : undefined}
            className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-[13px] transition-colors ${
              isActive(view, item.view)
                ? "bg-indigo-600/10 font-medium text-indigo-700 dark:text-indigo-300"
                : "text-slate-700 hover:bg-slate-200/60 dark:text-slate-300 dark:hover:bg-slate-800/60"
            }`}
          >
            <span aria-hidden className="w-4 text-center text-xs opacity-70">
              {item.glyph}
            </span>
            {item.label}
          </button>
        ))}
      </nav>

      <p className="mt-6 mb-1 px-2.5 text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
        Categories
      </p>
      <nav aria-label="Categories" className="space-y-0.5">
        {CATEGORIES.map((category) => {
          const item: View = { kind: "category", category };
          return (
            <button
              key={category}
              type="button"
              onClick={() => onSelect(item)}
              aria-current={isActive(view, item) ? "page" : undefined}
              className={`w-full rounded-lg px-2.5 py-1.5 text-left text-[13px] transition-colors ${
                isActive(view, item)
                  ? "bg-indigo-600/10 font-medium text-indigo-700 dark:text-indigo-300"
                  : "text-slate-600 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:bg-slate-800/60"
              }`}
            >
              {CATEGORY_LABELS[category]}
            </button>
          );
        })}
      </nav>

      <p className="mt-6 mb-1 px-2.5 text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
        Collections
      </p>
      <div className="space-y-0.5 overflow-y-auto">
        {collections.length === 0 ? (
          <p className="px-2.5 py-1 text-[12px] text-slate-400 dark:text-slate-500">
            No collections yet
          </p>
        ) : (
          collections.map((collection) => (
            <div
              key={collection.id}
              className="flex items-center justify-between rounded-lg px-2.5 py-1.5 text-[13px] text-slate-600 dark:text-slate-400"
            >
              <span className="truncate">{collection.name}</span>
              <span className="ml-2 text-[11px] text-slate-400">{collection.entry_count}</span>
            </div>
          ))
        )}
      </div>

      <button
        type="button"
        onClick={onOpenSettings}
        className="mt-auto flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[13px] text-slate-600 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:bg-slate-800/60"
      >
        <span aria-hidden className="w-4 text-center">
          ⚙
        </span>
        Settings
      </button>
    </aside>
  );
}
