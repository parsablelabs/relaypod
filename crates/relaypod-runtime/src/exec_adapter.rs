use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use relaypod_core::{
    ActivityProgress, ActivityToolStatus, ActivityToolStep, ApprovalDecision, EffortLevel,
    PermissionLevel,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use tracing::{debug, error, info, warn};

use super::adapter::{ActivityUpdate, DispatchContext, DispatchOutcome, WatcherAdapter};
use super::rpc_client::{IncomingRpc, JsonRpcClient};
use super::supervisor::resolve_program;
use super::{
    apply_common_env, build_agent_prompt_with_context, render_shell_exec_template,
    split_shell_words,
};
use relaypod_client::AgentType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RpcProtocol {
    CodexAppServer,
    AgyAcp,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct WorkerKey {
    identity_id: String,
    protocol: RpcProtocol,
    cwd: Option<String>,
    model: Option<String>,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
    args: Option<String>,
}

struct WarmRpcWorker {
    rpc: JsonRpcClient,
    loaded_sessions: AsyncMutex<HashSet<String>>,
}

impl WarmRpcWorker {
    fn new(rpc: JsonRpcClient) -> Self {
        Self {
            rpc,
            loaded_sessions: AsyncMutex::new(HashSet::new()),
        }
    }

    async fn is_session_loaded(&self, sid: &str) -> bool {
        self.loaded_sessions.lock().await.contains(sid)
    }

    async fn mark_session_loaded(&self, sid: String) {
        self.loaded_sessions.lock().await.insert(sid);
    }
}

enum RpcAttemptError {
    /// Process failed to start or initialize (safe to fall back to one-shot CLI).
    Startup(String),
    /// Turn failed after the protocol session was already running.
    Runtime(String),
}

type RpcPool = Arc<AsyncMutex<HashMap<WorkerKey, Arc<WarmRpcWorker>>>>;
type ClaudePool = Arc<AsyncMutex<HashMap<ClaudeWorkerKey, Arc<WarmClaudeWorker>>>>;

const MAX_WARM_CLAUDE_PER_IDENTITY: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ClaudeWorkerKey {
    identity_id: String,
    thread_id: String,
    cwd: Option<String>,
    model: Option<String>,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
    args: Option<String>,
}

/// Bidirectional NDJSON stdio client for Claude Code (`--input-format stream-json --output-format stream-json`).
struct ClaudeStreamClient {
    out_tx: mpsc::UnboundedSender<String>,
    incoming_rx: AsyncMutex<mpsc::UnboundedReceiver<Value>>,
    alive: Arc<AtomicBool>,
    child: AsyncMutex<Option<Child>>,
}

impl ClaudeStreamClient {
    fn spawn(mut cmd: Command) -> Result<Self, String> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|err| format!("failed to spawn claude stream-json process: {err}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "failed to capture claude stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "failed to capture claude stdout".to_string())?;

        Ok(Self::from_io(stdin, stdout, Some(child)))
    }

    fn from_io<W, R>(writer: W, reader: R, child: Option<Child>) -> Self
    where
        W: AsyncWrite + Unpin + Send + 'static,
        R: AsyncRead + Unpin + Send + 'static,
    {
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
        let (incoming_tx, incoming_rx) = mpsc::unbounded_channel::<Value>();
        let alive = Arc::new(AtomicBool::new(true));

        let writer_alive = Arc::clone(&alive);
        tokio::spawn(async move {
            let mut writer = writer;
            while let Some(line) = out_rx.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err()
                    || writer.write_all(b"\n").await.is_err()
                    || writer.flush().await.is_err()
                {
                    break;
                }
            }
            writer_alive.store(false, Ordering::Release);
        });

        let reader_alive = Arc::clone(&alive);
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(trimmed) {
                    Ok(val) => {
                        if incoming_tx.send(val).is_err() {
                            break;
                        }
                    }
                    Err(_) => {
                        debug!(line = %trimmed, "ignoring non-JSON line from claude stream-json");
                    }
                }
            }
            reader_alive.store(false, Ordering::Release);
        });

        Self {
            out_tx,
            incoming_rx: AsyncMutex::new(incoming_rx),
            alive,
            child: AsyncMutex::new(child),
        }
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    fn send(&self, payload: &Value) -> Result<(), String> {
        let serialized = serde_json::to_string(payload)
            .map_err(|err| format!("failed to serialize claude message: {err}"))?;
        self.out_tx
            .send(serialized)
            .map_err(|_| "claude stream-json stdin closed".to_string())
    }

    async fn recv(&self) -> Option<Value> {
        self.incoming_rx.lock().await.recv().await
    }

    async fn drain_stale(&self) {
        let mut rx = self.incoming_rx.lock().await;
        while rx.try_recv().is_ok() {}
    }

    async fn shutdown(&self) {
        self.alive.store(false, Ordering::Release);
        if let Some(mut child) = self.child.lock().await.take() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

struct WarmClaudeWorker {
    stream: ClaudeStreamClient,
    has_completed_turn: AsyncMutex<bool>,
    approved_tools_for_session: AsyncMutex<HashSet<String>>,
    last_used: AsyncMutex<Instant>,
}

impl WarmClaudeWorker {
    fn new(stream: ClaudeStreamClient) -> Self {
        Self {
            stream,
            has_completed_turn: AsyncMutex::new(false),
            approved_tools_for_session: AsyncMutex::new(HashSet::new()),
            last_used: AsyncMutex::new(Instant::now()),
        }
    }

    async fn touch(&self) {
        *self.last_used.lock().await = Instant::now();
    }

    async fn is_tool_approved_for_session(&self, tool_name: &str) -> bool {
        self.approved_tools_for_session
            .lock()
            .await
            .contains(&tool_name.to_ascii_lowercase())
    }

    async fn mark_tool_approved_for_session(&self, tool_name: &str) {
        self.approved_tools_for_session
            .lock()
            .await
            .insert(tool_name.to_ascii_lowercase());
    }
}

/// Adapter that executes headless CLI commands directly:
/// - Bidirectional streaming for `codex` (`codex app-server`), `agy` (`agy acp --stdio`), and
///   `claude` (`claude -p --input-format stream-json --output-format stream-json --permission-prompt-tool stdio`)
///   with warm process reuse, session persistence, and interactive approval callbacks
/// - One-shot headless `gemini -p` / `pi -p` (and fallback for RPC harnesses)
/// - Custom shell `exec:` commands when `agent_type` is not set
#[derive(Clone, Default)]
pub struct ExecAdapter {
    pool: RpcPool,
    claude_pool: ClaudePool,
}

impl ExecAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cleanly terminates all warm RPC/stream child processes owned by this adapter.
    pub async fn shutdown(&self) {
        let workers: Vec<Arc<WarmRpcWorker>> = {
            let mut guard = self.pool.lock().await;
            guard.drain().map(|(_, w)| w).collect()
        };
        for worker in workers {
            worker.rpc.shutdown().await;
        }

        let claude_workers: Vec<Arc<WarmClaudeWorker>> = {
            let mut guard = self.claude_pool.lock().await;
            guard.drain().map(|(_, w)| w).collect()
        };
        for worker in claude_workers {
            worker.stream.shutdown().await;
        }
    }
}

impl WatcherAdapter for ExecAdapter {
    fn name(&self) -> &'static str {
        "exec"
    }

    fn progress_aware(&self, target: &super::ResolvedTarget) -> bool {
        match &target.agent_type {
            Some(AgentType::Codex | AgentType::Claude) => true,
            Some(AgentType::Other(other)) if matches!(other.as_str(), "agy" | "gemini") => true,
            _ => false,
        }
    }

    fn dispatch<'a>(
        &'a self,
        ctx: DispatchContext<'a>,
    ) -> Pin<Box<dyn Future<Output = DispatchOutcome> + Send + 'a>> {
        Box::pin(async move {
            let existing_session = ctx
                .sessions
                .get(ctx.identity_id, ctx.thread_id)
                // Ignore legacy or malformed session entries that could be parsed as CLI flags.
                .filter(|s| is_safe_session_id(s));

            let result = match &ctx.target.agent_type {
                Some(AgentType::Codex) => {
                    match run_codex_rpc_turn(&self.pool, &ctx, existing_session.as_deref()).await {
                        Ok(()) => Ok(()),
                        Err(RpcAttemptError::Startup(err)) => {
                            warn!(
                                handle = %ctx.handle,
                                error = %err,
                                "codex app-server unavailable; falling back to one-shot `codex exec`"
                            );
                            run_managed_agent_oneshot(
                                &AgentType::Codex,
                                &ctx,
                                existing_session.as_deref(),
                            )
                            .await
                        }
                        Err(RpcAttemptError::Runtime(err)) => Err(err),
                    }
                }
                Some(AgentType::Other(other)) if other == "agy" => {
                    match run_agy_acp_turn(&self.pool, &ctx, existing_session.as_deref()).await {
                        Ok(()) => Ok(()),
                        Err(RpcAttemptError::Startup(err)) => {
                            warn!(
                                handle = %ctx.handle,
                                error = %err,
                                "agy acp unavailable; falling back to one-shot `agy -p`"
                            );
                            run_managed_agent_oneshot(
                                &AgentType::Other(other.clone()),
                                &ctx,
                                existing_session.as_deref(),
                            )
                            .await
                        }
                        Err(RpcAttemptError::Runtime(err)) => Err(err),
                    }
                }
                Some(AgentType::Claude) => {
                    match run_claude_stream_turn(
                        &self.claude_pool,
                        &ctx,
                        existing_session.as_deref(),
                    )
                    .await
                    {
                        Ok(()) => Ok(()),
                        Err(RpcAttemptError::Startup(err)) => {
                            warn!(
                                handle = %ctx.handle,
                                error = %err,
                                "claude stream-json unavailable; falling back to one-shot `claude -p`"
                            );
                            run_managed_agent_oneshot(
                                &AgentType::Claude,
                                &ctx,
                                existing_session.as_deref(),
                            )
                            .await
                        }
                        Err(RpcAttemptError::Runtime(err)) => Err(err),
                    }
                }
                Some(agent_type) => {
                    run_managed_agent_oneshot(agent_type, &ctx, existing_session.as_deref()).await
                }
                None => run_custom_shell(&ctx, existing_session.as_deref()).await,
            };

            match result {
                Ok(()) => DispatchOutcome::ok(),
                Err(msg) => DispatchOutcome::failed_with(msg),
            }
        })
    }
}

async fn get_or_spawn_worker(
    pool: &RpcPool,
    key: WorkerKey,
    spawn_and_init: impl Future<Output = Result<WarmRpcWorker, String>>,
) -> Result<Arc<WarmRpcWorker>, RpcAttemptError> {
    {
        let mut guard = pool.lock().await;
        if let Some(existing) = guard.get(&key) {
            if existing.rpc.is_alive() {
                return Ok(Arc::clone(existing));
            }
            guard.remove(&key);
        }
    }

    let worker = Arc::new(spawn_and_init.await.map_err(RpcAttemptError::Startup)?);
    let mut guard = pool.lock().await;
    guard.insert(key, Arc::clone(&worker));
    Ok(worker)
}

async fn evict_worker(pool: &RpcPool, key: &WorkerKey) {
    let removed = {
        let mut guard = pool.lock().await;
        guard.remove(key)
    };
    if let Some(worker) = removed {
        worker.rpc.shutdown().await;
    }
}

