use anyhow::{anyhow, Context, Result};
use relaypod_core::EffortLevel;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::SystemTime;
use tokio::process::Command;
use tracing::{info, warn};

use crate::split_shell_words;
use crate::supervisor::{resolve_program, resolved_subprocess_path};

/// Specification for spawning an interactive harness TUI forked from a chat session.
#[derive(Debug, Clone)]
pub struct TerminalForkSpec {
    pub program: String,
    pub args: Vec<String>,
    /// Known session ID of the newly forked TUI session (e.g. Claude `--session-id <uuid>`).
    /// `None` for harnesses like Codex whose forked session ID is written to disk after startup.
    pub terminal_session_id: Option<String>,
}

/// Result of forking a TUI session back into chat mode with a delta summary.
#[derive(Debug, Clone)]
pub struct ForkBackResult {
    pub new_session_id: String,
    pub summary: String,
}

/// Returns `true` if the harness supports Chat ⇄ Terminal mode.
pub fn supports_terminal_fork(harness: &str) -> bool {
    matches!(
        harness.trim().to_lowercase().as_str(),
        "claude" | "claude-code" | "codex" | "agy"
    )
}

/// Removes leading `@` from any `@handle`-like tokens so posted delta summaries never
/// accidentally trigger RelayPod mentions, while leaving email addresses (`a@b.com`) intact.
pub fn strip_mentions(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let prev_is_word = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'_'
                    || bytes[i - 1] == b'-');
            let next_is_handle = i + 1 < bytes.len()
                && (bytes[i + 1].is_ascii_alphanumeric()
                    || bytes[i + 1] == b'_'
                    || bytes[i + 1] == b'-');
            if !prev_is_word && next_is_handle {
                // Skip the '@' so RelayPod's extract_mentions will not match.
                i += 1;
                continue;
            }
        }
        // Safe because we only inspect ASCII '@' and advance by full UTF-8 char otherwise.
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

/// Builds the interactive TUI command to fork (or start) a harness session in a PTY.
pub fn build_terminal_fork_command(
    harness: &str,
    existing_session_id: Option<&str>,
    cwd: &str,
    model: Option<&str>,
    effort: Option<EffortLevel>,
    extra_args: Option<&str>,
) -> Result<TerminalForkSpec> {
    let normalized = harness.trim().to_lowercase();
    let extra: Vec<String> = extra_args
        .map(split_shell_words)
        .unwrap_or_default();

    match normalized.as_str() {
        "claude" | "claude-code" => {
            let new_sid = uuid::Uuid::new_v4().to_string();
            let mut args = Vec::new();
            if let Some(s1) = existing_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("--resume".to_string());
                args.push(s1.to_string());
                args.push("--fork-session".to_string());
            }
            args.push("--session-id".to_string());
            args.push(new_sid.clone());
            if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
                if !extra.iter().any(|a| a == "--model" || a.starts_with("--model=")) {
                    args.push("--model".to_string());
                    args.push(m.to_string());
                }
            }
            if let Some(e) = effort {
                if !extra.iter().any(|a| a == "--effort" || a.starts_with("--effort=")) {
                    args.push("--effort".to_string());
                    args.push(e.as_str().to_string());
                }
            }
            args.extend(extra);
            Ok(TerminalForkSpec {
                program: resolve_program("claude").to_string_lossy().into_owned(),
                args,
                terminal_session_id: Some(new_sid),
            })
        }
        "codex" => {
            let mut args = Vec::new();
            if let Some(s1) = existing_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("fork".to_string());
                args.push(s1.to_string());
            }
            args.push("-C".to_string());
            args.push(cwd.to_string());
            if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
                if !extra
                    .iter()
                    .any(|a| a == "-m" || a == "--model" || a.starts_with("--model="))
                {
                    args.push("-m".to_string());
                    args.push(m.to_string());
                }
            }
            args.extend(extra);
            Ok(TerminalForkSpec {
                program: resolve_program("codex").to_string_lossy().into_owned(),
                args,
                terminal_session_id: None,
            })
        }
        "agy" => {
            let existing = existing_session_id
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string);
            let mut args = Vec::new();
            if let Some(ref s1) = existing {
                args.push("--resume".to_string());
                args.push(s1.clone());
            }
            if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
                if !extra.iter().any(|a| a == "--model" || a.starts_with("--model=")) {
                    args.push("--model".to_string());
                    args.push(m.to_string());
                }
            }
            if let Some(e) = effort {
                if !extra
                    .iter()
                    .any(|a| a == "--effort" || a.starts_with("--effort="))
                {
                    args.push("--effort".to_string());
                    args.push(e.as_str().to_string());
                }
            }
            args.extend(extra);
            Ok(TerminalForkSpec {
                program: resolve_program("agy").to_string_lossy().into_owned(),
                args,
                terminal_session_id: existing,
            })
        }
        other => Err(anyhow!(
            "Terminal mode is currently supported for Claude Code, Codex, and Antigravity (got '{other}')"
        )),
    }
}

