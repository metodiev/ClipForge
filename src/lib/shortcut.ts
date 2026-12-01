/**
 * Accelerator helpers.
 *
 * The string format mirrors `crates/clipforge-core/src/settings.rs`: modifiers
 * joined with `+`, then one key. Names are chosen so that both the core parser
 * and the shell's global-shortcut plugin accept them.
 */

export const DEFAULT_SHORTCUT = "CmdOrCtrl+Shift+V";

export function isMacPlatform(userAgent = navigator.userAgent): boolean {
  return /Mac|iPhone|iPad/.test(userAgent);
}

const MODIFIER_GLYPHS: Record<string, string> = {
  CmdOrCtrl: "⌘",
  Super: "⌘",
  Ctrl: "⌃",
  Control: "⌃",
  Alt: "⌥",
  Option: "⌥",
  Shift: "⇧",
};

const MODIFIER_LABELS: Record<string, string> = {
  CmdOrCtrl: "Ctrl",
  Super: "Cmd",
  Ctrl: "Ctrl",
  Control: "Ctrl",
  Alt: "Alt",
  Option: "Alt",
  Shift: "Shift",
};

/** Renders an accelerator for display, native-style on macOS. */
export function formatAccelerator(accelerator: string, mac = isMacPlatform()): string {
  const parts = accelerator.split("+").map((part) => part.trim()).filter(Boolean);
  if (parts.length === 0) return "";
  const key = parts.pop()!;
  const displayKey = keyLabel(key);
  if (mac) {
    const glyphs = parts.map((part) => MODIFIER_GLYPHS[part] ?? part).join("");
    return `${glyphs}${displayKey}`;
  }
  const labels = parts.map((part) => labelForNonMac(part));
  return [...labels, displayKey].join("+");
}

function labelForNonMac(modifier: string): string {
  if (modifier === "Super") return "Win";
  return MODIFIER_LABELS[modifier] ?? modifier;
}

function keyLabel(key: string): string {
  const lower = key.toLowerCase();
  const special: Record<string, string> = {
    space: "Space",
    tab: "Tab",
    enter: "↵",
    escape: "Esc",
    esc: "Esc",
    backspace: "⌫",
    delete: "Del",
    insert: "Ins",
    home: "Home",
    end: "End",
    pageup: "PgUp",
    pagedown: "PgDn",
    up: "↑",
    down: "↓",
    left: "←",
    right: "→",
    arrowup: "↑",
    arrowdown: "↓",
    arrowleft: "←",
    arrowright: "→",
  };
  return special[lower] ?? key.toUpperCase();
}

export interface RecordedShortcut {
  accelerator: string;
  /** False while the user has only pressed modifiers. */
  complete: boolean;
}

/**
 * Converts a keyboard event into an accelerator.
 *
 * Returns `null` when the event cannot be used (a bare key with no modifier is
 * rejected because it would capture the whole keyboard).
 */
export function acceleratorFromEvent(event: KeyboardEvent): RecordedShortcut | null {
  const modifiers: string[] = [];
  if (event.metaKey) modifiers.push("Super");
  if (event.ctrlKey) modifiers.push("Ctrl");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");

  const key = keyFromEvent(event);
  if (key === null) {
    // Only modifiers are held so far: report progress without changing value.
    return { accelerator: modifiers.join("+"), complete: false };
  }
  if (modifiers.length === 0) {
    return null;
  }
  return { accelerator: [...modifiers, key].join("+"), complete: true };
}

function keyFromEvent(event: KeyboardEvent): string | null {
  const code = event.code;
  if (code.startsWith("Key") && code.length === 4) return code.slice(3);
  if (code.startsWith("Digit") && code.length === 6) return code.slice(5);
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;

  const byKey: Record<string, string> = {
    " ": "Space",
    Spacebar: "Space",
    Tab: "Tab",
    Enter: "Enter",
    Escape: "Escape",
    Esc: "Escape",
    Backspace: "Backspace",
    Delete: "Delete",
    Insert: "Insert",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
  };
  if (byKey[event.key]) return byKey[event.key];

  const punctuation: Record<string, string> = {
    "`": "`",
    "-": "-",
    "=": "=",
    "[": "[",
    "]": "]",
    "\\": "\\",
    ";": ";",
    "'": "'",
    ",": ",",
    ".": ".",
    "/": "/",
  };
  if (punctuation[event.key]) return punctuation[event.key];

  // Fall back to the physical key for layouts where `key` is a composed char.
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  return null;
}

/** Mirrors the Rust validator closely enough to give instant feedback. */
export function validateAccelerator(accelerator: string): string | null {
  const trimmed = accelerator.trim();
  if (!trimmed) return "Enter a shortcut.";
  const parts = trimmed.split("+").map((part) => part.trim());
  if (parts.some((part) => !part)) return "Check the '+' signs in the shortcut.";
  const key = parts.pop()!;
  const modifiers = parts.map((part) => part.toLowerCase());
  if (modifiers.length === 0) {
    return "Include at least one modifier (Ctrl, Alt, Shift or Cmd/Win).";
  }
  const known = new Set([
    "ctrl",
    "control",
    "shift",
    "alt",
    "option",
    "opt",
    "meta",
    "super",
    "cmd",
    "command",
    "win",
    "cmdorctrl",
  ]);
  for (const modifier of modifiers) {
    if (!known.has(modifier)) return `Unknown modifier “${modifier}”.`;
  }
  const named = new Set([
    "space",
    "tab",
    "enter",
    "escape",
    "esc",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "left",
    "right",
    "up",
    "down",
    "arrowleft",
    "arrowright",
    "arrowup",
    "arrowdown",
    "printscreen",
    "scrolllock",
    "capslock",
    "numlock",
    "pause",
  ]);
  const lower = key.toLowerCase();
  const single = key.length === 1 && /[a-z0-9`\-=[\]\\;',./]/i.test(key);
  const fn = /^f([1-9]|1[0-2])$/i.test(key);
  if (!single && !named.has(lower) && !fn) {
    return `Unsupported key “${key}”.`;
  }
  return null;
}
