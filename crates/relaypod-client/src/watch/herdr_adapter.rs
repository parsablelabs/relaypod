use std::future::Future;
use std::pin::Pin;
use std::process::Stdio;

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use tokio::process::Command;
use tracing::{error, info, warn};

use super::adapter::{ActivityUpdate, DispatchContext, DispatchOutcome, WatcherAdapter};
use super::supervisor::{resolve_program, resolved_subprocess_path};
use super::{
    build_agent_prompt_with_context, common_env_pairs, format_reply_instructions,
    format_turn1_instructions_directive, server_has_instructions, split_shell_words,
};

const SESSION_PREFIX: &str = "herdr:";
const DEFAULT_HERDR_WORKSPACE: &str = "relaypod";
const READY_STATE_TIMEOUT_MS: &str = "30000";
const ACTIVATION_TIMEOUT_MS: &str = "5000";
const QUIESCENCE_POLL_INTERVAL_MS: u64 = 700;
const QUIESCENCE_MAX_WAIT_MS: u64 = 10_000;
const VERIFY_TEXT_POLL_INTERVAL_MS: u64 = 250;
const VERIFY_TEXT_MAX_POLLS: usize = 8;
const MAX_PROMPT_SEND_ATTEMPTS: usize = 5;
const MAX_ENTER_ATTEMPTS: usize = 3;

/// Adapter that launches and drives interactive coding agents inside `herdr` panes.
///
/// Each RelayPod thread maps 1:1 to a live Herdr agent pane named `relaypod-<handle>-<short_thread>`
/// (tab label `relaypod-<channel>-<short_thread>`), allowing humans to inspect live terminal output,
/// see `working`/`blocked`/`idle` status in Herdr's sidebar, and intervene when needed.
pub struct HerdrAdapter;

impl WatcherAdapter for HerdrAdapter {
    fn name(&self) -> &'static str {
        "herdr"
    }

    fn dispatch<'a>(
        &'a self,
        ctx: DispatchContext<'a>,
    ) -> Pin<Box<dyn Future<Output = DispatchOutcome> + Send + 'a>> {
        Box::pin(async move {
            match dispatch_herdr(&ctx).await {
                Ok(outcome) => outcome,
                Err(err) => {
                    let msg = format!("{err:#}");
                    error!(
                        handle = %ctx.handle,
                        thread_id = %ctx.thread_id,
                        unread_id = %ctx.item.id,
                        error = %msg,
                        "Herdr adapter dispatch failed"
                    );
                    DispatchOutcome::failed_with(msg)
                }
            }
        })
    }
}

async fn dispatch_herdr(ctx: &DispatchContext<'_>) -> Result<DispatchOutcome> {
    let agent_type = ctx.target.agent_type.as_ref().ok_or_else(|| {
        anyhow!(
            "handle '{}' with `runner: herdr` requires `agent_type` (e.g. codex, claude, gemini)",
            ctx.handle
        )
    })?;
    let kind = agent_type.as_herdr_kind();

    let existing_pane = ctx
        .sessions
        .get(ctx.identity_id, ctx.thread_id)
        .and_then(|s| s.strip_prefix(SESSION_PREFIX).map(ToString::to_string));

    let (pane_id, is_resume) = if let Some(pane) = existing_pane {
        match get_herdr_agent_status(&pane).await {
            Ok(status) => {
                ctx.sessions.touch(ctx.identity_id, ctx.thread_id);
                info!(
                    handle = %ctx.handle,
                    thread_id = %ctx.thread_id,
                    pane_id = %pane,
                    status = %status,
                    "Reusing live Herdr agent pane"
                );
                if status == "working" {
                    info!(
                        handle = %ctx.handle,
                        pane_id = %pane,
                        "Waiting for busy Herdr agent to settle before sending follow-up"
                    );
                    run_herdr_json(&["agent", "wait", &pane]).await?;
                }
                (pane, true)
            }
            Err(err) => {
                warn!(
                    handle = %ctx.handle,
                    thread_id = %ctx.thread_id,
                    pane_id = %pane,
                    error = %err,
                    "Previous Herdr agent pane is no longer available; starting a fresh pane"
                );
                ctx.sessions.remove(ctx.identity_id, ctx.thread_id);
                evict_lru_panes_if_needed(ctx).await;
                let new_pane = spawn_herdr_agent_pane(ctx, kind).await?;
                ctx.sessions.set(
                    ctx.identity_id,
                    ctx.thread_id,
                    format!("{SESSION_PREFIX}{new_pane}"),
                );
                (new_pane, false)
            }
        }
    } else {
        evict_lru_panes_if_needed(ctx).await;
        let new_pane = spawn_herdr_agent_pane(ctx, kind).await?;
        ctx.sessions.set(
            ctx.identity_id,
            ctx.thread_id,
            format!("{SESSION_PREFIX}{new_pane}"),
        );
        (new_pane, false)
    };

    let after_message_id = if is_resume {
        ctx.sessions
            .get_last_message_id(ctx.identity_id, ctx.thread_id)
            .filter(|id| id != &ctx.item.message_id)
    } else {
        None
    };

    let prompt = if ctx.target.prompt.is_some() {
        build_agent_prompt_with_context(ctx, is_resume).await
    } else {
        let has_server_instructions = if !is_resume {
            server_has_instructions(ctx.client).await
        } else {
            false
        };
        build_herdr_trigger_prompt(
            ctx.target,
            ctx.handle,
            ctx.item,
            ctx.thread_id,
            is_resume,
            has_server_instructions,
            after_message_id.as_deref(),
        )
    };

    // Step 1: Ensure the pane is ready (`idle` or `done`, resolving `blocked` if needed)
    // and wait for terminal output to go quiet on fresh panes before typing anything.
    let baseline_screen = match wait_for_herdr_pane_ready(ctx, &pane_id, !is_resume).await? {
        PaneReadyState::Ready { baseline_screen } => baseline_screen,
        PaneReadyState::Blocked => return Ok(DispatchOutcome::blocked()),
    };

    info!(
        handle = %ctx.handle,
        thread_id = %ctx.thread_id,
        unread_id = %ctx.item.id,
        pane_id = %pane_id,
        resuming = is_resume,
        "Submitting prompt to Herdr agent"
    );

    // Step 2: Type prompt via `pane send-text`, verify it appears on screen, then send `enter`
    // and wait for the agent turn to activate and settle.
    let settled_status =
        match submit_herdr_prompt_verified(ctx, &pane_id, &prompt, !is_resume, baseline_screen)
            .await?
        {
            PromptSubmitOutcome::Settled(status) => status,
            PromptSubmitOutcome::Blocked => return Ok(DispatchOutcome::blocked()),
        };

    info!(
        handle = %ctx.handle,
        thread_id = %ctx.thread_id,
        pane_id = %pane_id,
        status = %settled_status,
        "Herdr agent prompt settled"
    );

    if settled_status == "blocked"
        && wait_through_blocked_states(ctx, &pane_id, settled_status)
            .await
            .is_none()
    {
        return Ok(DispatchOutcome::blocked());
    }

    ctx.sessions
        .set_last_message_id(ctx.identity_id, ctx.thread_id, ctx.item.message_id.clone());

    Ok(DispatchOutcome::ok())
}

