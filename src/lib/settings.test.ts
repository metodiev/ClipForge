import { describe, expect, it } from "vitest";

import { formatMib, fromDraft, hasErrors, parseMib, toDraft } from "./settings";
import type { Settings } from "./types";

const base: Settings = {
  monitoring_enabled: true,
  history_limit: 500,
  retention_days: null,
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
};

describe("MiB formatting", () => {
  it("round-trips whole and fractional values", () => {
    expect(formatMib(8 * 1024 * 1024)).toBe("8");
    expect(formatMib(1.5 * 1024 * 1024)).toBe("1.5");
    expect(parseMib("8")).toBe(8 * 1024 * 1024);
    expect(parseMib("1.5")).toBe(1.5 * 1024 * 1024);
  });

  it("rejects nonsense", () => {
    expect(parseMib("")).toBeNull();
    expect(parseMib("-1")).toBeNull();
    expect(parseMib("abc")).toBeNull();
  });
});

describe("toDraft / fromDraft", () => {
  it("round-trips the editable fields", () => {
    const settings: Settings = {
      ...base,
      history_limit: 1234,
      retention_days: 14,
      poll_interval_ms: 750,
    };
    const { settings: restored, errors } = fromDraft(toDraft(settings), base);
    expect(errors).toEqual({});
    expect(restored.history_limit).toBe(1234);
    expect(restored.retention_days).toBe(14);
    expect(restored.poll_interval_ms).toBe(750);
    expect(restored.max_image_bytes).toBe(settings.max_image_bytes);
  });

  it("maps retainForever to a null retention", () => {
    const draft = { ...toDraft({ ...base, retention_days: 7 }), retainForever: true };
    const { settings } = fromDraft(draft, base);
    expect(settings.retention_days).toBeNull();
  });

  it("reports field errors without throwing", () => {
    const draft = { ...toDraft(base), historyLimit: "5", pollIntervalMs: "10", maxTextMb: "0" };
    const { errors } = fromDraft(draft, base);
    expect(hasErrors(errors)).toBe(true);
    expect(errors.historyLimit).toContain("between 10");
    expect(errors.pollIntervalMs).toContain("between 100");
    expect(errors.maxTextMb).toBeDefined();
    expect(errors.retentionDays).toBeUndefined();
  });

  it("rejects negative and fractional integers", () => {
    const draft = { ...toDraft(base), historyLimit: "-10", pollIntervalMs: "1.5" };
    const { errors } = fromDraft(draft, base);
    expect(errors.historyLimit).toBeDefined();
    expect(errors.pollIntervalMs).toBeDefined();
  });

  it("keeps untouched settings from the base payload", () => {
    const { settings } = fromDraft(toDraft(base), base);
    expect(settings.theme).toBe(base.theme);
    expect(settings.sensitive_policy).toBe(base.sensitive_policy);
    expect(settings.global_shortcut).toBe(base.global_shortcut);
  });
});
