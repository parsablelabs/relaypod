import React, { useEffect, useMemo, useState } from "react";
import { Dialog } from "@base-ui/react/dialog";
import { Bot, ChevronDown, ChevronRight, Sparkles, X } from "lucide-react";
import {
  type EffortLevel,
  getHarnessEntry,
  getSupportedEfforts,
  type Identity,
  type PermissionLevel,
} from "../../api/index.js";
import { useRelayPod } from "../context.js";

interface AgentModalProps {
  readonly open: boolean;
  readonly editing: Identity | null;
  readonly onClose: () => void;
}

const EFFORT_LABELS: Record<EffortLevel, string> = {
  low: "Low",
  medium: "Medium",
  high: "High",
  max: "Max",
};

const PERMISSION_OPTIONS: ReadonlyArray<{
  readonly id: PermissionLevel;
  readonly label: string;
}> = [
  { id: "ask", label: "Ask" },
  { id: "auto_edit", label: "Auto-Edit" },
  { id: "full_auto", label: "Full Auto" },
];

export function AgentModal({ open, editing, onClose }: AgentModalProps) {
  const {
    capabilities,
    activeWorkspace,
    state,
    harnesses,
    createAgent,
    updateAgent,
  } = useRelayPod();

  const isReadOnly = Boolean(
    editing &&
      (!state.me || !editing.owner_id || editing.owner_id !== state.me.id),
  );
  const ownerHandle = editing?.owner_id
    ? state.identities.find((i) => i.id === editing.owner_id)?.handle
    : null;

  const [handle, setHandle] = useState("");
  const [description, setDescription] = useState("");
  const [harnessId, setHarnessId] = useState("claude");
  const [model, setModel] = useState("claude-opus-4-6");
  const [customModel, setCustomModel] = useState("");
  const [effort, setEffort] = useState<EffortLevel>("high");
  const [permissionLevel, setPermissionLevel] =
    useState<PermissionLevel>("auto_edit");
  const [runLocally, setRunLocally] = useState(true);
  const [allowRemoteTerminal, setAllowRemoteTerminal] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [cwd, setCwd] = useState("");
  const [args, setArgs] = useState("");
  const [prompt, setPrompt] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (editing) {
      const cfg = editing.agent_config;
      const h = cfg?.harness ?? "claude";
      const entry = getHarnessEntry(h);
      const existingModel = cfg?.model ?? entry?.defaultModel ?? "";
      const isCatalogModel = entry?.models.some((m) => m.id === existingModel);
      setHandle(editing.handle);
      setDescription(cfg?.description ?? "");
      setHarnessId(h);
      setModel(isCatalogModel ? existingModel : "__custom__");
      setCustomModel(isCatalogModel ? "" : existingModel);
      setEffort(cfg?.effort ?? "medium");
      setPermissionLevel(cfg?.permission_level ?? "auto_edit");
      setAllowRemoteTerminal(Boolean(cfg?.allow_remote_terminal));
      setCwd(cfg?.cwd ?? "");
      setArgs(cfg?.args ?? "");
      setPrompt(cfg?.prompt ?? "");
      setRunLocally(false);
    } else {
      const preferred =
        harnesses.find((h) => h.installed)?.id ?? harnesses[0]?.id ?? "claude";
      const entry = getHarnessEntry(preferred);
      setHandle("");
      setDescription("");
      setHarnessId(preferred);
      setModel(entry?.defaultModel ?? "");
      setCustomModel("");
      setEffort(entry?.models[0]?.defaultEffort ?? "medium");
      setPermissionLevel("auto_edit");
      setAllowRemoteTerminal(false);
      setCwd("");
      setArgs("");
      setPrompt("");
      setRunLocally(activeWorkspace?.kind === "local");
      setShowAdvanced(false);
    }
  }, [open, editing, harnesses, activeWorkspace?.kind]);

  const selectedHarness = useMemo(
    () => getHarnessEntry(harnessId) ?? harnesses[0],
    [harnessId, harnesses],
  );

  const effectiveModel = model === "__custom__" ? customModel.trim() : model;
  const supportedEfforts = useMemo(
    () => getSupportedEfforts(harnessId, effectiveModel),
    [harnessId, effectiveModel],
  );

  const handleSelectHarness = (nextId: string) => {
    setHarnessId(nextId);
    const entry = getHarnessEntry(nextId);
    if (entry) {
      setModel(entry.defaultModel);
      setCustomModel("");
      const def = entry.models[0]?.defaultEffort;
      if (def) setEffort(def);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isReadOnly) return;
    const cleanedHandle = handle.trim().replace(/^@+/, "");
    if (!cleanedHandle) {
      setError("Agent handle is required.");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const agentConfig = {
        runner: "exec",
        harness: harnessId,
        model: effectiveModel || null,
        effort: supportedEfforts.length > 0 ? effort : null,
        permission_level: permissionLevel,
        description: description.trim() || null,
        cwd: cwd.trim() || null,
        args: args.trim() || null,
        prompt: prompt.trim() || null,
        allow_remote_terminal: allowRemoteTerminal,
      };
      if (editing) {
        await updateAgent(editing.id, {
          handle: cleanedHandle !== editing.handle ? cleanedHandle : null,
          agent_config: agentConfig,
        });
      } else {
        await createAgent(
          {
            handle: cleanedHandle,
            kind: "agent",
            agent_config: agentConfig,
          },
          runLocally,
        );
      }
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
        <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-[min(540px,calc(100vw-2rem))] max-h-[88vh] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl">
          <div className="mb-4 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Bot className="h-4 w-4 text-violet-400" />
              <Dialog.Title className="text-sm font-semibold text-zinc-100">
                {editing
                  ? isReadOnly
                    ? `@${editing.handle}`
                    : `Edit @${editing.handle}`
                  : "Create Agent Handle"}
              </Dialog.Title>
              {isReadOnly && (
                <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
                  Read-only
                </span>
              )}
            </div>
            <Dialog.Close className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
              <X className="h-4 w-4" />
            </Dialog.Close>
          </div>

          <form onSubmit={handleSubmit} className="space-y-4">
            {isReadOnly && (
              <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-xs text-zinc-400">
                {ownerHandle
                  ? `Owned by @${ownerHandle} — only the owner can edit this agent.`
                  : "Only the owner of this agent can edit its settings."}
              </div>
            )}
            {error && (
              <div className="rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-300">
                {error}
              </div>
            )}

            <fieldset
              disabled={isReadOnly}
              className="space-y-4 disabled:opacity-75"
            >
            {/* Handle + Role */}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-300">
                  Handle
                </label>
                <input
                  type="text"
                  value={handle}
                  onChange={(e) => setHandle(e.target.value)}
                  placeholder="claude-architect"
                  className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-300">
                  Role / Description
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Backend & architecture reviewer"
                  className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
                />
              </div>
            </div>

            {/* Harness Picker */}
            <div>
              <label className="mb-1.5 block text-xs font-medium text-zinc-300">
                Harness
              </label>
              <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
                {harnesses.map((h) => {
                  const selected = h.id === harnessId;
                  return (
                    <button
                      key={h.id}
                      type="button"
                      onClick={() => handleSelectHarness(h.id)}
                      className={`flex items-center justify-between rounded-lg border px-2.5 py-2 text-left text-xs transition-all ${
                        selected
                          ? "border-blue-500 bg-blue-500/15 text-blue-200"
                          : "border-zinc-800 bg-zinc-950/70 text-zinc-300 hover:border-zinc-700"
                      }`}
                    >
                      <span className="truncate font-medium">{h.label}</span>
                      {capabilities.harnessDetection && (
                        <span
                          title={
                            h.installed
                              ? `Installed (${h.path ?? h.binary})`
                              : `${h.binary} not found on PATH`
                          }
                          className={`ml-1.5 h-1.5 w-1.5 shrink-0 rounded-full ${
                            h.installed ? "bg-emerald-400" : "bg-zinc-700"
                          }`}
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Model + Thinking Effort */}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-300">
                  Model
                </label>
                <select
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                  className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-2 text-xs text-zinc-100 focus:border-blue-500 focus:outline-none"
                >
                  {selectedHarness?.models.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                  <option value="__custom__">Custom model ID…</option>
                </select>
                {model === "__custom__" && (
                  <input
                    type="text"
                    value={customModel}
                    onChange={(e) => setCustomModel(e.target.value)}
                    placeholder="e.g. claude-sonnet-4-6"
                    className="mt-2 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-blue-500 focus:outline-none"
                  />
                )}
              </div>

              <div>
                <label className="mb-1 flex items-center gap-1 text-xs font-medium text-zinc-300">
                  <Sparkles className="h-3 w-3 text-blue-400" />
                  Thinking / Effort
                </label>
                {supportedEfforts.length > 0 ? (
                  <div className="grid grid-cols-4 gap-1 rounded-lg border border-zinc-800 bg-zinc-950 p-1">
                    {supportedEfforts.map((lvl) => (
                      <button
                        key={lvl}
                        type="button"
                        onClick={() => setEffort(lvl)}
                        className={`rounded-md py-1 text-xs font-medium transition-colors ${
                          effort === lvl
                            ? "bg-blue-500/20 text-blue-200"
                            : "text-zinc-400 hover:text-zinc-200"
                        }`}
                      >
                        {EFFORT_LABELS[lvl]}
                      </button>
                    ))}
                  </div>
                ) : (
                  <div className="rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2 text-xs text-zinc-500">
                    Managed automatically by harness
                  </div>
                )}
              </div>
            </div>

            {/* Permission Level */}
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-300">
                Permission Level
              </label>
              <div className="grid grid-cols-3 gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 p-1">
                {PERMISSION_OPTIONS.map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => setPermissionLevel(opt.id)}
                    className={`rounded-md py-1.5 text-xs font-medium transition-colors ${
                      permissionLevel === opt.id
                        ? "bg-zinc-800 text-zinc-100"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Allow remote terminal mode toggle */}
            <label className="flex items-start gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2.5 text-xs text-zinc-200 cursor-pointer">
              <input
                type="checkbox"
                checked={allowRemoteTerminal}
                onChange={(e) => setAllowRemoteTerminal(e.target.checked)}
                className="mt-0.5 h-3.5 w-3.5 accent-emerald-500"
              />
              <div>
                <div className="font-medium text-zinc-200">
                  Allow remote terminal mode
                </div>
                <div className="text-[11px] text-zinc-400">
                  Lets anyone in this workspace switch this agent into live
                  terminal mode (local/owner access is always allowed).
                </div>
              </div>
            </label>

            {/* Run locally toggle (new agents only) */}
            {!editing && capabilities.agentRuntime && (
              <label className="flex items-center gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2.5 text-xs text-zinc-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={runLocally}
                  onChange={(e) => setRunLocally(e.target.checked)}
                  className="h-3.5 w-3.5 accent-blue-500"
                />
                <span>
                  Run on this machine (save token to Agent Runtime &amp; start
                  automatically)
                </span>
              </label>
            )}
            </fieldset>

            {/* Collapsible Advanced Section */}
            <div className="border-t border-zinc-800 pt-3">
              <button
                type="button"
                onClick={() => setShowAdvanced((v) => !v)}
                className="flex items-center gap-1.5 text-xs font-medium text-zinc-400 hover:text-zinc-200"
              >
                {showAdvanced ? (
                  <ChevronDown className="h-3.5 w-3.5" />
                ) : (
                  <ChevronRight className="h-3.5 w-3.5" />
                )}
                Advanced settings
              </button>

              {showAdvanced && (
                <fieldset
                  disabled={isReadOnly}
                  className="mt-3 space-y-3 disabled:opacity-75"
                >
                  <div>
                    <label className="mb-1 block text-xs text-zinc-400">
                      Working directory (cwd)
                    </label>
                    <input
                      type="text"
                      value={cwd}
                      onChange={(e) => setCwd(e.target.value)}
                      placeholder="Defaults to workspace/"
                      className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs text-zinc-400">
                      Extra CLI args
                    </label>
                    <input
                      type="text"
                      value={args}
                      onChange={(e) => setArgs(e.target.value)}
                      placeholder="Optional CLI flags"
                      className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs text-zinc-400">
                      Custom prompt template
                    </label>
                    <textarea
                      rows={2}
                      value={prompt}
                      onChange={(e) => setPrompt(e.target.value)}
                      placeholder="Optional custom trigger prompt"
                      className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100"
                    />
                  </div>
                </fieldset>
              )}
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-zinc-700 px-3.5 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-800"
              >
                {isReadOnly ? "Close" : "Cancel"}
              </button>
              {!isReadOnly && (
                <button
                  type="submit"
                  disabled={saving}
                  className="rounded-lg bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-500 disabled:opacity-50"
                >
                  {saving
                    ? "Saving…"
                    : editing
                      ? "Save Changes"
                      : "Create Agent"}
                </button>
              )}
            </div>
          </form>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
