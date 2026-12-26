use anyhow::{anyhow, Context, Result};
use relaypod_client::{write_private_file, WorkspaceEntry, DEFAULT_WORKTREE_BRANCH_PREFIX};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedWorktree {
    pub id: String,
    pub thread_id: String,
    pub repo_root: PathBuf,
    pub repo_name: String,
    pub worktree_path: PathBuf,
    pub branch: String,
    pub base_ref: String,
    pub created_by_handle: String,
    pub created_at: i64,
    pub last_used_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedWorktreeStatus {
    pub worktree: ManagedWorktree,
    pub exists_on_disk: bool,
    pub dirty_files: usize,
    pub untracked_files: usize,
    pub ahead: usize,
    pub behind: usize,
    pub merged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeDiff {
    pub worktree_id: String,
    pub branch: String,
    pub stat: String,
    pub diff: String,
    pub dirty_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryGitInfo {
    pub is_git_repo: bool,
    pub repo_name: Option<String>,
    pub branch: Option<String>,
    pub dirty_files: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CreateWorktreeInput {
    pub thread_id: String,
    pub repo_path: PathBuf,
    pub created_by_handle: String,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub slug: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct RemoveWorktreeOptions {
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub delete_branch: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PruneWorktreesOptions {
    #[serde(default = "default_true")]
    pub merged_only: bool,
    #[serde(default)]
    pub older_than_days: u32,
}

fn default_true() -> bool {
    true
}

impl Default for PruneWorktreesOptions {
    fn default() -> Self {
        Self {
            merged_only: true,
            older_than_days: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PruneWorktreesResult {
    pub removed_ids: Vec<String>,
    pub skipped_dirty_ids: Vec<String>,
    pub pruned_orphans: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RegistryFile {
    #[serde(default)]
    worktrees: Vec<ManagedWorktree>,
}

/// Manages per-thread Git worktrees, `.worktreeinclude` bootstrapping, `worktrees.json`
/// persistence, and per-worktree turn locks for safe multi-agent collaboration.
#[derive(Clone)]
pub struct WorktreeManager {
    registry_path: PathBuf,
    worktrees_root: PathBuf,
    branch_prefix: String,
    registry_lock: Arc<Mutex<()>>,
}

impl WorktreeManager {
    pub fn new(
        registry_path: PathBuf,
        worktrees_root: PathBuf,
        branch_prefix: impl Into<String>,
    ) -> Self {
        let raw_prefix = branch_prefix.into();
        let trimmed = raw_prefix.trim();
        let normalized_prefix = if trimmed.is_empty() {
            DEFAULT_WORKTREE_BRANCH_PREFIX.to_string()
        } else if trimmed.ends_with('/') {
            trimmed.to_string()
        } else {
            format!("{trimmed}/")
        };

        let registry_lock = Self::registry_lock_for(&registry_path);
        Self {
            registry_path,
            worktrees_root,
            branch_prefix: normalized_prefix,
            registry_lock,
        }
    }

    pub fn for_workspace(ws: &WorkspaceEntry) -> Result<Self> {
        let registry_path = ws.worktrees_registry_path()?;
        let worktrees_root = ws.resolved_worktrees_dir()?;
        let branch_prefix = ws.runtime.worktrees.resolved_branch_prefix();
        Ok(Self::new(registry_path, worktrees_root, branch_prefix))
    }

    pub fn worktrees_root(&self) -> &Path {
        &self.worktrees_root
    }

    pub fn registry_path(&self) -> &Path {
        &self.registry_path
    }

    /// Acquires an exclusive async turn lock for a given `worktree_id` so multiple agents
    /// collaborating in the same thread's worktree serialize their turns cleanly.
    pub async fn acquire_turn_lock(&self, worktree_id: &str) -> OwnedMutexGuard<()> {
        Self::turn_lock(worktree_id).lock_owned().await
    }

    // Desktop commands and the in-process agent runtime load independent managers.
    // Share turn locks by worktree ID so cleanup can detect an active turn.
    fn turn_lock(worktree_id: &str) -> Arc<AsyncMutex<()>> {
        static LOCKS: OnceLock<Mutex<HashMap<String, Weak<AsyncMutex<()>>>>> = OnceLock::new();
        let mut locks = LOCKS
            .get_or_init(Mutex::default)
            .lock()
            .expect("worktree turn locks poisoned");
        if let Some(lock) = locks.get(worktree_id).and_then(Weak::upgrade) {
            return lock;
        }
        locks.retain(|_, lock| lock.strong_count() > 0);
        let lock = Arc::new(AsyncMutex::new(()));
        locks.insert(worktree_id.to_string(), Arc::downgrade(&lock));
        lock
    }

    fn registry_lock_for(path: &Path) -> Arc<Mutex<()>> {
        static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Weak<Mutex<()>>>>> = OnceLock::new();
        let mut locks = LOCKS
            .get_or_init(Mutex::default)
            .lock()
            .expect("worktree registries lock poisoned");
        if let Some(lock) = locks.get(path).and_then(Weak::upgrade) {
            return lock;
        }
        locks.retain(|_, lock| lock.strong_count() > 0);
        let lock = Arc::new(Mutex::new(()));
        locks.insert(path.to_path_buf(), Arc::downgrade(&lock));
        lock
    }

    fn load_registry_unlocked(&self) -> RegistryFile {
        if !self.registry_path.exists() {
            return RegistryFile::default();
        }
        match std::fs::read_to_string(&self.registry_path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => RegistryFile::default(),
        }
    }

    fn save_registry_unlocked(&self, reg: &RegistryFile) -> Result<()> {
        if let Some(parent) = self.registry_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(reg)?;
        write_private_file(&self.registry_path, json.as_bytes())
            .with_context(|| format!("failed to write {}", self.registry_path.display()))?;
        Ok(())
    }

    /// Reconciles `worktrees.json` against directories on disk and runs `git worktree prune`
    /// on affected repositories so stale admin entries never block future worktree creation.
    pub fn reconcile(&self) -> usize {
        self.reconcile_where(|_| true)
    }

    fn reconcile_where(&self, can_remove: impl Fn(&ManagedWorktree) -> bool) -> usize {
        let _guard = self.registry_lock.lock().expect("registry lock poisoned");
        let mut reg = self.load_registry_unlocked();
        let before = reg.worktrees.len();
        let mut repos_to_prune = HashSet::new();

        reg.worktrees.retain(|wt| {
            if wt.worktree_path.exists() || !can_remove(wt) {
                return true;
            }
            repos_to_prune.insert(wt.repo_root.clone());
            false
        });

        let removed = before.saturating_sub(reg.worktrees.len());
        if removed > 0 {
            if let Err(err) = self.save_registry_unlocked(&reg) {
                warn!(error = %err, "failed to save reconciled worktrees.json");
            }
            for repo in repos_to_prune {
                if repo.exists() {
                    let _ = run_git(&repo, &["worktree", "prune"]);
                }
            }
        }
        removed
    }

    pub fn list(&self) -> Vec<ManagedWorktree> {
        let _guard = self.registry_lock.lock().expect("registry lock poisoned");
        let mut items = self.load_registry_unlocked().worktrees;
        items.sort_by(|a, b| b.last_used_at.cmp(&a.last_used_at));
        items
    }

    pub fn list_statuses(&self) -> Vec<ManagedWorktreeStatus> {
        self.list()
            .into_iter()
            .map(|wt| inspect_worktree_status(wt))
            .collect()
    }

    pub fn find_by_id_or_thread(&self, id_or_thread: &str) -> Option<ManagedWorktree> {
        let _guard = self.registry_lock.lock().expect("registry lock poisoned");
        let reg = self.load_registry_unlocked();
        reg.worktrees
            .into_iter()
            .find(|wt| wt.id == id_or_thread || wt.thread_id == id_or_thread)
    }

    pub fn find_for_thread(
        &self,
        thread_id: &str,
        repo_root: Option<&Path>,
    ) -> Option<ManagedWorktree> {
        let _guard = self.registry_lock.lock().expect("registry lock poisoned");
        let reg = self.load_registry_unlocked();
        if let Some(root) = repo_root {
            let canonical_root = canonicalize_or_self(root);
            if let Some(wt) = reg.worktrees.iter().find(|wt| {
                wt.thread_id == thread_id
                    && canonicalize_or_self(&wt.repo_root) == canonical_root
                    && wt.worktree_path.exists()
            }) {
                return Some(wt.clone());
            }
        }
        reg.worktrees
            .into_iter()
            .find(|wt| wt.thread_id == thread_id && wt.worktree_path.exists())
    }

    pub fn status_for_thread(&self, thread_id: &str) -> Option<ManagedWorktreeStatus> {
        self.find_for_thread(thread_id, None)
            .map(inspect_worktree_status)
    }

    fn touch_last_used(&self, worktree_id: &str) {
        let _guard = self.registry_lock.lock().expect("registry lock poisoned");
        let mut reg = self.load_registry_unlocked();
        if let Some(wt) = reg.worktrees.iter_mut().find(|w| w.id == worktree_id) {
            wt.last_used_at = now_ms();
            let _ = self.save_registry_unlocked(&reg);
        }
    }

    /// Attaches to an existing managed worktree bound to `thread_id` (if one exists on this host)
    /// so all collaborating peer agents and follow-up turns on the thread share the same checkout.
    pub fn attach_for_thread(&self, thread_id: &str, cwd: &Path) -> Option<ManagedWorktree> {
        let detected_repo = detect_git_repo_root(cwd).ok();
        let existing = self.find_for_thread(thread_id, detected_repo.as_deref())?;
        self.touch_last_used(&existing.id);
        Some(existing)
    }

    /// Creates (or attaches to an existing) managed worktree for a thread.
    pub fn create(&self, input: CreateWorktreeInput) -> Result<ManagedWorktree> {
        let thread_id = input.thread_id.trim();
        if thread_id.is_empty() {
            return Err(anyhow!("thread_id cannot be empty"));
        }

        let repo_root = detect_git_repo_root(&input.repo_path).with_context(|| {
            format!(
                "'{}' is not inside a git repository",
                input.repo_path.display()
            )
        })?;

        // Idempotent: if a worktree already exists for (thread_id, repo_root), return it.
        if let Some(existing) = self.find_for_thread(thread_id, Some(&repo_root)) {
            self.touch_last_used(&existing.id);
            return Ok(existing);
        }

        let repo_name = repo_root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("repo")
            .to_string();
        let repo_slug = sanitize_slug(&repo_name, "repo");
        let short_thread = short_id(thread_id);
        let slug = sanitize_slug(input.slug.as_deref().unwrap_or("work"), "work");

        let base_ref = resolve_base_ref(&repo_root, input.base_ref.as_deref())?;
        let base_branch_name = input
            .branch
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{}{short_thread}/{slug}", self.branch_prefix));

        let branch = ensure_unique_branch(&repo_root, &base_branch_name);
        let dir_name = format!("{short_thread}-{slug}");
        let worktree_path =
            ensure_unique_path(&self.worktrees_root.join(&repo_slug), &dir_name);

        if let Some(parent) = worktree_path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create worktrees parent dir {}", parent.display())
            })?;
        }

        let wt_str = worktree_path.to_string_lossy().to_string();
        run_git(
            &repo_root,
            &["worktree", "add", "-b", &branch, &wt_str, &base_ref],
        )
        .with_context(|| {
            format!(
                "failed to create git worktree at '{}' (branch '{}', base '{}')",
                worktree_path.display(),
                branch,
                base_ref
            )
        })?;

        // Bootstrap ignored files listed in `.worktreeinclude` (interoperable with T3/Claude).
        if let Err(err) = apply_worktree_include(&repo_root, &worktree_path) {
            warn!(
                repo = %repo_root.display(),
                worktree = %worktree_path.display(),
                error = %err,
                "failed to copy .worktreeinclude entries"
            );
        }

        let now = now_ms();
        let managed = ManagedWorktree {
            id: format!("wt_{}", &Uuid::new_v4().simple().to_string()[..12]),
            thread_id: thread_id.to_string(),
            repo_root: repo_root.clone(),
            repo_name,
            worktree_path: canonicalize_or_self(&worktree_path),
            branch,
            base_ref,
            created_by_handle: if input.created_by_handle.trim().is_empty() {
                "human".to_string()
            } else {
                input.created_by_handle.trim().to_string()
            },
            created_at: now,
            last_used_at: now,
        };

        {
            let _guard = self.registry_lock.lock().expect("registry lock poisoned");
            let mut reg = self.load_registry_unlocked();
            reg.worktrees.push(managed.clone());
            self.save_registry_unlocked(&reg)?;
        }

        info!(
            worktree_id = %managed.id,
            thread_id = %managed.thread_id,
            branch = %managed.branch,
            path = %managed.worktree_path.display(),
            "Created managed git worktree"
        );
        Ok(managed)
    }

    /// Promotes an active thread from the main checkout into a managed worktree,
    /// optionally carrying over uncommitted tracked changes via `git diff HEAD` + `git apply`.
    pub fn handoff(
        &self,
        input: CreateWorktreeInput,
        carry_changes: bool,
    ) -> Result<ManagedWorktree> {
        let repo_root = detect_git_repo_root(&input.repo_path)?;
        let patch = if carry_changes {
            let diff = run_git(&repo_root, &["diff", "HEAD"]).unwrap_or_default();
            if diff.trim().is_empty() {
                None
            } else {
                Some(diff)
            }
        } else {
            None
        };

        let managed = self.create(input)?;

        if let Some(patch_text) = patch {
            let mut child = Command::new("git")
                .args(["-C", &managed.worktree_path.to_string_lossy(), "apply", "-"])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .context("failed to spawn git apply for handoff")?;
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(patch_text.as_bytes());
            }
            let output = child.wait_with_output()?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                warn!(
                    worktree = %managed.worktree_path.display(),
                    stderr = %stderr,
                    "failed to apply carried uncommitted changes during handoff"
                );
            }
        }

        Ok(managed)
    }

    /// Computes a unified diff (tracked changes against `HEAD` plus diffstat) for a worktree.
    pub fn diff(&self, id_or_thread: &str) -> Result<WorktreeDiff> {
        let wt = self
            .find_by_id_or_thread(id_or_thread)
            .ok_or_else(|| anyhow!("worktree '{id_or_thread}' not found"))?;
        if !wt.worktree_path.exists() {
            return Err(anyhow!(
                "worktree directory '{}' no longer exists on disk",
                wt.worktree_path.display()
            ));
        }

        let (dirty_files, _) = count_dirty_and_untracked(&wt.worktree_path);
        let stat = run_git(&wt.worktree_path, &["diff", "HEAD", "--stat"]).unwrap_or_default();
        let diff = run_git(&wt.worktree_path, &["diff", "HEAD"]).unwrap_or_default();

        Ok(WorktreeDiff {
            worktree_id: wt.id,
            branch: wt.branch,
            stat,
            diff,
            dirty_files,
        })
    }

    /// Safely removes a managed worktree. Refuses if dirty/untracked unless `opts.force` is true.
    pub fn remove(
        &self,
        id_or_thread: &str,
        opts: RemoveWorktreeOptions,
    ) -> Result<ManagedWorktree> {
        let wt = self
            .find_by_id_or_thread(id_or_thread)
            .ok_or_else(|| anyhow!("worktree '{id_or_thread}' not found"))?;

        let _turn_guard = Self::turn_lock(&wt.id).try_lock_owned().map_err(|_| {
            anyhow!(
                "An agent is using worktree '{}'. Wait for the turn to finish.",
                wt.branch
            )
        })?;

        if wt.worktree_path.exists() {
            let (dirty, untracked) = count_dirty_and_untracked(&wt.worktree_path);
            if !opts.force && (dirty > 0 || untracked > 0) {
                return Err(anyhow!(
                    "worktree '{}' has uncommitted changes ({dirty} modified, {untracked} untracked)",
                    wt.branch
                ));
            }

            let wt_str = wt.worktree_path.to_string_lossy().to_string();
            let mut args = vec!["worktree", "remove"];
            if opts.force {
                args.push("--force");
            }
            args.push(&wt_str);

            if let Err(err) = run_git(&wt.repo_root, &args) {
                if opts.force {
                    let _ = std::fs::remove_dir_all(&wt.worktree_path);
                    let _ = run_git(&wt.repo_root, &["worktree", "prune"]);
                } else {
                    return Err(err);
                }
            }
        } else if wt.repo_root.exists() {
            let _ = run_git(&wt.repo_root, &["worktree", "prune"]);
        }

        if opts.delete_branch && wt.repo_root.exists() {
            let flag = if opts.force { "-D" } else { "-d" };
            let _ = run_git(&wt.repo_root, &["branch", flag, &wt.branch]);
        }

        {
            let _guard = self.registry_lock.lock().expect("registry lock poisoned");
            let mut reg = self.load_registry_unlocked();
            reg.worktrees.retain(|item| item.id != wt.id);
            self.save_registry_unlocked(&reg)?;
        }

        info!(worktree_id = %wt.id, branch = %wt.branch, "Removed managed git worktree");
        Ok(wt)
    }

    /// Prunes orphaned registry entries and clean worktrees matching `opts`.
    pub fn prune(&self, opts: PruneWorktreesOptions) -> Result<PruneWorktreesResult> {
        self.prune_where(opts, |_| true)
    }

    /// Prunes matching worktrees and orphaned records allowed by the caller.
    pub fn prune_where(
        &self,
        opts: PruneWorktreesOptions,
        can_remove: impl Fn(&ManagedWorktree) -> bool,
    ) -> Result<PruneWorktreesResult> {
        let pruned_orphans = self.reconcile_where(&can_remove);
        let cutoff_ms = if opts.older_than_days > 0 {
            now_ms().saturating_sub(i64::from(opts.older_than_days) * 86_400_000)
        } else {
            i64::MAX
        };

        let statuses = self.list_statuses();
        let mut result = PruneWorktreesResult {
            pruned_orphans,
            ..Default::default()
        };

        for status in statuses {
            if !status.exists_on_disk
                || status.worktree.last_used_at > cutoff_ms
                || !can_remove(&status.worktree)
            {
                continue;
            }
            if opts.merged_only && !status.merged {
                continue;
            }
            if status.dirty_files > 0 || status.untracked_files > 0 {
                result.skipped_dirty_ids.push(status.worktree.id);
                continue;
            }
            if self
                .remove(
                    &status.worktree.id,
                    RemoveWorktreeOptions {
                        force: false,
                        delete_branch: true,
                    },
                )
                .is_ok()
            {
                result.removed_ids.push(status.worktree.id);
            }
        }

        Ok(result)
    }
}

/// Detects the top-level git repository root for `path`.
pub fn detect_git_repo_root(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        return Err(anyhow!("path '{}' does not exist", path.display()));
    }
    let out = run_git(path, &["rev-parse", "--show-toplevel"])?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("not a git repository: {}", path.display()));
    }
    Ok(canonicalize_or_self(Path::new(trimmed)))
}

/// Inspects a directory for git repository info (current checked-out branch, repo name, dirty count).
pub fn inspect_directory_git(path: &Path) -> DirectoryGitInfo {
    let Ok(root) = detect_git_repo_root(path) else {
        return DirectoryGitInfo {
            is_git_repo: false,
            repo_name: None,
            branch: None,
            dirty_files: 0,
        };
    };
    let repo_name = root
        .file_name()
        .and_then(|s| s.to_str())
        .map(ToString::to_string);
    let branch = run_git(&root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let (dirty, untracked) = count_dirty_and_untracked(&root);
    DirectoryGitInfo {
        is_git_repo: true,
        repo_name,
        branch,
        dirty_files: dirty + untracked,
    }
}

fn inspect_worktree_status(wt: ManagedWorktree) -> ManagedWorktreeStatus {
    let exists_on_disk = wt.worktree_path.exists();
    if !exists_on_disk {
        return ManagedWorktreeStatus {
            worktree: wt,
            exists_on_disk: false,
            dirty_files: 0,
            untracked_files: 0,
            ahead: 0,
            behind: 0,
            merged: false,
        };
    }

    let (dirty_files, untracked_files) = count_dirty_and_untracked(&wt.worktree_path);
    let (ahead, behind) = count_ahead_behind(&wt.worktree_path, &wt.base_ref);
    let merged = is_branch_merged(&wt.repo_root, &wt.branch, &wt.base_ref);

    ManagedWorktreeStatus {
        worktree: wt,
        exists_on_disk,
        dirty_files,
        untracked_files,
        ahead,
        behind,
        merged,
    }
}

fn count_dirty_and_untracked(path: &Path) -> (usize, usize) {
    let Ok(out) = run_git(path, &["status", "--porcelain"]) else {
        return (0, 0);
    };
    let mut dirty = 0usize;
    let mut untracked = 0usize;
    for line in out.lines() {
        if line.starts_with("?? ") {
            untracked += 1;
        } else if !line.trim().is_empty() {
            dirty += 1;
        }
    }
    (dirty, untracked)
}

fn count_ahead_behind(path: &Path, base_ref: &str) -> (usize, usize) {
    let range = format!("{base_ref}...HEAD");
    let Ok(out) = run_git(path, &["rev-list", "--left-right", "--count", &range]) else {
        return (0, 0);
    };
    let mut parts = out.split_whitespace();
    let behind = parts
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    let ahead = parts
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    (ahead, behind)
}

fn is_branch_merged(repo_root: &Path, branch: &str, base_ref: &str) -> bool {
    let Ok(status) = Command::new("git")
        .args([
            "-C",
            &repo_root.to_string_lossy(),
            "merge-base",
            "--is-ancestor",
            branch,
            base_ref,
        ])
        .status()
    else {
        return false;
    };
    status.success()
}

fn resolve_base_ref(repo_root: &Path, explicit_base: Option<&str>) -> Result<String> {
    if let Some(base) = explicit_base.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(base.to_string());
    }

    // Try origin's symbolic default branch (e.g. `origin/main`) if an origin remote exists.
    if let Ok(sym) = run_git(repo_root, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        let trimmed = sym.trim();
        if !trimmed.is_empty() {
            if let Some(branch_name) = trimmed.strip_prefix("origin/") {
                let _ = run_git(repo_root, &["fetch", "origin", branch_name]);
            }
            return Ok(trimmed.to_string());
        }
    }

    for candidate in ["origin/main", "origin/master", "main", "master", "HEAD"] {
        if run_git(repo_root, &["rev-parse", "--verify", candidate]).is_ok() {
            return Ok(candidate.to_string());
        }
    }

    Err(anyhow!(
        "could not determine base ref for repository '{}' (make at least one commit first)",
        repo_root.display()
    ))
}

fn ensure_unique_branch(repo_root: &Path, desired: &str) -> String {
    if run_git(
        repo_root,
        &["show-ref", "--verify", &format!("refs/heads/{desired}")],
    )
    .is_err()
    {
        return desired.to_string();
    }
    for n in 2..=99 {
        let candidate = format!("{desired}-{n}");
        if run_git(
            repo_root,
            &["show-ref", "--verify", &format!("refs/heads/{candidate}")],
        )
        .is_err()
        {
            return candidate;
        }
    }
    format!("{desired}-{}", &Uuid::new_v4().simple().to_string()[..6])
}

fn ensure_unique_path(parent: &Path, desired_name: &str) -> PathBuf {
    let first = parent.join(desired_name);
    if !first.exists() {
        return first;
    }
    for n in 2..=99 {
        let candidate = parent.join(format!("{desired_name}-{n}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        "{desired_name}-{}",
        &Uuid::new_v4().simple().to_string()[..6]
    ))
}

/// Copies untracked/ignored files listed in `<repo_root>/.worktreeinclude` into the new worktree.
fn apply_worktree_include(repo_root: &Path, worktree_path: &Path) -> Result<()> {
    let include_file = repo_root.join(".worktreeinclude");
    if !include_file.is_file() {
        return Ok(());
    }
    let contents = std::fs::read_to_string(&include_file)?;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let rel = line.trim_start_matches("./").trim_end_matches('/');
        if rel.is_empty() || rel.contains("..") || rel == ".git" {
            continue;
        }
        let src = repo_root.join(rel);
        let dst = worktree_path.join(rel);
        if !src.exists() {
            continue;
        }
        copy_path_recursive(&src, &dst)?;
    }
    Ok(())
}

fn copy_path_recursive(src: &Path, dst: &Path) -> Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == ".git" {
                continue;
            }
            copy_path_recursive(&entry.path(), &dst.join(name))?;
        }
    } else if src.is_file() {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

fn run_git(cwd: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .with_context(|| format!("failed to run `git {}`", args.join(" ")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(anyhow!(
            "git {} failed: {}",
            args.join(" "),
            if stderr.is_empty() {
                output.status.to_string()
            } else {
                stderr
            }
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn short_id(id: &str) -> String {
    let clean: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    if clean.len() >= 8 {
        clean[..8].to_string()
    } else if clean.is_empty() {
        "thread".to_string()
    } else {
        clean
    }
}

fn sanitize_slug(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

fn canonicalize_or_self(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init_temp_git_repo(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        run_git(dir, &["init", "-b", "main"]).unwrap();
        run_git(dir, &["config", "user.email", "test@relaypod.dev"]).unwrap();
        run_git(dir, &["config", "user.name", "RelayPod Test"]).unwrap();
        std::fs::write(dir.join("README.md"), "# Test Repo\n").unwrap();
        run_git(dir, &["add", "."]).unwrap();
        run_git(dir, &["commit", "-m", "initial commit"]).unwrap();
    }

    #[test]
    fn creates_shares_bootstraps_and_safely_removes_worktree() {
        let base = std::env::temp_dir().join(format!("rp-wt-test-{}", Uuid::new_v4()));
        let repo = base.join("demo-repo");
        init_temp_git_repo(&repo);

        // Add .worktreeinclude + ignored .env
        std::fs::write(repo.join(".gitignore"), ".env\n").unwrap();
        std::fs::write(repo.join(".worktreeinclude"), ".env\n").unwrap();
        std::fs::write(repo.join(".env"), "SECRET=42\n").unwrap();

        let mgr = WorktreeManager::new(
            base.join("worktrees.json"),
            base.join("worktrees"),
            "rp/",
        );

        // Before creation, attach_for_thread returns None
        assert!(mgr.attach_for_thread("thr_12345678", &repo).is_none());

        // Creating a worktree provisions it and copies .env
        let wt = mgr
            .create(CreateWorktreeInput {
                thread_id: "thr_12345678".to_string(),
                repo_path: repo.clone(),
                created_by_handle: "claude".to_string(),
                branch: None,
                base_ref: None,
                slug: Some("Fix Auth".to_string()),
            })
            .unwrap();
        assert!(wt.worktree_path.exists());
        assert_eq!(wt.branch, "rp/thr12345/fix-auth");
        assert_eq!(
            std::fs::read_to_string(wt.worktree_path.join(".env")).unwrap(),
            "SECRET=42\n"
        );

        // A peer agent on the same thread attaches to the same worktree!
        let peer = mgr
            .attach_for_thread("thr_12345678", &repo)
            .expect("expected shared worktree");
        assert_eq!(peer.id, wt.id);
        assert_eq!(peer.worktree_path, wt.worktree_path);

        // Dirty worktree refuses non-force removal
        std::fs::write(wt.worktree_path.join("README.md"), "# Modified\n").unwrap();
        let status = mgr.status_for_thread("thr_12345678").unwrap();
        assert_eq!(status.dirty_files, 1);
        assert!(mgr
            .remove(&wt.id, RemoveWorktreeOptions::default())
            .is_err());

        // Diff reports the modified content
        let diff = mgr.diff(&wt.id).unwrap();
        assert!(diff.diff.contains("# Modified"));

        // Force removal cleans up worktree + registry
        mgr.remove(
            &wt.id,
            RemoveWorktreeOptions {
                force: true,
                delete_branch: true,
            },
        )
        .unwrap();
        assert!(!wt.worktree_path.exists());
        assert!(mgr.list().is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }
    #[tokio::test]
    async fn settling_waits_for_active_turn_and_preserves_branch_for_checkout() {
        let base = std::env::temp_dir().join(format!("rp-settle-test-{}", Uuid::new_v4()));
        let repo = base.join("repo");
        init_temp_git_repo(&repo);
        let registry = base.join("worktrees.json");
        let root = base.join("worktrees");
        let runtime = WorktreeManager::new(registry.clone(), root.clone(), "rp/");
        let desktop = WorktreeManager::new(registry, root, "rp/");
        let wt = runtime
            .create(CreateWorktreeInput {
                thread_id: "settle-thread".into(),
                repo_path: repo.clone(),
                ..Default::default()
            })
            .unwrap();

        let turn = runtime.acquire_turn_lock(&wt.id).await;
        let blocked = desktop
            .remove(&wt.id, RemoveWorktreeOptions::default())
            .unwrap_err();
        assert!(blocked.to_string().contains("Wait for the turn"));
        assert!(wt.worktree_path.is_dir());
        drop(turn);

        desktop
            .remove(&wt.id, RemoveWorktreeOptions::default())
            .unwrap();
        assert!(!wt.worktree_path.exists());
        assert!(runtime.attach_for_thread(&wt.thread_id, &repo).is_none());
        run_git(&repo, &["checkout", &wt.branch]).unwrap();

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn prune_keeps_worktrees_excluded_by_the_caller() {
        let base = std::env::temp_dir().join(format!("rp-prune-test-{}", Uuid::new_v4()));
        let repo = base.join("repo");
        init_temp_git_repo(&repo);
        let mgr = WorktreeManager::new(base.join("worktrees.json"), base.join("worktrees"), "rp/");
        let create = |thread_id: &str| {
            mgr.create(CreateWorktreeInput {
                thread_id: thread_id.into(),
                repo_path: repo.clone(),
                ..Default::default()
            })
            .unwrap()
        };
        let selected = create("selected");
        let selected_orphan = create("selected-orphan");
        let selected_dirty = create("selected-dirty");
        let other = create("other");
        let other_orphan = create("other-orphan");
        for orphan in [&selected_orphan, &other_orphan] {
            run_git(
                &repo,
                &["worktree", "remove", orphan.worktree_path.to_str().unwrap()],
            )
            .unwrap();
        }
        std::fs::write(selected_dirty.worktree_path.join("untracked.txt"), "keep").unwrap();

        let selected_ids = [&selected.id, &selected_orphan.id, &selected_dirty.id];
        let result = mgr
            .prune_where(PruneWorktreesOptions::default(), |wt| {
                selected_ids.contains(&&wt.id)
            })
            .unwrap();

        assert_eq!(result.removed_ids, vec![selected.id]);
        assert_eq!(result.pruned_orphans, 1);
        assert_eq!(result.skipped_dirty_ids, vec![selected_dirty.id]);
        assert!(!selected.worktree_path.exists());
        assert!(mgr.find_by_id_or_thread(&selected_orphan.id).is_none());
        assert!(other.worktree_path.is_dir());
        assert!(mgr.find_by_id_or_thread(&other_orphan.id).is_some());
        assert!(selected_dirty.worktree_path.join("untracked.txt").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }
}
