import { Dialog } from "@base-ui/react/dialog";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

export interface Deletion {
  readonly title: string;
  readonly description: string;
  readonly details?: ReactNode;
  readonly actionLabel?: string;
  readonly confirm: () => Promise<unknown>;
}

interface DeleteConfirmationProps {
  readonly deletion: Deletion | null;
  readonly onClose: () => void;
}

export function DeleteConfirmation({ deletion, onClose }: DeleteConfirmationProps) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  const submitting = useRef(false);
  const activeDeletion = useRef<Deletion | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useLayoutEffect(() => {
    activeDeletion.current = deletion;
    setError(null);
    return () => {
      activeDeletion.current = null;
    };
  }, [deletion]);

  const close = () => {
    if (!submitting.current) {
      setError(null);
      onClose();
    }
  };

  const confirm = async () => {
    if (!deletion || submitting.current) return;
    submitting.current = true;
    setBusy(true);
    setError(null);
    try {
      await deletion.confirm();
      if (activeDeletion.current === deletion) onClose();
    } catch (err) {
      if (activeDeletion.current === deletion) {
        setError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      submitting.current = false;
      setBusy(false);
    }
  };

  return (
    <Dialog.Root open={deletion !== null} onOpenChange={(open) => !open && close()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-50 bg-black/60" />
        <Dialog.Popup
          initialFocus={cancelRef}
          className="fixed top-1/2 left-1/2 z-50 w-[min(440px,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border border-zinc-800 bg-zinc-900 p-5 text-zinc-100 shadow-xl"
        >
          <Dialog.Title className="text-sm font-semibold">{deletion?.title}</Dialog.Title>
          <Dialog.Description className="mt-2 text-sm text-zinc-300">
            {deletion?.description}
          </Dialog.Description>
          {deletion?.details}
          {error && <p role="alert" className="mt-2 text-sm text-red-300">{error}</p>}
          <div className="mt-4 flex justify-end gap-2 text-xs">
            <Dialog.Close
              ref={cancelRef}
              disabled={busy}
              className="rounded-md px-3 py-2 text-zinc-300 hover:bg-zinc-800 disabled:opacity-50"
            >
              Cancel
            </Dialog.Close>
            <button
              type="button"
              disabled={busy}
              onClick={() => void confirm()}
              className="rounded-md bg-red-600 px-3 py-2 font-medium text-white hover:bg-red-500 disabled:opacity-50"
            >
              {busy ? "Working…" : deletion?.actionLabel ?? "Delete"}
            </button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
