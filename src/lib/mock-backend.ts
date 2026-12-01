/**
 * In-memory backend used for UI development and tests.
 *
 * Enabled only when the app is built or started with
 * `VITE_CLIPFORGE_MOCK=1`; the branch in `backend.ts` is a compile-time
 * constant, so this module is excluded from normal production bundles.
 *
 * It mirrors the documented IPC contract (snake_case keys) and is deliberately
 * simple: no persistence, no clipboard access, no timers.
 */

import { buildPreview, classify, type MockKind } from "./mock-data";
import type {
  AppMatchKind,
  Category,
  ClipboardEntry,
  Collection,
  EntryQuery,
  ExcludedApp,
  MonitorStatus,
  Page,
  Settings,
} from "./types";

interface MockState {
  entries: ClipboardEntry[];
  collections: Collection[];
  membership: Map<number, Set<number>>;
  settings: Settings;
  excluded: ExcludedApp[];
  paused: boolean;
  nextEntryId: number;
  nextCollectionId: number;
  nextExcludedId: number;
}

const now = Date.now();
const MINUTE = 60_000;

const SEED: { kind: MockKind; preview: string; category: Category; minutesAgo: number; app?: string }[] = [
  { kind: "code", category: "code", minutesAgo: 1, app: "Code", preview: "const entries = await db.list_entries({ limit: 50 });" },
  { kind: "text", category: "text", minutesAgo: 3, app: "Slack", preview: "Deploy is green on main — shipping the release notes now." },
  { kind: "url", category: "url", minutesAgo: 7, app: "Safari", preview: "https://tauri.app/reference/config/" },
  { kind: "email", category: "email", minutesAgo: 12, app: "Mail", preview: "dev@clipforge.app" },
  { kind: "image", category: "image", minutesAgo: 26, app: "Screenshot", preview: "Image · png · 412.6 KB" },
  { kind: "sensitive", category: "other", minutesAgo: 34, app: "1Password", preview: "password=hunter2" },
  { kind: "files", category: "files", minutesAgo: 58, app: "Finder", preview: "clipforge.sqlite3, schema.sql" },
  { kind: "code", category: "code", minutesAgo: 74, app: "Code", preview: "SELECT id, preview FROM clipboard_entries WHERE deleted_at IS NULL ORDER BY last_copied_at DESC;" },
  { kind: "text", category: "text", minutesAgo: 96, app: "Notes", preview: "Remember: keep clipboard content out of logs; only ids and hashes." },
  { kind: "url", category: "url", minutesAgo: 140, app: "Firefox", preview: "https://docs.rs/rusqlite/latest/rusqlite/" },
  { kind: "code", category: "code", minutesAgo: 190, app: "Terminal", preview: "fn main() {\n    println!(\"hello\");\n}" },
  { kind: "text", category: "text", minutesAgo: 60 * 8, app: "Pages", preview: "Quarterly review: capture cost down 12%, retention up 4 points." },
  { kind: "text", category: "text", minutesAgo: 60 * 26, app: "Slack", preview: "Standup notes — blocked on the tray icon build." },
  { kind: "url", category: "url", minutesAgo: 60 * 30, app: "Safari", preview: "https://developer.apple.com/documentation/appkit/nspasteboard" },
  { kind: "text", category: "text", minutesAgo: 60 * 54, app: "Notes", preview: "Wayland limits background clipboard reads; document it rather than bypass it." },
  { kind: "text", category: "text", minutesAgo: 60 * 24 * 4, app: "Mail", preview: "Thanks for the review — I addressed the pagination comment." },
];

/** Extra generated rows so infinite scrolling can be exercised in the UI. */
const GENERATED = 120;

