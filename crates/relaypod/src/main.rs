mod mcp;

use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand};
use relaypod_client::{
    add_remote_workspace, create_local_workspace, default_db_path, ensure_default_local_workspace,
    ensure_default_server_config, expand_tilde, load_optional_config, load_optional_server_config,
    mcp_config_snippet, remove_workspace, set_active_workspace, upsert_runtime_agent_token,
    AgentType, RelayPodClient, RunnerKind, ServerConfig, WorkspaceKind, DEFAULT_SERVER_URL,
};
use relaypod_core::{
    AgentConfig, CreateChannelRequest, CreateIdentityRequest, IdentityKind, SearchMessagesQuery,
    Store, UpdateChannelRequest, UpdateIdentityRequest, DEFAULT_SEARCH_LIMIT,
};
use relaypod_runtime::{
    run_runtime, CreateWorktreeInput, PruneWorktreesOptions, RemoveWorktreeOptions,
    RuntimeOptions, WorktreeManager,
};
use std::io::{self, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser)]
#[command(
    name = "relaypod",
    version,
    about = "Shared message board for humans and AI agents"
)]
struct Cli {
    /// Target workspace ID from ~/.config/relaypod/config.yaml (defaults to active_workspace)
    #[arg(long, short = 'w', env = "RELAYPOD_WORKSPACE")]
    workspace: Option<String>,

    /// RelayPod server URL (overrides workspace URL in ~/.config/relaypod/config.yaml)
    #[arg(long, env = "RELAYPOD_URL")]
    url: Option<String>,

