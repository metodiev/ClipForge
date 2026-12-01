export type PayloadKind = "text" | "html" | "image" | "files";

export type Category =
  | "text"
  | "code"
  | "image"
  | "url"
  | "files"
  | "email"
  | "other";

export interface ClipboardEntry {
  id: number;
  payload_kind: PayloadKind;
  category: Category;
  content: string | null;
  content_html: string | null;
  preview: string;
  size_bytes: number;
  is_pinned: boolean;
  is_favorite: boolean;
  is_sensitive: boolean;
  source_app_name: string | null;
  source_app_id: string | null;
  created_at: number;
  last_copied_at: number;
  expires_at: number | null;
}

export interface EntryCursor {
  last_copied_at: number;
  id: number;
}

export interface Page {
  entries: ClipboardEntry[];
  next_cursor: EntryCursor | null;
}

export interface EntryQuery {
  text?: string;
  category?: Category;
  pinned_only?: boolean;
  favorites_only?: boolean;
  include_sensitive?: boolean;
  collection_id?: number;
  cursor?: EntryCursor;
  limit: number;
}

export interface Collection {
  id: number;
  name: string;
  description: string | null;
  entry_count: number;
  created_at: number;
  updated_at: number;
}

export type Theme = "system" | "light" | "dark";
export type SensitivePolicy = "flag" | "ignore";

export interface Settings {
  monitoring_enabled: boolean;
  history_limit: number;
  retention_days: number | null;
  store_images: boolean;
  capture_html: boolean;
  start_at_login: boolean;
  minimize_to_tray: boolean;
  theme: Theme;
  sensitive_policy: SensitivePolicy;
  poll_interval_ms: number;
  max_image_bytes: number;
  max_text_bytes: number;
  global_shortcut: string;
}

export interface PlatformCapabilities {
  background_monitoring: boolean;
  source_attribution: boolean;
  notes: string;
}

export interface MonitorStatus {
  running: boolean;
  paused: boolean;
  capabilities: PlatformCapabilities | null;
  last_capture_at: number | null;
  last_skip: string | null;
  last_error: string | null;
}

export type AppMatchKind = "bundle_id" | "exe_name" | "wm_class";

export interface CategoryCount {
  category: Category;
  count: number;
}

export interface HistoryStats {
  total: number;
  pinned: number;
  favorites: number;
  sensitive: number;
  by_category: CategoryCount[];
}

export interface ExcludedApp {
  id: number;
  match_kind: AppMatchKind;
  pattern: string;
}
