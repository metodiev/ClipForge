// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ClipboardEntry } from "../lib/types";
import { EntryList } from "./EntryList";

afterEach(cleanup);

// Day labels are relative to the real clock, so fixtures must be too.
const NOW = Date.now();

function entry(overrides: Partial<ClipboardEntry> & { id: number }): ClipboardEntry {
  return {
    payload_kind: "text",
    category: "text",
    content: `content ${overrides.id}`,
    content_html: null,
    preview: `preview ${overrides.id}`,
    size_bytes: 10,
    is_pinned: false,
    is_favorite: false,
    is_sensitive: false,
    source_app_name: null,
    source_app_id: null,
    created_at: NOW,
    last_copied_at: NOW - overrides.id * 1000,
    expires_at: null,
    ...overrides,
  };
}

function renderList(entries: ClipboardEntry[], overrides: Partial<Parameters<typeof EntryList>[0]> = {}) {
  const props = {
    entries,
    selectedId: entries[0]?.id ?? null,
    onSelect: vi.fn(),
    onActivate: vi.fn(),
    onTogglePin: vi.fn(),
    onToggleFavorite: vi.fn(),
    emptyMessage: "Copy something.",
    hasMore: false,
    loadingMore: false,
    loading: false,
    onLoadMore: vi.fn(),
    ...overrides,
  };
  render(<EntryList {...props} />);
  return props;
}

describe("EntryList", () => {
  it("renders an empty state that explains what to do", () => {
    renderList([], { emptyMessage: "Copy something and it will appear here." });
    expect(screen.getByText("Nothing here yet")).toBeTruthy();
    expect(screen.getByText("Copy something and it will appear here.")).toBeTruthy();
  });

  it("shows a loading state instead of the empty guidance", () => {
    renderList([], { loading: true });
    expect(screen.getByText("Loading…")).toBeTruthy();
    expect(screen.queryByText("Copy something.")).toBeNull();
  });

  it("groups entries by day and renders today first", () => {
    // Two entries 20 hours apart are always in different local days when the
    // second one is pinned to yesterday's noon.
    const yesterdayNoon = new Date(NOW);
    yesterdayNoon.setDate(yesterdayNoon.getDate() - 1);
    yesterdayNoon.setHours(12, 0, 0, 0);
    const entries = [
      entry({ id: 1 }),
      entry({ id: 2, last_copied_at: yesterdayNoon.getTime() }),
    ];
    renderList(entries);
    expect(screen.getByText("Today")).toBeTruthy();
    expect(screen.getByText("Yesterday")).toBeTruthy();
  });

  it("masks sensitive previews in the list", () => {
    renderList([entry({ id: 1, preview: "password=hunter2", is_sensitive: true })]);
    expect(screen.queryByText(/hunter2/)).toBeNull();
    expect(screen.getAllByText(/Sensitive content hidden/).length).toBeGreaterThan(0);
  });

  it("selects on click and activates on double click", async () => {
    const user = userEvent.setup();
    const props = renderList([entry({ id: 1 })]);
    const row = screen.getByRole("button", { name: /Text: preview 1/ });
    await user.click(row);
    expect(props.onSelect).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));
    await user.dblClick(row);
    expect(props.onActivate).toHaveBeenCalledTimes(1);
  });

  it("activates the focused row with Enter", async () => {
    const user = userEvent.setup();
    const props = renderList([entry({ id: 1 })]);
    const row = screen.getByRole("button", { name: /Text: preview 1/ });
    row.focus();
    await user.keyboard("{Enter}");
    expect(props.onActivate).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));
  });

  it("toggles pin and favorite without activating the row", async () => {
    const user = userEvent.setup();
    const props = renderList([entry({ id: 1 })]);
    await user.click(screen.getByRole("button", { name: "Pin entry" }));
    expect(props.onTogglePin).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));
    await user.click(screen.getByRole("button", { name: "Mark favorite" }));
    expect(props.onToggleFavorite).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));
    expect(props.onActivate).not.toHaveBeenCalled();
  });

  it("offers a manual load-more fallback when more pages exist", async () => {
    const user = userEvent.setup();
    const props = renderList([entry({ id: 1 })], { hasMore: true });
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(props.onLoadMore).toHaveBeenCalledTimes(1);
  });

  it("reports the item count when the feed is exhausted", () => {
    renderList([entry({ id: 1 }), entry({ id: 2 })]);
    expect(screen.getByText("2 items")).toBeTruthy();
  });
});
