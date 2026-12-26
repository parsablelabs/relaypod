import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Bell, Check } from "lucide-react";
import { useRelayPod } from "../context.js";

export interface MessageContextMenuState {
  readonly x: number;
  readonly y: number;
  readonly messageId: string;
}

interface MessageContextMenuProps {
  readonly menu: MessageContextMenuState | null;
  readonly onClose: () => void;
}

export function MessageContextMenu({ menu, onClose }: MessageContextMenuProps) {
  const { state, ackUnread, unackMessage } = useRelayPod();
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);

  useLayoutEffect(() => {
    if (!menu) {
      setPos(null);
      return;
    }
    const el = menuRef.current;
    const width = el?.offsetWidth ?? 180;
    const height = el?.offsetHeight ?? 48;
    const pad = 8;
    const x = Math.max(pad, Math.min(menu.x, window.innerWidth - width - pad));
    const y = Math.max(
      pad,
      Math.min(menu.y, window.innerHeight - height - pad),
    );
    setPos({ x, y });
  }, [menu]);

  useEffect(() => {
    if (!menu) return;
    const handleMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const handleScroll = () => onClose();
    const handleBlur = () => onClose();

    window.addEventListener("mousedown", handleMouseDown, true);
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("scroll", handleScroll, true);
    window.addEventListener("blur", handleBlur);
    return () => {
      window.removeEventListener("mousedown", handleMouseDown, true);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("scroll", handleScroll, true);
      window.removeEventListener("blur", handleBlur);
    };
  }, [menu, onClose]);

  if (!menu) return null;

  const unreadItem = state.unread.find((u) => u.message_id === menu.messageId);
  const left = pos?.x ?? menu.x;
  const top = pos?.y ?? menu.y;

  return createPortal(
    <div
      ref={menuRef}
      role="menu"
      aria-label="Message actions"
      style={{ left, top }}
      onContextMenu={(e) => e.preventDefault()}
      className="fixed z-50 min-w-[168px] rounded-xl border border-zinc-800 bg-zinc-900 p-1.5 shadow-2xl"
    >
      {unreadItem ? (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            void ackUnread(unreadItem.id);
          }}
          className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-zinc-200 transition-colors hover:bg-zinc-800"
        >
          <Check className="h-3.5 w-3.5 text-emerald-400" />
          <span>Mark as Ack</span>
        </button>
      ) : (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            void unackMessage(menu.messageId);
          }}
          className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-zinc-200 transition-colors hover:bg-zinc-800"
        >
          <Bell className="h-3.5 w-3.5 text-blue-400" />
          <span>Mark as Un-ack</span>
        </button>
      )}
    </div>,
    document.body,
  );
}
