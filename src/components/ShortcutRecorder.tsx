import { useEffect, useRef, useState } from "react";

import {
  acceleratorFromEvent,
  formatAccelerator,
  validateAccelerator,
} from "../lib/shortcut";

interface ShortcutRecorderProps {
  value: string;
  onChange: (accelerator: string) => void;
}

/**
 * Records a global shortcut by capturing the next key combination.
 *
 * The browser cannot register global shortcuts, and it cannot prevent the OS
 * from acting on the combination either; this component only records the
 * accelerator, which the Rust side registers. A combination the OS already owns
 * is reported by the backend after saving.
 */
export function ShortcutRecorder({ value, onChange }: ShortcutRecorderProps) {
  const [recording, setRecording] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const buttonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!recording) return;
    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setRecording(false);
        setPreview(null);
        setError(null);
        return;
      }
      const recorded = acceleratorFromEvent(event);
      if (recorded === null) {
        setError("Include at least one modifier (Ctrl, Alt, Shift or Cmd/Win).");
        setPreview(null);
        return;
      }
      setPreview(formatAccelerator(recorded.accelerator));
      if (!recorded.complete) {
        setError(null);
        return;
      }
      const problem = validateAccelerator(recorded.accelerator);
      if (problem) {
        setError(problem);
        return;
      }
      onChange(recorded.accelerator);
      setRecording(false);
      setPreview(null);
      setError(null);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, onChange]);

  return (
    <div>
      <button
        ref={buttonRef}
        type="button"
        aria-label="Change global shortcut"
        aria-pressed={recording}
        onClick={() => {
          setRecording(true);
          setPreview(null);
          setError(null);
          buttonRef.current?.focus();
        }}
        className={`w-full rounded-md border px-2 py-1 font-mono text-[12px] ${
          recording
            ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/40 dark:text-indigo-300"
            : "border-slate-300 text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
        }`}
      >
        {recording ? (preview ?? "Press a key combination…") : formatAccelerator(value)}
      </button>
      {recording ? (
        <p className="mt-1 text-[10px] text-slate-400 dark:text-slate-500">
          Esc cancels. The shortcut is registered after saving.
        </p>
      ) : null}
      {error ? (
        <p role="alert" className="mt-1 text-[10px] text-rose-600 dark:text-rose-400">
          {error}
        </p>
      ) : null}
    </div>
  );
}
