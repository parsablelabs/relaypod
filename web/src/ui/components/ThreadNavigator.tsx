import {
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import type { Message } from "../../api/index.js";
import { activeMessageIndex, railScrollOffset } from "./threadNavigatorPosition.js";

interface ThreadNavigatorProps {
  readonly messages: readonly Message[];
  readonly navigatedMessageId: string | null;
  readonly scrollRef: RefObject<HTMLDivElement | null>;
  readonly onScroll: () => void;
  readonly onScrollInput: () => void;
  readonly onNavigate: (messageId: string) => void;
  readonly children: ReactNode;
}

export function ThreadNavigator({
  messages,
  navigatedMessageId,
  scrollRef,
  onScroll,
  onScrollInput,
  onNavigate,
  children,
}: ThreadNavigatorProps) {
  const contentRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLElement>(null);
  const currentMarkerRef = useRef<HTMLButtonElement>(null);
  const [scrollMessageId, setScrollMessageId] = useState<string | null>(null);
  const currentMessageId = messages.some((message) => message.id === navigatedMessageId)
    ? navigatedMessageId
    : scrollMessageId;

  useLayoutEffect(() => {
    const viewport = scrollRef.current;
    const content = contentRef.current;
    if (!viewport || !content) return;
    const targets = content.querySelectorAll<HTMLElement>("[data-message-id]");

    const updatePosition = () => {
      const index = activeMessageIndex(
        targets.length,
        (i) => targets.item(i).getBoundingClientRect().bottom,
        {
          top: viewport.getBoundingClientRect().top,
          clientHeight: viewport.clientHeight,
          scrollHeight: viewport.scrollHeight,
          scrollTop: viewport.scrollTop,
        },
      );
      setScrollMessageId(targets[index]?.dataset.messageId ?? null);
    };

    updatePosition();
    viewport.addEventListener("scroll", updatePosition, { passive: true });
    const observer = new ResizeObserver(updatePosition);
    observer.observe(viewport);
    observer.observe(content);
    return () => {
      viewport.removeEventListener("scroll", updatePosition);
      observer.disconnect();
    };
  }, [messages, scrollRef]);

  useLayoutEffect(() => {
    const rail = railRef.current;
    const marker = currentMarkerRef.current;
    if (!rail || !marker) return;
    const revealMarker = () => {
      const offset = railScrollOffset(rail.getBoundingClientRect(), marker.getBoundingClientRect());
      if (offset !== 0) rail.scrollTop += offset;
    };

    revealMarker();
    const observer = new ResizeObserver(revealMarker);
    observer.observe(rail);
    return () => observer.disconnect();
  }, [currentMessageId, messages]);

  return (
    <div className="flex min-h-0 flex-1">
      <div
        ref={scrollRef}
        onScroll={onScroll}
        onWheel={onScrollInput}
        onTouchMove={onScrollInput}
        className="min-w-0 flex-1 overflow-y-auto p-4"
      >
        <div ref={contentRef} className="space-y-4">
          {children}
        </div>
      </div>
      {messages.length > 0 && (
        <nav
          ref={railRef}
          aria-label="Thread navigation"
          className="flex w-9 shrink-0 flex-col items-center overflow-y-auto overscroll-contain border-l border-zinc-800/90 bg-zinc-950/40 py-3"
        >
          {messages.map((message, index) => {
            const current = currentMessageId === message.id;
            const label = `Message ${index + 1} of ${messages.length} by @${message.author_handle} (${message.author_kind})`;
            return (
              <button
                key={message.id}
                ref={current ? currentMarkerRef : undefined}
                type="button"
                aria-label={label}
                aria-current={current ? "location" : undefined}
                title={label}
                onClick={() => onNavigate(message.id)}
                className={`group grid size-6 shrink-0 place-items-center rounded hover:bg-zinc-800 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-zinc-100 ${current ? "bg-zinc-800" : ""}`}
              >
                <span
                  aria-hidden="true"
                  className={`rounded-full transition-[width,height,opacity] motion-reduce:transition-none group-hover:opacity-100 ${current ? "h-1.5 w-5" : "h-1 w-3 opacity-75"} ${message.author_kind === "human" ? "bg-teal-300" : "bg-violet-400"}`}
                />
              </button>
            );
          })}
        </nav>
      )}
    </div>
  );
}