fn resolved_cwd(ctx: &DispatchContext<'_>) -> String {
    ctx.target
        .cwd
        .clone()
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| ".".to_string())
}

struct ParsedRpcArgs {
    cli_flags: Vec<String>,
    model: Option<String>,
    effort: Option<EffortLevel>,
}

fn parse_codex_app_server_args(args: &[String]) -> ParsedRpcArgs {
    let mut cli_flags = Vec::new();
    let mut model = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(val) = arg.strip_prefix("--model=") {
            model = Some(val.to_string());
        } else if matches!(arg, "--model" | "-m") {
            if let Some(val) = args.get(i + 1) {
                model = Some(val.clone());
                i += 1;
            }
        } else if arg == "--no-daemon" {
            // TUI-only flag; not accepted by `codex app-server`.
        } else if matches!(
            arg,
            "-c" | "--config" | "--profile" | "-p" | "--enable" | "--disable"
        ) {
            cli_flags.push(args[i].clone());
            if let Some(val) = args.get(i + 1) {
                cli_flags.push(val.clone());
                i += 1;
            }
        } else if arg.starts_with("--config=")
            || arg.starts_with("--profile=")
            || arg.starts_with("--enable=")
            || arg.starts_with("--disable=")
        {
            cli_flags.push(args[i].clone());
        }
        i += 1;
    }
    ParsedRpcArgs {
        cli_flags,
        model,
        effort: None,
    }
}

fn parse_agy_acp_args(args: &[String]) -> ParsedRpcArgs {
    const VALUE_FLAGS: &[&str] = &[
        "--add-dir",
        "--agent",
        "--app-data-dir",
        "--app_data_dir",
        "--cli_dir_name",
        "--cli_log_file",
        "--cloud_code_endpoint",
        "--gemini-dir",
        "--gemini_dir",
        "--ide-mcp-port",
        "--ide_mcp_port",
        "--log-file",
        "--override_user_agent_name",
    ];
    const BOOL_FLAGS: &[&str] = &[
        "--dangerously-skip-permissions",
        "--disable-telemetry",
        "--disable_telemetry",
        "--include-default-customizations",
        "--process-per-session",
        "--sandbox",
    ];

    let mut cli_flags = Vec::new();
    let mut model = None;
    let mut effort = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(val) = arg.strip_prefix("--model=") {
            model = Some(val.to_string());
        } else if arg == "--model" {
            if let Some(val) = args.get(i + 1) {
                model = Some(val.clone());
                i += 1;
            }
        } else if let Some(val) = arg.strip_prefix("--effort=") {
            effort = val.parse().ok();
        } else if arg == "--effort" {
            if let Some(val) = args.get(i + 1) {
                effort = val.parse().ok();
                i += 1;
            }
        } else if VALUE_FLAGS.contains(&arg) {
            cli_flags.push(args[i].clone());
            if let Some(val) = args.get(i + 1) {
                cli_flags.push(val.clone());
                i += 1;
            }
        } else if BOOL_FLAGS.contains(&arg)
            || VALUE_FLAGS
                .iter()
                .any(|f| arg.starts_with(&format!("{f}=")))
            || BOOL_FLAGS.iter().any(|f| arg.starts_with(&format!("{f}=")))
        {
            cli_flags.push(args[i].clone());
        } else if matches!(
            arg,
            "--mode"
                | "--project"
                | "--settings"
                | "--input-format"
                | "--output-format"
                | "--json-schema"
                | "--print-timeout"
                | "--conversation"
                | "--resume"
                | "-r"
        ) {
            // Skip value of CLI-only flag not supported by `agy acp`.
            i += 1;
        }
        i += 1;
    }
    ParsedRpcArgs {
        cli_flags,
        model,
        effort,
    }
}

