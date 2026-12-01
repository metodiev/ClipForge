import type { MonitorStatus } from "../lib/types";

interface MonitorBannerProps {
  status: MonitorStatus;
  onToggle: () => void;
  busy: boolean;
}

const tone = {
  info: "border-slate-200 bg-slate-50 text-slate-600 dark:border-slate-800 dark:bg-slate-900/60 dark:text-slate-300",
  warn: "border-amber-200 bg-amber-50 text-amber-800 dark:border-amber-900/60 dark:bg-amber-950/40 dark:text-amber-300",
  error:
    "border-rose-200 bg-rose-50 text-rose-700 dark:border-rose-900/60 dark:bg-rose-950/40 dark:text-rose-300",
} as const;

const KIND_LABELS: Record<string, string> = {
  Empty: "empty",
  ExcludedApplication: "excluded application",
  SensitiveContent: "sensitive content",
  ImagesDisabled: "images disabled",
  ImageTooLarge: "image too large",
  TextTooLarge: "content too large",
  Paused: "paused",
};

function describeSkip(skip: string): string {
  return KIND_LABELS[skip] ?? skip;
}

/**
 * Reports the real state of the capture pipeline: stopped, paused, limited by
 * the platform, or rejecting payloads. It never renders clipboard content.
 */
export function MonitorBanner({ status, onToggle, busy }: MonitorBannerProps) {
  if (!status.running) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.error}`}>
        Clipboard monitoring stopped
        {status.last_error ? `: ${status.last_error}` : "."}
      </div>
    );
  }

  if (status.last_error) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.error}`}>
        Monitoring error: {status.last_error}
      </div>
    );
  }

  if (!status.capabilities) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.info}`}>
        Starting clipboard monitor…
      </div>
    );
  }

  if (!status.capabilities.background_monitoring) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.warn}`}>
        Background capture is not available on this system. {status.capabilities.notes}
      </div>
    );
  }

  if (status.paused) {
    return (
      <div className={`flex items-center justify-between gap-3 border-b px-4 py-2 text-[12px] ${tone.warn}`}>
        <span>Capture is paused. Nothing you copy is stored.</span>
        <button
          type="button"
          onClick={onToggle}
          disabled={busy}
          className="rounded-md border border-amber-300 px-2 py-0.5 text-[11px] hover:bg-amber-100 disabled:opacity-60 dark:border-amber-800 dark:hover:bg-amber-900/40"
        >
          Resume
        </button>
      </div>
    );
  }

  if (status.last_skip) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.info}`}>
        Last item not captured: {describeSkip(status.last_skip)}.
      </div>
    );
  }

  if (!status.capabilities.source_attribution) {
    return (
      <div className={`border-b px-4 py-2 text-[12px] ${tone.info}`}>
        {status.capabilities.notes}
      </div>
    );
  }

  return null;
}