enum PaneReadyState {
    Ready { baseline_screen: String },
    Blocked,
}

enum PromptSubmitOutcome {
    Settled(String),
    Blocked,
}

pub(crate) fn is_ready_status(status: &str) -> bool {
    status == "idle" || status == "done"
}

/// Handles the `blocked` -> human approval -> `working` -> settle loop.
/// Returns `Some(status)` once the pane settles into `idle` or `done`,
/// or `None` if waiting stopped/failed and the caller should return `DispatchOutcome::blocked()`.
async fn wait_through_blocked_states(
    ctx: &DispatchContext<'_>,
    pane_id: &str,
    mut status: String,
) -> Option<String> {
    while status == "blocked" {
        warn!(
            handle = %ctx.handle,
            thread_id = %ctx.thread_id,
            pane_id = %pane_id,
            "Herdr agent is blocked waiting for human input/approval in Herdr"
        );
        let peek = read_herdr_blocked_peek(pane_id).await;
        (ctx.on_activity)(ActivityUpdate::blocked(Some(pane_id.to_string()), peek));

        let next_status = match wait_for_herdr_unblock(pane_id).await {
            Ok(s) => s,
            Err(err) => {
                warn!(
                    handle = %ctx.handle,
                    thread_id = %ctx.thread_id,
                    pane_id = %pane_id,
                    error = %err,
                    "Stopped waiting for blocked Herdr pane"
                );
                return None;
            }
        };

        if next_status == "working" {
            (ctx.on_activity)(ActivityUpdate::working());
            status = match wait_for_herdr_settle(pane_id).await {
                Ok(s) => s,
                Err(err) => {
                    warn!(
                        handle = %ctx.handle,
                        thread_id = %ctx.thread_id,
                        pane_id = %pane_id,
                        error = %err,
                        "Failed waiting for unblocked Herdr pane to settle"
                    );
                    return None;
                }
            };
        } else if is_ready_status(&next_status) {
            status = next_status;
        } else {
            return None;
        }
    }

    Some(status)
}

/// Step 1: Wait until the Herdr pane is in a ready state (`idle` or `done`, resolving `blocked`
/// through the human-approval loop) and, when `probe_quiescence` is true, probe visible screen
/// snapshots until no more updates are occurring.
async fn wait_for_herdr_pane_ready(
    ctx: &DispatchContext<'_>,
    pane_id: &str,
    probe_quiescence: bool,
) -> Result<PaneReadyState> {
    let mut status = wait_for_herdr_ready_or_blocked(pane_id, READY_STATE_TIMEOUT_MS).await?;
    if status == "blocked" {
        match wait_through_blocked_states(ctx, pane_id, status).await {
            Some(settled) => status = settled,
            None => return Ok(PaneReadyState::Blocked),
        }
    }
    if !is_ready_status(&status) {
        return Err(anyhow!(
            "Herdr pane {pane_id} did not reach idle/done before prompt submission (status: {status})"
        ));
    }

    if !probe_quiescence {
        let baseline = read_herdr_visible_screen(pane_id).await.unwrap_or_default();
        return Ok(PaneReadyState::Ready {
            baseline_screen: baseline,
        });
    }

    let deadline =
        tokio::time::Instant::now() + std::time::Duration::from_millis(QUIESCENCE_MAX_WAIT_MS);
    let poll_interval = std::time::Duration::from_millis(QUIESCENCE_POLL_INTERVAL_MS);

    let mut prev_snapshot = read_herdr_visible_screen(pane_id).await.unwrap_or_default();
    loop {
        tokio::time::sleep(poll_interval).await;

        let current_status = get_herdr_agent_status(pane_id)
            .await
            .unwrap_or_else(|_| "unknown".to_string());
        if current_status == "blocked" {
            match wait_through_blocked_states(ctx, pane_id, current_status).await {
                Some(_) => {
                    prev_snapshot = read_herdr_visible_screen(pane_id).await.unwrap_or_default();
                    continue;
                }
                None => return Ok(PaneReadyState::Blocked),
            }
        }
        if !is_ready_status(&current_status) {
            info!(
                handle = %ctx.handle,
                pane_id = %pane_id,
                status = %current_status,
                "Herdr pane became busy during startup quiescence check; waiting for ready state"
            );
            let next = wait_for_herdr_ready_or_blocked(pane_id, READY_STATE_TIMEOUT_MS).await?;
            if next == "blocked"
                && wait_through_blocked_states(ctx, pane_id, next)
                    .await
                    .is_none()
            {
                return Ok(PaneReadyState::Blocked);
            }
            prev_snapshot = read_herdr_visible_screen(pane_id).await.unwrap_or_default();
            continue;
        }

        let next_snapshot = read_herdr_visible_screen(pane_id).await.unwrap_or_default();
        if next_snapshot == prev_snapshot {
            info!(
                handle = %ctx.handle,
                pane_id = %pane_id,
                status = %current_status,
                "Herdr pane screen is quiet and ready for prompt submission"
            );
            return Ok(PaneReadyState::Ready {
                baseline_screen: next_snapshot,
            });
        }

        if tokio::time::Instant::now() >= deadline {
            warn!(
                handle = %ctx.handle,
                pane_id = %pane_id,
                status = %current_status,
                "Herdr pane screen still updating after quiescence timeout; proceeding with verified submission"
            );
            return Ok(PaneReadyState::Ready {
                baseline_screen: next_snapshot,
            });
        }

        prev_snapshot = next_snapshot;
    }
}