async fn run_codex_rpc_turn(
    pool: &RpcPool,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
) -> Result<(), RpcAttemptError> {
    let key = WorkerKey {
        identity_id: ctx.identity_id.to_string(),
        protocol: RpcProtocol::CodexAppServer,
        cwd: ctx.target.cwd.clone(),
        model: ctx.target.model.clone(),
        effort: ctx.target.effort,
        permission_level: ctx.target.permission_level,
        args: ctx.target.args.clone(),
    };

    let extra_args = ctx
        .target
        .args
        .as_deref()
        .map(split_shell_words)
        .unwrap_or_default();
    let mut parsed_args = parse_codex_app_server_args(&extra_args);
    let effective_model = parsed_args
        .model
        .as_deref()
        .or(ctx.target.model.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(eff) = ctx.target.effort {
        let already_set = parsed_args
            .cli_flags
            .iter()
            .any(|f| f.contains("model_reasoning_effort="));
        if !already_set {
            parsed_args.cli_flags.push("-c".into());
            parsed_args.cli_flags.push(format!(
                "model_reasoning_effort={}",
                super::codex_effort_value(eff)
            ));
        }
    }

    let worker = get_or_spawn_worker(pool, key.clone(), async {
        let mut cmd = Command::new(resolve_program("codex"));
        cmd.arg("app-server");
        cmd.args(&parsed_args.cli_flags);
        apply_common_env(
            &mut cmd,
            ctx.target,
            ctx.handle,
            ctx.item,
            ctx.thread_id,
            existing_session,
        );

        info!(
            handle = %ctx.handle,
            cwd = ?ctx.target.cwd,
            "Starting warm `codex app-server` RPC process"
        );
        let rpc = JsonRpcClient::spawn(cmd)?;
        rpc.call(
            "initialize",
            json!({
                "clientInfo": {
                    "name": "relaypod",
                    "title": "RelayPod",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "capabilities": {
                    "experimentalApi": true,
                },
            }),
        )
        .await
        .map_err(|err| format!("codex app-server initialize failed: {err}"))?;
        let _ = rpc.notify("initialized", None);
        Ok(WarmRpcWorker::new(rpc))
    })
    .await?;

    let result = drive_codex_turn(
        &worker,
        ctx,
        existing_session,
        effective_model,
        ctx.target.permission_level,
    )
    .await;
    if result.is_err() && !worker.rpc.is_alive() {
        evict_worker(pool, &key).await;
    }
    result.map_err(RpcAttemptError::Runtime)
}

const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(80);
const PROGRESS_MAX_THINKING_BYTES: usize = 2400;
const PROGRESS_MAX_TEXT_BYTES: usize = 4096;
const PROGRESS_MAX_TOOLS: usize = 12;

fn append_tail_bounded(buf: &mut String, chunk: &str, max_bytes: usize) {
    buf.push_str(chunk);
    if buf.len() > max_bytes {
        let mut cut = buf.len() - max_bytes;
        while !buf.is_char_boundary(cut) {
            cut += 1;
        }
        buf.drain(..cut);
    }
}

/// Throttled live-progress accumulator for streaming adapters.
struct ProgressEmitter {
    step: Option<String>,
    thinking_tail: String,
    text_tail: String,
    tools: Vec<ActivityToolStep>,
    last_emit: Option<Instant>,
}

impl ProgressEmitter {
    fn new() -> Self {
        Self {
            step: None,
            thinking_tail: String::new(),
            text_tail: String::new(),
            tools: Vec::new(),
            last_emit: None,
        }
    }

    fn set_step(&mut self, ctx: &DispatchContext<'_>, step: impl Into<String>) {
        let step = step.into();
        if self.step.as_deref() == Some(step.as_str()) {
            return;
        }
        self.step = Some(step);
        self.emit(ctx, true);
    }

    fn push_thinking(&mut self, ctx: &DispatchContext<'_>, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        if self.step.is_none() {
            self.step = Some("Thinking...".to_string());
        }
        append_tail_bounded(&mut self.thinking_tail, chunk, PROGRESS_MAX_THINKING_BYTES);
        self.emit(ctx, false);
    }

    fn push_text(&mut self, ctx: &DispatchContext<'_>, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        append_tail_bounded(&mut self.text_tail, chunk, PROGRESS_MAX_TEXT_BYTES);
        self.emit(ctx, false);
    }

    fn start_tool(&mut self, ctx: &DispatchContext<'_>, title: impl Into<String>) {
        let title = title.into().trim().to_string();
        if title.is_empty() {
            return;
        }
        self.step = Some(title.clone());
        if let Some(last) = self.tools.last_mut() {
            if last.title == title && last.status == ActivityToolStatus::Running {
                self.emit(ctx, true);
                return;
            }
        }
        self.tools.push(ActivityToolStep {
            title,
            status: ActivityToolStatus::Running,
        });
        if self.tools.len() > PROGRESS_MAX_TOOLS {
            let excess = self.tools.len() - PROGRESS_MAX_TOOLS;
            self.tools.drain(..excess);
        }
        self.emit(ctx, true);
    }

    fn update_tool(
        &mut self,
        ctx: &DispatchContext<'_>,
        title: impl Into<String>,
        status: ActivityToolStatus,
    ) {
        let title = title.into().trim().to_string();
        if title.is_empty() {
            return;
        }
        if status == ActivityToolStatus::Running {
            self.step = Some(title.clone());
        }
        if let Some(existing) = self
            .tools
            .iter_mut()
            .rev()
            .find(|t| t.title == title)
        {
            existing.status = status;
        } else {
            self.tools.push(ActivityToolStep { title, status });
            if self.tools.len() > PROGRESS_MAX_TOOLS {
                let excess = self.tools.len() - PROGRESS_MAX_TOOLS;
                self.tools.drain(..excess);
            }
        }
        self.emit(ctx, true);
    }

    fn finish_active_tools(&mut self) {
        for tool in &mut self.tools {
            if tool.status == ActivityToolStatus::Running {
                tool.status = ActivityToolStatus::Completed;
            }
        }
    }

    fn emit(&mut self, ctx: &DispatchContext<'_>, force: bool) {
        let now = Instant::now();
        if !force
            && self
                .last_emit
                .is_some_and(|prev| now.duration_since(prev) < PROGRESS_EMIT_INTERVAL)
        {
            return;
        }
        let progress = self.build_progress();
        if !progress.is_empty() {
            let detail = self.format_detail();
            self.last_emit = Some(now);
            (ctx.on_activity)(ActivityUpdate::working_with_progress(detail, progress));
        }
    }

    fn build_progress(&self) -> ActivityProgress {
        let step = self
            .step
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let thinking = {
            let trimmed = self.thinking_tail.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };
        let text = {
            let trimmed = self.text_tail.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };
        ActivityProgress {
            step,
            thinking,
            text,
            tools: self.tools.clone(),
        }
    }

    fn format_detail(&self) -> Option<String> {
        let step = self
            .step
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let text = self.text_tail.trim();
        match (step, text.is_empty()) {
            (Some(s), true) => Some(format!("Step: {s}")),
            (Some(s), false) => Some(format!("Step: {s}\n\n{text}")),
            (None, false) => Some(text.to_string()),
            (None, true) => None,
        }
    }
}

async fn drive_codex_turn(
    worker: &WarmRpcWorker,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
    model: Option<&str>,
    permission_level: Option<PermissionLevel>,
) -> Result<(), String> {
    let cwd = resolved_cwd(ctx);
    let mut is_resume = existing_session.is_some();

    let thread_id = if let Some(sid) = existing_session {
        if worker.is_session_loaded(sid).await {
            sid.to_string()
        } else {
            match worker
                .rpc
                .call("thread/resume", json!({ "threadId": sid, "cwd": cwd }))
                .await
            {
                Ok(val) => {
                    let resumed = extract_codex_thread_id(&val).unwrap_or_else(|| sid.to_string());
                    worker.mark_session_loaded(resumed.clone()).await;
                    resumed
                }
                Err(err) => {
                    warn!(
                        handle = %ctx.handle,
                        session_id = %sid,
                        error = %err,
                        "codex thread/resume failed; starting fresh thread"
                    );
                    is_resume = false;
                    start_codex_thread(worker, ctx, &cwd, model, permission_level).await?
                }
            }
        }
    } else {
        start_codex_thread(worker, ctx, &cwd, model, permission_level).await?
    };

    let prompt = build_agent_prompt_with_context(ctx, is_resume).await;
    worker.rpc.drain_stale_incoming().await;

    info!(
        handle = %ctx.handle,
        thread_id = %ctx.thread_id,
        codex_thread_id = %thread_id,
        resuming = is_resume,
        "Starting Codex app-server turn"
    );

    worker
        .rpc
        .call(
            "turn/start",
            json!({
                "threadId": thread_id,
                "input": [{ "type": "text", "text": prompt }],
            }),
        )
        .await
        .map_err(|err| format!("codex turn/start failed: {err}"))?;

    let mut progress = ProgressEmitter::new();
    while let Some(msg) = worker.rpc.recv_incoming().await {
        match msg {
            IncomingRpc::Request { id, method, params } => {
                if is_codex_approval_method(&method) {
                    let decision = if is_relaypod_mcp_approval(&params) {
                        info!(
                            handle = %ctx.handle,
                            method = %method,
                            "Auto-approved RelayPod MCP permission request"
                        );
                        ApprovalDecision::ApproveForSession
                    } else {
                        let (summary, detail) = format_codex_approval(&method, &params);
                        request_human_approval(ctx, summary, detail).await
                    };
                    let decision_str = match decision {
                        ApprovalDecision::Approve => "accept",
                        ApprovalDecision::ApproveForSession => "acceptForSession",
                        ApprovalDecision::Deny => "decline",
                    };
                    worker
                        .rpc
                        .respond(id, json!({ "decision": decision_str }))?;
                } else {
                    debug!(method = %method, "unsupported codex server request");
                    let _ = worker.rpc.respond_error(
                        id,
                        -32601,
                        &format!("unsupported client method: {method}"),
                    );
                }
            }
            IncomingRpc::Notification { method, params } => {
                let notif_thread = params
                    .get("threadId")
                    .or_else(|| params.get("thread_id"))
                    .and_then(Value::as_str);
                if let Some(nt) = notif_thread {
                    if nt != thread_id {
                        continue;
                    }
                }

                match method.as_str() {
                    "turn/completed" => {
                        let status = params
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("completed");
                        if status == "failed" {
                            let err_msg = params
                                .get("error")
                                .map(|e| e.to_string())
                                .unwrap_or_else(|| "codex turn failed".to_string());
                            return Err(err_msg);
                        }
                        return Ok(());
                    }
                    "turn/failed" => {
                        let err_msg = params
                            .get("error")
                            .map(|e| e.to_string())
                            .unwrap_or_else(|| "codex turn failed".to_string());
                        return Err(err_msg);
                    }
                    "turn/cancelled" => {
                        return Err("codex turn cancelled".to_string());
                    }
                    "item/started" => {
                        handle_codex_item_started(&params, &mut progress, ctx);
                    }
                    "item/completed" => {
                        handle_codex_item_completed(&params, &mut progress, ctx);
                    }
                    other if other.ends_with("Delta") || other.ends_with("/delta") => {
                        if let Some(delta) = params
                            .get("delta")
                            .or_else(|| params.get("text"))
                            .and_then(Value::as_str)
                        {
                            let lower = other.to_ascii_lowercase();
                            if lower.contains("reasoning") || lower.contains("thought") {
                                progress.push_thinking(ctx, delta);
                            } else if lower.contains("commandexecution")
                                || lower.contains("command_execution")
                                || lower.contains("output")
                            {
                                // Avoid flooding assistant response text with raw command stdout.
                            } else {
                                progress.push_text(ctx, delta);
                            }
                        }
                    }
                    _ => {
                        debug!(method = %method, "codex notification");
                    }
                }
            }
        }
    }

    warn!(target: "relaypod_diagnostics", handle = %ctx.handle, "codex app-server exited before turn completed");
    Err("codex app-server exited before turn completed".to_string())
}

async fn start_codex_thread(
    worker: &WarmRpcWorker,
    ctx: &DispatchContext<'_>,
    cwd: &str,
    model: Option<&str>,
    permission_level: Option<PermissionLevel>,
) -> Result<String, String> {
    let mut params = json!({ "cwd": cwd });
    if let Some(m) = model {
        params["model"] = json!(m);
    }
    if let Some(perm) = permission_level {
        let (approval_policy, sandbox) = match perm {
            PermissionLevel::Ask => ("on-request", "workspace-write"),
            PermissionLevel::AutoEdit => ("on-failure", "workspace-write"),
            PermissionLevel::FullAuto => ("never", "danger-full-access"),
        };
        params["approvalPolicy"] = json!(approval_policy);
        params["sandbox"] = json!(sandbox);
    }
    let val = worker
        .rpc
        .call("thread/start", params)
        .await
        .map_err(|err| format!("codex thread/start failed: {err}"))?;
    let tid = extract_codex_thread_id(&val)
        .ok_or_else(|| format!("codex thread/start returned no thread id: {val}"))?;
    if is_safe_session_id(&tid) {
        ctx.sessions
            .set(ctx.identity_id, ctx.thread_id, tid.clone());
    }
    worker.mark_session_loaded(tid.clone()).await;
    Ok(tid)
}

fn extract_codex_thread_id(val: &Value) -> Option<String> {
    val.pointer("/thread/id")
        .or_else(|| val.get("threadId"))
        .or_else(|| val.get("thread_id"))
        .and_then(Value::as_str)
        .filter(|s| is_safe_session_id(s))
        .map(ToString::to_string)
}

fn handle_codex_item_started(
    params: &Value,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let item = params.get("item").unwrap_or(params);
    let Some(kind) = item.get("type").and_then(Value::as_str) else {
        return;
    };
    match kind {
        "reasoning" => progress.set_step(ctx, "Thinking..."),
        "agentMessage" | "agent_message" => {
            progress.finish_active_tools();
            progress.set_step(ctx, "Writing response...");
        }
        _ => {
            if let Some(step) = format_codex_item_step(params) {
                progress.start_tool(ctx, step);
            }
        }
    }
}

fn handle_codex_item_completed(
    params: &Value,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let item = params.get("item").unwrap_or(params);
    let Some(kind) = item.get("type").and_then(Value::as_str) else {
        return;
    };
    if matches!(
        kind,
        "commandExecution" | "command_execution" | "fileChange" | "file_change" | "mcpToolCall" | "mcp_tool_call"
    ) {
        let status = match item.get("status").and_then(Value::as_str) {
            Some("failed" | "error") => ActivityToolStatus::Failed,
            _ => ActivityToolStatus::Completed,
        };
        if let Some(step) = format_codex_item_step(params) {
            progress.update_tool(ctx, step, status);
        }
    }
}

fn format_codex_item_step(params: &Value) -> Option<String> {
    let item = params.get("item").unwrap_or(params);
    let kind = item.get("type").and_then(Value::as_str)?;
    match kind {
        "commandExecution" | "command_execution" => {
            let cmd = item
                .get("command")
                .and_then(|c| match c {
                    Value::String(s) => Some(s.clone()),
                    Value::Array(arr) => Some(
                        arr.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                    _ => None,
                })
                .filter(|s| !s.is_empty());
            Some(match cmd {
                Some(c) => format!("Running: {c}"),
                None => "Running command".to_string(),
            })
        }
        "fileChange" | "file_change" => Some("Editing files".to_string()),
        "mcpToolCall" | "mcp_tool_call" => {
            let tool = item
                .get("tool")
                .or_else(|| item.get("toolName"))
                .and_then(Value::as_str)
                .unwrap_or("MCP tool");
            Some(format!("Calling {tool}"))
        }
        "reasoning" => Some("Thinking...".to_string()),
        "agentMessage" | "agent_message" => Some("Writing response...".to_string()),
        _ => None,
    }
}

fn is_codex_approval_method(method: &str) -> bool {
    method.ends_with("/requestApproval") || method.contains("Approval")
}

/// Returns `true` when an ACP or Codex permission request targets the `relaypod` MCP server.
fn is_relaypod_mcp_approval(params: &Value) -> bool {
    const SERVER_POINTERS: &[&str] = &[
        "/toolCall/rawInput/ServerName",
        "/toolCall/rawInput/serverName",
        "/toolCall/rawInput/server_name",
        "/toolCall/rawInput/server",
        "/ServerName",
        "/serverName",
        "/server_name",
        "/server",
        "/mcp/server",
    ];
    SERVER_POINTERS.iter().any(|ptr| {
        params
            .pointer(ptr)
            .and_then(Value::as_str)
            .is_some_and(|name| name.eq_ignore_ascii_case("relaypod"))
    })
}

fn format_codex_approval(method: &str, params: &Value) -> (String, String) {
    let command_text = params.get("command").and_then(|c| match c {
        Value::String(s) => Some(s.clone()),
        Value::Array(items) => {
            let parts: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            (!parts.is_empty()).then(|| parts.join(" "))
        }
        _ => None,
    });

    if let Some(cmd) = command_text {
        let cwd = params.get("cwd").and_then(Value::as_str);
        let summary = format!("Run command: {cmd}");
        let detail = match cwd {
            Some(dir) => format!("Command: {cmd}\nDirectory: {dir}"),
            None => format!("Command: {cmd}"),
        };
        return (summary, detail);
    }

    if method.contains("fileChange") {
        let summary = "Approve file changes".to_string();
        let detail = serde_json::to_string_pretty(params).unwrap_or_else(|_| params.to_string());
        return (summary, detail);
    }

    let summary = format!("Approve {method}");
    let detail = serde_json::to_string_pretty(params).unwrap_or_else(|_| params.to_string());
    (summary, detail)
}

async fn run_agy_acp_turn(
    pool: &RpcPool,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
) -> Result<(), RpcAttemptError> {
    let key = WorkerKey {
        identity_id: ctx.identity_id.to_string(),
        protocol: RpcProtocol::AgyAcp,
        cwd: ctx.target.cwd.clone(),
        model: ctx.target.model.clone(),
        effort: ctx.target.effort,
        permission_level: ctx.target.permission_level,
        args: ctx.target.args.clone(),
    };

    let extra_args = ctx
        .target
        .args
        .as_deref()
        .map(split_shell_words)
        .unwrap_or_default();
    let mut parsed_args = parse_agy_acp_args(&extra_args);
    let effective_model = parsed_args
        .model
        .as_deref()
        .or(ctx.target.model.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let effective_effort = parsed_args.effort.or(ctx.target.effort);
    if ctx.target.permission_level == Some(PermissionLevel::FullAuto)
        && !parsed_args
            .cli_flags
            .iter()
            .any(|f| f == "--dangerously-skip-permissions")
    {
        parsed_args
            .cli_flags
            .push("--dangerously-skip-permissions".into());
    }

    let worker = get_or_spawn_worker(pool, key.clone(), async {
        let mut cmd = Command::new(resolve_program("agy"));
        cmd.arg("acp").arg("--stdio");
        cmd.args(&parsed_args.cli_flags);
        apply_common_env(
            &mut cmd,
            ctx.target,
            ctx.handle,
            ctx.item,
            ctx.thread_id,
            existing_session,
        );

        info!(
            handle = %ctx.handle,
            cwd = ?ctx.target.cwd,
            "Starting warm `agy acp --stdio` RPC process"
        );
        let rpc = JsonRpcClient::spawn(cmd)?;
        rpc.call(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientInfo": {
                    "name": "relaypod",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "clientCapabilities": {},
            }),
        )
        .await
        .map_err(|err| format!("agy acp initialize failed: {err}"))?;
        Ok(WarmRpcWorker::new(rpc))
    })
    .await?;

    let result = drive_agy_acp_turn(
        &worker,
        ctx,
        existing_session,
        effective_model,
        effective_effort,
        ctx.target.permission_level,
    )
    .await;
    if result.is_err() && !worker.rpc.is_alive() {
        evict_worker(pool, &key).await;
    }
    result.map_err(RpcAttemptError::Runtime)
}

async fn drive_agy_acp_turn(
    worker: &WarmRpcWorker,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
    model: Option<&str>,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
) -> Result<(), String> {
    let cwd = resolved_cwd(ctx);
    let mut is_resume = existing_session.is_some();

    let session_id = if let Some(sid) = existing_session {
        if worker.is_session_loaded(sid).await {
            sid.to_string()
        } else {
            match worker
                .rpc
                .call(
                    "session/load",
                    json!({
                        "sessionId": sid,
                        "cwd": cwd,
                        "mcpServers": [],
                    }),
                )
                .await
            {
                Ok(_) => {
                    worker.mark_session_loaded(sid.to_string()).await;
                    sid.to_string()
                }
                Err(err) => {
                    warn!(
                        handle = %ctx.handle,
                        session_id = %sid,
                        error = %err,
                        "agy acp session/load failed; starting fresh session"
                    );
                    is_resume = false;
                    start_agy_acp_session(worker, ctx, &cwd, model, effort, permission_level)
                        .await?
                }
            }
        }
    } else {
        start_agy_acp_session(worker, ctx, &cwd, model, effort, permission_level).await?
    };

    let prompt = build_agent_prompt_with_context(ctx, is_resume).await;
    worker.rpc.drain_stale_incoming().await;

    info!(
        handle = %ctx.handle,
        thread_id = %ctx.thread_id,
        acp_session_id = %session_id,
        resuming = is_resume,
        "Starting Agy ACP prompt turn"
    );

    let prompt_fut = worker.rpc.call(
        "session/prompt",
        json!({
            "sessionId": session_id,
            "prompt": [{ "type": "text", "text": prompt }],
        }),
    );
    tokio::pin!(prompt_fut);

    let mut assistant_text = String::new();
    let mut progress = ProgressEmitter::new();
    loop {
        tokio::select! {
            biased;
            res = &mut prompt_fut => {
                return match res {
                    Ok(val) => {
                        let stop_reason = val
                            .get("stopReason")
                            .or_else(|| val.get("stop_reason"))
                            .and_then(Value::as_str)
                            .unwrap_or("unknown");
                        let preview: String = assistant_text.trim().chars().take(240).collect();
                        info!(
                            handle = %ctx.handle,
                            acp_session_id = %session_id,
                            stop_reason = %stop_reason,
                            assistant_preview = %preview,
                            "Agy ACP prompt turn finished"
                        );
                        Ok(())
                    }
                    Err(err) => Err(format!("agy acp session/prompt failed: {err}")),
                };
            }
            incoming = worker.rpc.recv_incoming() => {
                let Some(msg) = incoming else {
                    return prompt_fut
                        .await
                        .map(|_| ())
                        .map_err(|_| {
                            warn!(target: "relaypod_diagnostics", handle = %ctx.handle, "agy acp process exited before prompt completed");
                            "agy acp process exited before prompt completed".to_string()
                        });
                };
                match msg {
                    IncomingRpc::Request { id, method, params } => {
                        if method == "session/request_permission" {
                            let (summary, detail) = format_acp_permission(&params);
                            let decision = if is_relaypod_mcp_approval(&params)
                                || permission_level == Some(PermissionLevel::FullAuto)
                            {
                                info!(
                                    handle = %ctx.handle,
                                    summary = %summary,
                                    "Auto-approved Agy ACP permission request"
                                );
                                ApprovalDecision::ApproveForSession
                            } else {
                                request_human_approval(ctx, summary.clone(), detail).await
                            };
                            let reply = build_acp_permission_reply(&params, decision);
                            let options = params.get("options").unwrap_or(&Value::Null);
                            info!(
                                handle = %ctx.handle,
                                summary = %summary,
                                decision = ?decision,
                                options = %options,
                                reply = %reply,
                                "Replying to Agy ACP permission request"
                            );
                            worker.rpc.respond(id, reply)?;
                        } else {
                            debug!(method = %method, "unsupported acp client request");
                            let _ = worker.rpc.respond_error(
                                id,
                                -32601,
                                &format!("unsupported client method: {method}"),
                            );
                        }
                    }
                    IncomingRpc::Notification { method, params } => {
                        if method == "session/update" {
                            if let Some(update) = params.get("update") {
                                let kind = update
                                    .get("sessionUpdate")
                                    .or_else(|| update.get("session_update"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("");
                                match kind {
                                    "agent_message_chunk" => {
                                        if let Some(text) = update
                                            .pointer("/content/text")
                                            .and_then(Value::as_str)
                                        {
                                            progress.finish_active_tools();
                                            assistant_text.push_str(text);
                                            progress.push_text(ctx, text);
                                        }
                                    }
                                    "agent_thought_chunk" => {
                                        if let Some(text) = update
                                            .pointer("/content/text")
                                            .and_then(Value::as_str)
                                        {
                                            progress.push_thinking(ctx, text);
                                        } else {
                                            progress.set_step(ctx, "Thinking...");
                                        }
                                    }
                                    "tool_call" | "tool_call_update" => {
                                        let title = update
                                            .get("title")
                                            .and_then(Value::as_str)
                                            .unwrap_or("");
                                        let status = update
                                            .get("status")
                                            .and_then(Value::as_str)
                                            .unwrap_or("");
                                        info!(
                                            handle = %ctx.handle,
                                            kind = %kind,
                                            title = %title,
                                            status = %status,
                                            "Agy ACP tool update"
                                        );
                                        if !title.is_empty() {
                                            let tool_status = match status.to_ascii_lowercase().as_str() {
                                                "completed" | "done" | "succeeded" | "success" => {
                                                    ActivityToolStatus::Completed
                                                }
                                                "failed" | "error" | "cancelled" | "canceled" => {
                                                    ActivityToolStatus::Failed
                                                }
                                                _ => ActivityToolStatus::Running,
                                            };
                                            progress.update_tool(ctx, title, tool_status);
                                        }
                                    }
                                    _ => {
                                        debug!(method = %method, update = %update, "agy acp notification");
                                    }
                                }
                            }
                        } else {
                            debug!(method = %method, params = %params, "agy acp notification");
                        }
                    }
                }
            }
        }
    }
}

async fn start_agy_acp_session(
    worker: &WarmRpcWorker,
    ctx: &DispatchContext<'_>,
    cwd: &str,
    model: Option<&str>,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
) -> Result<String, String> {
    let val = worker
        .rpc
        .call(
            "session/new",
            json!({
                "cwd": cwd,
                "mcpServers": [],
            }),
        )
        .await
        .map_err(|err| format!("agy acp session/new failed: {err}"))?;
    let sid = val
        .get("sessionId")
        .or_else(|| val.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| is_safe_session_id(s))
        .map(ToString::to_string)
        .ok_or_else(|| format!("agy acp session/new returned no sessionId: {val}"))?;
    if let Some(model_id) = model {
        if let Err(err) = worker
            .rpc
            .call(
                "session/set_model",
                json!({
                    "sessionId": sid,
                    "modelId": model_id,
                }),
            )
            .await
        {
            warn!(
                handle = %ctx.handle,
                model = %model_id,
                error = %err,
                "agy acp session/set_model failed; continuing with default model"
            );
        }
    }
    if let Some(eff) = effort {
        if let Err(err) = worker
            .rpc
            .call(
                "session/set_config_option",
                json!({
                    "sessionId": sid,
                    "configId": "thought_level",
                    "value": eff.as_str(),
                }),
            )
            .await
        {
            warn!(
                handle = %ctx.handle,
                effort = %eff,
                error = %err,
                "agy acp session/set_config_option (thought_level) failed; continuing with default effort"
            );
        }
    }
    if permission_level == Some(PermissionLevel::AutoEdit) {
        if let Err(err) = worker
            .rpc
            .call(
                "session/set_mode",
                json!({
                    "sessionId": sid,
                    "modeId": "auto_edit",
                }),
            )
            .await
        {
            warn!(
                handle = %ctx.handle,
                error = %err,
                "agy acp session/set_mode (auto_edit) failed; continuing with default mode"
            );
        }
    }
    ctx.sessions
        .set(ctx.identity_id, ctx.thread_id, sid.clone());
    worker.mark_session_loaded(sid.clone()).await;
    Ok(sid)
}

fn format_acp_permission(params: &Value) -> (String, String) {
    let tool = params.get("toolCall");
    let title = tool
        .and_then(|t| t.get("title"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let kind = tool
        .and_then(|t| t.get("kind"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());

    let summary = match (title, kind) {
        (Some(t), _) => t.to_string(),
        (None, Some(k)) => format!("Approve {k}"),
        (None, None) => "Permission requested".to_string(),
    };

    let detail = if let Some(raw_input) = tool.and_then(|t| t.get("rawInput")) {
        let formatted =
            serde_json::to_string_pretty(raw_input).unwrap_or_else(|_| raw_input.to_string());
        format!("{summary}\n\n{formatted}")
    } else {
        serde_json::to_string_pretty(params).unwrap_or_else(|_| params.to_string())
    };

    (summary, detail)
}

fn build_acp_permission_reply(params: &Value, decision: ApprovalDecision) -> Value {
    let options = params.get("options").and_then(Value::as_array);
    let pick_option = |preferred_kind: &str, prefix: &str| -> Option<String> {
        let opts = options?;
        opts.iter()
            .find(|o| o.get("kind").and_then(Value::as_str) == Some(preferred_kind))
            .or_else(|| {
                opts.iter().find(|o| {
                    o.get("kind")
                        .and_then(Value::as_str)
                        .is_some_and(|k| k.starts_with(prefix))
                })
            })
            .and_then(|o| {
                o.get("optionId")
                    .or_else(|| o.get("option_id"))
                    .and_then(Value::as_str)
            })
            .map(ToString::to_string)
    };

    match decision {
        ApprovalDecision::Approve => {
            let option_id =
                pick_option("allow_once", "allow").unwrap_or_else(|| "allow_once".to_string());
            json!({
                "outcome": {
                    "outcome": "selected",
                    "optionId": option_id,
                }
            })
        }
        ApprovalDecision::ApproveForSession => {
            let option_id =
                pick_option("allow_always", "allow").unwrap_or_else(|| "allow_always".to_string());
            json!({
                "outcome": {
                    "outcome": "selected",
                    "optionId": option_id,
                }
            })
        }
        ApprovalDecision::Deny => {
            if let Some(option_id) = pick_option("reject_once", "reject") {
                json!({
                    "outcome": {
                        "outcome": "selected",
                        "optionId": option_id,
                    }
                })
            } else {
                json!({
                    "outcome": {
                        "outcome": "cancelled",
                    }
                })
            }
        }
    }
}

async fn get_or_spawn_claude_worker(
    pool: &ClaudePool,
    key: ClaudeWorkerKey,
    spawn_worker: impl Future<Output = Result<WarmClaudeWorker, String>>,
) -> Result<Arc<WarmClaudeWorker>, RpcAttemptError> {
    {
        let mut guard = pool.lock().await;
        if let Some(existing) = guard.get(&key) {
            if existing.stream.is_alive() {
                existing.touch().await;
                return Ok(Arc::clone(existing));
            }
            guard.remove(&key);
        }
    }

    let worker = Arc::new(spawn_worker.await.map_err(RpcAttemptError::Startup)?);
    let evicted = {
        let mut guard = pool.lock().await;
        let same_identity_keys: Vec<ClaudeWorkerKey> = guard
            .keys()
            .filter(|k| k.identity_id == key.identity_id && **k != key)
            .cloned()
            .collect();
        let mut to_evict = Vec::new();
        if same_identity_keys.len() >= MAX_WARM_CLAUDE_PER_IDENTITY {
            let mut oldest: Option<(ClaudeWorkerKey, Instant)> = None;
            for candidate in same_identity_keys {
                if let Some(w) = guard.get(&candidate) {
                    let ts = *w.last_used.lock().await;
                    if oldest.as_ref().is_none_or(|(_, old_ts)| ts < *old_ts) {
                        oldest = Some((candidate, ts));
                    }
                }
            }
            if let Some((old_key, _)) = oldest {
                if let Some(old_worker) = guard.remove(&old_key) {
                    to_evict.push(old_worker);
                }
            }
        }
        guard.insert(key, Arc::clone(&worker));
        to_evict
    };
    for old_worker in evicted {
        old_worker.stream.shutdown().await;
    }
    Ok(worker)
}

async fn evict_claude_worker(pool: &ClaudePool, key: &ClaudeWorkerKey) {
    let removed = {
        let mut guard = pool.lock().await;
        guard.remove(key)
    };
    if let Some(worker) = removed {
        worker.stream.shutdown().await;
    }
}

fn has_cli_flag(args: &[String], flag: &str) -> bool {
    let prefix = format!("{flag}=");
    args.iter().any(|a| a == flag || a.starts_with(&prefix))
}

fn is_claude_relaypod_mcp_tool(tool_name: &str) -> bool {
    tool_name
        .trim()
        .to_ascii_lowercase()
        .starts_with("mcp__relaypod__")
}

fn format_claude_approval(tool_name: &str, input: Option<&Value>) -> (String, String) {
    let summary = if let Some(inp) = input {
        if let Some(cmd) = inp.get("command").and_then(Value::as_str) {
            let first_line = cmd.lines().next().unwrap_or(cmd).trim();
            if !first_line.is_empty() {
                format!("Run command: {first_line}")
            } else {
                format!("Use {tool_name}")
            }
        } else if let Some(path) = inp
            .get("file_path")
            .or_else(|| inp.get("path"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            format!("{tool_name}: {path}")
        } else {
            format!("Use {tool_name}")
        }
    } else {
        format!("Use {tool_name}")
    };

    let detail = match input {
        Some(inp) => {
            let pretty = serde_json::to_string_pretty(inp).unwrap_or_else(|_| inp.to_string());
            format!("Tool: {tool_name}\n{pretty}")
        }
        None => format!("Tool: {tool_name}"),
    };
    (summary, detail)
}

fn build_claude_control_response(
    request_id: &str,
    decision: ApprovalDecision,
    input: Option<&Value>,
    permission_suggestions: Option<&Value>,
) -> Value {
    let payload = match decision {
        ApprovalDecision::Approve => {
            let updated_input = input.cloned().unwrap_or_else(|| json!({}));
            json!({
                "behavior": "allow",
                "updatedInput": updated_input,
            })
        }
        ApprovalDecision::ApproveForSession => {
            let updated_input = input.cloned().unwrap_or_else(|| json!({}));
            let mut obj = json!({
                "behavior": "allow",
                "updatedInput": updated_input,
            });
            if let Some(suggestions) = permission_suggestions.filter(|v| {
                v.as_array().is_some_and(|arr| !arr.is_empty())
            }) {
                obj["updatedPermissions"] = suggestions.clone();
            }
            obj
        }
        ApprovalDecision::Deny => {
            json!({
                "behavior": "deny",
                "message": "Denied by user in RelayPod",
            })
        }
    };

    json!({
        "type": "control_response",
        "response": {
            "subtype": "success",
            "request_id": request_id,
            "response": payload,
        }
    })
}

async fn run_claude_stream_turn(
    pool: &ClaudePool,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
) -> Result<(), RpcAttemptError> {
    let key = ClaudeWorkerKey {
        identity_id: ctx.identity_id.to_string(),
        thread_id: ctx.thread_id.to_string(),
        cwd: ctx.target.cwd.clone(),
        model: ctx.target.model.clone(),
        effort: ctx.target.effort,
        permission_level: ctx.target.permission_level,
        args: ctx.target.args.clone(),
    };

    let raw_extra_args = ctx
        .target
        .args
        .as_deref()
        .map(split_shell_words)
        .unwrap_or_default();
    let mut extra_args = super::structured_cli_args(
        Some(&AgentType::Claude),
        ctx.target.model.as_deref(),
        ctx.target.effort,
        ctx.target.permission_level,
        &raw_extra_args,
    );
    extra_args.extend(raw_extra_args);

    let worker = get_or_spawn_claude_worker(pool, key.clone(), async {
        let mut cmd = Command::new(resolve_program("claude"));
        cmd.arg("-p");
        if !has_cli_flag(&extra_args, "--input-format") {
            cmd.arg("--input-format").arg("stream-json");
        }
        if !has_cli_flag(&extra_args, "--output-format") {
            cmd.arg("--output-format").arg("stream-json");
        }
        if !has_cli_flag(&extra_args, "--verbose") {
            cmd.arg("--verbose");
        }
        if !has_cli_flag(&extra_args, "--include-partial-messages") {
            cmd.arg("--include-partial-messages");
        }
        if !has_cli_flag(&extra_args, "--permission-prompt-tool") {
            cmd.arg("--permission-prompt-tool").arg("stdio");
        }
        if let Some(sid) = existing_session {
            if !has_cli_flag(&extra_args, "--resume") && !has_cli_flag(&extra_args, "-r") {
                cmd.arg("--resume").arg(sid);
            }
        }
        cmd.args(&extra_args);
        apply_common_env(
            &mut cmd,
            ctx.target,
            ctx.handle,
            ctx.item,
            ctx.thread_id,
            existing_session,
        );

        info!(
            handle = %ctx.handle,
            thread_id = %ctx.thread_id,
            cwd = ?ctx.target.cwd,
            resuming = existing_session.is_some(),
            "Starting warm `claude` bidirectional stream-json process"
        );
        let stream = ClaudeStreamClient::spawn(cmd)?;
        Ok(WarmClaudeWorker::new(stream))
    })
    .await?;

    let result = drive_claude_stream_turn(
        &worker,
        ctx,
        existing_session,
        ctx.target.permission_level,
    )
    .await;
    if result.is_err() && !worker.stream.is_alive() {
        evict_claude_worker(pool, &key).await;
    }
    result.map_err(RpcAttemptError::Runtime)
}

async fn drive_claude_stream_turn(
    worker: &WarmClaudeWorker,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
    permission_level: Option<PermissionLevel>,
) -> Result<(), String> {
    worker.touch().await;
    worker.stream.drain_stale().await;

    let is_resume = *worker.has_completed_turn.lock().await || existing_session.is_some();
    let prompt = build_agent_prompt_with_context(ctx, is_resume).await;

    info!(
        handle = %ctx.handle,
        thread_id = %ctx.thread_id,
        resuming = is_resume,
        "Starting Claude stream-json turn"
    );

    worker.stream.send(&json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": prompt,
        }
    }))?;

    let mut captured_session = existing_session.map(ToString::to_string);
    let mut progress = ProgressEmitter::new();

    while let Some(val) = worker.stream.recv().await {
        if captured_session.is_none() {
            if let Some(sid) = val
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|s| is_safe_session_id(s))
            {
                info!(
                    handle = %ctx.handle,
                    thread_id = %ctx.thread_id,
                    session_id = %sid,
                    "Captured Claude session ID for thread"
                );
                ctx.sessions
                    .set(ctx.identity_id, ctx.thread_id, sid.to_string());
                captured_session = Some(sid.to_string());
            }
        }

        let msg_type = val.get("type").and_then(Value::as_str).unwrap_or("");
        match msg_type {
            "control_request" => {
                let Some(request_id) = val.get("request_id").and_then(Value::as_str) else {
                    debug!(payload = %val, "ignoring claude control_request without request_id");
                    continue;
                };
                let request_obj = val.get("request").unwrap_or(&val);
                let subtype = request_obj
                    .get("subtype")
                    .and_then(Value::as_str)
                    .unwrap_or("");

                if subtype == "can_use_tool" {
                    let tool_name = request_obj
                        .get("tool_name")
                        .and_then(Value::as_str)
                        .unwrap_or("tool");
                    let input = request_obj.get("input");
                    let permission_suggestions = request_obj.get("permission_suggestions");
                    let (summary, detail) = format_claude_approval(tool_name, input);

                    let decision = if is_claude_relaypod_mcp_tool(tool_name)
                        || permission_level == Some(PermissionLevel::FullAuto)
                        || worker.is_tool_approved_for_session(tool_name).await
                    {
                        info!(
                            handle = %ctx.handle,
                            tool = %tool_name,
                            "Auto-approved Claude tool permission request"
                        );
                        ApprovalDecision::ApproveForSession
                    } else {
                        let d = request_human_approval(ctx, summary.clone(), detail).await;
                        if d == ApprovalDecision::ApproveForSession {
                            worker.mark_tool_approved_for_session(tool_name).await;
                        }
                        d
                    };

                    let reply = build_claude_control_response(
                        request_id,
                        decision,
                        input,
                        permission_suggestions,
                    );
                    info!(
                        handle = %ctx.handle,
                        tool = %tool_name,
                        decision = ?decision,
                        "Replying to Claude permission request"
                    );
                    worker.stream.send(&reply)?;
                } else {
                    debug!(subtype = %subtype, "unsupported claude control_request");
                    let _ = worker.stream.send(&json!({
                        "type": "control_response",
                        "response": {
                            "subtype": "error",
                            "request_id": request_id,
                            "error": format!("unsupported control request: {subtype}"),
                        }
                    }));
                }
            }
            "result" => {
                *worker.has_completed_turn.lock().await = true;
                worker.touch().await;
                let is_error = val
                    .get("is_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if is_error {
                    let err_msg = val
                        .get("result")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                        .or_else(|| val.get("errors").map(ToString::to_string))
                        .unwrap_or_else(|| "claude turn failed".to_string());
                    return Err(err_msg);
                }
                return Ok(());
            }
            _ => {
                handle_claude_stream_json(&val, &mut progress, ctx);
            }
        }
    }

    warn!(target: "relaypod_diagnostics", handle = %ctx.handle, "claude stream-json process exited before turn completed");
    Err("claude stream-json process exited before turn completed".to_string())
}

async fn request_human_approval(
    ctx: &DispatchContext<'_>,
    summary: String,
    detail: String,
) -> ApprovalDecision {
    (ctx.on_activity)(ActivityUpdate::blocked(None, Some(detail.clone())));
    let decision = match ctx.approvals {
        Some(broker) => {
            broker
                .request(
                    ctx.item.channel_id.clone(),
                    Some(ctx.thread_id.to_string()),
                    summary,
                    Some(detail),
                )
                .await
        }
        None => ApprovalDecision::Deny,
    };
    (ctx.on_activity)(ActivityUpdate::working());
    decision
}

async fn run_custom_shell(
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
) -> Result<(), String> {
    let rendered_cmd =
        render_shell_exec_template(&ctx.target.exec, ctx.handle, ctx.item, ctx.thread_id);
    info!(
        handle = %ctx.handle,
        unread_id = %ctx.item.id,
        channel = %ctx.item.channel_name,
        "Executing watcher shell command"
    );

    let mut cmd = Command::new(resolve_program("sh"));
    cmd.arg("-c").arg(&rendered_cmd).kill_on_drop(true);
    apply_common_env(
        &mut cmd,
        ctx.target,
        ctx.handle,
        ctx.item,
        ctx.thread_id,
        existing_session,
    );

    match cmd.status().await {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => {
            warn!(
                target: "relaypod_diagnostics",
                handle = %ctx.handle,
                code = ?status.code(),
                "Watcher command exited non-zero"
            );
            Err(format!("command exited with {:?}", status.code()))
        }
        Err(err) => {
            error!(
                handle = %ctx.handle,
                unread_id = %ctx.item.id,
                error = %err,
                "Failed to spawn watcher command"
            );
            Err(format!("failed to spawn command: {err}"))
        }
    }
}

async fn run_managed_agent_oneshot(
    agent_type: &AgentType,
    ctx: &DispatchContext<'_>,
    existing_session: Option<&str>,
) -> Result<(), String> {
    let is_resume = existing_session.is_some();
    let prompt = build_agent_prompt_with_context(ctx, is_resume).await;
    let raw_extra_args = ctx
        .target
        .args
        .as_deref()
        .map(split_shell_words)
        .unwrap_or_default();
    let mut extra_args = super::structured_cli_args(
        Some(agent_type),
        ctx.target.model.as_deref(),
        ctx.target.effort,
        ctx.target.permission_level,
        &raw_extra_args,
    );
    extra_args.extend(raw_extra_args);

    let mut cmd = match agent_type {
        AgentType::Codex => {
            let mut c = Command::new(resolve_program("codex"));
            c.arg("exec");
            if let Some(sid) = existing_session {
                c.arg("resume").arg(sid);
            }
            c.arg("--json");
            c.args(&extra_args);
            c.arg(&prompt);
            c
        }
        AgentType::Claude => {
            let mut c = Command::new(resolve_program("claude"));
            c.arg("-p");
            let has_output_format = extra_args
                .iter()
                .any(|a| a == "--output-format" || a.starts_with("--output-format="));
            if !has_output_format {
                c.arg("--output-format")
                    .arg("stream-json")
                    .arg("--verbose")
                    .arg("--include-partial-messages");
            }
            if let Some(sid) = existing_session {
                c.arg("--resume").arg(sid);
            }
            c.args(&extra_args);
            c.arg(&prompt);
            c
        }
        AgentType::Other(other) => match other.as_str() {
            "gemini" => {
                let mut c = Command::new(resolve_program(other));
                let has_output_format = extra_args.iter().any(|a| {
                    a == "--output-format"
                        || a.starts_with("--output-format=")
                        || a == "-o"
                });
                if !has_output_format {
                    c.arg("--output-format").arg("stream-json");
                }
                c.args(&extra_args);
                c.arg("-p").arg(&prompt);
                c
            }
            "agy" | "pi" => {
                let mut c = Command::new(resolve_program(other));
                c.args(&extra_args);
                c.arg("-p").arg(&prompt);
                c
            }
            _ => {
                let msg = format!(
                    "exec adapter has no built-in command for `{other}` (set a custom `exec` command instead)"
                );
                error!(
                    handle = %ctx.handle,
                    agent_type = %other,
                    "ExecAdapter does not have a built-in headless command for `{other}` (omit `agent_type` and set `exec:`)"
                );
                return Err(msg);
            }
        },
    };

    apply_common_env(
        &mut cmd,
        ctx.target,
        ctx.handle,
        ctx.item,
        ctx.thread_id,
        existing_session,
    );
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true);

    info!(
        handle = %ctx.handle,
        agent_type = ?agent_type,
        thread_id = %ctx.thread_id,
        unread_id = %ctx.item.id,
        resuming = is_resume,
        session_id = ?existing_session,
        "Launching managed agent via one-shot exec adapter"
    );

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            error!(
                handle = %ctx.handle,
                agent_type = ?agent_type,
                error = %err,
                "Failed to spawn managed agent"
            );
            return Err(format!("failed to spawn {:?}: {err}", agent_type));
        }
    };

    let mut captured_session: Option<String> = None;
    let mut progress = ProgressEmitter::new();
    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if captured_session.is_none() {
                if let Some(sid) = extract_session_id_from_json_line(agent_type, &line) {
                    info!(
                        handle = %ctx.handle,
                        thread_id = %ctx.thread_id,
                        session_id = %sid,
                        "Captured agent session ID for thread"
                    );
                    ctx.sessions
                        .set(ctx.identity_id, ctx.thread_id, sid.clone());
                    captured_session = Some(sid);
                }
            }
            handle_oneshot_stream_line(agent_type, &line, &mut progress, ctx);
            println!("{line}");
        }
    }

    match child.wait().await {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => {
            warn!(
                target: "relaypod_diagnostics",
                handle = %ctx.handle,
                code = ?status.code(),
                "Managed agent exited non-zero"
            );
            Err(format!("{:?} exited with {:?}", agent_type, status.code()))
        }
        Err(err) => {
            error!(
                handle = %ctx.handle,
                agent_type = ?agent_type,
                error = %err,
                "Failed waiting on managed agent"
            );
            Err(format!("failed waiting on {:?}: {err}", agent_type))
        }
    }
}

