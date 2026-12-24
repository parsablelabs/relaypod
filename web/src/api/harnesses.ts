import type { EffortLevel, HarnessStatus } from "./schemas.js";

export interface ModelOption {
  readonly id: string;
  readonly label: string;
  readonly supportedEfforts: ReadonlyArray<EffortLevel>;
  readonly defaultEffort?: EffortLevel;
}

export interface HarnessCatalogEntry {
  readonly id: string;
  readonly label: string;
  readonly binary: string;
  readonly defaultModel: string;
  readonly supportsEffort: boolean;
  readonly models: ReadonlyArray<ModelOption>;
}

const ALL_EFFORTS: ReadonlyArray<EffortLevel> = ["low", "medium", "high", "max"];
const STANDARD_EFFORTS: ReadonlyArray<EffortLevel> = ["low", "medium", "high"];

/**
 * Curated per-harness model & thinking-effort catalog powering the T3 Code / Orca-style
 * agent handle creation and editing flow. Users can also enter any custom model ID.
 */
export const HARNESS_CATALOG: ReadonlyArray<HarnessCatalogEntry> = [
  {
    id: "claude",
    label: "Claude Code",
    binary: "claude",
    defaultModel: "claude-opus-4-6",
    supportsEffort: true,
    models: [
      {
        id: "claude-opus-4-6",
        label: "Claude Opus 4.6",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "high",
      },
      {
        id: "claude-sonnet-4-6",
        label: "Claude Sonnet 4.6",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "medium",
      },
      {
        id: "claude-haiku-4-5",
        label: "Claude Haiku 4.5",
        supportedEfforts: STANDARD_EFFORTS,
        defaultEffort: "low",
      },
    ],
  },
  {
    id: "codex",
    label: "Codex",
    binary: "codex",
    defaultModel: "gpt-5.3-codex",
    supportsEffort: true,
    models: [
      {
        id: "gpt-5.3-codex",
        label: "GPT-5.3 Codex",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "high",
      },
      {
        id: "gpt-5.2-codex",
        label: "GPT-5.2 Codex",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "medium",
      },
      {
        id: "o3",
        label: "o3",
        supportedEfforts: STANDARD_EFFORTS,
        defaultEffort: "high",
      },
    ],
  },
  {
    id: "gemini",
    label: "Gemini CLI",
    binary: "gemini",
    defaultModel: "gemini-2.5-pro",
    supportsEffort: true,
    models: [
      {
        id: "gemini-2.5-pro",
        label: "Gemini 2.5 Pro",
        supportedEfforts: STANDARD_EFFORTS,
        defaultEffort: "medium",
      },
      {
        id: "gemini-2.5-flash",
        label: "Gemini 2.5 Flash",
        supportedEfforts: STANDARD_EFFORTS,
        defaultEffort: "low",
      },
    ],
  },
  {
    id: "opencode",
    label: "OpenCode",
    binary: "opencode",
    defaultModel: "anthropic/claude-sonnet-4-6",
    supportsEffort: true,
    models: [
      {
        id: "anthropic/claude-opus-4-6",
        label: "Claude Opus 4.6",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "high",
      },
      {
        id: "anthropic/claude-sonnet-4-6",
        label: "Claude Sonnet 4.6",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "medium",
      },
      {
        id: "openai/gpt-5.3-codex",
        label: "GPT-5.3 Codex",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "high",
      },
    ],
  },
  {
    id: "agy",
    label: "Antigravity (agy)",
    binary: "agy",
    defaultModel: "gemini-4-neon",
    supportsEffort: true,
    models: [
      {
        id: "gemini-4-neon",
        label: "Gemini 4 Neon",
        supportedEfforts: ALL_EFFORTS,
        defaultEffort: "medium",
      },
    ],
  },
  {
    id: "cursor",
    label: "Cursor Agent",
    binary: "cursor-agent",
    defaultModel: "auto",
    supportsEffort: false,
    models: [
      {
        id: "auto",
        label: "Auto",
        supportedEfforts: [],
      },
    ],
  },
  {
    id: "pi",
    label: "Pi",
    binary: "pi",
    defaultModel: "default",
    supportsEffort: true,
    models: [
      {
        id: "default",
        label: "Default",
        supportedEfforts: STANDARD_EFFORTS,
        defaultEffort: "medium",
      },
    ],
  },
];

export interface HarnessWithAvailability extends HarnessCatalogEntry {
  readonly installed: boolean;
  readonly path: string | null;
}

export function getHarnessEntry(
  harnessId: string,
): HarnessCatalogEntry | undefined {
  const normalized = harnessId.trim().toLowerCase();
  return HARNESS_CATALOG.find((h) => h.id === normalized);
}

export function getSupportedEfforts(
  harnessId: string,
  modelId?: string | null,
): ReadonlyArray<EffortLevel> {
  const harness = getHarnessEntry(harnessId);
  if (!harness || !harness.supportsEffort) return [];
  if (modelId) {
    const model = harness.models.find((m) => m.id === modelId);
    if (model) return model.supportedEfforts;
  }
  return ALL_EFFORTS;
}

export function mergeHarnessAvailability(
  detected: ReadonlyArray<HarnessStatus>,
): ReadonlyArray<HarnessWithAvailability> {
  const byId = new Map(detected.map((d) => [d.id.toLowerCase(), d]));
  return HARNESS_CATALOG.map((entry) => {
    const status = byId.get(entry.id);
    return {
      ...entry,
      installed: status?.installed ?? false,
      path: status?.path ?? null,
    };
  });
}
