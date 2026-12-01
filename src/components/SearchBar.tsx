interface SearchBarProps {
  value: string;
  onChange: (value: string) => void;
  resultCount: number;
  loading: boolean;
  inputRef?: React.RefObject<HTMLInputElement | null>;
}

function shortcutLabel(): string {
  const isApple = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.userAgent);
  return isApple ? "⌘F" : "Ctrl+F";
}

export function SearchBar({ value, onChange, resultCount, loading, inputRef }: SearchBarProps) {
  return (
    <div className="flex items-center gap-3 border-b border-slate-200/80 px-4 py-3 dark:border-slate-800">
      <div className="relative flex-1">
        <span
          aria-hidden
          className="pointer-events-none absolute inset-y-0 left-3 grid place-items-center text-slate-400"
        >
          ⌕
        </span>
        <input
          ref={inputRef}
          type="search"
          value={value}
          onChange={(event) => onChange(event.target.value)}
          placeholder="Search clipboard history"
          aria-label="Search clipboard history"
          className="w-full rounded-lg border border-slate-200 bg-white py-2 pr-16 pl-8 text-[13px] text-slate-800 shadow-sm outline-none placeholder:text-slate-400 focus:border-indigo-400 focus:ring-2 focus:ring-indigo-500/20 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
        />
        <kbd className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 rounded border border-slate-200 bg-slate-50 px-1.5 py-0.5 text-[10px] text-slate-400 dark:border-slate-700 dark:bg-slate-800">
          {shortcutLabel()}
        </kbd>
      </div>
      <span className="text-[11px] whitespace-nowrap text-slate-400 tabular-nums">
        {loading ? "Searching…" : `${resultCount} ${resultCount === 1 ? "item" : "items"}`}
      </span>
    </div>
  );
}
