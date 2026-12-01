import type { Category, EntryCursor, EntryQuery } from "./types";

/** Sidebar selection. Collections behave like a filtered list. */
export type View =
  | { kind: "all" }
  | { kind: "pinned" }
  | { kind: "favorites" }
  | { kind: "sensitive" }
  | { kind: "category"; category: Category }
  | { kind: "collection"; id: number };

export const PAGE_SIZE = 50;

export function viewTitle(view: View, collectionName?: string): string {
  switch (view.kind) {
    case "pinned":
      return "Pinned";
    case "favorites":
      return "Favorites";
    case "sensitive":
      return "Sensitive";
    case "category":
      return CATEGORY_TITLES[view.category];
    case "collection":
      return collectionName ?? "Collection";
    default:
      return "All items";
  }
}

const CATEGORY_TITLES: Record<Category, string> = {
  text: "Text",
  code: "Code",
  url: "Links",
  image: "Images",
  files: "Files",
  email: "Email",
  other: "Other",
};

/** Stable key for the current view, used to reset pagination. */
export function viewKey(view: View): string {
  return view.kind === "category" ? `category:${view.category}` : view.kind === "collection" ? `collection:${view.id}` : view.kind;
}

export function buildQuery(view: View, text: string, cursor?: EntryCursor): EntryQuery {
  const query: EntryQuery = {
    limit: PAGE_SIZE,
    // The Sensitive view is the only place that hides nothing; every other
    // view still shows flagged entries because they are useful context, but
    // their previews stay masked in the UI.
    include_sensitive: true,
    pinned_only: view.kind === "pinned",
    favorites_only: view.kind === "favorites",
  };
  if (view.kind === "category") {
    query.category = view.category;
  }
  if (view.kind === "collection") {
    query.collection_id = view.id;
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

export function emptyMessage(view: View, searching: boolean, backendReady: boolean): string {
  if (!backendReady) {
    return "Run `pnpm tauri dev` to start the desktop app and capture clipboard content.";
  }
  if (searching) {
    return "No entries match this search.";
  }
  switch (view.kind) {
    case "pinned":
      return "Pin an entry to keep it at hand.";
    case "favorites":
      return "Mark entries as favorites to find them quickly.";
    case "sensitive":
      return "Nothing that looks like a credential has been captured.";
    case "category":
      return "Nothing captured in this category yet.";
    case "collection":
      return "Add entries to this collection from the preview panel.";
    default:
      return "Copy something and it will appear here.";
  }
}
