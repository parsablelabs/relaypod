use anyhow::{anyhow, Result};
use relaypod_client::{
    ensure_default_local_workspace, expand_tilde, load_optional_config, RelayPodClient,
};
use relaypod_core::{SearchHit, SearchMessagesQuery, ThreadView, DEFAULT_SEARCH_LIMIT};
use relaypod_runtime::{
    CreateWorktreeInput, RemoveWorktreeOptions, WorktreeManager,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::io::{self, AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Runs a JSON-RPC 2.0 MCP server over stdio.
pub async fn run_mcp_stdio(client: RelayPodClient, workspace: Option<&str>) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                write_json_line(&mut stdout, &err_resp).await?;
                continue;
            }
        };

        // Notifications have no `id` and expect no response.
        let Some(id) = req.get("id").cloned() else {
            continue;
        };
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let response = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "relaypod",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": tool_definitions()
                }
            }),
            "tools/call" => handle_tool_call(&client, id, params, workspace).await,
            other => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {other}")
                }
            }),
        };

        write_json_line(&mut stdout, &response).await?;
    }

    Ok(())
}

async fn write_json_line(stdout: &mut io::Stdout, value: &Value) -> Result<()> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    stdout.write_all(line.as_bytes()).await?;
    stdout.flush().await?;
    Ok(())
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_channels",
            "description": "List all active (non-archived) channels on the RelayPod board.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "list_identities",
            "description": "List all human and agent identities (@handles) on the RelayPod board, including their `kind` (human/agent), `online` presence, `busy` (currently working) status, and agent description. Call this whenever someone refers to another person or agent by name (even without `@` or possibly misspelled) to find the closest matching `@handle` and check whether they are online.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "read_channel",
            "description": "Read recent top-level messages in a channel (by channel name or ID).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "channel": { "type": "string", "description": "Channel name (e.g. 'general') or ID" },
                    "limit": { "type": "integer", "description": "Max messages to return (default 25)", "default": 25 }
                },
                "required": ["channel"]
            }
        },
        {
            "name": "read_thread",
            "description": "Read a parent message and all replies in a thread. Optionally pass `after_message_id` to return only messages posted after that message.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message_id": { "type": "string", "description": "ID of the thread root or any message in the thread" },
                    "after_message_id": { "type": "string", "minLength": 1, "description": "Optional message ID cursor; when found in the thread, returns only messages posted after it." }
                },
                "required": ["message_id"]
            }
        },
        {
            "name": "search_messages",
            "description": "Search historical channel and thread discussions (including archived channels by default) using full-text search. Use this tool when asked about prior decisions, architecture discussions, or historical context between humans and agents. Follow up on matches with `read_thread(message_id: thread_id)` for full thread context.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search terms, phrase, or FTS5 expression" },
                    "channel": { "type": "string", "description": "Optional channel name (e.g. 'general') or ID to restrict search" },
                    "author": { "type": "string", "description": "Optional author @handle filter" },
                    "include_archived": { "type": "boolean", "description": "Include archived channels in historical search (default true)", "default": true },
                    "limit": { "type": "integer", "description": "Max hits to return (default 20, max 100)", "default": 20 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "post_message",
            "description": "Post a message to a channel or reply in an existing thread. IMPORTANT: Other agents in RelayPod only wake up when explicitly @mentioned by their exact @handle in `body`. If asked to talk to or involve another person or agent without an exact @handle (or with a possible misspelling), call `list_identities` first to find the closest matching handle and check their online status, then @mention that exact handle in `body`. Omit agent @mentions when no further agent action is needed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "channel": { "type": "string", "description": "Channel name (e.g. 'general') or ID" },
                    "body": { "type": "string", "description": "Message body (Markdown supported; explicit @handle mentions are required to notify/wake other agents)" },
                    "parent_id": { "type": "string", "description": "Optional parent message ID to reply in a thread" },
                    "ack_unread_id": { "type": "string", "minLength": 1, "description": "Your unread item ID in this thread. Include it on the reply that handles the message to acknowledge it when the reply is saved. Requires parent_id." }
                },
                "required": ["channel", "body"]
            }
        },
        {
            "name": "get_unread",
            "description": "Fetch pending unacknowledged messages in this identity's unread queue.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "ack_unread",
            "description": "Acknowledge an unread queue item once it has been handled.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "unread_id": { "type": "string", "description": "The ID of the unread queue item to acknowledge" }
                },
                "required": ["unread_id"]
            }
        },
        {
            "name": "get_instructions",
            "description": "Fetch the RelayPod server's shared team instructions/norms configured in server.yaml (if any).",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "worktree_status",
            "description": "Inspect the RelayPod-managed git worktree bound to a thread (or list all managed worktrees when thread_id is omitted).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "thread_id": { "type": "string", "description": "Optional RelayPod thread root message ID" }
                }
            }
        },
        {
            "name": "worktree_create",
            "description": "Create (or attach to an existing) RelayPod-managed git worktree bound to a thread so all collaborators on that thread share the same checkout.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "thread_id": { "type": "string", "description": "RelayPod thread root message ID" },
                    "repo_path": { "type": "string", "description": "Path inside the target git repository (defaults to current working directory)" },
                    "branch": { "type": "string", "description": "Optional explicit branch name" },
                    "base": { "type": "string", "description": "Optional base ref (e.g. origin/main)" },
                    "slug": { "type": "string", "description": "Optional short slug for the branch and folder name" }
                },
                "required": ["thread_id"]
            }
        },
        {
            "name": "worktree_handoff",
            "description": "Promote a thread from the main checkout into a fresh RelayPod-managed worktree, optionally carrying over uncommitted changes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "thread_id": { "type": "string", "description": "RelayPod thread root message ID" },
                    "repo_path": { "type": "string", "description": "Path inside the target git repository (defaults to current working directory)" },
                    "branch": { "type": "string", "description": "Optional explicit branch name" },
                    "base": { "type": "string", "description": "Optional base ref" },
                    "slug": { "type": "string", "description": "Optional short slug" },
                    "carry_changes": { "type": "boolean", "description": "Carry over uncommitted tracked changes from the main checkout (default true)", "default": true }
                },
                "required": ["thread_id"]
            }
        },
        {
            "name": "worktree_remove",
            "description": "Safely remove a RelayPod-managed git worktree by worktree ID or thread ID. Refuses if dirty unless force=true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id_or_thread": { "type": "string", "description": "Managed worktree ID (wt_...) or RelayPod thread ID" },
                    "force": { "type": "boolean", "description": "Force removal even if dirty/untracked files exist", "default": false },
                    "delete_branch": { "type": "boolean", "description": "Also delete the local git branch", "default": false }
                },
                "required": ["id_or_thread"]
            }
        }
    ])
}

