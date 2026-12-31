import { useEffect, useRef } from "react";
import { Loader2, Search, X } from "lucide-react";

interface TopBarSearchProps {
  readonly isOpen: boolean;
  readonly query: string;
  readonly isLoading: boolean;
  readonly disabled?: boolean;
  readonly onOpen: () => void;
  readonly onClose: () => void;
  readonly onQueryChange: (query: string) => void;
  readonly onSubmit: () => void;
}

export function TopBarSearch({
  isOpen,
  query,
  isLoading,
  disabled = false,
  onOpen,
  onClose,
  onQueryChange,
  onSubmit,
}: TopBarSearchProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (isOpen) {
      inputRef.current?.focus();
    }
  }, [isOpen]);

  // Global Cmd/Ctrl+K shortcut to enter and focus message search.
  useEffect(() => {
    if (disabled) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (isOpen) {
          inputRef.current?.focus();
          inputRef.current?.select();
        } else {
          onOpen();
        }
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [disabled, isOpen, onOpen]);

  if (disabled) return null;

  if (!isOpen) {
    return (
      <button
        type="button"
        onClick={onOpen}
        aria-label="Search messages"
        title="Search messages (⌘K)"
        className="rounded-md p-1.5 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-100"
      >
        <Search className="h-4 w-4" />
      </button>
    );
  }

  return (
    <div className="flex w-full max-w-sm items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1 transition-all focus-within:border-blue-500">
      {isLoading ? (
        <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin text-blue-400" />
      ) : (
        <Search className="h-3.5 w-3.5 shrink-0 text-zinc-400" />
      )}
      <input
        ref={inputRef}
        type="text"
        value={query}
        onChange={(e) => onQueryChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          } else if (e.key === "Enter") {
            e.preventDefault();
            onSubmit();
          }
        }}
        placeholder="Search messages across channels…"
        aria-label="Search messages"
        className="min-w-0 flex-1 bg-transparent text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none"
      />
      <button
        type="button"
        onClick={onClose}
        aria-label="Close search"
        title="Close search (Esc)"
        className="rounded p-0.5 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-100"
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </div>
  );
}
