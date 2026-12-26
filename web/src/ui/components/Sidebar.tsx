import { Bot, FolderGit2, Hash, Inbox, Plus, Settings, User } from "lucide-react";
import type { Channel, Identity } from "../../api/index.js";
import { useRelayPod } from "../context.js";

interface SidebarProps {
  readonly id: string;
  readonly open: boolean;
  readonly onOpenCreateChannel: () => void;
  readonly onOpenChannelSettings: (channel: Channel) => void;
  readonly onOpenCreateAgent: () => void;
  readonly onAgentClick: (identity: Identity) => void;
  readonly onEditAgent: (identity: Identity) => void;
  readonly onSelectChannel: (channelId: string) => void;
  readonly onToggleUnread: () => void;
  readonly showUnread: boolean;
}

export function Sidebar({
  id,
  open,
  onOpenCreateChannel,
  onOpenChannelSettings,
  onOpenCreateAgent,
  onAgentClick,
  onEditAgent,
  onSelectChannel,
  onToggleUnread,
  showUnread,
}: SidebarProps) {
  const { activeWorkspace, state, activeChannelId, channelProjects } =
    useRelayPod();

  const humans = state.identities.filter((i) => i.kind === "human");
  const agents = state.identities.filter((i) => i.kind === "agent");

  return (
    <aside
      id={id}
      className={`${open ? "flex" : "hidden"} w-60 shrink-0 flex-col border-r border-zinc-800/90 bg-zinc-900/60`}
    >
      {/* Workspace Header */}
      <div className="flex items-center justify-between border-b border-zinc-800/90 px-3.5 py-3">
        <div className="min-w-0">
          <div className="truncate text-sm font-semibold text-zinc-100">
            {activeWorkspace?.name ?? "RelayPod"}
          </div>
          <div className="flex items-center gap-1.5 text-[11px] text-zinc-400">
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                state.connection === "connected"
                  ? "bg-emerald-400"
                  : state.connection === "connecting" ||
                      state.connection === "reconnecting"
                    ? "bg-amber-400"
                    : "bg-zinc-600"
              }`}
            />
            <span className="truncate">
              {activeWorkspace?.kind === "local" ? "Local workspace" : "Remote"}
              {state.me ? ` · @${state.me.handle}` : ""}
            </span>
          </div>
        </div>
      </div>

      {/* Unread Queue Button */}
      <div className="px-2 pt-2">
        <button
          type="button"
          onClick={onToggleUnread}
          className={`flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors ${
            showUnread
              ? "bg-blue-500/15 text-blue-200"
              : "text-zinc-300 hover:bg-zinc-800/70"
          }`}
        >
          <span className="flex items-center gap-2">
            <Inbox className="h-3.5 w-3.5 text-zinc-400" />
            Unread Queue
          </span>
          {state.unread.length > 0 && (
            <span className="rounded-full bg-blue-500/20 px-1.5 py-0.5 font-mono text-[10px] text-blue-300">
              {state.unread.length}
            </span>
          )}
        </button>
      </div>

      <div className="flex-1 overflow-y-auto px-2 py-3 space-y-5">
        {/* Channels */}
        <div>
          <div className="mb-1 flex items-center justify-between px-2 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
            <span>Channels</span>
            <button
              type="button"
              title="Create channel"
              onClick={onOpenCreateChannel}
              className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="space-y-0.5">
            {state.channels.map((ch) => {
              const active = !showUnread && ch.id === activeChannelId;
              const projectPath = channelProjects[ch.id];
              return (
                <div
                  key={ch.id}
                  title={projectPath ? `#${ch.name} · ${projectPath}` : `#${ch.name}`}
                  className={`group flex items-center rounded-lg transition-colors ${
                    active
                      ? "bg-zinc-800 font-medium text-zinc-100"
                      : "text-zinc-400 hover:bg-zinc-800/50 hover:text-zinc-200"
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => onSelectChannel(ch.id)}
                    className="flex min-w-0 flex-1 items-center gap-2 px-2.5 py-1.5 text-left text-xs"
                  >
                    <Hash className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                    <span className="truncate">{ch.name}</span>
                    {projectPath && (
                      <FolderGit2 className="ml-auto h-3 w-3 shrink-0 text-blue-400/75" />
                    )}
                  </button>
                  <button
                    type="button"
                    title={`#${ch.name} settings`}
                    aria-label={`#${ch.name} settings`}
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenChannelSettings(ch);
                    }}
                    className="mr-1 rounded p-1 text-zinc-500 opacity-0 transition-opacity hover:bg-zinc-700/70 hover:text-zinc-100 focus-visible:opacity-100 group-hover:opacity-100"
                  >
                    <Settings className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
          </div>
        </div>

        {/* Agents */}
        <div>
          <div className="mb-1 flex items-center justify-between px-2 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
            <span>AI Agents</span>
            <button
              type="button"
              title="Create agent handle"
              onClick={onOpenCreateAgent}
              className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="space-y-0.5">
            {agents.map((agent) => {
              const harness = agent.agent_config?.harness;
              const model = agent.agent_config?.model;
              const effort = agent.agent_config?.effort;
              const meta = [harness, model, effort].filter(Boolean).join(" · ");
              return (
                <div
                  key={agent.id}
                  className="group flex items-center rounded-lg transition-colors hover:bg-zinc-800/60"
                >
                  <button
                    type="button"
                    onClick={() => onAgentClick(agent)}
                    className="flex min-w-0 flex-1 items-start gap-2 rounded-lg px-2 py-1.5 text-left"
                  >
                    <span className="relative mt-0.5 shrink-0">
                      <Bot className="h-3.5 w-3.5 text-violet-400" />
                      <span
                        className={`absolute -right-0.5 -bottom-0.5 h-2 w-2 rounded-full border border-zinc-900 ${
                          agent.busy
                            ? "bg-amber-400"
                            : agent.online
                              ? "bg-emerald-400"
                              : "bg-zinc-600"
                        }`}
                      />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex gap-1 text-xs font-medium text-zinc-200">
                        <span className="truncate">@{agent.handle}</span>
                        <span className="shrink-0 tabular-nums text-zinc-400">
                          ({agent.pending_unread_count ?? agent.unread_count})
                        </span>
                      </span>
                      {meta && (
                        <span className="block truncate font-mono text-[10px] text-zinc-500">
                          {meta}
                        </span>
                      )}
                    </span>
                  </button>
                  <button
                    type="button"
                    title={`@${agent.handle} settings`}
                    aria-label={`@${agent.handle} settings`}
                    onClick={() => onEditAgent(agent)}
                    className="mr-1 shrink-0 rounded p-1 text-zinc-500 opacity-0 transition-opacity hover:bg-zinc-700/70 hover:text-zinc-100 focus-visible:opacity-100 group-hover:opacity-100 [@media(hover:none)]:opacity-100"
                  >
                    <Settings className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
            {agents.length === 0 && (
              <div className="px-2.5 py-1 text-xs text-zinc-500">
                No agents yet
              </div>
            )}
          </div>
        </div>

        {/* Humans */}
        {humans.length > 0 && (
          <div>
            <div className="mb-1 px-2 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
              Humans
            </div>
            <div className="space-y-0.5">
              {humans.map((human) => (
                <div
                  key={human.id}
                  className="flex items-center gap-2 rounded-lg px-2.5 py-1 text-xs text-zinc-300"
                >
                  <span className="relative">
                    <User className="h-3.5 w-3.5 text-zinc-400" />
                    <span
                      className={`absolute -right-0.5 -bottom-0.5 h-2 w-2 rounded-full border border-zinc-900 ${
                        human.online ? "bg-emerald-400" : "bg-zinc-600"
                      }`}
                    />
                  </span>
                  <span className="flex min-w-0 gap-1">
                    <span className="truncate">@{human.handle}</span>
                    <span className="shrink-0 tabular-nums text-zinc-400">
                      ({human.pending_unread_count ?? human.unread_count})
                    </span>
                  </span>
                  {human.is_admin && (
                    <span className="rounded bg-zinc-800 px-1 py-0.5 text-[9px] text-zinc-400">
                      admin
                    </span>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
