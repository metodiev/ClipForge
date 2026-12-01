import type { Category } from "./types";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Compact relative time for the history list ("now", "12m", "3h", "2d"). */
export function formatRelativeTime(timestampMs: number, nowMs: number = Date.now()): string {
  const delta = Math.max(0, nowMs - timestampMs);
  if (delta < MINUTE) {
    return "now";
  }
  if (delta < HOUR) {
    return `${Math.floor(delta / MINUTE)}m`;
  }
  if (delta < DAY) {
    return `${Math.floor(delta / HOUR)}h`;
  }
  if (delta < 7 * DAY) {
    return `${Math.floor(delta / DAY)}d`;
  }
  return new Date(timestampMs).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: new Date(timestampMs).getFullYear() === new Date(nowMs).getFullYear() ? undefined : "numeric",
  });
}

const BYTE_UNITS = ["B", "KB", "MB", "GB"] as const;

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "0 B";
  }
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < BYTE_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${bytes} B` : `${value.toFixed(1)} ${BYTE_UNITS[unit]}`;
}

export const CATEGORY_LABELS: Record<Category, string> = {
  text: "Text",
  code: "Code",
  image: "Images",
  url: "Links",
  files: "Files",
  email: "Email",
  other: "Other",
};

export function categoryLabel(category: Category): string {
  return CATEGORY_LABELS[category] ?? "Other";
}

/** Masks credential-looking previews until the user explicitly reveals them. */
export function displayPreview(preview: string, isSensitive: boolean): string {
  return isSensitive ? "••••••••••  Sensitive content hidden" : preview;
}