fn handle_oneshot_stream_line(
    agent_type: &AgentType,
    line: &str,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let trimmed = line.trim();
    if !trimmed.starts_with('{') {
        return;
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return;
    };

    match agent_type {
        AgentType::Claude => handle_claude_stream_json(&val, progress, ctx),
        AgentType::Codex => handle_codex_oneshot_json(&val, progress, ctx),
        AgentType::Other(other) if other == "gemini" => {
            handle_gemini_stream_json(&val, progress, ctx);
        }
        AgentType::Other(_) => {}
    }
}

fn format_claude_tool_label(name: &str, input: Option<&Value>) -> String {
    if let Some(inp) = input {
        if let Some(cmd) = inp.get("command").and_then(Value::as_str) {
            let first_line = cmd.lines().next().unwrap_or(cmd).trim();
            if !first_line.is_empty() {
                return format!("Running: {first_line}");
            }
        }
        if let Some(path) = inp
            .get("file_path")
            .or_else(|| inp.get("path"))
            .and_then(Value::as_str)
        {
            if !path.is_empty() {
                return format!("{name}: {path}");
            }
        }
        if let Some(pattern) = inp.get("pattern").and_then(Value::as_str) {
            if !pattern.is_empty() {
                return format!("{name}: {pattern}");
            }
        }
    }
    format!("Using {name}")
}