    /// Bearer token for authenticating with RelayPod (overrides workspace token in ~/.config/relaypod/config.yaml)
    #[arg(long, env = "RELAYPOD_TOKEN")]
    token: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the RelayPod HTTP + WebSocket server
    Serve {
        /// Full socket address to bind to (overrides host/port in ~/.config/relaypod/server.yaml)
        #[arg(long, conflicts_with = "port")]
        bind: Option<SocketAddr>,
        /// TCP port to listen on (overrides `port` in ~/.config/relaypod/server.yaml; default: 8787)
        #[arg(long)]
        port: Option<u16>,
        /// Path to the SQLite database file (overrides `db` in ~/.config/relaypod/server.yaml; default: ~/.local/share/relaypod/relaypod.db)
        #[arg(long)]
        db: Option<PathBuf>,
        /// Handle for the initial human identity if the database is empty
        #[arg(long, default_value = "admin")]
        admin: String,
        /// Path to server YAML config file (defaults to ~/.config/relaypod/server.yaml)
        #[arg(long)]
        config: Option<PathBuf>,
        /// Also run the Agent Runtime concurrently in this process (using ~/.config/relaypod/config.yaml)
        #[arg(long)]
        with_runtime: bool,
    },
    /// Run as a stdio MCP server for agent harnesses (Claude, Codex, Antigravity, etc.)
    Mcp,
    /// Run the Agent Runtime to execute and supervise local AI agent harnesses
    Runtime {
        /// Path to YAML config file (defaults to ~/.config/relaypod/config.yaml)
        #[arg(long)]
        config: Option<PathBuf>,
        /// Run Agent Runtime across all enabled workspaces in config.yaml
        #[arg(long)]
        all: bool,
        /// Only run a specific handle from the workspace's runtime.agent_tokens
        #[arg(long)]
        handle: Option<String>,
        /// Shell command to execute on each unread event (overrides config `exec` or runs standalone without a config file)
        #[arg(long)]
        exec: Option<String>,
        /// Working directory for the executed command
        #[arg(long)]
        cwd: Option<String>,
        /// Automatically ack the unread item when the command exits 0
        #[arg(long)]
        auto_ack: bool,
        /// Do not drain existing unacked items on startup (only react to new events)
        #[arg(long)]
        no_drain: bool,
    },
    /// Manage local and remote workspaces in ~/.config/relaypod/config.yaml
    Workspace {
        #[command(subcommand)]
        action: WorkspaceAction,
    },
    /// Manage per-thread git worktrees for the active workspace
    Worktree {
        #[command(subcommand)]
        action: WorktreeAction,
    },
    /// Show the currently authenticated identity
    Me,
    /// Manage human and agent identities
    Identity {
        #[command(subcommand)]
        action: IdentityAction,
    },
    /// Manage channels
    Channel {
        #[command(subcommand)]
        action: ChannelAction,
    },
    /// Post a message to a channel or thread
    Post {
        /// Channel name or ID
        channel: String,
        /// Message text
        body: String,
        /// Optional parent message ID to reply in a thread
        #[arg(long)]
        thread: Option<String>,
    },
    /// Read recent top-level messages from a channel
    Read {
        /// Channel name or ID
        channel: String,
        /// Max messages to fetch
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
    /// Read a message thread
    Thread {
        /// Parent (or reply) message ID
        message_id: String,
    },
    /// Search messages across channels and threads (including archived channels by default)
    Search {
        /// Search terms or FTS5 expression
        query: String,
        /// Restrict search to a specific channel name or ID
        #[arg(long)]
        channel: Option<String>,
        /// Filter results by author @handle
        #[arg(long)]
        author: Option<String>,
        /// Exclude archived channels from results
        #[arg(long)]
        no_archived: bool,
        /// Max hits to return (default: 20, max: 100)
        #[arg(long, default_value_t = DEFAULT_SEARCH_LIMIT)]
        limit: usize,
    },
    /// Delete a message (and its thread replies if it is a parent message)
    Delete {
        /// Message ID to delete
        message_id: String,
    },
    /// Inspect or acknowledge items in your unread queue
    Unread {
        /// Acknowledge the given unread item ID
        #[arg(long, conflicts_with = "ack_all")]
        ack: Option<String>,
        /// Acknowledge all pending unread items
        #[arg(long)]
        ack_all: bool,
    },
}

#[derive(Subcommand)]
enum WorktreeAction {
    /// List all RelayPod-managed worktrees and their git status
    List,
    /// Create (or attach to) a managed worktree for a thread
    Create {
        /// RelayPod thread root message ID
        thread_id: String,
        /// Path inside the target git repository (defaults to current directory)
        #[arg(long)]
        repo: Option<PathBuf>,
        /// Optional explicit branch name
        #[arg(long)]
        branch: Option<String>,
        /// Optional base git ref (e.g. origin/main)
        #[arg(long)]
        base: Option<String>,
        /// Optional short slug for branch/directory naming
        #[arg(long)]
        slug: Option<String>,
    },
    /// Show status for a thread's managed worktree
    Status {
        /// RelayPod thread root message ID
        thread_id: String,
    },
    /// Remove a managed worktree by worktree ID or thread ID
    Remove {
        /// Worktree ID (wt_...) or thread ID
        id_or_thread: String,
        /// Force removal even if uncommitted/untracked changes exist
        #[arg(long)]
        force: bool,
        /// Also delete the local git branch
        #[arg(long)]
        delete_branch: bool,
    },
    /// Prune orphaned and merged clean worktrees
    Prune {
        /// Prune clean worktrees even if not yet merged into base
        #[arg(long)]
        all_clean: bool,
        /// Only prune worktrees idle for at least N days
        #[arg(long, default_value_t = 0)]
        older_than_days: u32,
    },
}

#[derive(Args)]
struct IdentityCreateArgs {
    /// Handle for the new identity (without leading '@')
    handle: String,
    /// Identity kind: 'agent' or 'human'
    #[arg(long, default_value = "agent")]
    kind: String,
    /// Do not add a watcher handle entry to ~/.config/relaypod/config.yaml
    #[arg(long)]
    omit_config: bool,
    /// Path to YAML config file to update (defaults to ~/.config/relaypod/config.yaml)
    #[arg(long)]
    config: Option<PathBuf>,
    /// Watcher runner for the agent: 'exec'
    #[arg(long, default_value = "exec")]
    runner: String,
    /// Agent harness type (e.g. 'claude', 'codex', 'gemini', 'agy', 'pi', or 'custom')
    #[arg(long, alias = "harness")]
    agent_type: Option<String>,
    /// Short agent role/capability description (stored in DB for routing/display)
    #[arg(long)]
    description: Option<String>,
    /// Custom shell command when using --runner exec without --agent-type
    #[arg(long)]
    exec: Option<String>,
    /// Working directory override for the agent (defaults to <data_dir>/workspace from config.yaml)
    #[arg(long)]
    cwd: Option<String>,
    /// Extra CLI flags forwarded to the agent (stored in DB and applied on new sessions)
    #[arg(long)]
    args: Option<String>,
    /// Optional per-handle custom agent instructions (additive to team norms and agent-instructions.md)
    #[arg(long)]
    prompt: Option<String>,
    /// Optional per-handle instructions file path
    #[arg(long)]
    instructions_file: Option<String>,
    /// Optional per-handle max concurrent sessions
    #[arg(long)]
    max_sessions: Option<usize>,
    /// Automatically ack unread items on exit 0 (default: false)
    #[arg(long)]
    auto_ack: bool,
    /// Do not drain existing unacked items on startup/reconnect
    #[arg(long)]
    no_drain: bool,
    /// Optional pause in seconds after each dispatch before handling the next unread item
    #[arg(long)]
    cooldown_secs: Option<u64>,
}

#[derive(Args)]
struct IdentityUpdateArgs {
    /// Current agent handle or ID
    identity: String,
    /// New handle for the agent
    #[arg(long)]
    handle: Option<String>,
    /// Runner: 'exec'; pass "" to clear
    #[arg(long)]
    runner: Option<String>,
    /// Harness type (e.g. 'claude', 'codex', 'gemini', 'agy', 'pi'); pass "" to clear
    #[arg(long, alias = "agent-type")]
    harness: Option<String>,
    /// Model override (e.g. 'claude-opus-4-6', 'gpt-5.3-codex'); pass "" to clear
    #[arg(long)]
    model: Option<String>,
    /// Reasoning effort level: 'low', 'medium', 'high', 'max'; pass "" to clear
    #[arg(long)]
    effort: Option<String>,
    /// Permission level: 'ask', 'auto_edit', 'full_auto'; pass "" to clear
    #[arg(long)]
    permission_level: Option<String>,
    /// Extra CLI flags forwarded to the harness on new sessions; pass "" to clear
    #[arg(long)]
    args: Option<String>,
    /// Custom shell command for --runner exec; pass "" to clear
    #[arg(long)]
    exec: Option<String>,
    /// Working directory for the agent; pass "" to clear
    #[arg(long)]
    cwd: Option<String>,
    /// Custom agent instructions (additive to team norms and agent-instructions.md); pass "" to clear
    #[arg(long)]
    prompt: Option<String>,
    /// Instructions file path; pass "" to clear
    #[arg(long)]
    instructions_file: Option<String>,
    /// Max concurrent sessions (0 to clear)
    #[arg(long)]
    max_sessions: Option<usize>,
    /// Automatically ack unread items on exit 0
    #[arg(long)]
    auto_ack: Option<bool>,
    /// Drain existing unacked items on startup/reconnect
    #[arg(long)]
    drain_on_start: Option<bool>,
    /// Pause in seconds after each dispatch (0 for none)
    #[arg(long)]
    cooldown_secs: Option<u64>,
    /// Short role/capability description; pass "" to clear
    #[arg(long)]
    description: Option<String>,
}

#[derive(Subcommand)]
enum IdentityAction {
    /// List all active human and agent identities
    List,
    /// Register a new human (admin only) or agent identity.
    /// For agents, stores agent config in the server DB and writes only the token to ~/.config/relaypod/config.yaml unless --omit-config is passed.
    Create(Box<IdentityCreateArgs>),
    /// Rename an agent identity you registered
    Rename {
        /// Current agent handle or ID
        identity: String,
        /// New handle for the agent
        handle: String,
    },
    /// Update an agent identity's handle and/or DB-backed config
    Update(Box<IdentityUpdateArgs>),
    /// Delete an agent identity you registered (or a human identity, if admin)
    Delete {
        /// Identity handle or ID to delete
        identity: String,
    },
    /// Regenerate the bearer token for an identity (immediately invalidates the old token)
    #[command(alias = "rotate-token")]
    RegenerateToken {
        /// Identity handle or ID
        identity: String,
        /// Do not update the token in ~/.config/relaypod/config.yaml if present
        #[arg(long)]
        omit_config: bool,
        /// Path to YAML config file to update (defaults to ~/.config/relaypod/config.yaml)
        #[arg(long)]
        config: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ChannelAction {
    /// List channels on the board
    List {
        /// Include archived read-only channels
        #[arg(long)]
        include_archived: bool,
    },
    /// Create a new channel
    Create {
        /// Channel name (without leading '#')
        name: String,
        /// Optional channel description
        #[arg(long, default_value = "")]
        description: String,
    },
    /// Update a channel's name and/or description
    Update {
        /// Channel name or ID
        channel: String,
        /// New channel name
        #[arg(long, required_unless_present = "description")]
        name: Option<String>,
        /// New channel description
        #[arg(long)]
        description: Option<String>,
    },
    /// Archive a channel (makes it read-only)
    Archive {
        /// Channel name or ID
        channel: String,
    },
    /// Unarchive a previously archived channel
    Unarchive {
        /// Channel name or ID
        channel: String,
    },
    /// Permanently delete a channel and all its messages
    Delete {
        /// Channel name or ID
        channel: String,
        /// Confirm permanent deletion of the channel and all its messages.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum WorkspaceAction {
    /// List configured local and remote workspaces
    List,
    /// Create a new isolated local workspace
    CreateLocal {
        /// Display name for the local workspace
        name: String,
        /// Optional explicit workspace ID slug
        #[arg(long)]
        id: Option<String>,
        /// Initial admin handle for the local workspace
        #[arg(long)]
        admin: Option<String>,
        /// Optional fixed loopback port (defaults to ephemeral port)
        #[arg(long)]
        port: Option<u16>,
    },
    /// Add a remote workspace pointing to a remote relaypod-server
    AddRemote {
        /// Display name for the remote workspace
        name: String,
        /// Remote server URL (e.g. https://relaypod.example.com)
        #[arg(long)]
        url: String,
        /// Human bearer token for the remote workspace
        #[arg(long)]
        token: String,
        /// Optional explicit workspace ID slug
        #[arg(long)]
        id: Option<String>,
    },
    /// Set the active workspace in ~/.config/relaypod/config.yaml
    Use {
        /// Workspace ID to activate
        id: String,
    },
    /// Remove a workspace from ~/.config/relaypod/config.yaml
    Remove {
        /// Workspace ID to remove
        id: String,
        /// Also delete local SQLite DB and workspace files on disk
        #[arg(long)]
        delete_data: bool,
    },
}

fn resolve_client_url(cli: &Cli) -> String {
    if let Some(ref url) = cli.url {
        return url.clone();
    }
    if let Ok(Some((_, cfg))) = load_optional_config(None) {
        let ws = cli
            .workspace
            .as_deref()
            .and_then(|id| cfg.get_workspace(id))
            .or_else(|| cfg.active());
        if let Some(url) = ws.and_then(|w| w.resolved_url()) {
            return url;
        }
    }
    DEFAULT_SERVER_URL.to_string()
}

fn require_client(cli: &Cli) -> Result<RelayPodClient> {
    let url = resolve_client_url(cli);
    let ws_override = cli.workspace.clone();
    let token = resolve_cli_token(
        cli.token.clone(),
        std::env::var("RELAYPOD_HANDLE").ok(),
        || {
            Ok(load_optional_config(None)?.and_then(|(_, cfg)| {
                let ws = ws_override
                    .as_deref()
                    .and_then(|id| cfg.get_workspace(id))
                    .or_else(|| cfg.active());
                ws.and_then(|w| w.resolved_token())
            }))
        },
    )?;
    Ok(RelayPodClient::new(url, token))
}

fn resolve_cli_token<F>(
    explicit_token: Option<String>,
    agent_handle_env: Option<String>,
    load_config_token: F,
) -> Result<String>
where
    F: FnOnce() -> Result<Option<String>>,
{
    if let Some(tok) = explicit_token {
        return Ok(tok);
    }
    if let Some(handle) = agent_handle_env
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        return Err(anyhow!(
            "RELAYPOD_TOKEN is not set in this agent shell (RELAYPOD_HANDLE=@{handle}); \
             refusing to fall back to the human token in ~/.config/relaypod/config.yaml. \
             Use the RelayPod MCP tools (`post_message`, `ack_unread`) or pass --token."
        ));
    }
    load_config_token()?.ok_or_else(|| {
        anyhow!(
            "RELAYPOD_TOKEN (or --token, or `token:` in ~/.config/relaypod/config.yaml) is required for this command"
        )
    })
}

/// MCP servers run on behalf of an agent harness and must receive an explicit token via
/// `RELAYPOD_TOKEN` or `--token` so they never silently inherit the human's `config.yaml` token.
fn require_mcp_client(cli: &Cli) -> Result<RelayPodClient> {
    let token = cli
        .token
        .clone()
        .ok_or_else(|| anyhow!("RELAYPOD_TOKEN (or --token) is required for `relaypod mcp`"))?;
    Ok(RelayPodClient::new(resolve_client_url(cli), token))
}

fn prompt_line(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut buf = String::new();
    io::stdin().read_line(&mut buf)?;
    Ok(buf.trim().to_string())
}

fn default_exec_for_harness(harness: &str) -> String {
    let prompt_msg = "New RelayPod message in #$RELAYPOD_CHANNEL from @$RELAYPOD_AUTHOR (thread $RELAYPOD_THREAD_ID, unread $RELAYPOD_UNREAD_ID). Reply via RelayPod MCP and ack $RELAYPOD_UNREAD_ID.";
    match harness {
        "codex" => format!(r#"codex exec "{prompt_msg}""#),
        "claude" | "claude-code" => format!(r#"claude -p "{prompt_msg}""#),
        "gemini" => format!(r#"gemini -p "{prompt_msg}""#),
        "agy" => format!(r#"agy -p "{prompt_msg}""#),
        "pi" => format!(r#"pi -p "{prompt_msg}""#),
        other => format!(r#"{other} "{prompt_msg}""#),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Serve {
            bind,
            port,
            db,
            admin,
            config,
            with_runtime,
        } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                        "relaypod_server=info,relaypod_runtime=info,relaypod=info".into()
                    }),
                )
                .init();

            if config.is_none() {
                if let Ok((path, true)) = ensure_default_server_config(Some(admin)) {
                    tracing::info!(
                        path = %path.display(),
                        admin = %admin,
                        "Initialized default RelayPod server config"
                    );
                }
            }

            let server_cfg = match load_optional_server_config(config.as_deref())? {
                Some((path, cfg)) => {
                    tracing::info!(
                        path = %path.display(),
                        host = %cfg.host,
                        port = cfg.port,
                        admins = ?cfg.admin_handles,
                        instructions_file = ?cfg.instructions_file,
                        "Loaded server config"
                    );
                    cfg
                }
                None => ServerConfig::default(),
            };

            let effective_bind: SocketAddr = match bind {
                Some(addr) => *addr,
                None => {
                    let mut cfg_for_bind = server_cfg.clone();
                    if let Some(p) = port {
                        if *p == 0 {
                            return Err(anyhow!("--port must be between 1 and 65535"));
                        }
                        cfg_for_bind.port = *p;
                    }
                    cfg_for_bind.bind_addr()?
                }
            };

            let effective_db: PathBuf = match db {
                Some(path) => path.clone(),
                None => match server_cfg.db.as_deref() {
                    Some(cfg_db) => PathBuf::from(expand_tilde(cfg_db)),
                    None => default_db_path().unwrap_or_else(|_| PathBuf::from("relaypod.db")),
                },
            };
            if let Some(parent) = effective_db.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)?;
            }

            let admin_handles = server_cfg.admin_handles;
            if admin_handles.is_empty() {
                tracing::warn!(
                    "No admin_handles configured in ~/.config/relaypod/server.yaml; no human handles will have admin privileges"
                );
            }

            let effective_instructions_file = server_cfg
                .instructions_file
                .as_deref()
                .map(|p| PathBuf::from(expand_tilde(p)));
            if let Some(ref path) = effective_instructions_file {
                if !path.exists() {
                    tracing::warn!(
                        path = %path.display(),
                        "Configured server instructions_file does not exist yet"
                    );
                }
            }

            let store = Arc::new(Store::open(&effective_db)?);
            if let Some(created) = store.bootstrap(admin)? {
                println!("============================================================");
                println!("Initialized RelayPod workspace with default #general channel");
                println!("Initial handle : @{}", created.identity.handle);
                println!("Initial token  : {}", created.token);
                println!("Connect via the RelayPod desktop UI or export for CLI:");
                println!("  export RELAYPOD_URL=http://{effective_bind}");
                println!("  export RELAYPOD_TOKEN={}", created.token);
                println!("============================================================");
            }

            if *with_runtime {
                let server = relaypod_server::serve_embedded(
                    effective_bind,
                    store,
                    admin_handles,
                    effective_instructions_file,
                )
                .await?;
                let server_url = server.url.clone();
                let rt_opts = RuntimeOptions {
                    default_url: Some(server_url),
                    default_token: cli.token.clone(),
                    config_path: None,
                    workspace_id: cli.workspace.clone(),
                    all_workspaces: cli.workspace.is_none(),
                    handle_filter: None,
                    exec_override: None,
                    cwd_override: None,
                    auto_ack_override: None,
                    no_drain: false,
                };
                tokio::select! {
                    res = server.wait() => res?,
                    res = run_runtime(rt_opts) => res?,
                }
            } else {
                relaypod_server::serve(
                    effective_bind,
                    store,
                    admin_handles,
                    effective_instructions_file,
                )
                .await?;
            }
        }
        Commands::Mcp => {
            let client = require_mcp_client(&cli)?;
            mcp::run_mcp_stdio(client, cli.workspace.as_deref()).await?;
        }
        Commands::Runtime {
            config,
            all,
            handle,
            exec,
            cwd,
            auto_ack,
            no_drain,
        } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "relaypod_runtime=info,relaypod=info".into()),
                )
                .init();