function seedEntries(): ClipboardEntry[] {
  const curated = SEED.map((item, index) => {
    const lastCopied = now - item.minutesAgo * MINUTE;
    const sensitive = item.kind === "sensitive";
    return {
      id: SEED.length - index,
      payload_kind:
        item.kind === "image"
          ? ("image" as const)
          : item.kind === "files"
            ? ("files" as const)
            : ("text" as const),
      category: item.category,
      content: sensitive ? item.preview : item.preview,
      content_html: null,
      preview: sensitive ? buildPreview(item.preview) : item.preview,
      size_bytes: item.preview.length * 3,
      is_pinned: item.kind === "code" && item.minutesAgo === 1,
      is_favorite: item.preview.startsWith("Remember"),
      is_sensitive: sensitive,
      source_app_name: item.app ?? null,
      source_app_id: null,
      created_at: lastCopied,
      last_copied_at: lastCopied,
      expires_at: null,
    };
  });

  const filler: ClipboardEntry[] = Array.from({ length: GENERATED }, (_, offset) => {
    const id = 1000 + offset;
    const minutesAgo = 60 * 24 * 5 + offset * 37;
    const lastCopied = now - minutesAgo * MINUTE;
    const preview = `Generated note ${offset + 1}: the quick brown fox jumps over the lazy dog (${offset + 1})`;
    return {
      id,
      payload_kind: "text",
      category: "text",
      content: preview,
      content_html: null,
      preview,
      size_bytes: preview.length,
      is_pinned: false,
      is_favorite: false,
      is_sensitive: false,
      source_app_name: "Notes",
      source_app_id: null,
      created_at: lastCopied,
      last_copied_at: lastCopied,
      expires_at: null,
    };
  });

  return [...curated, ...filler];
}

const state: MockState = {
  entries: seedEntries(),
  collections: [
    {
      id: 1,
      name: "Snippets",
      description: "Reusable code",
      entry_count: 2,
      created_at: now - 86_400_000,
      updated_at: now - 86_400_000,
    },
  ],
  membership: new Map([[1, new Set([SEED.length, SEED.length - 7])]]),
  settings: {
    monitoring_enabled: true,
    history_limit: 500,
    retention_days: 30,
    store_images: true,
    capture_html: true,
    start_at_login: false,
    minimize_to_tray: true,
    theme: "system",
    sensitive_policy: "flag",
    poll_interval_ms: 500,
    max_image_bytes: 8 * 1024 * 1024,
    max_text_bytes: 1024 * 1024,
    global_shortcut: "CmdOrCtrl+Shift+V",
  },
  excluded: [
    { id: 1, match_kind: "bundle_id", pattern: "com.1password.1password" },
  ],
  paused: false,
  nextEntryId: SEED.length + 1,
  nextCollectionId: 2,
  nextExcludedId: 2,
};

function filtered(query: EntryQuery): ClipboardEntry[] {
  const text = query.text?.trim().toLowerCase();
  return state.entries
    .filter((entry) => (query.pinned_only ? entry.is_pinned : true))
    .filter((entry) => (query.favorites_only ? entry.is_favorite : true))
    .filter((entry) => (query.category ? entry.category === query.category : true))
    .filter((entry) =>
      query.collection_id ? state.membership.get(query.collection_id)?.has(entry.id) ?? false : true,
    )
    .filter((entry) => (query.include_sensitive === false ? !entry.is_sensitive : true))
    .filter((entry) =>
      text ? (entry.content ?? entry.preview).toLowerCase().includes(text) : true,
    )
    .sort((a, b) => b.last_copied_at - a.last_copied_at || b.id - a.id);
}

function stats() {
  const live = state.entries;
  const byCategory = new Map<Category, number>();
  for (const entry of live) {
    byCategory.set(entry.category, (byCategory.get(entry.category) ?? 0) + 1);
  }
  return {
    total: live.length,
    pinned: live.filter((entry) => entry.is_pinned).length,
    favorites: live.filter((entry) => entry.is_favorite).length,
    sensitive: live.filter((entry) => entry.is_sensitive).length,
    by_category: [...byCategory].map(([category, count]) => ({ category, count })),
  };
}

