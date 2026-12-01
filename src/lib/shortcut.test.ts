import { describe, expect, it } from "vitest";

import {
  acceleratorFromEvent,
  formatAccelerator,
  isMacPlatform,
  validateAccelerator,
} from "./shortcut";

function keydown(init: Partial<KeyboardEvent>): KeyboardEvent {
  return {
    key: "",
    code: "",
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...init,
  } as KeyboardEvent;
}

describe("formatAccelerator", () => {
  it("renders macOS glyphs", () => {
    expect(formatAccelerator("CmdOrCtrl+Shift+V", true)).toBe("⌘⇧V");
    expect(formatAccelerator("Super+Space", true)).toBe("⌘Space");
    expect(formatAccelerator("Ctrl+Enter", true)).toBe("⌃↵");
  });

  it("renders readable labels elsewhere", () => {
    expect(formatAccelerator("Super+Shift+V", false)).toBe("Win+Shift+V");
    expect(formatAccelerator("Ctrl+Shift+V", false)).toBe("Ctrl+Shift+V");
    expect(formatAccelerator("Ctrl+ArrowUp", false)).toBe("Ctrl+↑");
  });

  it("handles empty input", () => {
    expect(formatAccelerator("")).toBe("");
  });

  it("detects the platform from the user agent", () => {
    expect(isMacPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe(true);
    expect(isMacPlatform("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe(false);
    expect(isMacPlatform("Mozilla/5.0 (X11; Linux x86_64)")).toBe(false);
  });
});

describe("acceleratorFromEvent", () => {
  it("records letter, digit and function keys by physical code", () => {
    expect(acceleratorFromEvent(keydown({ code: "KeyV", key: "v", metaKey: true }))).toEqual({
      accelerator: "Super+V",
      complete: true,
    });
    expect(acceleratorFromEvent(keydown({ code: "Digit7", key: "7", ctrlKey: true }))).toEqual({
      accelerator: "Ctrl+7",
      complete: true,
    });
    expect(acceleratorFromEvent(keydown({ code: "F5", key: "F5", altKey: true }))).toEqual({
      accelerator: "Alt+F5",
      complete: true,
    });
  });

  it("orders modifiers consistently", () => {
    const event = keydown({ code: "KeyK", key: "k", shiftKey: true, ctrlKey: true, altKey: true });
    expect(acceleratorFromEvent(event)?.accelerator).toBe("Ctrl+Alt+Shift+K");
  });

  it("uses named keys for special keys", () => {
    expect(acceleratorFromEvent(keydown({ key: " ", code: "Space", ctrlKey: true }))?.accelerator).toBe(
      "Ctrl+Space",
    );
    expect(
      acceleratorFromEvent(keydown({ key: "ArrowUp", code: "ArrowUp", metaKey: true }))?.accelerator,
    ).toBe("Super+Up");
  });

  it("reports partial input while only modifiers are held", () => {
    expect(acceleratorFromEvent(keydown({ key: "Shift", code: "ShiftLeft", shiftKey: true }))).toEqual({
      accelerator: "Shift",
      complete: false,
    });
  });

  it("rejects a bare key so the shortcut cannot capture the whole keyboard", () => {
    expect(acceleratorFromEvent(keydown({ code: "KeyV", key: "v" }))).toBeNull();
  });
});

describe("validateAccelerator", () => {
  it("accepts the default and recorded accelerators", () => {
    expect(validateAccelerator("CmdOrCtrl+Shift+V")).toBeNull();
    expect(validateAccelerator("Super+Space")).toBeNull();
    expect(validateAccelerator("Ctrl+F12")).toBeNull();
    expect(validateAccelerator("Ctrl+ArrowUp")).toBeNull();
    expect(validateAccelerator("Ctrl+/")).toBeNull();
  });

  it("explains each rejection", () => {
    expect(validateAccelerator("")).toContain("Enter a shortcut");
    expect(validateAccelerator("V")).toContain("at least one modifier");
    expect(validateAccelerator("Ctrl+")).toContain("'+'");
    expect(validateAccelerator("Hyper+V")).toContain("Unknown modifier");
    expect(validateAccelerator("Ctrl+F13")).toContain("Unsupported key");
    expect(validateAccelerator("Ctrl+Nonsense")).toContain("Unsupported key");
  });
});