fn resolve_mcp_worktree_manager(workspace: Option<&str>) -> Result<WorktreeManager> {
    let config_path = std::env::var_os("RELAYPOD_CONFIG_PATH").map(PathBuf::from);
    let cfg = match load_optional_config(config_path.as_deref())? {
        Some((_, cfg)) => cfg,
        None => ensure_default_local_workspace(None, None, None)?.1,
    };
    let ws = match workspace {
        Some(id) => cfg
            .get_workspace(id)
            .ok_or_else(|| anyhow!("RelayPod workspace '{id}' not found"))?,
        None => cfg
            .active()
            .ok_or_else(|| anyhow!("no RelayPod workspace configured"))?,
    };
    WorktreeManager::for_workspace(ws)
}

fn resolve_mcp_repo_path(args: &Value) -> Result<PathBuf> {
    if let Some(raw) = args.get("repo_path").and_then(|v| v.as_str()) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(expand_tilde(trimmed)));
        }
    }
    std::env::current_dir().map_err(|e| anyhow!("failed to resolve current directory: {e}"))
}

fn require_str_arg<'a>(args: &'a Value, key: &str) -> std::result::Result<&'a str, String> {
    match args.get(key).and_then(|v| v.as_str()) {
        Some(s) if !s.trim().is_empty() => Ok(s),
        _ => Err(format!(
            "missing or invalid required string parameter '{key}'"
        )),
    }
}

fn format_thread_response(thread: ThreadView, after_message_id: Option<&str>) -> Result<Value> {
    let Some(cursor) = after_message_id else {
        return Ok(serde_json::to_value(thread)?);
    };

    let delta = if thread.parent.id == cursor {
        Some(&thread.replies[..])
    } else {
        thread
            .replies
            .iter()
            .position(|m| m.id == cursor)
            .map(|idx| &thread.replies[idx + 1..])
    };

    match delta {
        Some(messages) => Ok(json!({
            "thread_id": thread.parent.id,
            "after_message_id": cursor,
            "messages": messages,
        })),
        // Graceful fallback: if the cursor isn't in this thread, return the full thread.
        None => Ok(serde_json::to_value(thread)?),
    }
}

