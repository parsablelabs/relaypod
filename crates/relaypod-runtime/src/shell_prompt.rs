//! Short, path-free shell prompt configuration for embedded worktree terminals.
//!
//! Managed thread worktrees live under deep data paths (for example
//! `~/.local/share/relaypod/workspaces/<ws>/worktrees/<repo>/<slug>`). Interactive
//! user shells normally source `~/.zshrc` or `~/.bashrc`, which override `PROMPT`/`PS1`
//! with the full working directory. This module prepares per-shell launch arguments,
//! environment updates, and RAII-cleaned init wrappers so the user's own shell config
//! still loads while the prompt omits the path.

use std::fs;
use std::path::{Path, PathBuf};

const RELAYPOD_ORIG_ZDOTDIR_ENV: &str = "RELAYPOD_ORIG_ZDOTDIR";

const ZSH_ENV_WRAPPER: &str = r#"__rp_wrapper_zdotdir=$ZDOTDIR
if [[ -n ${RELAYPOD_ORIG_ZDOTDIR+x} ]]; then
  ZDOTDIR=$RELAYPOD_ORIG_ZDOTDIR
else
  unset ZDOTDIR
fi
if [[ -r "${ZDOTDIR:-${HOME:-}}/.zshenv" ]]; then
  source "${ZDOTDIR:-${HOME:-}}/.zshenv"
fi
if [[ -n ${ZDOTDIR+x} ]]; then
  RELAYPOD_ORIG_ZDOTDIR=$ZDOTDIR
else
  unset RELAYPOD_ORIG_ZDOTDIR
fi
ZDOTDIR=$__rp_wrapper_zdotdir
unset __rp_wrapper_zdotdir
"#;

const ZSH_RC_WRAPPER: &str = r#"__rp_wrapper_zdotdir=${ZDOTDIR:-}
if [[ -n ${RELAYPOD_ORIG_ZDOTDIR+x} ]]; then
  ZDOTDIR=$RELAYPOD_ORIG_ZDOTDIR
else
  unset ZDOTDIR
fi
unset RELAYPOD_ORIG_ZDOTDIR
if [[ -n $__rp_wrapper_zdotdir && ${HISTFILE:-} == "${__rp_wrapper_zdotdir}/.zsh_history" ]]; then
  HISTFILE="${ZDOTDIR:-${HOME:-}}/.zsh_history"
fi
unset __rp_wrapper_zdotdir
if [[ -r "${ZDOTDIR:-${HOME:-}}/.zshrc" ]]; then
  source "${ZDOTDIR:-${HOME:-}}/.zshrc"
fi
__relaypod_prompt() {
  local exit_status=$?
  emulate -L zsh
  local branch
  branch=$(command git symbolic-ref --quiet --short HEAD 2>/dev/null || command git rev-parse --short HEAD 2>/dev/null)
  if [[ -n $branch ]]; then
    psvar[1]=" ($branch)"
  else
    psvar[1]=""
  fi
  PROMPT='%n@%m%1v %# '
  RPROMPT=''
  return $exit_status
}
autoload -Uz add-zsh-hook
add-zsh-hook precmd __relaypod_prompt
__relaypod_prompt
"#;

const BASH_RC_WRAPPER: &str = r#"if [ -r /etc/bash.bashrc ]; then
  . /etc/bash.bashrc
fi
if [ -n "${HOME:-}" ] && [ -r "$HOME/.bashrc" ]; then
  . "$HOME/.bashrc"
fi
shopt -s promptvars 2>/dev/null || true
__relaypod_prompt() {
  local exit_status=$?
  local branch
  branch=$(command git symbolic-ref --quiet --short HEAD 2>/dev/null || command git rev-parse --short HEAD 2>/dev/null)
  if [ -n "$branch" ]; then
    __relaypod_branch=" ($branch)"
  else
    __relaypod_branch=""
  fi
  PS1='\u@\h${__relaypod_branch} \$ '
  return "$exit_status"
}
if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
  PROMPT_COMMAND+=(__relaypod_prompt)
elif [ -n "${PROMPT_COMMAND:-}" ]; then
  PROMPT_COMMAND="${PROMPT_COMMAND}"$'\n'"__relaypod_prompt"
else
  PROMPT_COMMAND="__relaypod_prompt"
fi
__relaypod_prompt
"#;

const FISH_INIT_COMMAND: &str = "\
function fish_prompt; \
set -l b (command git symbolic-ref --quiet --short HEAD 2>/dev/null; or command git rev-parse --short HEAD 2>/dev/null); \
if test -n \"$b\"; printf '%s@%s (%s) > ' \"$USER\" (prompt_hostname) \"$b\"; \
else; printf '%s@%s > ' \"$USER\" (prompt_hostname); end; \
end; \
function fish_right_prompt; end";

