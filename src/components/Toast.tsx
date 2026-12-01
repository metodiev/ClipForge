import { useEffect } from "react";

export interface ToastMessage {
  id: number;
  text: string;
  tone: "info" | "error";
}

interface ToastProps {
  message: ToastMessage | null;
  onDismiss: () => void;
}

/** Single transient message; auto-dismisses so it never blocks the list. */
export function Toast({ message, onDismiss }: ToastProps) {
  useEffect(() => {
    if (!message) return;
    const timer = window.setTimeout(onDismiss, message.tone === "error" ? 6000 : 2500);
    return () => window.clearTimeout(timer);
  }, [message, onDismiss]);

  if (!message) {
    return null;
  }

  return (
    <div
      role={message.tone === "error" ? "alert" : "status"}
      className={`pointer-events-none fixed bottom-4 left-1/2 z-50 -translate-x-1/2 rounded-lg px-3 py-1.5 text-[12px] shadow-lg ${
        message.tone === "error"
          ? "bg-rose-600 text-white"
          : "bg-slate-900 text-slate-50 dark:bg-slate-100 dark:text-slate-900"
      }`}
    >
      {message.text}
    </div>
  );
}
