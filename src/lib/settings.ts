import type { Settings } from "./types";

/** Bounds mirrored from `crates/clipforge-core/src/settings.rs`. */
export const LIMITS = {
  historyLimit: { min: 10, max: 1_000_000 },
  retentionDays: { min: 1, max: 3_650 },
  pollIntervalMs: { min: 100, max: 10_000 },
  maxImageBytes: { min: 64 * 1024, max: 256 * 1024 * 1024 },
  maxTextBytes: { min: 1024, max: 64 * 1024 * 1024 },
} as const;

const MIB = 1024 * 1024;

export interface SettingsDraft {
  historyLimit: string;
  retentionDays: string;
  pollIntervalMs: string;
  maxImageMb: string;
  maxTextMb: string;
  retainForever: boolean;
}

export function toDraft(settings: Settings): SettingsDraft {
  return {
    historyLimit: String(settings.history_limit),
    retentionDays: settings.retention_days === null ? "30" : String(settings.retention_days),
    pollIntervalMs: String(settings.poll_interval_ms),
    maxImageMb: formatMib(settings.max_image_bytes),
    maxTextMb: formatMib(settings.max_text_bytes),
    retainForever: settings.retention_days === null,
  };
}

/** Renders a byte count as a compact MiB value (up to two decimals). */
export function formatMib(bytes: number): string {
  const value = bytes / MIB;
  return Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0+$/, "").replace(/\.$/, "");
}

export function parseMib(value: string): number | null {
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed) || parsed <= 0) {
    return null;
  }
  return Math.round(parsed * MIB);
}

function parseInteger(value: string): number | null {
  const trimmed = value.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  return Number(trimmed);
}

/**
 * Validates the editable fields and produces a full `Settings` payload.
 * Returns field errors keyed by the draft field so the form can render them.
 */
export function fromDraft(
  draft: SettingsDraft,
  base: Settings,
): { settings: Settings; errors: Partial<Record<keyof SettingsDraft, string>> } {
  const errors: Partial<Record<keyof SettingsDraft, string>> = {};

  const historyLimit = parseInteger(draft.historyLimit);
  if (historyLimit === null) {
    errors.historyLimit = "Enter a whole number.";
  } else if (historyLimit < LIMITS.historyLimit.min || historyLimit > LIMITS.historyLimit.max) {
    errors.historyLimit = `Must be between ${LIMITS.historyLimit.min} and ${LIMITS.historyLimit.max}.`;
  }

  const pollIntervalMs = parseInteger(draft.pollIntervalMs);
  if (pollIntervalMs === null) {
    errors.pollIntervalMs = "Enter a whole number.";
  } else if (
    pollIntervalMs < LIMITS.pollIntervalMs.min ||
    pollIntervalMs > LIMITS.pollIntervalMs.max
  ) {
    errors.pollIntervalMs = `Must be between ${LIMITS.pollIntervalMs.min} and ${LIMITS.pollIntervalMs.max} ms.`;
  }

  let retentionDays: number | null = null;
  if (!draft.retainForever) {
    const parsed = parseInteger(draft.retentionDays);
    if (parsed === null) {
      errors.retentionDays = "Enter a whole number of days.";
    } else if (parsed < LIMITS.retentionDays.min || parsed > LIMITS.retentionDays.max) {
      errors.retentionDays = `Must be between ${LIMITS.retentionDays.min} and ${LIMITS.retentionDays.max}.`;
    } else {
      retentionDays = parsed;
    }
  }

  const maxImageBytes = parseMib(draft.maxImageMb);
  if (maxImageBytes === null) {
    errors.maxImageMb = "Enter a size in MiB.";
  } else if (
    maxImageBytes < LIMITS.maxImageBytes.min ||
    maxImageBytes > LIMITS.maxImageBytes.max
  ) {
    errors.maxImageMb = `Must be between ${formatMib(LIMITS.maxImageBytes.min)} and ${formatMib(
      LIMITS.maxImageBytes.max,
    )} MiB.`;
  }

  const maxTextBytes = parseMib(draft.maxTextMb);
  if (maxTextBytes === null) {
    errors.maxTextMb = "Enter a size in MiB.";
  } else if (maxTextBytes < LIMITS.maxTextBytes.min || maxTextBytes > LIMITS.maxTextBytes.max) {
    errors.maxTextMb = `Must be between ${formatMib(LIMITS.maxTextBytes.min)} and ${formatMib(
      LIMITS.maxTextBytes.max,
    )} MiB.`;
  }

  return {
    settings: {
      ...base,
      history_limit: historyLimit ?? base.history_limit,
      retention_days: retentionDays,
      poll_interval_ms: pollIntervalMs ?? base.poll_interval_ms,
      max_image_bytes: maxImageBytes ?? base.max_image_bytes,
      max_text_bytes: maxTextBytes ?? base.max_text_bytes,
    },
    errors,
  };
}

export function hasErrors(errors: Partial<Record<keyof SettingsDraft, string>>): boolean {
  return Object.keys(errors).length > 0;
}