/// Shell families with dedicated short-prompt launch behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellKind {
    Zsh,
    Bash,
    PosixSh,
    Fish,
    Cmd,
    Other,
}

/// Environment mutation applied to a spawned PTY command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EnvOp {
    Set { key: String, value: String },
    Remove { key: String },
}

/// Private temporary directory holding generated shell init wrappers.
///
/// Removed automatically when dropped (on shell exit, termination, or spawn failure).
#[derive(Debug)]
pub(crate) struct ShellInitDir {
    path: PathBuf,
}

impl ShellInitDir {
    fn create() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("relaypod-shell-{}", uuid::Uuid::new_v4()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).map_err(|err| {
            format!(
                "failed to create shell init directory '{}': {err}",
                path.display()
            )
        })?;
        Ok(Self { path })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    fn write_file(&self, name: &str, contents: &str) -> Result<PathBuf, String> {
        let file_path = self.path.join(name);
        fs::write(&file_path, contents).map_err(|err| {
            format!(
                "failed to write shell init file '{}': {err}",
                file_path.display()
            )
        })?;
        Ok(file_path)
    }
}

impl Drop for ShellInitDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Complete launch specification for an interactive worktree shell.
#[derive(Debug)]
pub(crate) struct ShellLaunch {
    pub program: String,
    pub args: Vec<String>,
    pub env_ops: Vec<EnvOp>,
    pub init_dir: Option<ShellInitDir>,
}

