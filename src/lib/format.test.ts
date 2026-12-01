import { describe, expect, it } from "vitest";

import { categoryLabel, displayPreview, formatBytes, formatRelativeTime } from "./format";

describe("formatRelativeTime", () => {
  const now = Date.UTC(2026, 5, 1, 12, 0, 0);

  it("renders sub-minute deltas as now", () => {
    expect(formatRelativeTime(now - 5_000, now)).toBe("now");
    expect(formatRelativeTime(now + 5_000, now)).toBe("now");
  });

  it("renders minutes, hours and days", () => {
    expect(formatRelativeTime(now - 12 * 60_000, now)).toBe("12m");
    expect(formatRelativeTime(now - 3 * 3_600_000, now)).toBe("3h");
    expect(formatRelativeTime(now - 2 * 86_400_000, now)).toBe("2d");
  });

  it("falls back to a date beyond a week", () => {
    const formatted = formatRelativeTime(Date.UTC(2026, 0, 15), now);
    expect(formatted).not.toMatch(/^\d+[mhd]$/);
    expect(formatted.length).toBeGreaterThan(0);
  });
});

describe("formatBytes", () => {
  it("formats byte quantities", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
  });

  it("treats invalid input as zero", () => {
    expect(formatBytes(-5)).toBe("0 B");
    expect(formatBytes(Number.NaN)).toBe("0 B");
  });
});

describe("labels and masking", () => {
  it("maps categories to human labels", () => {
    expect(categoryLabel("url")).toBe("Links");
    expect(categoryLabel("code")).toBe("Code");
  });

  it("never renders sensitive previews", () => {
    expect(displayPreview("password=hunter2", true)).not.toContain("hunter2");
    expect(displayPreview("hello", false)).toBe("hello");
  });
});
