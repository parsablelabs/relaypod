import { Check } from "lucide-react";

interface AcknowledgeButtonProps {
  readonly onAcknowledge: () => void;
  readonly iconOnly?: boolean;
}

export function AcknowledgeButton({
  onAcknowledge,
  iconOnly = false,
}: AcknowledgeButtonProps) {
  return (
    <button
      type="button"
      aria-label={iconOnly ? "Acknowledge message" : undefined}
      title={iconOnly ? "Acknowledge message" : undefined}
      onClick={(event) => {
        event.stopPropagation();
        onAcknowledge();
      }}
      className={`inline-flex shrink-0 items-center gap-1 rounded-md bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 ${iconOnly ? "ml-auto" : ""}`}
    >
      <Check aria-hidden="true" className="h-3 w-3 text-emerald-400" />
      {!iconOnly && "Ack"}
    </button>
  );
}
