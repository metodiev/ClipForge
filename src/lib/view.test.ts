import { describe, expect, it } from "vitest";

import { buildQuery, emptyMessage, viewKey, viewTitle, PAGE_SIZE } from "./view";

describe("buildQuery", () => {
  it("passes the page size and includes sensitive entries", () => {
    const query = buildQuery({ kind: "all" }, "");
    expect(query.limit).toBe(PAGE_SIZE);
    expect(query.include_sensitive).toBe(true);
    expect(query.text).toBeUndefined();
    expect(query.cursor).toBeUndefined();
  });

  it("maps pinned and favorites views to filters", () => {
    expect(buildQuery({ kind: "pinned" }, "").pinned_only).toBe(true);
    expect(buildQuery({ kind: "favorites" }, "").favorites_only).toBe(true);
  });

  it("maps categories and collections", () => {
    expect(buildQuery({ kind: "category", category: "code" }, "").category).toBe("code");
    expect(buildQuery({ kind: "collection", id: 7 }, "").collection_id).toBe(7);
  });

  it("trims search text and drops blank searches", () => {
    expect(buildQuery({ kind: "all" }, "  hello  ").text).toBe("hello");
    expect(buildQuery({ kind: "all" }, "   ").text).toBeUndefined();
  });

  it("forwards the cursor", () => {
    const cursor = { last_copied_at: 10, id: 4 };
    expect(buildQuery({ kind: "all" }, "", cursor).cursor).toEqual(cursor);
  });
});

describe("view metadata", () => {
  it("titles every view", () => {
    expect(viewTitle({ kind: "all" })).toBe("All items");
    expect(viewTitle({ kind: "pinned" })).toBe("Pinned");
    expect(viewTitle({ kind: "favorites" })).toBe("Favorites");
    expect(viewTitle({ kind: "sensitive" })).toBe("Sensitive");
    expect(viewTitle({ kind: "category", category: "url" })).toBe("Links");
    expect(viewTitle({ kind: "collection", id: 1 }, "Snippets")).toBe("Snippets");
    expect(viewTitle({ kind: "collection", id: 1 })).toBe("Collection");
  });

  it("produces distinct keys per view", () => {
    const keys = new Set([
      viewKey({ kind: "all" }),
      viewKey({ kind: "pinned" }),
      viewKey({ kind: "category", category: "code" }),
      viewKey({ kind: "category", category: "url" }),
      viewKey({ kind: "collection", id: 3 }),
    ]);
    expect(keys.size).toBe(5);
  });

  it("explains empty states, prioritising backend absence", () => {
    expect(emptyMessage({ kind: "all" }, true, false)).toContain("pnpm tauri dev");
    expect(emptyMessage({ kind: "all" }, true, true)).toContain("match this search");
    expect(emptyMessage({ kind: "pinned" }, false, true)).toContain("Pin an entry");
    expect(emptyMessage({ kind: "collection", id: 1 }, false, true)).toContain("collection");
  });
});