function collectionList(): Collection[] {
  return state.collections
    .map((collection) => ({
      ...collection,
      entry_count: state.entries.filter((entry) =>
        state.membership.get(collection.id)?.has(entry.id),
      ).length,
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

function monitor(): MonitorStatus {
  return {
    running: true,
    paused: state.paused,
    capabilities: {
      background_monitoring: true,
      source_attribution: true,
      notes: "",
    },
    last_capture_at: state.entries[0]?.last_copied_at ?? null,
    last_skip: null,
    last_error: null,
  };
}

export async function invokeMock<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const result = handle(command, args);
  if (result instanceof Error) {
    throw result;
  }
  return result as T;
}

function handle(command: string, args: Record<string, unknown>): unknown {
  switch (command) {
    case "list_entries": {
      const query = args.query as EntryQuery;
      const all = filtered(query);
      const start = query.cursor
        ? all.findIndex(
            (entry) =>
              entry.last_copied_at < query.cursor!.last_copied_at ||
              (entry.last_copied_at === query.cursor!.last_copied_at && entry.id < query.cursor!.id),
          )
        : 0;
      const slice = all.slice(start === -1 ? all.length : start, (start === -1 ? all.length : start) + query.limit);
      const page: Page = {
        entries: slice,
        next_cursor:
          slice.length > 0
            ? { last_copied_at: slice[slice.length - 1].last_copied_at, id: slice[slice.length - 1].id }
            : null,
      };
      // Only report a cursor when more rows remain.
      const consumed = (start === -1 ? all.length : start) + slice.length;
      if (consumed >= all.length) {
        page.next_cursor = null;
      }
      return page;
    }
    case "get_entry":
      return state.entries.find((entry) => entry.id === args.id) ?? new Error("Entry not found");
    case "copy_entry": {
      const entry = state.entries.find((item) => item.id === args.id);
      if (!entry) return new Error("Entry not found");
      entry.last_copied_at = Date.now();
      return null;
    }
    case "delete_entry":
      state.entries = state.entries.filter((entry) => entry.id !== args.id);
      return null;
    case "clear_history": {
      const keep = args.include_protected
        ? []
        : state.entries.filter((entry) => entry.is_pinned || entry.is_favorite);
      const removed = state.entries.length - keep.length;
      state.entries = keep;
      return removed;
    }
    case "set_pinned": {
      const entry = state.entries.find((item) => item.id === args.id);
      if (!entry) return new Error("Entry not found");
      entry.is_pinned = Boolean(args.pinned);
      return null;
    }
    case "set_favorite": {
      const entry = state.entries.find((item) => item.id === args.id);
      if (!entry) return new Error("Entry not found");
      entry.is_favorite = Boolean(args.favorite);
      return null;
    }
    case "history_stats":
      return stats();
    case "list_collections":
      return collectionList();
    case "create_collection": {
      const name = String(args.name ?? "").trim();
      if (!name) return new Error("Collection name must not be empty");
      if (state.collections.some((collection) => collection.name.toLowerCase() === name.toLowerCase())) {
        return new Error(`Collection "${name}" already exists`);
      }
      const created: Collection = {
        id: state.nextCollectionId++,
        name,
        description: (args.description as string | null) ?? null,
        entry_count: 0,
        created_at: Date.now(),
        updated_at: Date.now(),
      };
      state.collections.push(created);
      return created;
    }
    case "update_collection": {
      const collection = state.collections.find((item) => item.id === args.id);
      if (!collection) return new Error("Collection not found");
      collection.name = String(args.name ?? collection.name);
      collection.description = (args.description as string | null) ?? null;
      collection.updated_at = Date.now();
      return null;
    }
    case "delete_collection":
      state.collections = state.collections.filter((item) => item.id !== args.id);
      state.membership.delete(Number(args.id));
      return null;
    case "add_to_collection":
    case "remove_from_collection": {
      const collectionId = Number(args.collection_id);
      const entryId = Number(args.entry_id);
      const set = state.membership.get(collectionId) ?? new Set<number>();
      const added = command === "add_to_collection";
      if (added) {
        set.add(entryId);
      } else {
        set.delete(entryId);
      }
      state.membership.set(collectionId, set);
      return added;
    }
    case "collections_for_entry":
      return [...state.membership.entries()]
        .filter(([, ids]) => ids.has(Number(args.entry_id)))
        .map(([id]) => id);
    case "get_settings":
      return { ...state.settings };
    case "save_settings": {
      const settings = args.settings as Settings;
      state.settings = settings;
      // The mock cannot register OS shortcuts, so it reports the failure the way
      // the real backend would if the combination were taken.
      const warnings =
        settings.global_shortcut === "Super+Q"
          ? ["the system refused the shortcut \"Super+Q\": already in use"]
          : [];
      return { warnings };
    }
    case "monitor_status":
      return monitor();
    case "set_monitoring":
      state.paused = !args.enabled;
      state.settings.monitoring_enabled = Boolean(args.enabled);
      return monitor();
    case "list_excluded_apps":
      return [...state.excluded];
    case "add_excluded_app": {
      const pattern = String(args.pattern ?? "").trim();
      if (!pattern) return new Error("Pattern must not be empty");
      const kind = args.match_kind as AppMatchKind;
      if (state.excluded.some((app) => app.match_kind === kind && app.pattern === pattern)) {
        return false;
      }
      state.excluded.push({ id: state.nextExcludedId++, match_kind: kind, pattern });
      return true;
    }
    case "remove_excluded_app":
      state.excluded = state.excluded.filter((app) => app.id !== args.id);
      return true;
    default:
      return new Error(`Mock backend does not implement "${command}"`);
  }
}

export { classify };
