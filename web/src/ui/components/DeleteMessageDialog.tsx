import { Dialog } from "@base-ui/react/dialog";
import { Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import type { Message } from "../../api/index.js";

interface DeleteMessageDialogProps {
  readonly message: Message;
  readonly onDelete: (messageId: string) => Promise<void>;
  readonly onClose: () => void;
}

export function DeleteMessageDialog({
  message,
  onDelete,
  onClose,
}: DeleteMessageDialogProps) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  const [isDeleting, setIsDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const preview = message.body.trim().replace(/\s+/g, " ");

  const confirm = async () => {
    if (isDeleting) return;
    setIsDeleting(true);
    setError(null);
    try {
      await onDelete(message.id);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to delete message.");
    } finally {
      setIsDeleting(false);
    }
  };

  return (
    <Dialog.Root
      open
      onOpenChange={(open) => {
        if (!open && !isDeleting) onClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-50 bg-black/70 backdrop-blur-xs" />
        <Dialog.Popup
          initialFocus={cancelRef}
          className="fixed left-1/2 top-1/2 z-50 w-[min(24rem,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 space-y-4 rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl"
        >
          <Dialog.Title className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Trash2 className="h-4 w-4 shrink-0 text-red-400" />
            Delete message from @{message.author_handle}?
          </Dialog.Title>
          <Dialog.Description className="text-xs leading-relaxed text-zinc-400">
            This permanently deletes the message and all replies in its thread.
          </Dialog.Description>
          <blockquote className="line-clamp-3 wrap-anywhere rounded-lg bg-zinc-950 px-3 py-2 text-xs text-zinc-300">
            {preview.length > 240 ? `${preview.slice(0, 240)}…` : preview}
          </blockquote>
          {error && (
            <p role="alert" className="text-xs text-red-300">{error}</p>
          )}
          <div className="flex items-center justify-end gap-2 pt-1">
            <Dialog.Close
              ref={cancelRef}
              disabled={isDeleting}
              className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-800 disabled:opacity-50"
            >
              Cancel
            </Dialog.Close>
            <button
              type="button"
              disabled={isDeleting}
              onClick={() => void confirm()}
              className="rounded-lg bg-red-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
            >
              {isDeleting ? "Deleting…" : "Delete message"}
            </button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