/// Resolves the default user shell from environment variables with platform fallback.
#[must_use]
pub(crate) fn resolve_default_shell() -> String {
    let (variable, fallback) = if cfg!(windows) {
        ("COMSPEC", "cmd.exe")
    } else {
        ("SHELL", "/bin/sh")
    };
    std::env::var(variable)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// Classifies a shell executable path into a supported [`ShellKind`].
#[must_use]
pub(crate) fn classify_shell(program: &str) -> ShellKind {
    let basename = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(program)
        .trim()
        .to_ascii_lowercase();
    let stem = basename.strip_suffix(".exe").unwrap_or(&basename);
    match stem {
        "zsh" => ShellKind::Zsh,
        "bash" => ShellKind::Bash,
        "sh" | "dash" | "ash" => ShellKind::PosixSh,
        "fish" => ShellKind::Fish,
        "cmd" => ShellKind::Cmd,
        _ => ShellKind::Other,
    }
}

/// Builds a [`ShellLaunch`] configured to omit the working directory from the prompt.
///
/// `orig_zdotdir` should be the caller's existing `ZDOTDIR` value (if any) so zsh
/// wrappers restore it before sourcing the user's real startup files.
pub(crate) fn build_worktree_shell_launch(
    program: String,
    orig_zdotdir: Option<&str>,
) -> Result<ShellLaunch, String> {
    match classify_shell(&program) {
        ShellKind::Zsh => {
            let init_dir = ShellInitDir::create()?;
            init_dir.write_file(".zshenv", ZSH_ENV_WRAPPER)?;
            init_dir.write_file(".zshrc", ZSH_RC_WRAPPER)?;
            let mut env_ops = vec![EnvOp::Set {
                key: "ZDOTDIR".to_string(),
                value: init_dir.path().to_string_lossy().into_owned(),
            }];
            match orig_zdotdir.filter(|value| !value.is_empty()) {
                Some(existing) => env_ops.push(EnvOp::Set {
                    key: RELAYPOD_ORIG_ZDOTDIR_ENV.to_string(),
                    value: existing.to_string(),
                }),
                None => env_ops.push(EnvOp::Remove {
                    key: RELAYPOD_ORIG_ZDOTDIR_ENV.to_string(),
                }),
            }
            Ok(ShellLaunch {
                program,
                args: Vec::new(),
                env_ops,
                init_dir: Some(init_dir),
            })
        }
        ShellKind::Bash => {
            let init_dir = ShellInitDir::create()?;
            let rcfile = init_dir.write_file("bashrc", BASH_RC_WRAPPER)?;
            Ok(ShellLaunch {
                program,
                args: vec![
                    "--rcfile".to_string(),
                    rcfile.to_string_lossy().into_owned(),
                ],
                env_ops: Vec::new(),
                init_dir: Some(init_dir),
            })
        }
        ShellKind::PosixSh => Ok(ShellLaunch {
            program,
            args: Vec::new(),
            env_ops: vec![EnvOp::Set {
                key: "PS1".to_string(),
                value: "$ ".to_string(),
            }],
            init_dir: None,
        }),
        ShellKind::Fish => Ok(ShellLaunch {
            program,
            args: vec!["--init-command".to_string(), FISH_INIT_COMMAND.to_string()],
            env_ops: Vec::new(),
            init_dir: None,
        }),
        ShellKind::Cmd => Ok(ShellLaunch {
            program,
            args: Vec::new(),
            env_ops: vec![EnvOp::Set {
                key: "PROMPT".to_string(),
                value: "$G ".to_string(),
            }],
            init_dir: None,
        }),
        ShellKind::Other => Ok(ShellLaunch {
            program,
            args: Vec::new(),
            env_ops: Vec::new(),
            init_dir: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_shell_paths() {
        assert_eq!(classify_shell("/bin/zsh"), ShellKind::Zsh);
        assert_eq!(classify_shell("/opt/homebrew/bin/zsh"), ShellKind::Zsh);
        assert_eq!(classify_shell("zsh"), ShellKind::Zsh);
        assert_eq!(classify_shell("/bin/bash"), ShellKind::Bash);
        assert_eq!(
            classify_shell("C:\\Program Files\\Git\\bin\\bash.exe"),
            ShellKind::Bash
        );
        assert_eq!(classify_shell("/bin/sh"), ShellKind::PosixSh);
        assert_eq!(classify_shell("/usr/bin/dash"), ShellKind::PosixSh);
        assert_eq!(classify_shell("/bin/ash"), ShellKind::PosixSh);
        assert_eq!(classify_shell("/opt/homebrew/bin/fish"), ShellKind::Fish);
        assert_eq!(
            classify_shell("C:\\Windows\\System32\\cmd.exe"),
            ShellKind::Cmd
        );
        assert_eq!(classify_shell("CMD.EXE"), ShellKind::Cmd);
        assert_eq!(classify_shell("/usr/local/bin/nu"), ShellKind::Other);
        assert_eq!(classify_shell(""), ShellKind::Other);
    }

    #[test]
    fn zsh_launch_writes_wrappers_and_cleans_up_on_drop() {
        let launch = build_worktree_shell_launch("/bin/zsh".into(), Some("/custom/zdot")).unwrap();
        let dir_path = launch
            .init_dir
            .as_ref()
            .expect("zsh should allocate init dir")
            .path()
            .to_path_buf();
        assert!(dir_path.join(".zshenv").is_file());
        assert!(dir_path.join(".zshrc").is_file());
        assert!(launch.args.is_empty());
        assert_eq!(
            launch.env_ops,
            vec![
                EnvOp::Set {
                    key: "ZDOTDIR".into(),
                    value: dir_path.to_string_lossy().into_owned(),
                },
                EnvOp::Set {
                    key: RELAYPOD_ORIG_ZDOTDIR_ENV.into(),
                    value: "/custom/zdot".into(),
                },
            ]
        );

        drop(launch);
        assert!(!dir_path.exists(), "init dir should be removed on drop");
    }

    #[test]
    fn zsh_launch_removes_orig_zdotdir_when_unset_or_empty() {
        for orig in [None, Some("")] {
            let launch = build_worktree_shell_launch("/bin/zsh".into(), orig).unwrap();
            assert!(
                launch.env_ops.contains(&EnvOp::Remove {
                    key: RELAYPOD_ORIG_ZDOTDIR_ENV.into(),
                }),
                "expected RELAYPOD_ORIG_ZDOTDIR removal for orig={orig:?}"
            );
        }
    }

    #[test]
    fn bash_launch_writes_rcfile_and_cleans_up_on_drop() {
        let launch = build_worktree_shell_launch("/bin/bash".into(), None).unwrap();
        let dir_path = launch
            .init_dir
            .as_ref()
            .expect("bash should allocate init dir")
            .path()
            .to_path_buf();
        let rcfile = dir_path.join("bashrc");
        assert!(rcfile.is_file());
        assert_eq!(
            launch.args,
            vec![
                "--rcfile".to_string(),
                rcfile.to_string_lossy().into_owned()
            ]
        );
        assert!(launch.env_ops.is_empty());

        drop(launch);
        assert!(!dir_path.exists(), "init dir should be removed on drop");
    }

    #[test]
    fn posix_sh_and_cmd_and_fish_configure_short_prompts_without_temp_dirs() {
        let sh = build_worktree_shell_launch("/bin/sh".into(), None).unwrap();
        assert!(sh.init_dir.is_none());
        assert_eq!(
            sh.env_ops,
            vec![EnvOp::Set {
                key: "PS1".into(),
                value: "$ ".into(),
            }]
        );

        let cmd = build_worktree_shell_launch("cmd.exe".into(), None).unwrap();
        assert!(cmd.init_dir.is_none());
        assert_eq!(
            cmd.env_ops,
            vec![EnvOp::Set {
                key: "PROMPT".into(),
                value: "$G ".into(),
            }]
        );

        let fish = build_worktree_shell_launch("/usr/bin/fish".into(), None).unwrap();
        assert!(fish.init_dir.is_none());
        assert_eq!(
            fish.args.first().map(String::as_str),
            Some("--init-command")
        );
    }
}
