import React, { useState } from "react";
import { Dialog } from "@base-ui/react/dialog";
import { Globe, Laptop, X } from "lucide-react";
import { useRelayPod } from "../context.js";

interface WorkspaceModalProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

export function WorkspaceModal({ open, onClose }: WorkspaceModalProps) {
  const { capabilities, createLocalWorkspace, addRemoteWorkspace } =
    useRelayPod();

  const [mode, setMode] = useState<"local" | "remote">(
    capabilities.localWorkspaces ? "local" : "remote",
  );
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [token, setToken] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const effectiveMode = capabilities.localWorkspaces ? mode : "remote";

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError("Workspace name is required.");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      if (effectiveMode === "local") {
        await createLocalWorkspace({ name: name.trim() });
      } else {
        if (!url.trim() || !token.trim()) {
          setError("Remote server URL and bearer token are required.");
          setSaving(false);
          return;
        }
        await addRemoteWorkspace({
          name: name.trim(),
          url: url.trim(),
          token: token.trim(),
        });
      }
      setName("");
      setUrl("");
      setToken("");
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/60 backdrop-blur-[2px]" />
        <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-[min(440px,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl">
          <div className="mb-4 flex items-center justify-between">
            <Dialog.Title className="text-sm font-semibold text-zinc-100">
              Add Workspace
            </Dialog.Title>
            <Dialog.Close className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
              <X className="h-4 w-4" />
            </Dialog.Close>
          </div>

          {capabilities.localWorkspaces && (
            <div className="mb-4 grid grid-cols-2 gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 p-1">
              <button
                type="button"
                onClick={() => setMode("local")}
                className={`flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium ${
                  effectiveMode === "local"
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Laptop className="h-3.5 w-3.5 text-emerald-400" />
                Local Workspace
              </button>
              <button
                type="button"
                onClick={() => setMode("remote")}
                className={`flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium ${
                  effectiveMode === "remote"
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Globe className="h-3.5 w-3.5 text-violet-400" />
                Remote Server
              </button>
            </div>
          )}

          <form onSubmit={handleSubmit} className="space-y-3.5">
            {error && (
              <div className="rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-300">
                {error}
              </div>
            )}

            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-300">
                Workspace Name
              </label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={
                  effectiveMode === "local" ? "Side Project" : "Team Server"
                }
                className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
              />
            </div>

            {effectiveMode === "remote" && (
              <>
                <div>
                  <label className="mb-1 block text-xs font-medium text-zinc-300">
                    Server URL
                  </label>
                  <input
                    type="url"
                    value={url}
                    onChange={(e) => setUrl(e.target.value)}
                    placeholder="https://relaypod.example.com"
                    className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 font-mono text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs font-medium text-zinc-300">
                    Bearer Token
                  </label>
                  <input
                    type="password"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    placeholder="rp_..."
                    className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 font-mono text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
                  />
                </div>
              </>
            )}

            <p className="text-[11px] text-zinc-500">
              {effectiveMode === "local"
                ? "Creates an isolated local SQLite database, #general channel, and agent workspace on this machine."
                : "Connects directly to the remote RelayPod server. Remote data stays on the remote server."}
            </p>

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-zinc-700 px-3.5 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-800"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={saving}
                className="rounded-lg bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-500 disabled:opacity-50"
              >
                {saving
                  ? "Adding…"
                  : effectiveMode === "local"
                    ? "Create Local"
                    : "Connect Remote"}
              </button>
            </div>
          </form>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
