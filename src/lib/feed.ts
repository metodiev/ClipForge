import type { ClipboardEntry, EntryCursor, Page } from "./types";

export interface FeedState {
  entries: ClipboardEntry[];
  cursor: EntryCursor | null;
}

export const EMPTY_FEED: FeedState = { entries: [], cursor: null };

/**
 * Appends a page to the feed, dropping entries that are already present.
 *
 * Duplicates are possible when the monitor stores an entry between two page
 * requests: the entry then appears both in the page that was already rendered
 * (after a refresh) and in the next page returned by the backend.
 */
export function mergePage(state: FeedState, page: Page): FeedState {
  const seen = new Set(state.entries.map((entry) => entry.id));
  const additions = page.entries.filter((entry) => !seen.has(entry.id));
  return {
    entries: [...state.entries, ...additions],
    cursor: page.next_cursor,
  };
}

export function upsertEntry(entries: ClipboardEntry[], updated: ClipboardEntry): ClipboardEntry[] {
  const index = entries.findIndex((entry) => entry.id === updated.id);
  if (index === -1) {
    return entries;
  }
  const next = [...entries];
  next[index] = updated;
  return next;
}

export function removeEntry(entries: ClipboardEntry[], id: number): ClipboardEntry[] {
  return entries.filter((entry) => entry.id !== id);
}

/**
 * Moves the selection by `delta` rows, clamping at both ends.
 * Returns `null` only when the feed is empty.
 */
export function moveSelection(
  entries: ClipboardEntry[],
  currentId: number | null,
  delta: number,
): number | null {
  if (entries.length === 0) {
    return null;
  }
  const current = entries.findIndex((entry) => entry.id === currentId);
  const start = current === -1 ? (delta > 0 ? -1 : entries.length) : current;
  const next = Math.min(entries.length - 1, Math.max(0, start + delta));
  return entries[next].id;
}

/** Keeps the selection valid after an entry disappeared. */
export function clampSelection(
  entries: ClipboardEntry[],
  currentId: number | null,
): number | null {
  if (currentId !== null && entries.some((entry) => entry.id === currentId)) {
    return currentId;
  }
  return entries[0]?.id ?? null;
}

export interface DayGroup {
  /** Local midnight of the day, in epoch milliseconds. */
  day: number;
  label: string;
  entries: ClipboardEntry[];
}

const DAY_MS = 24 * 60 * 60 * 1000;

/** Groups a newest-first feed into day buckets with human labels. */
export function groupByDay(entries: ClipboardEntry[], nowMs: number = Date.now()): DayGroup[] {
  const groups: DayGroup[] = [];
  for (const entry of entries) {
    const day = startOfLocalDay(entry.last_copied_at);
    const last = groups[groups.length - 1];
    if (last && last.day === day) {
      last.entries.push(entry);
    } else {
      groups.push({ day, label: dayLabel(day, nowMs), entries: [entry] });
    }
  }
  return groups;
}

export function startOfLocalDay(timestampMs: number): number {
  const date = new Date(timestampMs);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

function dayLabel(day: number, nowMs: number): string {
  const today = startOfLocalDay(nowMs);
  const yesterday = today - DAY_MS;
  if (day === today) return "Today";
  if (day === yesterday) return "Yesterday";
  const date = new Date(day);
  const sameYear = date.getFullYear() === new Date(nowMs).getFullYear();
  return date.toLocaleDateString(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    year: sameYear ? undefined : "numeric",
  });
}