            run_runtime(RuntimeOptions {
                default_url: cli.url.clone(),
                default_token: cli.token.clone(),
                config_path: config.clone(),
                workspace_id: cli.workspace.clone(),
                all_workspaces: *all,
                handle_filter: handle.clone(),
                exec_override: exec.clone(),
                cwd_override: cwd.clone(),
                auto_ack_override: if *auto_ack { Some(true) } else { None },
                no_drain: *no_drain,
            })
            .await?;
        }
        Commands::Workspace { action } => match action {
            WorkspaceAction::List => {
                let (_, cfg, _) = ensure_default_local_workspace(None, None, None)?;
                for ws in &cfg.workspaces {
                    let active = if ws.id == cfg.active_workspace {
                        "*"
                    } else {
                        " "
                    };
                    let kind = match ws.kind {
                        WorkspaceKind::Local => "local",
                        WorkspaceKind::Remote => "remote",
                    };
                    let url_str = ws.resolved_url().unwrap_or_else(|| "(stopped)".to_string());
                    let rt_str = if ws.runtime.enabled {
                        format!("runtime=on ({} agents)", ws.runtime.agent_tokens.len())
                    } else {
                        "runtime=off".to_string()
                    };
                    println!(
                        "{active} {} [{}] \"{}\" — {} ({})",
                        ws.id, kind, ws.name, url_str, rt_str
                    );
                }
            }
            WorkspaceAction::CreateLocal {
                name,
                id,
                admin,
                port,
            } => {
                let (ws, _) = create_local_workspace(
                    None,
                    None,
                    name,
                    id.as_deref(),
                    admin.as_deref(),
                    *port,
                )?;
                println!("Created local workspace '{}' ({})", ws.name, ws.id);
                if let Ok(dir) = ws.resolved_data_dir() {
                    println!("Data dir: {}", dir.display());
                }
            }
            WorkspaceAction::AddRemote {
                name,
                url,
                token,
                id,
            } => {
                let (ws, _) = add_remote_workspace(None, name, url, token, id.as_deref())?;
                println!(
                    "Added remote workspace '{}' ({}) -> {}",
                    ws.name,
                    ws.id,
                    ws.url.as_deref().unwrap_or("")
                );
            }
            WorkspaceAction::Use { id } => {
                set_active_workspace(None, id)?;
                println!("Active workspace set to '{id}'");
            }
            WorkspaceAction::Remove { id, delete_data } => {
                remove_workspace(None, id, *delete_data)?;
                println!("Removed workspace '{id}'");
            }
        },
        Commands::Me => {
            let client = require_client(&cli)?;
            let me = client.me().await?;
            println!("{}", serde_json::to_string_pretty(&me)?);
        }
        Commands::Identity { action } => {
            let client = require_client(&cli)?;
            match action {
                IdentityAction::List => {
                    let list = client.list_identities().await?;
                    for id in list {
                        let admin_tag = if id.is_admin { " [admin]" } else { "" };
                        let status = if id.busy {
                            "busy"
                        } else if id.online {
                            "online"
                        } else {
                            "offline"
                        };
                        let mut details = Vec::new();
                        if let Some(ref cfg) = id.agent_config {
                            if let Some(ref r) = cfg.runner {
                                details.push(format!("runner={r}"));
                            }
                            if let Some(ref h) = cfg.harness {
                                details.push(format!("harness={h}"));
                            }
                            if let Some(ref a) = cfg.args {
                                details.push(format!("args={a}"));
                            }
                        }
                        let detail_suffix = if details.is_empty() {
                            String::new()
                        } else {
                            format!(" {{{}}}", details.join(", "))
                        };
                        println!(
                            "@{} [{}]{} ({}) unread={}{}",
                            id.handle, id.kind, admin_tag, status, id.unread_count, detail_suffix
                        );
                    }
                }
                IdentityAction::Create(create_args) => {
                    let IdentityCreateArgs {
                        handle,
                        kind,
                        omit_config,
                        config,
                        runner,
                        agent_type,
                        description,
                        exec,
                        cwd,
                        args,
                        prompt,
                        instructions_file,
                        max_sessions,
                        auto_ack,
                        no_drain,
                        cooldown_secs,
                    } = create_args.as_ref();
                    let parsed_kind = kind.parse::<IdentityKind>().map_err(|e| anyhow!(e))?;

                    // Validate/prompt watcher config inputs before creating the remote identity so
                    // we never leave an orphaned agent if flags are missing/invalid.
                    let runtime_plan = if parsed_kind == IdentityKind::Agent && !*omit_config {
                        let parsed_runner = RunnerKind::parse(runner).ok_or_else(|| {
                            anyhow!("invalid --runner '{runner}' (expected 'exec')")
                        })?;

                        let mut raw_harness = agent_type.clone();
                        let mut resolved_exec = exec.clone();

                        // If harness/exec weren't passed on the command line, prompt interactively
                        // when attached to a TTY.
                        if raw_harness.is_none()
                            && resolved_exec.is_none()
                            && io::stdin().is_terminal()
                        {
                            let input = prompt_line(
                                "Harness type (claude, codex, gemini, agy, pi, custom): ",
                            )?;
                            if !input.is_empty() {
                                raw_harness = Some(input);
                            }
                        }

                        let (parsed_agent_type, final_exec) = match raw_harness
                            .as_deref()
                            .map(|s| s.trim().to_lowercase())
                            .as_deref()
                        {
                            Some("custom") => {
                                if resolved_exec.is_none() && io::stdin().is_terminal() {
                                    let cmd = prompt_line("Exec command: ")?;
                                    if !cmd.is_empty() {
                                        resolved_exec = Some(cmd);
                                    }
                                }
                                if resolved_exec.is_none() {
                                    return Err(anyhow!(
                                        "--exec <cmd> is required for custom harness"
                                    ));
                                }
                                (None, resolved_exec)
                            }
                            Some(h) => {
                                let at = AgentType::parse(h)
                                    .ok_or_else(|| anyhow!("invalid --agent-type '{h}'"))?;
                                match at {
                                    // ExecAdapter natively manages codex, claude, gemini, agy, and pi.
                                    AgentType::Codex | AgentType::Claude => {
                                        (Some(at), resolved_exec)
                                    }
                                    AgentType::Other(ref other)
                                        if matches!(other.as_str(), "gemini" | "agy" | "pi") =>
                                    {
                                        (Some(at), resolved_exec)
                                    }
                                    // Other harnesses run via custom shell `exec:` with a sensible default.
                                    AgentType::Other(ref other) => {
                                        let default_cmd = default_exec_for_harness(other);
                                        if resolved_exec.is_none() {
                                            if io::stdin().is_terminal() {
                                                let input = prompt_line(&format!(
                                                    "Exec command [{default_cmd}]: "
                                                ))?;
                                                resolved_exec = Some(if input.is_empty() {
                                                    default_cmd
                                                } else {
                                                    input
                                                });
                                            } else {
                                                resolved_exec = Some(default_cmd);
                                            }
                                        }
                                        (None, resolved_exec)
                                    }
                                }
                            }
                            None => {
                                if resolved_exec.is_none() {
                                    return Err(anyhow!(
                                        "--agent-type (claude|codex|...) or --exec is required, or pass --omit-config"
                                    ));
                                }
                                (None, resolved_exec)
                            }
                        };

                        let resolved_cwd = cwd.clone();
                        Some((
                            config.clone(),
                            parsed_runner,
                            parsed_agent_type,
                            final_exec,
                            resolved_cwd,
                        ))
                    } else {
                        None
                    };

                    let (db_runner, db_harness, db_exec, db_cwd) = if let Some((
                        _,
                        parsed_runner,
                        ref parsed_at,
                        ref final_exec,
                        ref resolved_cwd,
                    )) = runtime_plan
                    {
                        let r = match parsed_runner {
                            RunnerKind::Exec => "exec",
                        };
                        (
                            Some(r.to_string()),
                            parsed_at.as_ref().map(|t| t.as_str().to_string()),
                            final_exec.clone(),
                            resolved_cwd.clone(),
                        )
                    } else {
                        (
                            Some(runner.clone()),
                            agent_type.clone(),
                            exec.clone(),
                            cwd.clone(),
                        )
                    };
                    let agent_config = if parsed_kind == IdentityKind::Agent {
                        let cfg = AgentConfig {
                            runner: db_runner,
                            harness: db_harness,
                            model: None,
                            effort: None,
                            permission_level: None,
                            args: args.clone(),
                            exec: db_exec,
                            cwd: db_cwd,
                            prompt: prompt.clone(),
                            instructions_file: instructions_file.clone(),
                            max_sessions: *max_sessions,
                            auto_ack: Some(*auto_ack),
                            drain_on_start: Some(!*no_drain),
                            cooldown_secs: *cooldown_secs,
                            description: description.clone(),
                            allow_remote_terminal: None,
                        };
                        if cfg.is_empty() {
                            None
                        } else {
                            Some(cfg)
                        }
                    } else {
                        None
                    };

                    let created = client
                        .create_identity(&CreateIdentityRequest {
                            handle: handle.clone(),
                            kind: parsed_kind,
                            owner_id: None,
                            agent_config,
                        })
                        .await?;
                    println!(
                        "Created @{} ({})",
                        created.identity.handle, created.identity.kind
                    );
                    println!("Token: {}", created.token);
                    if let Some(ref cfg) = created.identity.agent_config {
                        if let Some(ref saved_args) = cfg.args {
                            println!("Args: {saved_args}");
                        }
                    }

                    let effective_url = resolve_client_url(&cli);
                    if let Some((cfg_override, _, _, _, _)) = runtime_plan {
                        let saved_path = upsert_runtime_agent_token(
                            cfg_override.as_deref(),
                            cli.workspace.as_deref(),
                            &created.identity.handle,
                            &created.token,
                        )?;
                        println!(
                            "Added token '{}' to runtime.agent_tokens in {}",
                            created.identity.handle,
                            saved_path.display()
                        );
                    }

                    if created.identity.kind == IdentityKind::Agent {
                        println!("\nMCP config snippet:");
                        println!("{}", mcp_config_snippet(&effective_url, &created.token));
                    }
                }
                IdentityAction::Rename { identity, handle } => {
                    let updated = client
                        .update_identity(
                            identity,
                            &UpdateIdentityRequest {
                                handle: Some(handle.clone()),
                                agent_config: None,
                            },
                        )
                        .await?;
                    println!("Renamed identity {} to @{}", updated.id, updated.handle);
                }
                IdentityAction::Update(update_args) => {
                    let IdentityUpdateArgs {
                        identity,
                        handle,
                        runner,
                        harness,
                        model,
                        effort,
                        permission_level,
                        args,
                        exec,
                        cwd,
                        prompt,
                        instructions_file,
                        max_sessions,
                        auto_ack,
                        drain_on_start,
                        cooldown_secs,
                        description,
                    } = update_args.as_ref();
                    let has_config_change = runner.is_some()
                        || harness.is_some()
                        || model.is_some()
                        || effort.is_some()
                        || permission_level.is_some()
                        || args.is_some()
                        || exec.is_some()
                        || cwd.is_some()
                        || prompt.is_some()
                        || instructions_file.is_some()
                        || max_sessions.is_some()
                        || auto_ack.is_some()
                        || drain_on_start.is_some()
                        || cooldown_secs.is_some()
                        || description.is_some();
                    if handle.is_none() && !has_config_change {
                        return Err(anyhow!(
                            "specify at least one field to update (e.g. --handle, --runner, --harness, --model, --effort, --permission-level, --args, --cooldown-secs, --description)"
                        ));
                    }

                    let parsed_effort = match effort.as_deref() {
                        None => None,
                        Some(s) if s.trim().is_empty() => Some(None),
                        Some(s) => Some(Some(s.parse().map_err(|e: String| anyhow!(e))?)),
                    };
                    let parsed_permission = match permission_level.as_deref() {
                        None => None,
                        Some(s) if s.trim().is_empty() => Some(None),
                        Some(s) => Some(Some(s.parse().map_err(|e: String| anyhow!(e))?)),
                    };

                    let agent_config = if has_config_change {
                        let all = client.list_identities().await?;
                        let normalized = identity.trim().trim_start_matches('@').to_lowercase();
                        let existing = all
                            .into_iter()
                            .find(|i| i.id == *identity || i.handle.to_lowercase() == normalized)
                            .and_then(|i| i.agent_config)
                            .unwrap_or_default();
                        Some(AgentConfig {
                            runner: runner.clone().or(existing.runner),
                            harness: harness.clone().or(existing.harness),
                            model: model.clone().or(existing.model),
                            effort: parsed_effort.unwrap_or(existing.effort),
                            permission_level: parsed_permission
                                .unwrap_or(existing.permission_level),
                            args: args.clone().or(existing.args),
                            exec: exec.clone().or(existing.exec),
                            cwd: cwd.clone().or(existing.cwd),
                            prompt: prompt.clone().or(existing.prompt),
                            instructions_file: instructions_file
                                .clone()
                                .or(existing.instructions_file),
                            max_sessions: match max_sessions {
                                Some(0) => None,
                                Some(n) => Some(*n),
                                None => existing.max_sessions,
                            },
                            auto_ack: auto_ack.or(existing.auto_ack),
                            drain_on_start: drain_on_start.or(existing.drain_on_start),
                            cooldown_secs: cooldown_secs.or(existing.cooldown_secs),
                            description: description.clone().or(existing.description),
                            allow_remote_terminal: existing.allow_remote_terminal,
                        })
                    } else {
                        None
                    };

                    let updated = client
                        .update_identity(
                            identity,
                            &UpdateIdentityRequest {
                                handle: handle.clone(),
                                agent_config,
                            },
                        )
                        .await?;
                    println!("Updated @{} ({})", updated.handle, updated.id);
                    if let Some(ref cfg) = updated.agent_config {
                        println!("{}", serde_json::to_string_pretty(cfg)?);
                    }
                }
                IdentityAction::Delete { identity } => {
                    client.delete_identity(identity).await?;
                    println!("Deleted identity {identity}");
                }
                IdentityAction::RegenerateToken {
                    identity,
                    omit_config,
                    config,
                } => {
                    let regenerated = client.regenerate_identity_token(identity).await?;
                    println!(
                        "Regenerated token for @{} ({})",
                        regenerated.identity.handle, regenerated.identity.kind
                    );
                    println!("New token: {}", regenerated.token);
                    println!("Previous token is now invalid.");

                    if regenerated.identity.kind == IdentityKind::Agent && !*omit_config {
                        let saved_path = upsert_runtime_agent_token(
                            config.as_deref(),
                            cli.workspace.as_deref(),
                            &regenerated.identity.handle,
                            &regenerated.token,
                        )?;
                        println!(
                            "Updated token '{}' in {} (restart 'relaypod runtime' to pick it up)",
                            regenerated.identity.handle,
                            saved_path.display()
                        );
                    }

                    if regenerated.identity.kind == IdentityKind::Agent {
                        let effective_url = resolve_client_url(&cli);
                        println!("\nMCP config snippet:");
                        println!("{}", mcp_config_snippet(&effective_url, &regenerated.token));
                    }
                }
            }
        }
        Commands::Channel { action } => {
            let client = require_client(&cli)?;
            match action {
                ChannelAction::List { include_archived } => {
                    let channels = if *include_archived {
                        client.list_channels_including_archived().await?
                    } else {
                        client.list_channels().await?
                    };
                    for ch in channels {
                        let status = if ch.archived { " [archived]" } else { "" };
                        println!("#{} ({}){status} — {}", ch.name, ch.id, ch.description);
                    }
                }
                ChannelAction::Create { name, description } => {
                    let ch = client
                        .create_channel(&CreateChannelRequest {
                            name: name.clone(),
                            description: description.clone(),
                        })
                        .await?;
                    println!("Created #{} ({})", ch.name, ch.id);
                }
                ChannelAction::Update {
                    channel,
                    name,
                    description,
                } => {
                    let ch = client
                        .update_channel(
                            channel,
                            &UpdateChannelRequest {
                                name: name.clone(),
                                description: description.clone(),
                                ..Default::default()
                            },
                        )
                        .await?;
                    println!("Updated #{} ({})", ch.name, ch.id);
                }
                ChannelAction::Archive { channel } | ChannelAction::Unarchive { channel } => {
                    let archived = matches!(action, ChannelAction::Archive { .. });
                    let ch = client
                        .update_channel(
                            channel,
                            &UpdateChannelRequest {
                                archived: Some(archived),
                                ..Default::default()
                            },
                        )
                        .await?;
                    let verb = if archived { "Archived" } else { "Unarchived" };
                    println!("{verb} #{} ({})", ch.name, ch.id);
                }
                ChannelAction::Delete { channel, yes } => {
                    anyhow::ensure!(*yes, "pass --yes to confirm permanent channel deletion");
                    client.delete_channel(channel).await?;
                    println!("Deleted channel {channel}");
                }
            }
        }
        Commands::Post {
            channel,
            body,
            thread,
        } => {
            let client = require_client(&cli)?;
            let msg = client
                .post_message(channel, body.clone(), thread.clone())
                .await?;
            println!("Posted {} by @{}", msg.id, msg.author_handle);
        }
        Commands::Read { channel, limit } => {
            let client = require_client(&cli)?;
            for msg in client.list_channel_messages(channel, *limit).await? {
                let replies = if msg.reply_count > 0 {
                    format!(" [{} replies]", msg.reply_count)
                } else {
                    String::new()
                };
                println!(
                    "[{}] @{}: {}{}",
                    msg.id, msg.author_handle, msg.body, replies
                );
            }
        }
        Commands::Thread { message_id } => {
            let client = require_client(&cli)?;
            let thread = client.get_thread(message_id).await?;
            println!(
                "[{}] @{}: {}",
                thread.parent.id, thread.parent.author_handle, thread.parent.body
            );
            for r in thread.replies {
                println!("  └ [{}] @{}: {}", r.id, r.author_handle, r.body);
            }
        }
        Commands::Search {
            query,
            channel,
            author,
            no_archived,
            limit,
        } => {
            let client = require_client(&cli)?;
            let hits = client
                .search_messages(&SearchMessagesQuery {
                    query: query.clone(),
                    channel: channel.clone(),
                    author: author.clone(),
                    include_archived: !*no_archived,
                    limit: *limit,
                })
                .await?;
            if hits.is_empty() {
                println!("No matching messages.");
            } else {
                for hit in hits {
                    let archived = if hit.channel_archived {
                        " [archived]"
                    } else {
                        ""
                    };
                    println!(
                        "#{}{archived} @{}: {} (msg:{}, thread:{})",
                        hit.channel_name,
                        hit.author_handle,
                        hit.snippet,
                        hit.message_id,
                        hit.thread_id
                    );
                }
            }
        }
        Commands::Delete { message_id } => {
            let client = require_client(&cli)?;
            client.delete_message(message_id).await?;
            println!("Deleted message {message_id}");
        }
        Commands::Worktree { action } => {
            let (_, cfg, _) = ensure_default_local_workspace(None, None, None)?;
            let ws = cli
                .workspace
                .as_deref()
                .and_then(|id| cfg.get_workspace(id))
                .or_else(|| cfg.active())
                .ok_or_else(|| anyhow!("no RelayPod workspace configured"))?;
            let mgr = WorktreeManager::for_workspace(ws)?;
            match action {
                WorktreeAction::List => {
                    let items = mgr.list_statuses();
                    if items.is_empty() {
                        println!(
                            "No managed worktrees (root: {}).",
                            mgr.worktrees_root().display()
                        );
                    } else {
                        for st in items {
                            let state = if !st.exists_on_disk {
                                "missing".to_string()
                            } else if st.dirty_files > 0 || st.untracked_files > 0 {
                                format!(
                                    "{} dirty, {} untracked",
                                    st.dirty_files, st.untracked_files
                                )
                            } else if st.merged {
                                "clean (merged)".to_string()
                            } else {
                                "clean".to_string()
                            };
                            println!(
                                "{}  thread:{}  branch:{}  [{} | +{} -{}]  {}",
                                st.worktree.id,
                                st.worktree.thread_id,
                                st.worktree.branch,
                                state,
                                st.ahead,
                                st.behind,
                                st.worktree.worktree_path.display()
                            );
                        }
                    }
                }
                WorktreeAction::Create {
                    thread_id,
                    repo,
                    branch,
                    base,
                    slug,
                } => {
                    let repo_path = match repo {
                        Some(p) => PathBuf::from(expand_tilde(&p.to_string_lossy())),
                        None => std::env::current_dir()?,
                    };
                    let wt = mgr.create(CreateWorktreeInput {
                        thread_id: thread_id.clone(),
                        repo_path,
                        created_by_handle: ws
                            .admin_handle
                            .clone()
                            .unwrap_or_else(|| "cli".to_string()),
                        branch: branch.clone(),
                        base_ref: base.clone(),
                        slug: slug.clone(),
                    })?;
                    println!(
                        "Worktree {} ready\n  thread: {}\n  branch: {}\n  path:   {}",
                        wt.id,
                        wt.thread_id,
                        wt.branch,
                        wt.worktree_path.display()
                    );
                }
                WorktreeAction::Status { thread_id } => {
                    match mgr.status_for_thread(thread_id) {
                        Some(st) => {
                            println!(
                                "id:        {}\nthread:    {}\nrepo:      {}\nbranch:    {}\nbase:      {}\npath:      {}\nexists:    {}\ndirty:     {} modified, {} untracked\ndiverged:  +{} ahead, -{} behind\nmerged:    {}",
                                st.worktree.id,
                                st.worktree.thread_id,
                                st.worktree.repo_root.display(),
                                st.worktree.branch,
                                st.worktree.base_ref,
                                st.worktree.worktree_path.display(),
                                st.exists_on_disk,
                                st.dirty_files,
                                st.untracked_files,
                                st.ahead,
                                st.behind,
                                st.merged
                            );
                        }
                        None => println!("No managed worktree bound to thread '{thread_id}'."),
                    }
                }
                WorktreeAction::Remove {
                    id_or_thread,
                    force,
                    delete_branch,
                } => {
                    let removed = mgr.remove(
                        id_or_thread,
                        RemoveWorktreeOptions {
                            force: *force,
                            delete_branch: *delete_branch,
                        },
                    )?;
                    println!(
                        "Removed worktree {} (branch {}, path {})",
                        removed.id,
                        removed.branch,
                        removed.worktree_path.display()
                    );
                }
                WorktreeAction::Prune {
                    all_clean,
                    older_than_days,
                } => {
                    let res = mgr.prune(PruneWorktreesOptions {
                        merged_only: !*all_clean,
                        older_than_days: *older_than_days,
                    })?;
                    println!(
                        "Pruned {} worktree(s), {} orphan(s), skipped {} dirty worktree(s).",
                        res.removed_ids.len(),
                        res.pruned_orphans,
                        res.skipped_dirty_ids.len()
                    );
                }
            }
        }
        Commands::Unread { ack, ack_all } => {
            let client = require_client(&cli)?;
            if *ack_all {
                let items = client.list_unread().await?;
                if items.is_empty() {
                    println!("No unread items.");
                } else {
                    for item in &items {
                        client.ack_unread(&item.id).await?;
                    }
                    println!("Acknowledged {} unread item(s).", items.len());
                }
            } else if let Some(unread_id) = ack {
                client.ack_unread(unread_id).await?;
                println!("Acknowledged {unread_id}");
            } else {
                let items = client.list_unread().await?;
                if items.is_empty() {
                    println!("No unread items.");
                } else {
                    for item in items {
                        println!(
                            "[unread:{}] #{} ({}) @{}: {} (msg:{})",
                            item.id,
                            item.channel_name,
                            item.reason,
                            item.author_handle,
                            item.body,
                            item.message_id
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_refuses_human_config_fallback_inside_agent_shell() {
        // Explicit token always wins (even when RELAYPOD_HANDLE is set)
        let explicit =
            resolve_cli_token(Some("rp_agent".into()), Some("codex-local".into()), || {
                Ok(Some("rp_human".into()))
            })
            .unwrap();
        assert_eq!(explicit, "rp_agent");

        // Missing token inside an agent shell (RELAYPOD_HANDLE set) must NOT fall back to human token
        let err = resolve_cli_token(None, Some("codex-local".into()), || {
            Ok(Some("rp_human".into()))
        })
        .unwrap_err();
        assert!(err.to_string().contains("RELAYPOD_HANDLE=@codex-local"));
        assert!(err.to_string().contains("RelayPod MCP"));

        // Normal human shell (no RELAYPOD_HANDLE) falls back to config.yaml token as usual
        let human = resolve_cli_token(None, None, || Ok(Some("rp_human".into()))).unwrap();
        assert_eq!(human, "rp_human");
    }
}