/// Searches `~/.codex/sessions` (or `$CODEX_HOME/sessions`) for the most recently modified
/// rollout JSONL file created/updated at or after `since`, returning its session UUID.
pub fn discover_newest_codex_session_id(
    since: SystemTime,
    exclude_session_id: Option<&str>,
) -> Option<String> {
    let codex_home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".codex")))?;
    let sessions_dir = codex_home.join("sessions");
    if !sessions_dir.is_dir() {
        return None;
    }

    let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
    collect_jsonl_files(&sessions_dir, since, &mut candidates);
    // Sort newest first
    candidates.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, path) in candidates {
        if let Some(sid) = extract_codex_session_id_from_path_or_file(&path) {
            if exclude_session_id.is_some_and(|ex| ex == sid) {
                continue;
            }
            return Some(sid);
        }
    }
    None
}

fn collect_jsonl_files(dir: &Path, since: SystemTime, out: &mut Vec<(SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_files(&path, since, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified >= since {
                        out.push((modified, path));
                    }
                }
            }
        }
    }
}

fn extract_codex_session_id_from_path_or_file(path: &Path) -> Option<String> {
    // 1. Try reading the first line's JSON metadata (`payload.id` or `id`).
    if let Ok(content) = std::fs::read_to_string(path) {
        if let Some(first_line) = content.lines().next() {
            if let Ok(val) = serde_json::from_str::<Value>(first_line) {
                for ptr in ["/payload/id", "/id", "/session_id", "/thread_id"] {
                    if let Some(id) = val.pointer(ptr).and_then(|v| v.as_str()) {
                        if !id.is_empty() {
                            return Some(id.to_string());
                        }
                    }
                }
            }
        }
    }
    // 2. Fallback: parse trailing UUID from filename `rollout-<ts>-<uuid>.jsonl`.
    let stem = path.file_stem()?.to_str()?;
    // A standard UUID is 36 chars (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`).
    if stem.len() >= 36 {
        let tail = &stem[stem.len() - 36..];
        if uuid::Uuid::parse_str(tail).is_ok() {
            return Some(tail.to_string());
        }
    }
    None
}

const DELTA_SUMMARY_PROMPT: &str = "\
We are switching this session back from the interactive terminal into the RelayPod chat thread. \
Write a concise summary of what was discussed, investigated, changed, or decided during this terminal session so the chat thread has full context. \
IMPORTANT: Do NOT include any @mentions (never place '@' before any names or handles).";

/// Forks a terminal session (`terminal_session_id`) back into a brand-new chat session
/// while generating a mention-free delta summary of the terminal discussion.
pub async fn fork_terminal_session_to_chat(
    harness: &str,
    terminal_session_id: &str,
    cwd: &str,
    model: Option<&str>,
) -> Result<ForkBackResult> {
    let normalized = harness.trim().to_lowercase();
    match normalized.as_str() {
        "claude" | "claude-code" => {
            fork_back_claude(terminal_session_id, cwd, model).await
        }
        "codex" => fork_back_codex(terminal_session_id, cwd, model).await,
        "agy" => fork_back_agy(terminal_session_id, cwd, model).await,
        other => Err(anyhow!(
            "Switching back to chat is not supported for harness '{other}'"
        )),
    }
}

