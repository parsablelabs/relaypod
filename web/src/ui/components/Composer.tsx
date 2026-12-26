import React, { useEffect, useMemo, useRef, useState } from "react";
import { Bot, Send, User } from "lucide-react";
import type { Identity } from "../../api/index.js";

interface ComposerProps {
  readonly textareaRef?: React.RefObject<HTMLTextAreaElement | null>;
  readonly value: string;
  readonly onChange: (next: string) => void;
  readonly onSubmit: () => Promise<void> | void;
  readonly identities: ReadonlyArray<Identity>;
  readonly placeholder: string;
}

interface MentionMatch {
  readonly start: number;
  readonly end: number;
  readonly query: string;
}

function findMentionAtCursor(text: string, cursor: number): MentionMatch | null {
  const before = text.slice(0, cursor);
  const match = /(^|\s)@([a-zA-Z0-9_-]*)$/.exec(before);
  if (!match) return null;
  const query = match[2] ?? "";
  const atIndex = before.length - query.length - 1;
  return { start: atIndex, end: cursor, query };
}

export function Composer({
  textareaRef: passedTextareaRef,
  value,
  onChange,
  onSubmit,
  identities,
  placeholder,
}: ComposerProps) {
  const localTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const textareaRef = passedTextareaRef ?? localTextareaRef;
  const [cursorPos, setCursorPos] = useState(value.length);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [dismissedAt, setDismissedAt] = useState<number | null>(null);

  const mention = useMemo(
    () => findMentionAtCursor(value, cursorPos),
    [value, cursorPos],
  );

  const suggestions = useMemo(() => {
    if (!mention || dismissedAt === mention.start) return [];
    const q = mention.query.toLowerCase();
    const matches = identities.filter((id) => {
      if (!q) return true;
      const handle = id.handle.toLowerCase();
      const desc = id.agent_config?.description?.toLowerCase() ?? "";
      return handle.includes(q) || desc.includes(q);
    });
    matches.sort((a, b) => {
      // Prefix matches first, then agents before humans, then alphabetical
      const aPrefix = a.handle.toLowerCase().startsWith(q) ? 0 : 1;
      const bPrefix = b.handle.toLowerCase().startsWith(q) ? 0 : 1;
      if (aPrefix !== bPrefix) return aPrefix - bPrefix;
      const aKind = a.kind === "agent" ? 0 : 1;
      const bKind = b.kind === "agent" ? 0 : 1;
      if (aKind !== bKind) return aKind - bKind;
      return a.handle.localeCompare(b.handle);
    });
    return matches.slice(0, 8);
  }, [mention, dismissedAt, identities]);

  const isOpen = suggestions.length > 0;

  useEffect(() => {
    setSelectedIndex(0);
  }, [mention?.query, mention?.start]);

  useEffect(() => {
    if (!mention) {
      setDismissedAt(null);
    }
  }, [mention]);

  const insertSuggestion = (identity: Identity) => {
    if (!mention) return;
    const inserted = `@${identity.handle} `;
    const nextValue =
      value.slice(0, mention.start) + inserted + value.slice(mention.end);
    const nextCursor = mention.start + inserted.length;
    onChange(nextValue);
    setCursorPos(nextCursor);
    setDismissedAt(null);

    requestAnimationFrame(() => {
      const el = textareaRef.current;
      if (el) {
        el.focus();
        el.setSelectionRange(nextCursor, nextCursor);
      }
    });
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (isOpen) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((i) => (i + 1) % suggestions.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex(
          (i) => (i - 1 + suggestions.length) % suggestions.length,
        );
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        const chosen = suggestions[selectedIndex] ?? suggestions[0];
        if (chosen) insertSuggestion(chosen);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        if (mention) setDismissedAt(mention.start);
        return;
      }
    }

    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      if (value.trim()) {
        void onSubmit();
      }
    }
  };

  const syncCursor = (el: HTMLTextAreaElement) => {
    setCursorPos(el.selectionStart ?? el.value.length);
  };

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (value.trim()) {
          void onSubmit();
        }
      }}
      className="relative border-t border-zinc-800/90 bg-zinc-950 p-3.5"
    >
      {isOpen && (
        <div
          role="listbox"
          aria-label="Mention suggestions"
          className="absolute right-3.5 bottom-full left-3.5 z-30 mb-1.5 max-h-60 overflow-y-auto rounded-xl border border-zinc-700/90 bg-zinc-900 p-1 shadow-2xl"
        >
          {suggestions.map((id, idx) => {
            const active = idx === selectedIndex;
            const meta = [
              id.agent_config?.harness,
              id.agent_config?.model,
              id.agent_config?.effort,
            ]
              .filter(Boolean)
              .join(" · ");
            return (
              <button
                key={id.id}
                type="button"
                role="option"
                aria-selected={active}
                onMouseDown={(e) => {
                  e.preventDefault();
                  insertSuggestion(id);
                }}
                onMouseEnter={() => setSelectedIndex(idx)}
                className={`flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors ${
                  active
                    ? "bg-blue-500/20 text-zinc-100"
                    : "text-zinc-300 hover:bg-zinc-800/80"
                }`}
              >
                <div className="flex min-w-0 items-center gap-2">
                  <span className="relative shrink-0">
                    {id.kind === "agent" ? (
                      <Bot className="h-3.5 w-3.5 text-violet-400" />
                    ) : (
                      <User className="h-3.5 w-3.5 text-zinc-400" />
                    )}
                    <span
                      className={`absolute -right-0.5 -bottom-0.5 h-2 w-2 rounded-full border border-zinc-900 ${
                        id.busy
                          ? "bg-amber-400"
                          : id.online
                            ? "bg-emerald-400"
                            : "bg-zinc-600"
                      }`}
                    />
                  </span>
                  <span className="truncate font-medium">@{id.handle}</span>
                </div>
                {meta && (
                  <span className="truncate font-mono text-[10px] text-zinc-500">
                    {meta}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}

      <div className="flex items-end gap-2 rounded-xl border border-zinc-800 bg-zinc-900 px-3.5 py-2.5 focus-within:border-blue-500/70">
        <textarea
          ref={textareaRef}
          rows={2}
          value={value}
          onChange={(e) => {
            onChange(e.target.value);
            syncCursor(e.target);
          }}
          onSelect={(e) => syncCursor(e.currentTarget)}
          onClick={(e) => syncCursor(e.currentTarget)}
          onKeyUp={(e) => syncCursor(e.currentTarget)}
          onKeyDown={handleKeyDown}
          placeholder={placeholder}
          className="flex-1 resize-none bg-transparent text-[13px] leading-relaxed text-zinc-100 placeholder:text-zinc-500 focus:outline-none"
        />
        <button
          type="submit"
          disabled={!value.trim()}
          className="rounded-lg bg-blue-600 p-2 text-white hover:bg-blue-500 disabled:opacity-40"
        >
          <Send className="h-3.5 w-3.5" />
        </button>
      </div>
    </form>
  );
}