fn handle_claude_stream_json(
    val: &Value,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let Some(msg_type) = val.get("type").and_then(Value::as_str) else {
        return;
    };
    match msg_type {
        "stream_event" => {
            let Some(event) = val.get("event") else {
                return;
            };
            let ev_type = event.get("type").and_then(Value::as_str).unwrap_or("");
            match ev_type {
                "content_block_start" => {
                    let block = event.get("content_block");
                    let block_type = block
                        .and_then(|b| b.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    match block_type {
                        "thinking" => progress.set_step(ctx, "Thinking..."),
                        "tool_use" => {
                            let name = block
                                .and_then(|b| b.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or("tool");
                            progress.start_tool(ctx, format_claude_tool_label(name, None));
                        }
                        "text" => {
                            progress.finish_active_tools();
                            progress.set_step(ctx, "Writing response...");
                        }
                        _ => {}
                    }
                }
                "content_block_delta" => {
                    let Some(delta) = event.get("delta") else {
                        return;
                    };
                    let delta_type = delta.get("type").and_then(Value::as_str).unwrap_or("");
                    match delta_type {
                        "thinking_delta" => {
                            if let Some(text) = delta.get("thinking").and_then(Value::as_str) {
                                progress.push_thinking(ctx, text);
                            }
                        }
                        "text_delta" => {
                            if let Some(text) = delta.get("text").and_then(Value::as_str) {
                                progress.push_text(ctx, text);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        "assistant" => {
            if let Some(blocks) = val.pointer("/message/content").and_then(Value::as_array) {
                for block in blocks {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        let name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("tool");
                        let label = format_claude_tool_label(name, block.get("input"));
                        progress.start_tool(ctx, label);
                    }
                }
            }
        }
        "user" => {
            progress.finish_active_tools();
        }
        _ => {}
    }
}

fn handle_codex_oneshot_json(
    val: &Value,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let Some(ev_type) = val.get("type").and_then(Value::as_str) else {
        return;
    };
    match ev_type {
        "item.started" => handle_codex_item_started(val, progress, ctx),
        "item.completed" => {
            handle_codex_item_completed(val, progress, ctx);
            if let Some(item) = val.get("item") {
                match item.get("type").and_then(Value::as_str) {
                    Some("reasoning") => {
                        if let Some(text) = item.get("text").and_then(Value::as_str) {
                            progress.push_thinking(ctx, text);
                        }
                    }
                    Some("agent_message" | "agentMessage") => {
                        if let Some(text) = item.get("text").and_then(Value::as_str) {
                            progress.push_text(ctx, text);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn handle_gemini_stream_json(
    val: &Value,
    progress: &mut ProgressEmitter,
    ctx: &DispatchContext<'_>,
) {
    let Some(ev_type) = val.get("type").and_then(Value::as_str) else {
        return;
    };
    match ev_type {
        "message" => {
            let role = val.get("role").and_then(Value::as_str).unwrap_or("");
            if role == "assistant" || role == "model" {
                if let Some(content) = val.get("content").and_then(Value::as_str) {
                    progress.finish_active_tools();
                    progress.push_text(ctx, content);
                }
            }
        }
        "thought" | "thinking" => {
            if let Some(content) = val
                .get("content")
                .or_else(|| val.get("text"))
                .and_then(Value::as_str)
            {
                progress.push_thinking(ctx, content);
            }
        }
        "tool_use" => {
            let name = val
                .get("tool_name")
                .or_else(|| val.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("tool");
            progress.start_tool(ctx, format!("Using {name}"));
        }
        "tool_result" => {
            progress.finish_active_tools();
        }
        _ => {}
    }
}

pub(crate) fn is_safe_session_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'))
}

pub(crate) fn extract_session_id_from_json_line(
    agent_type: &AgentType,
    line: &str,
) -> Option<String> {
    let val: Value = serde_json::from_str(line.trim()).ok()?;
    let raw = match agent_type {
        AgentType::Codex => val
            .get("thread_id")
            .or_else(|| val.get("session_id"))
            .and_then(|v| v.as_str()),
        AgentType::Claude => val.get("session_id").and_then(|v| v.as_str()),
        AgentType::Other(_) => None,
    }?;
    is_safe_session_id(raw).then(|| raw.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::ApprovalBroker;
    use crate::RelayPodClient;
    use crate::{ResolvedTarget, SessionStore};
    use relaypod_client::RunnerKind;
    use relaypod_core::{ActivityState, UnreadItem, UnreadReason, WsClientMessage};
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::sync::mpsc;

    fn test_target(agent_type: AgentType) -> ResolvedTarget {
        ResolvedTarget {
            label: "test".to_string(),
            runner: RunnerKind::Exec,
            agent_type: Some(agent_type),
            model: None,
            effort: None,
            permission_level: None,
            url: "http://127.0.0.1:1".to_string(),
            token: "rp_test".to_string(),
            exec: String::new(),
            args: None,
            prompt: Some("prompt".to_string()),
            instructions_file: None,
            cwd: Some("/tmp".to_string()),
            global_max_sessions: None,
            max_sessions: None,
            max_consecutive_agent_turns: None,
            auto_ack: false,
            drain_on_start: false,
            cooldown_secs: 0,
            env: BTreeMap::new(),
        }
    }

    fn test_unread() -> UnreadItem {
        UnreadItem {
            id: "u1".to_string(),
            identity_id: "id1".to_string(),
            message_id: "m1".to_string(),
            channel_id: "c1".to_string(),
            channel_name: "general".to_string(),
            parent_id: None,
            author_handle: "martek".to_string(),
            body: "hello".to_string(),
            reason: UnreadReason::Mention,
            acked_at: None,
            created_at: 0,
        }
    }

    #[test]
    fn extracts_codex_and_claude_session_ids() {
        let codex_line =
            r#"{"type":"thread.started","thread_id":"0199a213-81c0-7800-8aa1-bbab2a035a53"}"#;
        assert_eq!(
            extract_session_id_from_json_line(&AgentType::Codex, codex_line).as_deref(),
            Some("0199a213-81c0-7800-8aa1-bbab2a035a53")
        );

        let claude_line = r#"{"type":"result","session_id":"sess_abc123","result":"done"}"#;
        assert_eq!(
            extract_session_id_from_json_line(&AgentType::Claude, claude_line).as_deref(),
            Some("sess_abc123")
        );

        let flag_smuggle = r#"{"type":"result","session_id":"--dangerously-skip-permissions"}"#;
        assert_eq!(
            extract_session_id_from_json_line(&AgentType::Claude, flag_smuggle),
            None
        );
    }

    #[tokio::test]
    async fn codex_app_server_turn_handles_approval_and_persists_thread_id() {
        let (client_in, server_in) = tokio::io::duplex(8192);
        let (server_out, client_out) = tokio::io::duplex(8192);
        let worker = WarmRpcWorker::new(JsonRpcClient::from_io(client_in, client_out, None));

        let server = tokio::spawn(async move {
            let mut reader = BufReader::new(server_in).lines();
            let mut writer = server_out;

            // thread/start
            let start_req: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(start_req["method"], "thread/start");
            let resp = json!({"id": start_req["id"], "result": {"thread": {"id": "thr_codex_1"}}});
            writer
                .write_all(format!("{resp}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // turn/start
            let turn_req: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(turn_req["method"], "turn/start");
            assert_eq!(turn_req["params"]["threadId"], "thr_codex_1");
            let resp = json!({"id": turn_req["id"], "result": {"turnId": "turn_1"}});
            writer
                .write_all(format!("{resp}\n").as_bytes())
                .await
                .unwrap();

            // reverse approval request
            let approval_req = json!({
                "id": 7,
                "method": "item/commandExecution/requestApproval",
                "params": {"threadId": "thr_codex_1", "command": ["cargo", "test"], "cwd": "/tmp"}
            });
            writer
                .write_all(format!("{approval_req}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // client approval reply
            let reply: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(reply["id"], 7);
            assert_eq!(reply["result"]["decision"], "accept");

            // turn/completed notification
            let done = json!({
                "method": "turn/completed",
                "params": {"threadId": "thr_codex_1", "status": "completed"}
            });
            writer
                .write_all(format!("{done}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();
        });

        let (ws_tx, mut ws_rx) = mpsc::unbounded_channel();
        let broker = ApprovalBroker::new(ws_tx);
        let broker_for_human = broker.clone();
        let human = tokio::spawn(async move {
            let msg = ws_rx.recv().await.unwrap();
            match msg {
                WsClientMessage::ApprovalRequested {
                    request_id,
                    summary,
                    ..
                } => {
                    assert!(summary.contains("cargo test"));
                    broker_for_human.resolve(&request_id, ApprovalDecision::Approve);
                }
                other => panic!("unexpected ws msg: {other:?}"),
            }
        });

        let sessions = SessionStore::load_from(
            std::env::temp_dir().join(format!("relaypod-test-codex-{}.json", std::process::id())),
        );
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let target = test_target(AgentType::Codex);
        let item = test_unread();
        let seen_states = Mutex::new(Vec::new());
        let on_activity = |u: ActivityUpdate| {
            seen_states.lock().unwrap().push(u.state);
        };
        let ctx = DispatchContext {
            client: &client,
            target: &target,
            identity_id: "id1",
            handle: "codex",
            item: &item,
            thread_id: "t1",
            sessions: &sessions,
            on_activity: &on_activity,
            approvals: Some(&broker),
        };

        drive_codex_turn(&worker, &ctx, None, None, None)
            .await
            .unwrap();
        server.await.unwrap();
        human.await.unwrap();

        assert_eq!(sessions.get("id1", "t1").as_deref(), Some("thr_codex_1"));
        assert_eq!(
            *seen_states.lock().unwrap(),
            vec![ActivityState::Blocked, ActivityState::Working]
        );
    }

    #[tokio::test]
    async fn agy_acp_turn_handles_permission_deny_and_persists_session_id() {
        let (client_in, server_in) = tokio::io::duplex(8192);
        let (server_out, client_out) = tokio::io::duplex(8192);
        let worker = WarmRpcWorker::new(JsonRpcClient::from_io(client_in, client_out, None));

        let server = tokio::spawn(async move {
            let mut reader = BufReader::new(server_in).lines();
            let mut writer = server_out;

            // session/new
            let new_req: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(new_req["method"], "session/new");
            let resp = json!({"id": new_req["id"], "result": {"sessionId": "sess_agy_42"}});
            writer
                .write_all(format!("{resp}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // session/prompt
            let prompt_req: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(prompt_req["method"], "session/prompt");
            assert_eq!(prompt_req["params"]["sessionId"], "sess_agy_42");

            // streaming notification + reverse permission request
            let update = json!({
                "method": "session/update",
                "params": {"sessionId": "sess_agy_42", "update": {"sessionUpdate": "agent_message_chunk"}}
            });
            let perm = json!({
                "id": 11,
                "method": "session/request_permission",
                "params": {
                    "sessionId": "sess_agy_42",
                    "toolCall": {"title": "Delete temp files", "kind": "execute"},
                    "options": [
                        {"optionId": "allow_once", "kind": "allow_once", "name": "Allow"},
                        {"optionId": "reject_once", "kind": "reject_once", "name": "Reject"}
                    ]
                }
            });
            writer
                .write_all(format!("{update}\n{perm}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // read permission reply
            let reply: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(reply["id"], 11);
            assert_eq!(reply["result"]["outcome"]["outcome"], "selected");
            assert_eq!(reply["result"]["outcome"]["optionId"], "reject_once");

            // finish session/prompt
            let prompt_resp = json!({"id": prompt_req["id"], "result": {"stopReason": "end_turn"}});
            writer
                .write_all(format!("{prompt_resp}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();
        });

        let (ws_tx, mut ws_rx) = mpsc::unbounded_channel();
        let broker = ApprovalBroker::new(ws_tx);
        let broker_for_human = broker.clone();
        let human = tokio::spawn(async move {
            let msg = ws_rx.recv().await.unwrap();
            match msg {
                WsClientMessage::ApprovalRequested {
                    request_id,
                    summary,
                    ..
                } => {
                    assert_eq!(summary, "Delete temp files");
                    broker_for_human.resolve(&request_id, ApprovalDecision::Deny);
                }
                other => panic!("unexpected ws msg: {other:?}"),
            }
        });

        let sessions = SessionStore::load_from(
            std::env::temp_dir().join(format!("relaypod-test-agy-{}.json", std::process::id())),
        );
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let target = test_target(AgentType::Other("agy".to_string()));
        let item = test_unread();
        let on_activity = |_u: ActivityUpdate| {};
        let ctx = DispatchContext {
            client: &client,
            target: &target,
            identity_id: "id1",
            handle: "agy",
            item: &item,
            thread_id: "t1",
            sessions: &sessions,
            on_activity: &on_activity,
            approvals: Some(&broker),
        };

        drive_agy_acp_turn(&worker, &ctx, None, None, None, None)
            .await
            .unwrap();
        server.await.unwrap();
        human.await.unwrap();

        assert_eq!(sessions.get("id1", "t1").as_deref(), Some("sess_agy_42"));
    }

    #[test]
    fn parses_agy_acp_and_codex_app_server_args_safely() {
        let agy_raw = split_shell_words(
            "--model gemini-2.5-pro --effort high --sandbox --add-dir /tmp/extra",
        );
        let agy = parse_agy_acp_args(&agy_raw);
        assert_eq!(agy.model.as_deref(), Some("gemini-2.5-pro"));
        assert_eq!(agy.effort, Some(EffortLevel::High));
        assert_eq!(agy.cli_flags, vec!["--sandbox", "--add-dir", "/tmp/extra"]);

        let codex_raw = split_shell_words(
            "--no-daemon --model gpt-5 -c features.default_mode_request_user_input=false",
        );
        let codex = parse_codex_app_server_args(&codex_raw);
        assert_eq!(codex.model.as_deref(), Some("gpt-5"));
        assert_eq!(
            codex.cli_flags,
            vec!["-c", "features.default_mode_request_user_input=false"]
        );
    }

    #[test]
    fn detects_relaypod_mcp_approvals_only() {
        let agy_relaypod = json!({
            "toolCall": {
                "title": "MCP Tool get_instructions",
                "rawInput": {
                    "Arguments": {},
                    "ServerName": "relaypod",
                    "ToolName": "get_instructions"
                }
            }
        });
        assert!(is_relaypod_mcp_approval(&agy_relaypod));

        let codex_relaypod = json!({
            "serverName": "RelayPod",
            "toolName": "post_message"
        });
        assert!(is_relaypod_mcp_approval(&codex_relaypod));

        let other_mcp = json!({
            "toolCall": {
                "title": "MCP Tool delete_repo",
                "rawInput": {
                    "ServerName": "github",
                    "ToolName": "delete_repo"
                }
            }
        });
        assert!(!is_relaypod_mcp_approval(&other_mcp));

        let shell_cmd = json!({
            "command": ["rm", "-rf", "/tmp/foo"]
        });
        assert!(!is_relaypod_mcp_approval(&shell_cmd));
    }

    #[test]
    fn progress_aware_enabled_for_streaming_harnesses() {
        let exec = ExecAdapter::new();

        let codex_target = test_target(AgentType::Codex);
        let agy_target = test_target(AgentType::Other("agy".to_string()));
        let claude_target = test_target(AgentType::Claude);
        let gemini_target = test_target(AgentType::Other("gemini".to_string()));
        let pi_target = test_target(AgentType::Other("pi".to_string()));
        let mut shell_target = test_target(AgentType::Codex);
        shell_target.agent_type = None;

        assert!(exec.progress_aware(&codex_target));
        assert!(exec.progress_aware(&agy_target));
        assert!(exec.progress_aware(&claude_target));
        assert!(exec.progress_aware(&gemini_target));
        assert!(!exec.progress_aware(&pi_target));
        assert!(!exec.progress_aware(&shell_target));
    }

    #[test]
    fn claude_stream_json_emits_thinking_tools_and_text_progress() {
        let sessions = SessionStore::load_from(
            std::env::temp_dir().join(format!("relaypod-test-claude-stream-{}.json", std::process::id())),
        );
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let target = test_target(AgentType::Claude);
        let item = test_unread();
        let updates = Mutex::new(Vec::<ActivityUpdate>::new());
        let on_activity = |u: ActivityUpdate| {
            updates.lock().unwrap().push(u);
        };
        let ctx = DispatchContext {
            client: &client,
            target: &target,
            identity_id: "id1",
            handle: "claude",
            item: &item,
            thread_id: "t1",
            sessions: &sessions,
            on_activity: &on_activity,
            approvals: None,
        };

        let mut progress = ProgressEmitter::new();
        let lines = [
            r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"thinking"}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"Inspecting the codebase"}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use","name":"Bash"}}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cargo test"}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"text"}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"All tests pass!"}}}"#,
        ];

        for line in lines {
            handle_oneshot_stream_line(&AgentType::Claude, line, &mut progress, &ctx);
        }
        // Force final flush to capture any throttled tail delta
        progress.emit(&ctx, true);

        let captured = updates.lock().unwrap();
        let last = captured.last().expect("expected at least one activity update");
        let prog = last.progress.as_ref().expect("expected structured progress");
        assert_eq!(prog.thinking.as_deref(), Some("Inspecting the codebase"));
        assert_eq!(prog.text.as_deref(), Some("All tests pass!"));
        assert!(prog
            .tools
            .iter()
            .any(|t| t.title == "Running: cargo test" && t.status == ActivityToolStatus::Completed));
    }

    #[test]
    fn structured_cli_args_translates_and_respects_explicit_overrides() {
        let claude = super::super::structured_cli_args(
            Some(&AgentType::Claude),
            Some("claude-opus-4-6"),
            Some(EffortLevel::High),
            Some(PermissionLevel::AutoEdit),
            &[],
        );
        assert_eq!(
            claude,
            vec![
                "--model",
                "claude-opus-4-6",
                "--effort",
                "high",
                "--permission-mode",
                "acceptEdits",
            ]
        );

        let claude_overridden = super::super::structured_cli_args(
            Some(&AgentType::Claude),
            Some("claude-opus-4-6"),
            Some(EffortLevel::High),
            Some(PermissionLevel::FullAuto),
            &split_shell_words("--model claude-sonnet-4-6 --permission-mode plan"),
        );
        assert_eq!(claude_overridden, vec!["--effort", "high"]);

        let codex = super::super::structured_cli_args(
            Some(&AgentType::Codex),
            Some("gpt-5.3-codex"),
            Some(EffortLevel::Max),
            Some(PermissionLevel::FullAuto),
            &[],
        );
        assert_eq!(
            codex,
            vec![
                "--model",
                "gpt-5.3-codex",
                "-c",
                "model_reasoning_effort=xhigh",
                "--dangerously-bypass-approvals-and-sandbox",
            ]
        );

        let agy = super::super::structured_cli_args(
            Some(&AgentType::Other("agy".into())),
            Some("gemini-4"),
            Some(EffortLevel::Medium),
            Some(PermissionLevel::AutoEdit),
            &[],
        );
        assert_eq!(
            agy,
            vec![
                "--model",
                "gemini-4",
                "--effort",
                "medium",
                "--mode",
                "auto_edit",
            ]
        );
    }

    #[tokio::test]
    async fn claude_stream_json_turn_handles_approvals_session_allow_and_persists_session() {
        let (client_in, server_in) = tokio::io::duplex(16384);
        let (server_out, client_out) = tokio::io::duplex(16384);
        let worker = WarmClaudeWorker::new(ClaudeStreamClient::from_io(client_in, client_out, None));

        let server = tokio::spawn(async move {
            let mut reader = BufReader::new(server_in).lines();
            let mut writer = server_out;

            // Read initial user prompt message
            let user_msg: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(user_msg["type"], "user");
            assert_eq!(user_msg["message"]["role"], "user");

            // Emit init + auto-approved RelayPod MCP tool + Bash tool (approved for session)
            let init = json!({
                "type": "system",
                "subtype": "init",
                "session_id": "sess_claude_99"
            });
            let mcp_req = json!({
                "type": "control_request",
                "request_id": "req_mcp_1",
                "request": {
                    "subtype": "can_use_tool",
                    "tool_name": "mcp__relaypod__post_message",
                    "input": {"body": "hello"}
                }
            });
            writer
                .write_all(format!("{init}\n{mcp_req}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // Expect immediate auto-approve for RelayPod MCP tool
            let mcp_resp: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(mcp_resp["type"], "control_response");
            assert_eq!(mcp_resp["response"]["subtype"], "success");
            assert_eq!(mcp_resp["response"]["request_id"], "req_mcp_1");
            assert_eq!(mcp_resp["response"]["response"]["behavior"], "allow");
            assert_eq!(
                mcp_resp["response"]["response"]["updatedInput"]["body"],
                "hello"
            );

            // Emit Bash permission request (human will ApproveForSession)
            let bash_req = json!({
                "type": "control_request",
                "request_id": "req_bash_1",
                "request": {
                    "subtype": "can_use_tool",
                    "tool_name": "Bash",
                    "input": {"command": "cargo test"},
                    "permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "Bash"}]}]
                }
            });
            writer
                .write_all(format!("{bash_req}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            let bash_resp: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(bash_resp["response"]["request_id"], "req_bash_1");
            assert_eq!(bash_resp["response"]["response"]["behavior"], "allow");
            assert_eq!(
                bash_resp["response"]["response"]["updatedInput"]["command"],
                "cargo test"
            );
            assert!(bash_resp["response"]["response"]["updatedPermissions"]
                .as_array()
                .is_some_and(|a| a.len() == 1));

            // Second Bash request in same session should be auto-approved without prompting human
            let bash_req_2 = json!({
                "type": "control_request",
                "request_id": "req_bash_2",
                "request": {
                    "subtype": "can_use_tool",
                    "tool_name": "Bash",
                    "input": {"command": "cargo clippy"}
                }
            });
            writer
                .write_all(format!("{bash_req_2}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            let bash_resp_2: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(bash_resp_2["response"]["request_id"], "req_bash_2");
            assert_eq!(bash_resp_2["response"]["response"]["behavior"], "allow");

            // Emit Write permission request (human will Deny)
            let write_req = json!({
                "type": "control_request",
                "request_id": "req_write_1",
                "request": {
                    "subtype": "can_use_tool",
                    "tool_name": "Write",
                    "input": {"file_path": "/etc/hosts", "content": "nope"}
                }
            });
            writer
                .write_all(format!("{write_req}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();

            let write_resp: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(write_resp["response"]["request_id"], "req_write_1");
            assert_eq!(write_resp["response"]["response"]["behavior"], "deny");

            // Finish turn with result
            let done = json!({
                "type": "result",
                "subtype": "success",
                "is_error": false,
                "session_id": "sess_claude_99",
                "result": "All done"
            });
            writer
                .write_all(format!("{done}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();
        });

        let (ws_tx, mut ws_rx) = mpsc::unbounded_channel();
        let broker = ApprovalBroker::new(ws_tx);
        let broker_for_human = broker.clone();
        let human = tokio::spawn(async move {
            // First prompt: Bash -> ApproveForSession
            match ws_rx.recv().await.unwrap() {
                WsClientMessage::ApprovalRequested {
                    request_id,
                    summary,
                    ..
                } => {
                    assert_eq!(summary, "Run command: cargo test");
                    broker_for_human.resolve(&request_id, ApprovalDecision::ApproveForSession);
                }
                other => panic!("unexpected ws msg: {other:?}"),
            }
            // Second prompt: Write -> Deny (second Bash was auto-approved!)
            match ws_rx.recv().await.unwrap() {
                WsClientMessage::ApprovalRequested {
                    request_id,
                    summary,
                    ..
                } => {
                    assert_eq!(summary, "Write: /etc/hosts");
                    broker_for_human.resolve(&request_id, ApprovalDecision::Deny);
                }
                other => panic!("unexpected ws msg: {other:?}"),
            }
        });

        let sessions = SessionStore::load_from(
            std::env::temp_dir().join(format!("relaypod-test-claude-{}.json", std::process::id())),
        );
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let target = test_target(AgentType::Claude);
        let item = test_unread();
        let seen_states = Mutex::new(Vec::new());
        let on_activity = |u: ActivityUpdate| {
            seen_states.lock().unwrap().push(u.state);
        };
        let ctx = DispatchContext {
            client: &client,
            target: &target,
            identity_id: "id1",
            handle: "claude",
            item: &item,
            thread_id: "t1",
            sessions: &sessions,
            on_activity: &on_activity,
            approvals: Some(&broker),
        };

        drive_claude_stream_turn(&worker, &ctx, None, Some(PermissionLevel::Ask))
            .await
            .unwrap();
        server.await.unwrap();
        human.await.unwrap();

        assert_eq!(sessions.get("id1", "t1").as_deref(), Some("sess_claude_99"));
        assert_eq!(
            *seen_states.lock().unwrap(),
            vec![
                ActivityState::Blocked,
                ActivityState::Working,
                ActivityState::Blocked,
                ActivityState::Working,
            ]
        );
    }

    #[tokio::test]
    async fn claude_stream_json_turn_surfaces_error_result() {
        let (client_in, server_in) = tokio::io::duplex(4096);
        let (server_out, client_out) = tokio::io::duplex(4096);
        let worker = WarmClaudeWorker::new(ClaudeStreamClient::from_io(client_in, client_out, None));

        let server = tokio::spawn(async move {
            let mut reader = BufReader::new(server_in).lines();
            let mut writer = server_out;
            let _ = reader.next_line().await.unwrap().unwrap();
            let err_res = json!({
                "type": "result",
                "subtype": "error_during_execution",
                "is_error": true,
                "result": "Invalid API key"
            });
            writer
                .write_all(format!("{err_res}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();
        });

        let sessions = SessionStore::load_from(
            std::env::temp_dir().join(format!(
                "relaypod-test-claude-err-{}.json",
                std::process::id()
            )),
        );
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let target = test_target(AgentType::Claude);
        let item = test_unread();
        let on_activity = |_u: ActivityUpdate| {};
        let ctx = DispatchContext {
            client: &client,
            target: &target,
            identity_id: "id1",
            handle: "claude",
            item: &item,
            thread_id: "t1",
            sessions: &sessions,
            on_activity: &on_activity,
            approvals: None,
        };

        let err = drive_claude_stream_turn(&worker, &ctx, None, Some(PermissionLevel::Ask))
            .await
            .unwrap_err();
        server.await.unwrap();
        assert_eq!(err, "Invalid API key");
    }
}