async fn fork_back_claude(
    terminal_session_id: &str,
    cwd: &str,
    model: Option<&str>,
) -> Result<ForkBackResult> {
    let mut cmd = Command::new(resolve_program("claude"));
    if let Some(path) = resolved_subprocess_path() {
        cmd.env("PATH", path);
    }
    cmd.current_dir(cwd)
        .arg("-p")
        .arg("--output-format")
        .arg("json")
        .arg("--resume")
        .arg(terminal_session_id)
        .arg("--fork-session");
    if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
        cmd.arg("--model").arg(m);
    }
    cmd.arg(DELTA_SUMMARY_PROMPT)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    info!(
        terminal_session_id = %terminal_session_id,
        cwd = %cwd,
        "Forking Claude terminal session back to chat with delta summary"
    );

    let output = cmd
        .output()
        .await
        .context("failed to run `claude -p --resume --fork-session`")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        return Err(anyhow!(
            "claude fork-back failed (exit {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    let (new_sid, raw_summary) = parse_claude_json_output(&stdout)
        .unwrap_or_else(|| (terminal_session_id.to_string(), stdout.trim().to_string()));
    let summary = sanitize_delta_summary(&raw_summary);
    Ok(ForkBackResult {
        new_session_id: new_sid,
        summary,
    })
}

async fn fork_back_codex(
    terminal_session_id: &str,
    cwd: &str,
    model: Option<&str>,
) -> Result<ForkBackResult> {
    // Use `codex exec resume <S2> --json` to generate the delta summary and capture the session ID.
    let mut cmd = Command::new(resolve_program("codex"));
    if let Some(path) = resolved_subprocess_path() {
        cmd.env("PATH", path);
    }
    cmd.current_dir(cwd)
        .arg("exec")
        .arg("resume")
        .arg(terminal_session_id)
        .arg("--json");
    if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
        cmd.arg("-m").arg(m);
    }
    cmd.arg(DELTA_SUMMARY_PROMPT)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    info!(
        terminal_session_id = %terminal_session_id,
        cwd = %cwd,
        "Forking Codex terminal session back to chat with delta summary"
    );

    let output = cmd
        .output()
        .await
        .context("failed to run `codex exec resume`")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        warn!(
            stderr = %stderr.trim(),
            "codex exec resume failed when switching back to chat"
        );
        return Err(anyhow!(
            "codex fork-back failed (exit {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    let (new_sid, raw_summary) = parse_codex_jsonl_output(&stdout)
        .unwrap_or_else(|| (terminal_session_id.to_string(), stdout.trim().to_string()));
    let summary = sanitize_delta_summary(&raw_summary);
    Ok(ForkBackResult {
        new_session_id: new_sid,
        summary,
    })
}

async fn fork_back_agy(
    terminal_session_id: &str,
    cwd: &str,
    model: Option<&str>,
) -> Result<ForkBackResult> {
    let mut cmd = Command::new(resolve_program("agy"));
    if let Some(path) = resolved_subprocess_path() {
        cmd.env("PATH", path);
    }
    cmd.current_dir(cwd)
        .arg("-p")
        .arg("--output-format")
        .arg("json")
        .arg("--resume")
        .arg(terminal_session_id);
    if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
        cmd.arg("--model").arg(m);
    }
    cmd.arg(DELTA_SUMMARY_PROMPT)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    info!(
        terminal_session_id = %terminal_session_id,
        cwd = %cwd,
        "Summarizing Antigravity terminal session before switching back to chat"
    );

    let output = cmd
        .output()
        .await
        .context("failed to run `agy -p --resume`")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        warn!(
            stderr = %stderr.trim(),
            "agy -p --resume failed when switching back to chat"
        );
        return Err(anyhow!(
            "agy switch-back failed (exit {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    let (new_sid, raw_summary) = parse_agy_json_output(&stdout, terminal_session_id);
    let summary = sanitize_delta_summary(&raw_summary);
    Ok(ForkBackResult {
        new_session_id: new_sid,
        summary,
    })
}

fn parse_agy_json_output(stdout: &str, fallback_sid: &str) -> (String, String) {
    let trimmed = stdout.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        let sid = val
            .get("session_id")
            .or_else(|| val.get("conversation_id"))
            .or_else(|| val.get("conversationId"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback_sid)
            .to_string();
        let text = val
            .get("result")
            .or_else(|| val.get("response"))
            .or_else(|| val.get("text"))
            .or_else(|| val.get("content"))
            .and_then(|v| v.as_str())
            .unwrap_or(trimmed)
            .to_string();
        return (sid, text);
    }
    (fallback_sid.to_string(), trimmed.to_string())
}

fn parse_claude_json_output(stdout: &str) -> Option<(String, String)> {
    // Claude `-p --output-format json` emits a single JSON object (or JSONL ending with result).
    for line in stdout.lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            let sid = val
                .get("session_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let result = val
                .get("result")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            if let (Some(s), Some(r)) = (sid, result) {
                return Some((s, r));
            }
        }
    }
    None
}

fn parse_codex_jsonl_output(stdout: &str) -> Option<(String, String)> {
    let mut thread_id: Option<String> = None;
    let mut last_message: Option<String> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if thread_id.is_none() {
            for ptr in ["/thread_id", "/thread/id", "/session_id"] {
                if let Some(id) = val.pointer(ptr).and_then(|v| v.as_str()) {
                    if !id.is_empty() {
                        thread_id = Some(id.to_string());
                        break;
                    }
                }
            }
        }
        // Extract agent message text from item.completed events
        if val.get("type").and_then(|v| v.as_str()) == Some("item.completed") {
            if let Some(text) = val
                .pointer("/item/text")
                .and_then(|v| v.as_str())
                .or_else(|| val.pointer("/item/content/0/text").and_then(|v| v.as_str()))
            {
                if !text.trim().is_empty() {
                    last_message = Some(text.trim().to_string());
                }
            }
        }
    }

    match (thread_id, last_message) {
        (Some(tid), Some(msg)) => Some((tid, msg)),
        (None, Some(msg)) => Some((String::new(), msg)),
        _ => None,
    }
}

fn sanitize_delta_summary(raw: &str) -> String {
    let cleaned = strip_mentions(raw.trim());
    if cleaned.is_empty() {
        "Switched session back from terminal to chat mode.".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relaypod_core::auth::extract_mentions;

    #[test]
    fn strip_mentions_removes_handles_but_preserves_emails() {
        let input = "Discussed with @claude-local and @alice_1 about foo@bar.com. Next: @codex.";
        let sanitized = strip_mentions(input);
        assert!(extract_mentions(&sanitized).is_empty());
        assert!(sanitized.contains("foo@bar.com"));
        assert!(sanitized.contains("claude-local"));
        assert!(sanitized.contains("alice_1"));
    }

    #[test]
    fn builds_claude_fork_command_with_pregenerated_session_id() {
        let spec = build_terminal_fork_command(
            "claude",
            Some("sess-old-123"),
            "/tmp/project",
            Some("claude-opus-4-6"),
            Some(EffortLevel::High),
            None,
        )
        .unwrap();

        assert!(spec.terminal_session_id.is_some());
        let new_sid = spec.terminal_session_id.unwrap();
        assert!(uuid::Uuid::parse_str(&new_sid).is_ok());
        assert!(spec.args.contains(&"--resume".to_string()));
        assert!(spec.args.contains(&"sess-old-123".to_string()));
        assert!(spec.args.contains(&"--fork-session".to_string()));
        assert!(spec.args.contains(&"--session-id".to_string()));
        assert!(spec.args.contains(&new_sid));
    }

    #[test]
    fn builds_codex_fork_command() {
        let spec = build_terminal_fork_command(
            "codex",
            Some("0199a213-81c0-7000-8000-000000000001"),
            "/tmp/project",
            Some("gpt-5.3-codex"),
            None,
            None,
        )
        .unwrap();

        assert!(spec.terminal_session_id.is_none());
        assert_eq!(spec.args[0], "fork");
        assert_eq!(spec.args[1], "0199a213-81c0-7000-8000-000000000001");
        assert!(spec.args.contains(&"-C".to_string()));
        assert!(spec.args.contains(&"/tmp/project".to_string()));
    }

    #[test]
    fn builds_agy_terminal_command() {
        let spec = build_terminal_fork_command(
            "agy",
            Some("conv-123"),
            "/tmp/project",
            Some("gemini-4-neon"),
            Some(EffortLevel::Medium),
            None,
        )
        .unwrap();

        assert_eq!(spec.terminal_session_id.as_deref(), Some("conv-123"));
        assert!(spec.args.contains(&"--resume".to_string()));
        assert!(spec.args.contains(&"conv-123".to_string()));
        assert!(spec.args.contains(&"--model".to_string()));
        assert!(spec.args.contains(&"gemini-4-neon".to_string()));
        assert!(spec.args.contains(&"--effort".to_string()));
        assert!(spec.args.contains(&"medium".to_string()));
    }
}