/// Step 2: Send literal prompt text via `herdr pane send-text`, verify it appears in the visible
/// terminal output, then send `enter` via `herdr agent send-keys` and wait for activation + settle.
async fn submit_herdr_prompt_verified(
    ctx: &DispatchContext<'_>,
    pane_id: &str,
    prompt: &str,
    is_fresh_pane: bool,
    mut baseline_screen: String,
) -> Result<PromptSubmitOutcome> {
    let mut verified_screen: Option<String> = None;

    for attempt in 1..=MAX_PROMPT_SEND_ATTEMPTS {
        if attempt > 1 {
            match wait_for_herdr_pane_ready(ctx, pane_id, true).await? {
                PaneReadyState::Ready {
                    baseline_screen: fresh_baseline,
                } => baseline_screen = fresh_baseline,
                PaneReadyState::Blocked => return Ok(PromptSubmitOutcome::Blocked),
            }
        }

        run_herdr_text(&["pane", "send-text", pane_id, prompt])
            .await
            .with_context(|| format!("failed to send prompt text to Herdr pane {pane_id}"))?;

        let mut landed_screen: Option<String> = None;
        for _ in 0..VERIFY_TEXT_MAX_POLLS {
            tokio::time::sleep(std::time::Duration::from_millis(
                VERIFY_TEXT_POLL_INTERVAL_MS,
            ))
            .await;
            if let Ok(screen) = read_herdr_visible_screen(pane_id).await {
                if prompt_visible_on_screen(&screen, &baseline_screen, prompt) {
                    landed_screen = Some(screen);
                    break;
                }
            }
        }

        if let Some(screen) = landed_screen {
            verified_screen = Some(screen);
            break;
        }

        let current_status = get_herdr_agent_status(pane_id)
            .await
            .unwrap_or_else(|_| "unknown".to_string());
        if current_status == "blocked" {
            return Ok(PromptSubmitOutcome::Blocked);
        }
        if current_status == "working" {
            info!(
                handle = %ctx.handle,
                pane_id = %pane_id,
                attempt = attempt,
                "Herdr pane transitioned to working after send-text; waiting for settle"
            );
            let settled = wait_for_herdr_settle(pane_id).await?;
            return Ok(PromptSubmitOutcome::Settled(settled));
        }

        if attempt < MAX_PROMPT_SEND_ATTEMPTS {
            warn!(
                handle = %ctx.handle,
                pane_id = %pane_id,
                attempt = attempt,
                status = %current_status,
                "Prompt text did not appear in Herdr pane after send-text; retrying"
            );
            if is_fresh_pane && attempt == 1 {
                // Dismiss any startup announcement banner (e.g. `esc to dismiss`) before retrying.
                let _ = run_herdr_text(&["agent", "send-keys", pane_id, "esc"]).await;
            }
            let backoff_ms = (1000 * attempt as u64).min(3000);
            tokio::time::sleep(std::time::Duration::from_millis(backoff_ms)).await;
        }
    }

    let before_enter_screen = verified_screen.ok_or_else(|| {
        anyhow!(
            "prompt text did not appear in Herdr pane {pane_id} after {MAX_PROMPT_SEND_ATTEMPTS} attempts"
        )
    })?;

    for enter_attempt in 1..=MAX_ENTER_ATTEMPTS {
        run_herdr_text(&["agent", "send-keys", pane_id, "enter"])
            .await
            .with_context(|| format!("failed to send Enter to Herdr pane {pane_id}"))?;

        match wait_for_herdr_activation(pane_id, ACTIVATION_TIMEOUT_MS).await {
            Ok(status) if status == "working" => {
                let settled = wait_for_herdr_settle(pane_id).await?;
                return Ok(PromptSubmitOutcome::Settled(settled));
            }
            Ok(status) if status == "blocked" => {
                return Ok(PromptSubmitOutcome::Settled(status));
            }
            Ok(status) => {
                return Ok(PromptSubmitOutcome::Settled(status));
            }
            Err(_) => {
                let status = get_herdr_agent_status(pane_id)
                    .await
                    .unwrap_or_else(|_| "unknown".to_string());
                if status == "working" {
                    let settled = wait_for_herdr_settle(pane_id).await?;
                    return Ok(PromptSubmitOutcome::Settled(settled));
                }
                if status == "blocked" {
                    return Ok(PromptSubmitOutcome::Settled(status));
                }
                if is_ready_status(&status) {
                    let after_enter_screen = read_herdr_visible_screen(pane_id)
                        .await
                        .unwrap_or_else(|_| before_enter_screen.clone());
                    if after_enter_screen != before_enter_screen {
                        info!(
                            handle = %ctx.handle,
                            pane_id = %pane_id,
                            status = %status,
                            "Herdr pane screen updated and settled after Enter"
                        );
                        return Ok(PromptSubmitOutcome::Settled(status));
                    }
                }
                if enter_attempt < MAX_ENTER_ATTEMPTS {
                    warn!(
                        handle = %ctx.handle,
                        pane_id = %pane_id,
                        enter_attempt = enter_attempt,
                        status = %status,
                        "Herdr pane did not activate after Enter and screen is unchanged; retrying Enter"
                    );
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }
    }

    Err(anyhow!(
        "prompt appeared in Herdr pane {pane_id} but did not submit after {MAX_ENTER_ATTEMPTS} Enter attempts"
    ))
}

/// Enforces per-handle `max_sessions` and top-level `global_max_sessions` before spawning a new
/// Herdr pane by closing the least-recently-used `idle`/`done` pane(s).
/// Active (`working`) or `blocked` panes are never evicted.
async fn evict_lru_panes_if_needed(ctx: &DispatchContext<'_>) {
    if let Some(handle_cap) = ctx.target.max_sessions.filter(|&n| n > 0) {
        let handle_candidates: Vec<(String, String, String)> = ctx
            .sessions
            .list_for_handle_lru(ctx.identity_id)
            .into_iter()
            .filter_map(|(tid, sid)| {
                if tid == ctx.thread_id {
                    return None;
                }
                sid.strip_prefix(SESSION_PREFIX)
                    .map(|pane| (ctx.identity_id.to_string(), tid, pane.to_string()))
            })
            .collect();
        evict_candidates_to_cap(ctx, handle_candidates, handle_cap, "max_sessions").await;
    }

    if let Some(global_cap) = ctx.target.global_max_sessions.filter(|&n| n > 0) {
        let global_candidates: Vec<(String, String, String)> = ctx
            .sessions
            .list_all_lru()
            .into_iter()
            .filter_map(|(owner, tid, sid)| {
                if owner == ctx.identity_id && tid == ctx.thread_id {
                    return None;
                }
                sid.strip_prefix(SESSION_PREFIX)
                    .map(|pane| (owner, tid, pane.to_string()))
            })
            .collect();
        evict_candidates_to_cap(ctx, global_candidates, global_cap, "global_max_sessions").await;
    }
}

async fn evict_candidates_to_cap(
    ctx: &DispatchContext<'_>,
    candidates: Vec<(String, String, String)>,
    cap: usize,
    cap_label: &str,
) {
    // Check which panes are actually still alive in Herdr; prune stale entries immediately.
    let mut live: Vec<(String, String, String, String)> = Vec::new();
    for (owner_handle, tid, pane_id) in candidates {
        match get_herdr_agent_status(&pane_id).await {
            Ok(status) => live.push((owner_handle, tid, pane_id, status)),
            Err(_) => {
                ctx.sessions.remove(&owner_handle, &tid);
            }
        }
    }

    // Reserve 1 slot for the new pane we are about to spawn.
    let mut live_count = live.len();
    for (owner_handle, tid, pane_id, status) in live {
        if live_count < cap {
            break;
        }
        if status != "idle" && status != "done" {
            continue;
        }

        info!(
            handle = %ctx.handle,
            evicted_handle = %owner_handle,
            evicted_thread_id = %tid,
            pane_id = %pane_id,
            status = %status,
            cap_label = cap_label,
            cap = cap,
            "Evicting LRU Herdr pane to stay within session cap"
        );
        match run_herdr_json(&["pane", "close", &pane_id]).await {
            Ok(_) => {
                ctx.sessions.remove(&owner_handle, &tid);
                live_count = live_count.saturating_sub(1);
            }
            Err(err) => {
                warn!(
                    handle = %ctx.handle,
                    pane_id = %pane_id,
                    error = %err,
                    "Failed to close LRU Herdr pane"
                );
            }
        }
    }

    if live_count >= cap {
        warn!(
            handle = %ctx.handle,
            live_count = live_count,
            cap_label = cap_label,
            cap = cap,
            "All existing Herdr panes are working/blocked; spawning new pane without evicting active work"
        );
    }
}

async fn spawn_herdr_agent_pane(ctx: &DispatchContext<'_>, kind: &str) -> Result<String> {
    let label = herdr_tab_label(&ctx.item.channel_name, ctx.thread_id);
    let agent_name = herdr_agent_name(ctx.handle, ctx.thread_id);

    let env_pairs = common_env_pairs(ctx.target, ctx.handle, ctx.item, ctx.thread_id, None);
    let env_args: Vec<String> = env_pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();

    let pane_id = create_herdr_pane(ctx.target.cwd.as_deref(), &label, &env_args).await?;

    let raw_extra_args = ctx
        .target
        .args
        .as_deref()
        .map(split_shell_words)
        .unwrap_or_default();
    let mut extra_args = super::structured_cli_args(
        ctx.target.agent_type.as_ref(),
        ctx.target.model.as_deref(),
        ctx.target.effort,
        ctx.target.permission_level,
        &raw_extra_args,
    );
    extra_args.extend(raw_extra_args);

    let mut start_args: Vec<String> = vec![
        "agent".into(),
        "start".into(),
        agent_name.clone(),
        "--kind".into(),
        kind.into(),
        "--pane".into(),
        pane_id.clone(),
    ];
    if !extra_args.is_empty() {
        start_args.push("--".into());
        start_args.extend(extra_args);
    }

    info!(
        handle = %ctx.handle,
        agent_name = %agent_name,
        kind = %kind,
        pane_id = %pane_id,
        label = %label,
        "Starting interactive agent in Herdr pane"
    );

    // Give the newly created shell pane a moment to reach its interactive prompt,
    // and retry briefly if the shell is still initializing (~/.zshrc, prompt plugins, etc.).
    let start_refs: Vec<&str> = start_args.iter().map(String::as_str).collect();
    let max_attempts = 10;
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 1..=max_attempts {
        if attempt == 1 {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        } else {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        match run_herdr_json(&start_refs).await {
            Ok(_) => {
                last_err = None;
                break;
            }
            Err(err) => {
                let msg = format!("{err:#}");
                let retryable = msg.contains("prompt")
                    || msg.contains("foreground")
                    || msg.contains("busy")
                    || msg.contains("initializing")
                    || msg.contains("not ready");
                if retryable && attempt < max_attempts {
                    warn!(
                        handle = %ctx.handle,
                        pane_id = %pane_id,
                        attempt = attempt,
                        error = %msg,
                        "Herdr pane shell not ready yet; retrying `herdr agent start`"
                    );
                    last_err = Some(err);
                    continue;
                }
                last_err = Some(err);
                break;
            }
        }
    }

    if let Some(err) = last_err {
        // Avoid leaking an empty shell tab if agent startup failed.
        let _ = run_herdr_json(&["pane", "close", &pane_id]).await;
        return Err(err).with_context(|| {
            format!("failed to start Herdr agent `{agent_name}` ({kind}) in pane {pane_id}")
        });
    }

    Ok(pane_id)
}

async fn create_herdr_pane(
    cwd: Option<&str>,
    tab_label: &str,
    env_args: &[String],
) -> Result<String> {
    let target_ws = DEFAULT_HERDR_WORKSPACE;

    // Look up the dedicated "relaypod" workspace by ID or label.
    let existing_ws_id = match run_herdr_json(&["workspace", "list"]).await {
        Ok(val) => find_workspace_id(&val, target_ws),
        Err(err) => {
            warn!(error = %err, "Failed to list Herdr workspaces; will attempt to create workspace");
            None
        }
    };

    if let Some(ws_id) = existing_ws_id {
        let mut tab_args: Vec<String> =
            vec!["tab".into(), "create".into(), "--workspace".into(), ws_id];
        if let Some(dir) = cwd {
            tab_args.push("--cwd".into());
            tab_args.push(dir.into());
        }
        tab_args.push("--label".into());
        tab_args.push(tab_label.into());
        for pair in env_args {
            tab_args.push("--env".into());
            tab_args.push(pair.clone());
        }
        tab_args.push("--no-focus".into());

        let tab_refs: Vec<&str> = tab_args.iter().map(String::as_str).collect();
        let val = run_herdr_json(&tab_refs).await?;
        return extract_pane_id(&val)
            .ok_or_else(|| anyhow!("missing pane_id in `herdr tab create` response: {val}"));
    }

    // Dedicated "relaypod" workspace does not exist yet — create it and reuse its initial tab/pane.
    info!(workspace = %target_ws, "Creating dedicated Herdr workspace");
    let mut ws_args: Vec<String> = vec!["workspace".into(), "create".into()];
    if let Some(dir) = cwd {
        ws_args.push("--cwd".into());
        ws_args.push(dir.into());
    }
    ws_args.push("--label".into());
    ws_args.push(target_ws.into());
    for pair in env_args {
        ws_args.push("--env".into());
        ws_args.push(pair.clone());
    }
    ws_args.push("--no-focus".into());

    let ws_refs: Vec<&str> = ws_args.iter().map(String::as_str).collect();
    let val = run_herdr_json(&ws_refs).await?;

    if let Some(tab_id) = extract_tab_id(&val) {
        let _ = run_herdr_json(&["tab", "rename", &tab_id, tab_label]).await;
    }

    extract_pane_id(&val)
        .ok_or_else(|| anyhow!("missing pane_id in `herdr workspace create` response: {val}"))
}

async fn get_herdr_agent_status(pane_id: &str) -> Result<String> {
    let val = run_herdr_json(&["agent", "get", pane_id]).await?;
    Ok(extract_agent_status(&val).unwrap_or("unknown").to_string())
}

fn redact_herdr_args(args: &[&str]) -> String {
    let mut out = Vec::with_capacity(args.len());
    let mut redact_next = false;
    for &arg in args {
        if redact_next {
            let masked = match arg.split_once('=') {
                Some((k, _)) => format!("{k}=<redacted>"),
                None => "<redacted>".to_string(),
            };
            out.push(masked);
            redact_next = false;
        } else if arg == "--env" {
            out.push(arg.to_string());
            redact_next = true;
        } else if let Some(rest) = arg.strip_prefix("--env=") {
            let key = rest.split_once('=').map(|(k, _)| k).unwrap_or("?");
            out.push(format!("--env={key}=<redacted>"));
        } else {
            out.push(arg.to_string());
        }
    }
    out.join(" ")
}

/// Waits until a blocked Herdr pane leaves `blocked` (into `working`, `idle`, `done`, or `unknown`).
async fn wait_for_herdr_unblock(pane_id: &str) -> Result<String> {
    let val = run_herdr_json(&[
        "agent", "wait", pane_id, "--until", "working", "--until", "idle", "--until", "done",
        "--until", "unknown",
    ])
    .await?;
    match extract_agent_status(&val) {
        Some(status) => Ok(status.to_string()),
        None => get_herdr_agent_status(pane_id).await,
    }
}

/// Waits until a working Herdr pane settles into `idle`, `done`, or `blocked`.
async fn wait_for_herdr_settle(pane_id: &str) -> Result<String> {
    let val = run_herdr_json(&["agent", "wait", pane_id]).await?;
    match extract_agent_status(&val) {
        Some(status) => Ok(status.to_string()),
        None => get_herdr_agent_status(pane_id).await,
    }
}

/// Waits until a Herdr pane reaches a ready (`idle` or `done`) or `blocked` state.
async fn wait_for_herdr_ready_or_blocked(pane_id: &str, timeout_ms: &str) -> Result<String> {
    let val = run_herdr_json(&[
        "agent",
        "wait",
        pane_id,
        "--until",
        "idle",
        "--until",
        "done",
        "--until",
        "blocked",
        "--timeout",
        timeout_ms,
    ])
    .await?;
    match extract_agent_status(&val) {
        Some(status) => Ok(status.to_string()),
        None => get_herdr_agent_status(pane_id).await,
    }
}

/// Waits briefly after pressing Enter for the pane to leave `idle`/`done` into `working` or `blocked`.
/// Intentionally omits `idle` and `done` so a pane starting in `done` does not match immediately.
async fn wait_for_herdr_activation(pane_id: &str, timeout_ms: &str) -> Result<String> {
    let val = run_herdr_json(&[
        "agent",
        "wait",
        pane_id,
        "--until",
        "working",
        "--until",
        "blocked",
        "--timeout",
        timeout_ms,
    ])
    .await?;
    match extract_agent_status(&val) {
        Some(status) => Ok(status.to_string()),
        None => get_herdr_agent_status(pane_id).await,
    }
}

/// Reads and normalizes the current visible terminal viewport of a Herdr pane.
async fn read_herdr_visible_screen(pane_id: &str) -> Result<String> {
    let raw = run_herdr_text(&["agent", "read", pane_id, "--source", "visible"]).await?;
    Ok(normalize_visible_snapshot(&raw))
}

pub(crate) fn normalize_visible_snapshot(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.lines().map(str::trim_end).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extracts distinctive substrings from a prompt to verify it appeared in a TUI input box
/// even when the TUI wraps lines or horizontally scrolls long single-line input.
pub(crate) fn extract_prompt_needles(prompt: &str) -> Vec<String> {
    let norm = collapse_whitespace(prompt);
    if norm.is_empty() {
        return Vec::new();
    }

    let chars: Vec<char> = norm.chars().collect();
    if chars.len() <= 48 {
        return vec![norm];
    }

    let mut needles: Vec<String> = Vec::new();
    let mut push_unique = |candidate: String| {
        let trimmed = candidate.trim().to_string();
        if !trimmed.is_empty() && !needles.contains(&trimmed) {
            needles.push(trimmed);
        }
    };

    // Distinctive RelayPod metadata tokens (e.g. `ack_unread_id="..."`, `message_id="..."`)
    // are unlikely to collide with TUI chrome and stay unique across turns.
    for key in ["ack_unread_id=\"", "message_id=\""] {
        if let Some(start) = norm.find(key) {
            let after_key = &norm[start + key.len()..];
            if let Some(end_quote) = after_key.find('"') {
                let value = &after_key[..end_quote];
                if value.len() >= 4 {
                    push_unique(format!("{key}{value}\""));
                }
            }
        }
    }

    // Tail slice: remains visible when a single-line TUI input scrolls horizontally.
    let tail_start = chars.len().saturating_sub(40);
    let tail_raw: String = chars[tail_start..].iter().collect();
    let tail = tail_raw
        .find(' ')
        .map(|idx| tail_raw[idx + 1..].trim())
        .filter(|s| s.chars().count() >= 16)
        .unwrap_or(tail_raw.trim());
    push_unique(tail.to_string());

    // Head slice: remains visible when a TUI truncates the end of a long input.
    let head_raw: String = chars[..40].iter().collect();
    let head = head_raw
        .rfind(' ')
        .map(|idx| head_raw[..idx].trim())
        .filter(|s| s.chars().count() >= 16)
        .unwrap_or(head_raw.trim());
    push_unique(head.to_string());

    needles
}

/// Returns `true` if `screen` shows newly entered text from `prompt` compared to `baseline`.
pub(crate) fn prompt_visible_on_screen(screen: &str, baseline: &str, prompt: &str) -> bool {
    let norm_screen = collapse_whitespace(screen);
    let norm_baseline = collapse_whitespace(baseline);
    if norm_screen == norm_baseline {
        return false;
    }

    for needle in extract_prompt_needles(prompt) {
        let after = norm_screen.matches(needle.as_str()).count();
        let before = norm_baseline.matches(needle.as_str()).count();
        if after > before {
            return true;
        }
    }

    // Fallback for TUIs that collapse long input into a `[Pasted ...]` chip.
    let screen_lower = norm_screen.to_ascii_lowercase();
    let baseline_lower = norm_baseline.to_ascii_lowercase();
    screen_lower.matches("[pasted").count() > baseline_lower.matches("[pasted").count()
}

const MAX_PEEK_LINES: usize = 16;
const MAX_PEEK_CHARS: usize = 1500;

/// Focuses the given Herdr agent pane so the user can inspect or approve it directly in Herdr.
pub async fn focus_herdr_pane(pane_id: &str) -> Result<()> {
    let trimmed = pane_id.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("pane_id is empty"));
    }
    run_herdr_text(&["agent", "focus", trimmed]).await?;
    Ok(())
}

/// Reads a compact, read-only plain-text peek of the prompt/dialog currently blocking a Herdr pane.
async fn read_herdr_blocked_peek(pane_id: &str) -> Option<String> {
    let raw = match run_herdr_text(&[
        "agent",
        "read",
        pane_id,
        "--source",
        "detection",
        "--lines",
        "20",
    ])
    .await
    {
        Ok(text) if !text.trim().is_empty() => text,
        _ => run_herdr_text(&[
            "agent", "read", pane_id, "--source", "visible", "--lines", "20",
        ])
        .await
        .ok()?,
    };
    format_blocked_peek(&raw)
}

pub(crate) fn format_blocked_peek(raw: &str) -> Option<String> {
    let mut lines: Vec<&str> = Vec::new();
    let mut last_blank = false;
    for line in raw.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            if !lines.is_empty() && !last_blank {
                lines.push("");
                last_blank = true;
            }
        } else {
            lines.push(trimmed_end);
            last_blank = false;
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }

    let start = lines.len().saturating_sub(MAX_PEEK_LINES);
    let mut joined = lines[start..].join("\n");
    if joined.len() > MAX_PEEK_CHARS {
        let mut cut = joined.len() - MAX_PEEK_CHARS;
        while !joined.is_char_boundary(cut) {
            cut += 1;
        }
        if let Some(nl) = joined[cut..].find('\n') {
            cut += nl + 1;
        }
        joined = joined[cut..].trim_start_matches('\n').to_string();
    }
    if joined.trim().is_empty() {
        None
    } else {
        Some(joined)
    }
}

async fn run_herdr_text(args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(resolve_program("herdr"));
    if let Some(path) = resolved_subprocess_path() {
        cmd.env("PATH", path);
    }
    cmd.args(args);
    cmd.kill_on_drop(true);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let redacted = redact_herdr_args(args);
    let output = cmd
        .output()
        .await
        .with_context(|| format!("failed to execute `herdr {redacted}`"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let trimmed_out = stdout.trim();
        return Err(anyhow!(
            "`herdr {redacted}` exited with {:?}: {}",
            output.status.code(),
            if !stderr.is_empty() {
                stderr
            } else {
                trimmed_out.to_string()
            }
        ));
    }

    Ok(stdout)
}

async fn run_herdr_json(args: &[&str]) -> Result<Value> {
    let stdout = run_herdr_text(args).await?;
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Ok(Value::Null);
    }

    let redacted = redact_herdr_args(args);
    serde_json::from_str(trimmed)
        .with_context(|| format!("failed to parse JSON from `herdr {redacted}`: {trimmed}"))
}

/// Builds a Herdr-compliant agent name matching `[a-z][a-z0-9_-]{0,31}` with a `relaypod-` prefix.
pub(crate) fn herdr_agent_name(handle: &str, thread_id: &str) -> String {
    let clean_handle = sanitize_slug(handle);
    let clean_thread = sanitize_slug(thread_id);
    let short_thread: String = clean_thread.chars().take(8).collect();

    // Prefix is "relaypod-" (9 chars). Reserve "-" + short_thread at the end.
    let suffix = if short_thread.is_empty() {
        String::new()
    } else {
        format!("-{short_thread}")
    };
    let max_handle_len = 32usize.saturating_sub("relaypod-".len() + suffix.len());
    let truncated_handle: String = clean_handle
        .chars()
        .take(max_handle_len)
        .collect::<String>()
        .trim_end_matches(['-', '_'])
        .to_string();

    if truncated_handle.is_empty() {
        format!(
            "relaypod{}",
            if suffix.is_empty() { "-agent" } else { &suffix }
        )
    } else {
        format!("relaypod-{truncated_handle}{suffix}")
    }
}

/// Builds a human-readable Herdr tab/workspace label prefixed with `relaypod-`.
pub(crate) fn herdr_tab_label(channel: &str, thread_id: &str) -> String {
    let clean_channel = sanitize_slug(channel);
    let short_thread: String = sanitize_slug(thread_id).chars().take(8).collect();
    if short_thread.is_empty() {
        format!("relaypod-{clean_channel}")
    } else {
        format!("relaypod-{clean_channel}-{short_thread}")
    }
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut last_dash = false;
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' {
            out.push(lower);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches(['-', '_']).to_string()
}

pub(crate) fn extract_pane_id(val: &Value) -> Option<String> {
    val.pointer("/result/root_pane/pane_id")
        .or_else(|| val.pointer("/result/pane/pane_id"))
        .or_else(|| val.pointer("/result/pane_id"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
}

pub(crate) fn extract_tab_id(val: &Value) -> Option<String> {
    val.pointer("/result/tab/tab_id")
        .or_else(|| val.pointer("/result/tab_id"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
}

pub(crate) fn find_workspace_id(val: &Value, selector: &str) -> Option<String> {
    let workspaces = val.pointer("/result/workspaces")?.as_array()?;
    for ws in workspaces {
        let id = ws.get("workspace_id").and_then(|v| v.as_str());
        let label = ws.get("label").and_then(|v| v.as_str());
        if id == Some(selector) || label.is_some_and(|l| l.eq_ignore_ascii_case(selector)) {
            return id.map(ToString::to_string);
        }
    }
    None
}

pub(crate) fn extract_agent_status(val: &Value) -> Option<&str> {
    val.pointer("/result/agent/agent_status")
        .or_else(|| val.pointer("/result/event/data/agent_status"))
        .or_else(|| val.pointer("/result/event/data/final_status"))
        .or_else(|| val.pointer("/result/pane/agent_status"))
        .or_else(|| val.pointer("/result/agent_status"))
        .or_else(|| val.pointer("/result/agent/status"))
        .or_else(|| val.pointer("/result/status"))
        .or_else(|| val.pointer("/status"))
        .and_then(|v| v.as_str())
}

/// Builds a short, single-line, `@`-free trigger prompt for interactive Herdr TUIs.
///
/// Interactive agent TUIs (Codex, Claude Code, Gemini CLI, etc.) treat `@` as a file-mention
/// autocomplete trigger and can misparse leading `/` commands or large multiline pastes.
/// By sending only metadata and instructing the agent to fetch the thread via RelayPod MCP
/// `read_thread`, the agent receives the exact unmodified message without TUI input corruption.
pub(crate) fn build_herdr_trigger_prompt(
    target: &super::ResolvedTarget,
    handle: &str,
    item: &relaypod_core::models::UnreadItem,
    thread_id: &str,
    is_resume: bool,
    has_server_instructions: bool,
    after_message_id: Option<&str>,
) -> String {
    let clean = |s: &str| {
        s.replace(['\r', '\n'], " ")
            .replace('@', "")
            .trim()
            .to_string()
    };
    let handle = clean(handle);
    let channel = clean(&item.channel_name);
    let author = clean(&item.author_handle);
    let message_id = &item.message_id;
    let reply = format_reply_instructions(&channel, thread_id, &item.id);

    if is_resume {
        let after_clause = after_message_id
            .map(clean)
            .filter(|s| !s.is_empty())
            .map(|id| format!(" and after_message_id=\"{id}\""))
            .unwrap_or_default();
        return format!(
            "Follow-up RelayPod message for {handle} in channel {channel} (thread {thread_id}, unread {unread_id}) from {author}. Call RelayPod MCP read_thread with message_id=\"{thread_id}\"{after_clause} and respond to message {message_id}. {reply} Use RelayPod MCP tools.",
            unread_id = item.id,
        );
    }

    let instructions_prefix = format_turn1_instructions_directive(
        has_server_instructions,
        target.instructions_file.as_deref(),
    );

    format!(
        "You are {handle}. {instructions_prefix}New RelayPod message in channel {channel} (thread {thread_id}, unread {unread_id}) from {author}. Call RelayPod MCP read_thread with message_id=\"{thread_id}\" and respond to message {message_id}. {reply} Use RelayPod MCP tools.",
        unread_id = item.id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_valid_relaypod_prefixed_herdr_names() {
        let name = herdr_agent_name("codex-local", "0199a213-81c0-7800-8aa1");
        assert!(name.starts_with("relaypod-"));
        assert!(name.len() <= 32, "name too long: {name}");
        assert!(name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'));
        assert_eq!(name, "relaypod-codex-local-0199a213");

        let long_name = herdr_agent_name(
            "very-long-agent-handle-name-that-exceeds-limit",
            "abcdef1234567890",
        );
        assert!(long_name.starts_with("relaypod-"));
        assert!(long_name.len() <= 32, "name too long: {long_name}");
        assert!(long_name.ends_with("-abcdef12"));

        assert_eq!(
            herdr_tab_label("Backend Ops", "0199a213-81c0"),
            "relaypod-backend-ops-0199a213"
        );
    }

    #[test]
    fn parses_herdr_json_responses() {
        let tab_resp = json!({
            "ok": true,
            "result": {
                "tab": { "tab_id": "w1:t2" },
                "root_pane": { "pane_id": "w1:p5" }
            }
        });
        assert_eq!(extract_pane_id(&tab_resp).as_deref(), Some("w1:p5"));

        let agent_resp = json!({
            "id": "cli:agent:wait",
            "result": {
                "type": "agent_info",
                "agent": { "name": "relaypod-codex-1234", "agent_status": "idle" }
            }
        });
        assert_eq!(extract_agent_status(&agent_resp), Some("idle"));

        let prompt_resp = json!({
            "id": "cli:agent:prompt",
            "result": {
                "type": "agent_prompted",
                "agent": { "name": "relaypod-codex-1234", "agent_status": "blocked" }
            }
        });
        assert_eq!(extract_agent_status(&prompt_resp), Some("blocked"));

        let wait_event_resp = json!({
            "id": "cli:agent:wait",
            "result": {
                "type": "wait_matched",
                "event": {
                    "event": "pane_agent_status_changed",
                    "data": {
                        "type": "pane_agent_status_changed",
                        "pane_id": "w4:p7",
                        "agent_status": "working"
                    }
                }
            }
        });
        assert_eq!(extract_agent_status(&wait_event_resp), Some("working"));

        let legacy_prompt_resp = json!({
            "ok": true,
            "result": {
                "status": "blocked"
            }
        });
        assert_eq!(extract_agent_status(&legacy_prompt_resp), Some("blocked"));

        let ws_list = json!({
            "id": "cli:workspace:list",
            "result": {
                "type": "workspace_list",
                "workspaces": [
                    { "workspace_id": "w1", "label": "main" },
                    { "workspace_id": "w2", "label": "relaypod" }
                ]
            }
        });
        assert_eq!(
            find_workspace_id(&ws_list, "relaypod").as_deref(),
            Some("w2")
        );
        assert_eq!(find_workspace_id(&ws_list, "w1").as_deref(), Some("w1"));
        assert_eq!(find_workspace_id(&ws_list, "missing"), None);
    }

    #[test]
    fn redacts_env_secrets_in_herdr_args() {
        let args = [
            "tab",
            "create",
            "--env",
            "RELAYPOD_TOKEN=rp_super_secret",
            "--env=API_KEY=sk-1234",
            "--label",
            "demo",
        ];
        let redacted = redact_herdr_args(&args);
        assert!(!redacted.contains("rp_super_secret"));
        assert!(!redacted.contains("sk-1234"));
        assert!(redacted.contains("RELAYPOD_TOKEN=<redacted>"));
        assert!(redacted.contains("--env=API_KEY=<redacted>"));
    }

    #[test]
    fn formats_blocked_peek_cleanly() {
        let raw = "\n\n  Allow running command?   \n\n\n  $ cargo test  \n  1. Yes\n  2. No\n\n";
        let peek = format_blocked_peek(raw).unwrap();
        assert_eq!(
            peek,
            "  Allow running command?\n\n  $ cargo test\n  1. Yes\n  2. No"
        );

        assert_eq!(format_blocked_peek("   \n\n  "), None);

        let many: String = (1..=30).map(|i| format!("line {i}\n")).collect();
        let trimmed = format_blocked_peek(&many).unwrap();
        let kept: Vec<&str> = trimmed.lines().collect();
        assert_eq!(kept.len(), MAX_PEEK_LINES);
        assert_eq!(kept.first().copied(), Some("line 15"));
        assert_eq!(kept.last().copied(), Some("line 30"));
    }

    #[test]
    fn herdr_trigger_prompt_is_single_line_and_free_of_at_signs() {
        let target = super::super::ResolvedTarget {
            label: "codex-local".into(),
            runner: super::super::RunnerKind::Herdr,
            agent_type: Some(super::super::AgentType::Codex),
            model: None,
            effort: None,
            permission_level: None,
            url: "http://127.0.0.1:8787".into(),
            token: "rp_test".into(),
            exec: String::new(),
            args: None,
            prompt: None,
            instructions_file: Some(std::path::PathBuf::from("/home/user/team-norms.md")),
            cwd: None,
            global_max_sessions: None,
            max_sessions: None,
            max_consecutive_agent_turns: None,
            auto_ack: false,
            drain_on_start: true,
            cooldown_secs: 0,
            env: Default::default(),
        };
        let item = relaypod_core::models::UnreadItem {
            id: "u1".into(),
            identity_id: "id1".into(),
            message_id: "m2".into(),
            channel_id: "ch1".into(),
            channel_name: "backend".into(),
            parent_id: Some("m1".into()),
            author_handle: "alice".into(),
            body: "@codex-local check /clear\nline 2 with @file.rs".into(),
            reason: relaypod_core::models::UnreadReason::Mention,
            created_at: 0,
            acked_at: None,
        };

        let fresh =
            build_herdr_trigger_prompt(&target, "codex-local", &item, "m1", false, false, None);
        assert!(!fresh.contains('@'), "fresh prompt contained '@': {fresh}");
        assert!(!fresh.contains('\n'), "fresh prompt had newline: {fresh}");
        assert!(fresh.contains("First read your instructions file at /home/user/team-norms.md."));
        assert!(fresh.contains("read_thread with message_id=\"m1\""));
        assert!(!fresh.contains("after_message_id"));
        assert!(fresh.contains("respond to message m2"));
        assert!(fresh.contains("post_message (channel=\"backend\", parent_id=\"m1\")"));
        assert!(fresh.contains("Include ack_unread_id=\"u1\""));
        assert!(!fresh.contains("/clear"));

        let fresh_additive =
            build_herdr_trigger_prompt(&target, "codex-local", &item, "m1", false, true, None);
        assert!(
            !fresh_additive.contains('@'),
            "additive prompt contained '@': {fresh_additive}"
        );
        assert!(
            !fresh_additive.contains('\n'),
            "additive prompt had newline: {fresh_additive}"
        );
        assert!(fresh_additive.contains(
            "First call RelayPod MCP get_instructions to read the server team instructions, then also read your agent instructions file at /home/user/team-norms.md (both apply additively)."
        ));

        let mut server_only_target = target.clone();
        server_only_target.instructions_file = None;
        let fresh_server_only = build_herdr_trigger_prompt(
            &server_only_target,
            "codex-local",
            &item,
            "m1",
            false,
            true,
            None,
        );
        assert!(fresh_server_only.contains(
            "First call RelayPod MCP get_instructions to read the server team instructions."
        ));
        assert!(!fresh_server_only.contains("instructions file"));

        let resume_no_cursor =
            build_herdr_trigger_prompt(&target, "codex-local", &item, "m1", true, true, None);
        assert!(
            !resume_no_cursor.contains('@'),
            "resume prompt contained '@': {resume_no_cursor}"
        );
        assert!(
            !resume_no_cursor.contains('\n'),
            "resume prompt had newline: {resume_no_cursor}"
        );
        assert!(!resume_no_cursor.contains("get_instructions"));
        assert!(!resume_no_cursor.contains("instructions file"));
        assert!(resume_no_cursor.contains("read_thread with message_id=\"m1\" and respond"));
        assert!(!resume_no_cursor.contains("after_message_id"));
        assert!(resume_no_cursor.contains("respond to message m2"));
        assert!(resume_no_cursor.contains("Include ack_unread_id=\"u1\""));

        let resume_delta =
            build_herdr_trigger_prompt(&target, "codex-local", &item, "m1", true, true, Some("m1"));
        assert!(
            !resume_delta.contains('@'),
            "resume delta prompt contained '@': {resume_delta}"
        );
        assert!(
            !resume_delta.contains('\n'),
            "resume delta prompt had newline: {resume_delta}"
        );
        assert!(
            resume_delta.contains("read_thread with message_id=\"m1\" and after_message_id=\"m1\"")
        );
        assert!(resume_delta.contains("respond to message m2"));
    }

    #[test]
    fn recognizes_ready_statuses_for_idle_and_done() {
        assert!(is_ready_status("idle"));
        assert!(is_ready_status("done"));
        assert!(!is_ready_status("working"));
        assert!(!is_ready_status("blocked"));
        assert!(!is_ready_status("unknown"));
    }

    #[test]
    fn normalizes_visible_snapshots_for_quiescence() {
        let a = "Header   \n\n> prompt   \n   \n";
        let b = "Header\n\n> prompt";
        assert_eq!(normalize_visible_snapshot(a), normalize_visible_snapshot(b));
    }

    #[test]
    fn verifies_prompt_visibility_across_wrapping_scrolling_and_resumes() {
        let prompt = "You are agy-local. New RelayPod message in channel backend (thread t1, unread u200) from alice. Call RelayPod MCP read_thread with message_id=\"t1\" and respond to message m200. Reply with post_message (channel=\"backend\", parent_id=\"t1\"). Include ack_unread_id=\"u200\". Use RelayPod MCP tools.";
        let empty_baseline = "Welcome to agy\n> ";

        // Unchanged screen -> false
        assert!(!prompt_visible_on_screen(
            empty_baseline,
            empty_baseline,
            prompt
        ));

        // Wrapped across lines in input box -> true
        let wrapped_screen = "Welcome to agy\n> You are agy-local. New RelayPod message in channel backend\n  Call RelayPod MCP read_thread with message_id=\"t1\"\n  Include ack_unread_id=\"u200\". Use RelayPod MCP tools.";
        assert!(prompt_visible_on_screen(
            wrapped_screen,
            empty_baseline,
            prompt
        ));

        // Horizontally scrolled single-line input showing only tail -> true
        let scrolled_screen =
            "Welcome to agy\n> ...Include ack_unread_id=\"u200\". Use RelayPod MCP tools.";
        assert!(prompt_visible_on_screen(
            scrolled_screen,
            empty_baseline,
            prompt
        ));

        // Resumed pane where turn 1 already shows `Use RelayPod MCP tools.` in history:
        // unrelated spinner/footer change must NOT falsely match turn 2's prompt.
        let resume_baseline = "You: Follow-up ... Include ack_unread_id=\"u100\". Use RelayPod MCP tools.\nAgent: Done!\n> ";
        let unrelated_change = "You: Follow-up ... Include ack_unread_id=\"u100\". Use RelayPod MCP tools.\nAgent: Done!\n> \n12:01";
        assert!(!prompt_visible_on_screen(
            unrelated_change,
            resume_baseline,
            prompt
        ));

        // Once turn 2's prompt actually lands on resumed pane -> true
        let resume_with_turn2 = "You: Follow-up ... Include ack_unread_id=\"u100\". Use RelayPod MCP tools.\nAgent: Done!\n> ...Include ack_unread_id=\"u200\". Use RelayPod MCP tools.";
        assert!(prompt_visible_on_screen(
            resume_with_turn2,
            resume_baseline,
            prompt
        ));

        // Collapsed paste chip fallback -> true
        let pasted_chip_screen = "Welcome to agy\n> [Pasted text #1 +280 chars]";
        assert!(prompt_visible_on_screen(
            pasted_chip_screen,
            empty_baseline,
            prompt
        ));
    }
}
