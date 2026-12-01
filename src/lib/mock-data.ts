/** Tiny helpers shared by the mock backend. */

export type MockKind = "text" | "code" | "url" | "email" | "image" | "files" | "sensitive";

export function buildPreview(text: string): string {
  return text.split(/\s+/).join(" ").slice(0, 120);
}

export function classify(text: string): "text" | "code" | "url" | "email" {
  const trimmed = text.trim();
  if (/^https?:\/\//.test(trimmed)) return "url";
  if (/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(trimmed)) return "email";
  if (/(=>|->|::|fn |const |SELECT )/.test(trimmed)) return "code";
  return "text";
}
