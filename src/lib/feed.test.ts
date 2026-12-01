import { describe, expect, it } from "vitest";

import {
  EMPTY_FEED,
  clampSelection,
  groupByDay,
  mergePage,
  moveSelection,
  removeEntry,
  startOfLocalDay,
  upsertEntry,
} from "./feed";
import type { ClipboardEntry } from "./types";

function entry(id: number, lastCopied: number, preview = `entry ${id}`): ClipboardEntry {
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
    source_app_name: null,
    source_app_id: null,
    created_at: lastCopied,
    last_copied_at: lastCopied,
    expires_at: null,
  };
}

describe("mergePage", () => {
  it("appends a page and keeps the cursor", () => {
    const state = mergePage(EMPTY_FEED, {
      entries: [entry(2, 200), entry(1, 100)],
      next_cursor: { last_copied_at: 100, id: 1 },
    });
    expect(state.entries.map((item) => item.id)).toEqual([2, 1]);
    expect(state.cursor).toEqual({ last_copied_at: 100, id: 1 });
  });

  it("drops duplicate ids that arrived in a later page", () => {
    const first = mergePage(EMPTY_FEED, {
      entries: [entry(3, 300), entry(2, 200)],
      next_cursor: null,
    });
    const second = mergePage(first, {
      entries: [entry(2, 200), entry(1, 100)],
      next_cursor: null,
    });
    expect(second.entries.map((item) => item.id)).toEqual([3, 2, 1]);
    expect(second.cursor).toBeNull();
  });
});

describe("entry list mutations", () => {
  it("replaces a matching entry in place", () => {
    const entries = [entry(2, 200), entry(1, 100)];
    const updated = upsertEntry(entries, { ...entry(1, 100), is_pinned: true });
    expect(updated[1].is_pinned).toBe(true);
    expect(updated).toHaveLength(2);
    expect(entries[1].is_pinned).toBe(false);
  });

  it("ignores unknown entries", () => {
    const entries = [entry(1, 100)];
    expect(upsertEntry(entries, entry(9, 900))).toBe(entries);
  });

  it("removes by id", () => {
    expect(removeEntry([entry(2, 2), entry(1, 1)], 2).map((item) => item.id)).toEqual([1]);
  });
});

describe("moveSelection", () => {
  const entries = [entry(3, 300), entry(2, 200), entry(1, 100)];

  it("moves down and up", () => {
    expect(moveSelection(entries, 3, 1)).toBe(2);
    expect(moveSelection(entries, 2, -1)).toBe(3);
  });

  it("clamps at both ends", () => {
    expect(moveSelection(entries, 1, 1)).toBe(1);
    expect(moveSelection(entries, 3, -1)).toBe(3);
  });

  it("selects the first row when nothing is selected", () => {
    expect(moveSelection(entries, null, 1)).toBe(3);
  });

  it("returns null only for an empty feed", () => {
    expect(moveSelection([], 1, 1)).toBeNull();
  });
});

describe("clampSelection", () => {
  it("keeps a valid selection and falls back to the first row", () => {
    const entries = [entry(2, 2), entry(1, 1)];
    expect(clampSelection(entries, 1)).toBe(1);
    expect(clampSelection(entries, 42)).toBe(2);
    expect(clampSelection([], 42)).toBeNull();
  });
});

describe("groupByDay", () => {
  const now = new Date(2026, 5, 15, 12, 0, 0).getTime();
  const today = new Date(2026, 5, 15, 9, 0, 0).getTime();
  const yesterday = new Date(2026, 5, 14, 9, 0, 0).getTime();
  const earlier = new Date(2026, 5, 10, 9, 0, 0).getTime();

  it("labels today and yesterday", () => {
    const groups = groupByDay([entry(3, today), entry(2, yesterday)], now);
    expect(groups.map((group) => group.label)).toEqual(["Today", "Yesterday"]);
  });

  it("merges entries from the same day", () => {
    const groups = groupByDay([entry(3, today), entry(2, today - 3_600_000)], now);
    expect(groups).toHaveLength(1);
    expect(groups[0].entries.map((item) => item.id)).toEqual([3, 2]);
  });

  it("uses a date for older entries", () => {
    const groups = groupByDay([entry(1, earlier)], now);
    expect(groups[0].label).not.toBe("Today");
    expect(groups[0].label.length).toBeGreaterThan(3);
  });

  it("starts the day at local midnight", () => {
    const start = new Date(startOfLocalDay(today));
    expect(start.getHours()).toBe(0);
    expect(start.getMinutes()).toBe(0);
    expect(start.getSeconds()).toBe(0);
  });
});
