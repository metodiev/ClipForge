import { useEffect, useState } from "react";

import {
  addExcludedApp,
  listExcludedApps,
  loadSettings,
  removeExcludedApp,
  saveSettings,
} from "../lib/backend";
import { formatMib, fromDraft, hasErrors, toDraft, type SettingsDraft } from "../lib/settings";
import { ShortcutRecorder } from "./ShortcutRecorder";
import type { AppMatchKind, ExcludedApp, Settings, Theme } from "../lib/types";

interface SettingsDialogProps {
  open: boolean;
  onClose: () => void;
  onSaved: (settings: Settings, warnings: string[]) => void;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
}

const FIELD =
  "w-full rounded-md border border-slate-300 bg-white px-2 py-1 text-[12px] text-slate-800 outline-none focus:border-indigo-400 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100";
const LABEL = "block text-[11px] font-medium text-slate-500 dark:text-slate-400";
const HINT = "mt-0.5 text-[10px] text-slate-400 dark:text-slate-500";

const MATCH_LABELS: Record<AppMatchKind, string> = {
  bundle_id: "Bundle id (macOS)",
  exe_name: "Executable (Windows)",
  wm_class: "WM class (Linux)",
};

export function SettingsDialog({
  open,
  onClose,
  onSaved,
  theme,
  onThemeChange,
}: SettingsDialogProps) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [draft, setDraft] = useState<SettingsDraft | null>(null);
  const [errors, setErrors] = useState<Partial<Record<keyof SettingsDraft, string>>>({});
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [excluded, setExcluded] = useState<ExcludedApp[]>([]);
  const [newKind, setNewKind] = useState<AppMatchKind>("bundle_id");
  const [newPattern, setNewPattern] = useState("");

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    Promise.all([loadSettings(), listExcludedApps()])
      .then(([loaded, apps]) => {
        if (cancelled) return;
        setSettings(loaded);
        setDraft(toDraft(loaded));
        setExcluded(apps);
        setErrors({});
        setLoadError(null);
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setLoadError(cause instanceof Error ? cause.message : String(cause));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) {
    return null;
  }

  const update = (field: keyof SettingsDraft, value: string | boolean) => {
    setDraft((current) => (current ? { ...current, [field]: value } : current));
    setErrors((current) => ({ ...current, [field]: undefined }));
  };

  const save = async () => {
    if (!settings || !draft) return;
    const result = fromDraft(draft, settings);
    if (hasErrors(result.errors)) {
      setErrors(result.errors);
      return;
    }
    setSaving(true);
    setSaveError(null);
    try {
      const outcome = await saveSettings(result.settings);
      setSettings(result.settings);
      onSaved(result.settings, outcome.warnings);
      onClose();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const addExclusion = async () => {
    const pattern = newPattern.trim();
    if (!pattern) return;
    try {
      await addExcludedApp(newKind, pattern);
      setExcluded(await listExcludedApps());
      setNewPattern("");
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const removeExclusion = async (id: number) => {
    try {
      await removeExcludedApp(id);
      setExcluded(await listExcludedApps());
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Settings"
      className="fixed inset-0 z-40 grid place-items-center bg-slate-900/40 p-6"
      onClick={onClose}
    >
      <div
        className="flex max-h-[85vh] w-full max-w-lg flex-col overflow-hidden rounded-xl bg-white shadow-xl dark:bg-slate-900"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="flex items-center justify-between border-b border-slate-100 px-5 py-3 dark:border-slate-800">
          <h2 className="text-sm font-semibold">Settings</h2>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close settings"
            className="rounded px-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800"
          >
            ✕
          </button>
        </header>

        <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-5 py-4">
          {loadError ? (
            <p role="alert" className="text-[12px] text-rose-600 dark:text-rose-400">
              Could not load settings: {loadError}
            </p>
          ) : null}

          <section>
            <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
              Appearance
            </h3>
            <div className="mt-2 grid grid-cols-3 gap-2">
              {(["system", "light", "dark"] as const).map((choice) => (
                <button
                  key={choice}
                  type="button"
                  onClick={() => onThemeChange(choice)}
                  aria-pressed={theme === choice}
                  className={`rounded-lg border px-2 py-1.5 text-[12px] capitalize ${
                    theme === choice
                      ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/40 dark:text-indigo-300"
                      : "border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                  }`}
                >
                  {choice}
                </button>
              ))}
            </div>
          </section>

          {settings && draft ? (
            <>
              <section>
                <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
                  Capture
                </h3>
                <div className="mt-2 space-y-3">
                  <label className="flex items-center gap-2 text-[12px] text-slate-700 dark:text-slate-300">
                    <input
                      type="checkbox"
                      checked={settings.monitoring_enabled}
                      onChange={(event) =>
                        setSettings({ ...settings, monitoring_enabled: event.target.checked })
                      }
                      className="size-3.5 accent-indigo-600"
                    />
                    Monitor the clipboard
                  </label>
                  <label className="flex items-center gap-2 text-[12px] text-slate-700 dark:text-slate-300">
                    <input
                      type="checkbox"
                      checked={settings.capture_html}
                      onChange={(event) =>
                        setSettings({ ...settings, capture_html: event.target.checked })
                      }
                      className="size-3.5 accent-indigo-600"
                    />
                    Keep rich formatting (HTML)
                  </label>
                  <label className="flex items-center gap-2 text-[12px] text-slate-700 dark:text-slate-300">
                    <input
                      type="checkbox"
                      checked={settings.store_images}
                      onChange={(event) =>
                        setSettings({ ...settings, store_images: event.target.checked })
                      }
                      className="size-3.5 accent-indigo-600"
                    />
                    Capture images
                  </label>

                  <div>
                    <label className={LABEL} htmlFor="sensitive-policy">
                      Content that looks like a credential
                    </label>
                    <select
                      id="sensitive-policy"
                      value={settings.sensitive_policy}
                      onChange={(event) =>
                        setSettings({
                          ...settings,
                          sensitive_policy: event.target.value as Settings["sensitive_policy"],
                        })
                      }
                      className={`${FIELD} mt-1`}
                    >
                      <option value="flag">Store it, but mask it in the UI</option>
                      <option value="ignore">Never store it</option>
                    </select>
                  </div>

                  <div className="grid grid-cols-2 gap-3">
                    <div>
                      <label className={LABEL} htmlFor="poll-interval">
                        Poll interval (ms)
                      </label>
                      <input
                        id="poll-interval"
                        inputMode="numeric"
                        value={draft.pollIntervalMs}
                        onChange={(event) => update("pollIntervalMs", event.target.value)}
                        className={`${FIELD} mt-1`}
                        aria-invalid={errors.pollIntervalMs ? true : undefined}
                      />
                      {errors.pollIntervalMs ? (
                        <p className={HINT}>{errors.pollIntervalMs}</p>
                      ) : (
                        <p className={HINT}>100–10,000; lower feels faster.</p>
                      )}
                    </div>
                    <div>
                      <label className={LABEL} htmlFor="max-text">
                        Max text size (MiB)
                      </label>
                      <input
                        id="max-text"
                        inputMode="decimal"
                        value={draft.maxTextMb}
                        onChange={(event) => update("maxTextMb", event.target.value)}
                        className={`${FIELD} mt-1`}
                        aria-invalid={errors.maxTextMb ? true : undefined}
                      />
                      {errors.maxTextMb ? <p className={HINT}>{errors.maxTextMb}</p> : null}
                    </div>
                    <div>
                      <label className={LABEL} htmlFor="max-image">
                        Max image size (MiB)
                      </label>
                      <input
                        id="max-image"
                        inputMode="decimal"
                        value={draft.maxImageMb}
                        onChange={(event) => update("maxImageMb", event.target.value)}
                        className={`${FIELD} mt-1`}
                        aria-invalid={errors.maxImageMb ? true : undefined}
                      />
                      {errors.maxImageMb ? (
                        <p className={HINT}>{errors.maxImageMb}</p>
                      ) : (
                        <p className={HINT}>Up to {formatMib(256 * 1024 * 1024)} MiB.</p>
                      )}
                    </div>
                  </div>
                </div>
              </section>

              <section>
                <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
                  History
                </h3>
                <div className="mt-2 grid grid-cols-2 gap-3">
                  <div>
                    <label className={LABEL} htmlFor="history-limit">
                      Maximum entries
                    </label>
                    <input
                      id="history-limit"
                      inputMode="numeric"
                      value={draft.historyLimit}
                      onChange={(event) => update("historyLimit", event.target.value)}
                      className={`${FIELD} mt-1`}
                      aria-invalid={errors.historyLimit ? true : undefined}
                    />
                    {errors.historyLimit ? (
                      <p className={HINT}>{errors.historyLimit}</p>
                    ) : (
                      <p className={HINT}>Pinned and favorites never count.</p>
                    )}
                  </div>
                  <div>
                    <label className={LABEL} htmlFor="retention">
                      Keep for (days)
                    </label>
                    <input
                      id="retention"
                      inputMode="numeric"
                      disabled={draft.retainForever}
                      value={draft.retentionDays}
                      onChange={(event) => update("retentionDays", event.target.value)}
                      className={`${FIELD} mt-1 disabled:opacity-50`}
                      aria-invalid={errors.retentionDays ? true : undefined}
                    />
                    <label className="mt-1 flex items-center gap-1.5 text-[11px] text-slate-500 dark:text-slate-400">
                      <input
                        type="checkbox"
                        checked={draft.retainForever}
                        onChange={(event) => update("retainForever", event.target.checked)}
                        className="size-3 accent-indigo-600"
                      />
                      Keep forever
                    </label>
                    {errors.retentionDays ? <p className={HINT}>{errors.retentionDays}</p> : null}
                  </div>
                </div>
              </section>

              <section>
                <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
                  Excluded applications
                </h3>
                <p className="mt-0.5 text-[11px] text-slate-400 dark:text-slate-500">
                  Content copied from these applications is never stored. `*` works as a
                  wildcard. On Linux, source detection is unavailable, so exclusions do not
                  apply yet.
                </p>
                <ul className="mt-2 space-y-1">
                  {excluded.map((app) => (
                    <li
                      key={app.id}
                      className="flex items-center justify-between gap-2 rounded border border-slate-200 px-2 py-1 text-[11px] dark:border-slate-700"
                    >
                      <span className="min-w-0 truncate">
                        <span className="text-slate-400">{MATCH_LABELS[app.match_kind]}: </span>
                        <span className="font-mono text-slate-700 dark:text-slate-300">
                          {app.pattern}
                        </span>
                      </span>
                      <button
                        type="button"
                        onClick={() => void removeExclusion(app.id)}
                        aria-label={`Remove exclusion ${app.pattern}`}
                        className="shrink-0 rounded px-1 text-slate-400 hover:text-rose-600"
                      >
                        ✕
                      </button>
                    </li>
                  ))}
                </ul>
                <form
                  className="mt-2 flex gap-1.5"
                  onSubmit={(event) => {
                    event.preventDefault();
                    void addExclusion();
                  }}
                >
                  <select
                    aria-label="Match kind"
                    value={newKind}
                    onChange={(event) => setNewKind(event.target.value as AppMatchKind)}
                    className={`${FIELD} w-36 shrink-0`}
                  >
                    {(Object.keys(MATCH_LABELS) as AppMatchKind[]).map((kind) => (
                      <option key={kind} value={kind}>
                        {MATCH_LABELS[kind]}
                      </option>
                    ))}
                  </select>
                  <input
                    aria-label="Exclusion pattern"
                    value={newPattern}
                    onChange={(event) => setNewPattern(event.target.value)}
                    placeholder="com.1password.1password"
                    className={FIELD}
                  />
                  <button
                    type="submit"
                    className="shrink-0 rounded-md border border-slate-300 px-2 text-[11px] text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                  >
                    Add
                  </button>
                </form>
              </section>

              <section>
                <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
                  Shortcut
                </h3>
                <div className="mt-1">
                  <ShortcutRecorder
                    value={settings.global_shortcut}
                    onChange={(accelerator) =>
                      setSettings({ ...settings, global_shortcut: accelerator })
                    }
                  />
                </div>
                <p className="mt-1 text-[10px] text-slate-400 dark:text-slate-500">
                  Opens or hides ClipForge from anywhere. If the system already uses this
                  combination, saving will report it.
                </p>
              </section>

              <section>
                <h3 className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase dark:text-slate-500">
                  System
                </h3>
                <div className="mt-2 space-y-2">
                  <label className="flex items-center gap-2 text-[12px] text-slate-700 dark:text-slate-300">
                    <input
                      type="checkbox"
                      checked={settings.minimize_to_tray}
                      onChange={(event) =>
                        setSettings({ ...settings, minimize_to_tray: event.target.checked })
                      }
                      className="size-3.5 accent-indigo-600"
                    />
                    Keep running in the tray when the window is closed
                  </label>
                  <label className="flex items-center gap-2 text-[12px] text-slate-700 dark:text-slate-300">
                    <input
                      type="checkbox"
                      checked={settings.start_at_login}
                      onChange={(event) =>
                        setSettings({ ...settings, start_at_login: event.target.checked })
                      }
                      className="size-3.5 accent-indigo-600"
                    />
                    Start ClipForge when I log in (hidden in the tray)
                  </label>
                </div>
              </section>
            </>
          ) : null}

          {saveError ? (
            <p role="alert" className="text-[12px] text-rose-600 dark:text-rose-400">
              {saveError}
            </p>
          ) : null}
        </div>

        <footer className="flex justify-end gap-2 border-t border-slate-100 px-5 py-3 dark:border-slate-800">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-slate-300 px-3 py-1.5 text-[12px] text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => void save()}
            disabled={saving || !draft}
            className="rounded-lg bg-indigo-600 px-3 py-1.5 text-[12px] font-medium text-white hover:bg-indigo-500 disabled:opacity-60"
          >
            {saving ? "Saving…" : "Save"}
          </button>
        </footer>
      </div>
    </div>
  );
}