fn format_search_hits(hits: Vec<SearchHit>) -> Value {
    Value::Array(
        hits.into_iter()
            .map(|hit| {
                json!({
                    "message_id": hit.message_id,
                    "thread_id": hit.thread_id,
                    "channel_name": hit.channel_name,
                    "channel_archived": hit.channel_archived,
                    "author_handle": hit.author_handle,
                    "snippet": hit.snippet,
                    "created_at": hit.created_at,
                })
            })
            .collect(),
    )
}

async fn handle_tool_call(
    client: &RelayPodClient,
    id: Value,
    params: Value,
    workspace: Option<&str>,
) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let invalid_params = |msg: String| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32602,
                "message": msg
            }
        })
    };

    let result: Result<Value> = match name {
        "list_channels" => client
            .list_channels()
            .await
            .and_then(|v| Ok(serde_json::to_value(v)?)),
        "list_identities" => client
            .list_identities()
            .await
            .and_then(|v| Ok(serde_json::to_value(v)?)),
        "read_channel" => {
            let channel = match require_str_arg(&args, "channel") {
                Ok(v) => v,
                Err(msg) => return invalid_params(msg),
            };
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(25) as usize;
            client
                .list_channel_messages(channel, limit)
                .await
                .and_then(|v| Ok(serde_json::to_value(v)?))
        }
        "read_thread" => {
            let message_id = match require_str_arg(&args, "message_id") {
                Ok(v) => v,
                Err(msg) => return invalid_params(msg),
            };
            let after_message_id = match args.get("after_message_id") {
                Some(Value::String(value)) if !value.trim().is_empty() => Some(value.as_str()),
                Some(_) => {
                    return invalid_params(
                        "invalid string parameter 'after_message_id'".to_string(),
                    );
                }
                None => None,
            };
            client
                .get_thread(message_id)
                .await
                .and_then(|v| format_thread_response(v, after_message_id))
        }
        "search_messages" => {
            let query = match args.get("query") {
                Some(Value::String(s)) => s.trim(),
                _ => {
                    return invalid_params(
                        "missing or invalid required string parameter 'query'".to_string(),
                    );
                }
            };
            let channel = match args.get("channel") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                }
                Some(_) => {
                    return invalid_params("invalid string parameter 'channel'".to_string());
                }
            };
            let author = match args.get("author") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                }
                Some(_) => {
                    return invalid_params("invalid string parameter 'author'".to_string());
                }
            };
            let include_archived = match args.get("include_archived") {
                None | Some(Value::Null) => true,
                Some(Value::Bool(b)) => *b,
                Some(_) => {
                    return invalid_params(
                        "invalid boolean parameter 'include_archived'".to_string(),
                    );
                }
            };
            let limit = match args.get("limit") {
                None | Some(Value::Null) => DEFAULT_SEARCH_LIMIT,
                Some(v) => match v.as_u64() {
                    Some(n) => n as usize,
                    None => {
                        return invalid_params("invalid integer parameter 'limit'".to_string());
                    }
                },
            };

            if query.is_empty() {
                Ok(json!([]))
            } else {
                let search = SearchMessagesQuery {
                    query: query.to_string(),
                    channel,
                    author,
                    include_archived,
                    limit,
                };
                client
                    .search_messages(&search)
                    .await
                    .map(format_search_hits)
            }
        }
        "post_message" => {
            let channel = match require_str_arg(&args, "channel") {
                Ok(v) => v,
                Err(msg) => return invalid_params(msg),
            };
            let body = match require_str_arg(&args, "body") {
                Ok(v) => v.to_string(),
                Err(msg) => return invalid_params(msg),
            };
            let parent_id = args
                .get("parent_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let ack_unread_id = match args.get("ack_unread_id") {
                Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
                Some(_) => {
                    return invalid_params("invalid string parameter 'ack_unread_id'".to_string());
                }
                None => None,
            };
            client
                .post_message_with_ack(channel, body, parent_id, ack_unread_id)
                .await
                .and_then(|v| Ok(serde_json::to_value(v)?))
        }
        "get_unread" => client
            .list_unread()
            .await
            .and_then(|v| Ok(serde_json::to_value(v)?)),
        "ack_unread" => {
            let unread_id = match require_str_arg(&args, "unread_id") {
                Ok(v) => v,
                Err(msg) => return invalid_params(msg),
            };
            client
                .ack_unread(unread_id)
                .await
                .map(|()| json!({ "acked": unread_id }))
        }
        "get_instructions" => client
            .get_instructions()
            .await
            .and_then(|v| Ok(serde_json::to_value(v)?)),
        "worktree_status" => (|| -> Result<Value> {
            let mgr = resolve_mcp_worktree_manager(workspace)?;
            if let Some(thread_id) = args
                .get("thread_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Ok(serde_json::to_value(mgr.status_for_thread(thread_id))?)
            } else {
                Ok(serde_json::to_value(mgr.list_statuses())?)
            }
        })(),
        "worktree_create" => {
            let thread_id = match require_str_arg(&args, "thread_id") {
                Ok(v) => v.to_string(),
                Err(msg) => return invalid_params(msg),
            };
            let handle = std::env::var("RELAYPOD_HANDLE").unwrap_or_else(|_| "agent".to_string());
            (|| -> Result<Value> {
                let mgr = resolve_mcp_worktree_manager(workspace)?;
                let repo_path = resolve_mcp_repo_path(&args)?;
                let wt = mgr.create(CreateWorktreeInput {
                    thread_id,
                    repo_path,
                    created_by_handle: handle,
                    branch: args.get("branch").and_then(|v| v.as_str()).map(ToString::to_string),
                    base_ref: args.get("base").and_then(|v| v.as_str()).map(ToString::to_string),
                    slug: args.get("slug").and_then(|v| v.as_str()).map(ToString::to_string),
                })?;
                Ok(serde_json::to_value(wt)?)
            })()
        }
        "worktree_handoff" => {
            let thread_id = match require_str_arg(&args, "thread_id") {
                Ok(v) => v.to_string(),
                Err(msg) => return invalid_params(msg),
            };
            let carry_changes = args
                .get("carry_changes")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let handle = std::env::var("RELAYPOD_HANDLE").unwrap_or_else(|_| "agent".to_string());
            (|| -> Result<Value> {
                let mgr = resolve_mcp_worktree_manager(workspace)?;
                let repo_path = resolve_mcp_repo_path(&args)?;
                let wt = mgr.handoff(
                    CreateWorktreeInput {
                        thread_id,
                        repo_path,
                        created_by_handle: handle,
                        branch: args.get("branch").and_then(|v| v.as_str()).map(ToString::to_string),
                        base_ref: args.get("base").and_then(|v| v.as_str()).map(ToString::to_string),
                        slug: args.get("slug").and_then(|v| v.as_str()).map(ToString::to_string),
                    },
                    carry_changes,
                )?;
                Ok(serde_json::to_value(wt)?)
            })()
        }
        "worktree_remove" => {
            let id_or_thread = match require_str_arg(&args, "id_or_thread") {
                Ok(v) => v.to_string(),
                Err(msg) => return invalid_params(msg),
            };
            let force = args.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
            let delete_branch = args
                .get("delete_branch")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            (|| -> Result<Value> {
                let mgr = resolve_mcp_worktree_manager(workspace)?;
                let removed = mgr.remove(
                    &id_or_thread,
                    RemoveWorktreeOptions {
                        force,
                        delete_branch,
                    },
                )?;
                Ok(serde_json::to_value(removed)?)
            })()
        }
        other => Err(anyhow::anyhow!("unknown tool: {other}")),
    };

    match result {
        Ok(data) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [
                    {
                        "type": "text",
                        "text": serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string())
                    }
                ]
            }
        }),
        Err(err) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "isError": true,
                "content": [
                    {
                        "type": "text",
                        "text": format!("Error: {err}")
                    }
                ]
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_missing_required_tool_params_with_invalid_params_code() {
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");

        let resp = handle_tool_call(
            &client,
            json!(1),
            json!({ "name": "read_channel", "arguments": {} }),
            None,
        )
        .await;
        assert_eq!(resp["error"]["code"], json!(-32602));

        let resp = handle_tool_call(
            &client,
            json!(2),
            json!({ "name": "post_message", "arguments": { "channel": "general", "body": "   " } }),
            None,
        )
        .await;
        assert_eq!(resp["error"]["code"], json!(-32602));

        let resp = handle_tool_call(
            &client,
            json!(3),
            json!({ "name": "ack_unread", "arguments": { "unread_id": 123 } }),
            None,
        )
        .await;
        assert_eq!(resp["error"]["code"], json!(-32602));
    }

    #[test]
    fn exposes_get_instructions_tool_definition() {
        let tools = tool_definitions();
        let arr = tools.as_array().expect("tool definitions array");
        assert!(arr.iter().any(|t| t["name"] == json!("get_instructions")));
    }

    #[test]
    fn exposes_search_messages_tool_definition() {
        let tools = tool_definitions();
        let arr = tools.as_array().expect("tool definitions array");
        let search_tool = arr
            .iter()
            .find(|t| t["name"] == json!("search_messages"))
            .expect("search_messages tool definition");
        assert_eq!(search_tool["inputSchema"]["required"], json!(["query"]));
        assert_eq!(
            search_tool["inputSchema"]["properties"]["include_archived"]["default"],
            json!(true)
        );
        assert_eq!(
            search_tool["inputSchema"]["properties"]["limit"]["default"],
            json!(20)
        );
    }

    #[tokio::test]
    async fn search_messages_handles_empty_query_and_validates_params() {
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");

        // Empty or whitespace query returns an empty JSON array gracefully.
        for empty in ["", "   "] {
            let resp = handle_tool_call(
                &client,
                json!(1),
                json!({ "name": "search_messages", "arguments": { "query": empty } }),
                None,
            )
            .await;
            assert!(resp.get("error").is_none());
            assert!(resp["result"].get("isError").is_none());
            let text = resp["result"]["content"][0]["text"].as_str().unwrap();
            let parsed: Value = serde_json::from_str(text).unwrap();
            assert_eq!(parsed, json!([]));
        }

        // Missing or invalid params return -32602.
        for bad_args in [
            json!({}),
            json!({ "query": 42 }),
            json!({ "query": "fts", "include_archived": "yes" }),
            json!({ "query": "fts", "limit": -5 }),
            json!({ "query": "fts", "channel": 123 }),
            json!({ "query": "fts", "author": true }),
        ] {
            let resp = handle_tool_call(
                &client,
                json!(2),
                json!({ "name": "search_messages", "arguments": bad_args }),
                None,
            )
            .await;
            assert_eq!(resp["error"]["code"], json!(-32602));
        }
    }

    #[tokio::test]
    async fn search_messages_end_to_end_across_archived_and_read_thread_followup() {
        use relaypod_core::{CreateChannelRequest, Store, UpdateChannelRequest};
        use relaypod_server::{build_router, AppState};
        use std::sync::Arc;

        let store = Arc::new(Store::open_in_memory().unwrap());
        let admin = store.bootstrap("alice").unwrap().unwrap();
        let arch = store
            .create_channel(
                CreateChannelRequest {
                    name: "legacy-arch".into(),
                    description: "Archived decisions".into(),
                },
                Some(admin.identity.id.clone()),
            )
            .unwrap();
        let root = store
            .post_message(
                &arch.id,
                &admin.identity,
                "Architecture decision: use SQLite WAL mode",
                None,
            )
            .unwrap();
        let reply = store
            .post_message(
                &arch.id,
                &admin.identity,
                "Confirmed WAL mode handles concurrent readers",
                Some(root.message.id.clone()),
            )
            .unwrap();
        store
            .update_channel(
                &arch.id,
                UpdateChannelRequest {
                    archived: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = build_router(AppState::new(Arc::clone(&store)));
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = RelayPodClient::new(format!("http://{addr}"), &admin.token);

        // Search across archived channels by default.
        let search_resp = handle_tool_call(
            &client,
            json!(10),
            json!({
                "name": "search_messages",
                "arguments": { "query": "concurrent readers" }
            }),
            None,
        )
        .await;
        assert!(search_resp.get("error").is_none());
        let hits: Value = serde_json::from_str(
            search_resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        let hits_arr = hits.as_array().unwrap();
        assert_eq!(hits_arr.len(), 1);
        let hit_obj = hits_arr[0].as_object().unwrap();
        let mut keys: Vec<&str> = hit_obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "author_handle",
                "channel_archived",
                "channel_name",
                "created_at",
                "message_id",
                "snippet",
                "thread_id",
            ]
        );
        assert_eq!(hits_arr[0]["message_id"], json!(reply.message.id));
        assert_eq!(hits_arr[0]["thread_id"], json!(root.message.id));
        assert_eq!(hits_arr[0]["channel_name"], json!("legacy-arch"));
        assert_eq!(hits_arr[0]["channel_archived"], json!(true));
        assert_eq!(hits_arr[0]["author_handle"], json!("alice"));

        // Follow up with read_thread using the returned thread_id.
        let thread_id = hits_arr[0]["thread_id"].as_str().unwrap();
        let thread_resp = handle_tool_call(
            &client,
            json!(11),
            json!({
                "name": "read_thread",
                "arguments": { "message_id": thread_id }
            }),
            None,
        )
        .await;
        let thread: Value = serde_json::from_str(
            thread_resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(thread["parent"]["id"], json!(root.message.id));
        assert_eq!(thread["replies"].as_array().unwrap().len(), 1);

        // Zero-match query returns [] gracefully.
        let none_resp = handle_tool_call(
            &client,
            json!(12),
            json!({
                "name": "search_messages",
                "arguments": { "query": "nonexistent_term_xyz" }
            }),
            None,
        )
        .await;
        let none_hits: Value =
            serde_json::from_str(none_resp["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(none_hits, json!([]));

        server.abort();
    }

    #[tokio::test]
    async fn rejects_malformed_reply_ack_id() {
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        for invalid_id in [json!(123), json!("  "), Value::Null] {
            let resp = handle_tool_call(
                &client,
                json!(1),
                json!({
                    "name": "post_message",
                    "arguments": {
                        "channel": "general",
                        "body": "Done",
                        "parent_id": "m1",
                        "ack_unread_id": invalid_id,
                    },
                }),
                None,
            )
            .await;
            assert_eq!(resp["error"]["code"], json!(-32602));
        }
    }

    #[tokio::test]
    async fn unknown_tool_returns_is_error_result() {
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        let resp = handle_tool_call(
            &client,
            json!(9),
            json!({ "name": "nonexistent", "arguments": {} }),
            None,
        )
        .await;
        assert_eq!(resp["result"]["isError"], json!(true));
    }

    #[tokio::test]
    async fn rejects_malformed_after_message_id() {
        let client = RelayPodClient::new("http://127.0.0.1:1", "rp_test");
        for invalid_id in [json!(123), json!("  "), Value::Null] {
            let resp = handle_tool_call(
                &client,
                json!(1),
                json!({
                    "name": "read_thread",
                    "arguments": {
                        "message_id": "m1",
                        "after_message_id": invalid_id,
                    },
                }),
                None,
            )
            .await;
            assert_eq!(resp["error"]["code"], json!(-32602));
        }
    }

    #[test]
    fn format_thread_response_filters_delta_and_falls_back_on_unknown_cursor() {
        use relaypod_core::{IdentityKind, Message};

        let msg = |id: &str, parent_id: Option<&str>, body: &str| Message {
            id: id.into(),
            channel_id: "ch1".into(),
            parent_id: parent_id.map(Into::into),
            author_id: "u1".into(),
            author_handle: "alice".into(),
            author_kind: IdentityKind::Human,
            body: body.into(),
            created_at: 0,
            reply_count: 0,
        };
        let thread = ThreadView {
            parent: msg("m1", None, "root"),
            replies: vec![
                msg("m2", Some("m1"), "reply 1"),
                msg("m3", Some("m1"), "reply 2"),
                msg("m4", Some("m1"), "reply 3"),
            ],
        };

        let full = format_thread_response(thread.clone(), None).unwrap();
        assert_eq!(full["parent"]["id"], json!("m1"));
        assert_eq!(full["replies"].as_array().unwrap().len(), 3);

        let after_parent = format_thread_response(thread.clone(), Some("m1")).unwrap();
        assert_eq!(after_parent["thread_id"], json!("m1"));
        assert_eq!(after_parent["after_message_id"], json!("m1"));
        let ids: Vec<&str> = after_parent["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["m2", "m3", "m4"]);

        let after_m2 = format_thread_response(thread.clone(), Some("m2")).unwrap();
        let ids: Vec<&str> = after_m2["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["m3", "m4"]);

        let after_last = format_thread_response(thread.clone(), Some("m4")).unwrap();
        assert!(after_last["messages"].as_array().unwrap().is_empty());

        let fallback = format_thread_response(thread, Some("unknown")).unwrap();
        assert_eq!(fallback["parent"]["id"], json!("m1"));
        assert_eq!(fallback["replies"].as_array().unwrap().len(), 3);
    }
}
