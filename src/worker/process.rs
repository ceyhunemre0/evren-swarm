use crate::{
    config::{Config, MAX_OUTPUT_BYTES},
    error::{Error, Result},
    worker::{WorkerMode, WorkerResult, WorkerState},
};
use std::{ffi::OsStr, path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time};
use tokio_util::sync::CancellationToken;

pub struct CodexProcess {
    config: Config,
}
impl CodexProcess {
    pub fn new(config: Config) -> Self {
        Self { config }
    }
    pub async fn run(
        &self,
        id: crate::worker::WorkerId,
        task: &str,
        workspace: &Path,
        mode: WorkerMode,
        timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<WorkerResult> {
        let home = std::env::temp_dir().join(format!("evren-swarm-{id}"));
        tokio::fs::create_dir_all(&home).await?;
        // This file contains endpoint/model only. The credential remains solely in the inherited environment.
        let cfg = format!(
            "model_provider = \"evren\"\n[model_providers.evren]\nname = \"EVREN\"\nbase_url = \"{}\"\nenv_key = \"EVREN_API_KEY\"\nwire_api = \"responses\"\n",
            self.config.evren_endpoint
        );
        tokio::fs::write(home.join("config.toml"), cfg).await?;
        let instructions = worker_instructions(mode);
        let mut command = Command::new(&self.config.codex_bin);
        command
            .args([
                OsStr::new("exec"),
                OsStr::new("--json"),
                OsStr::new("--ephemeral"),
                OsStr::new("--ignore-rules"),
                OsStr::new("--skip-git-repo-check"),
                OsStr::new("-c"),
                OsStr::new(&instructions),
                OsStr::new("--model"),
                OsStr::new(&self.config.evren_model),
                OsStr::new("--sandbox"),
                OsStr::new(if mode == WorkerMode::ReadOnly {
                    "read-only"
                } else {
                    "workspace-write"
                }),
                OsStr::new("-C"),
            ])
            .arg(workspace)
            .arg(task)
            .env("CODEX_HOME", &home)
            .env_remove("CODEX_MCP_CONFIG")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        unsafe {
            command.pre_exec(|| {
                if libc::setpgid(0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command
            .spawn()
            .map_err(|_| Error::Process("could not start Codex CLI".into()))?;
        let pid = child
            .id()
            .ok_or_else(|| Error::Process("worker has no process id".into()))?
            as i32;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Process("could not capture stdout".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| Error::Process("could not capture stderr".into()))?;
        let out = tokio::spawn(read_bounded(stdout, MAX_OUTPUT_BYTES));
        let err = tokio::spawn(read_bounded(stderr, MAX_OUTPUT_BYTES));
        let mut needs_reap = false;
        let state = tokio::select! {
            outcome = time::timeout(timeout, child.wait()) => match outcome { Ok(Ok(s)) if s.success() => WorkerState::Succeeded, Ok(Ok(_)) | Ok(Err(_)) => WorkerState::Failed, Err(_) => { terminate_group(pid).await; needs_reap = true; WorkerState::TimedOut } },
            _ = cancel.cancelled() => { terminate_group(pid).await; needs_reap = true; WorkerState::Cancelled },
        };
        if needs_reap {
            let _ = child.wait().await;
        }
        let (output, truncated) = out
            .await
            .map_err(|_| Error::Process("stdout reader failed".into()))?;
        let (stderr, stderr_truncated) = err
            .await
            .map_err(|_| Error::Process("stderr reader failed".into()))?;
        let _ = tokio::fs::remove_dir_all(&home).await;
        let events = super::parse_jsonl(&output, MAX_OUTPUT_BYTES);
        let state = if state == WorkerState::Succeeded && events.turn_failed {
            WorkerState::Failed
        } else {
            state
        };
        let detail = if stderr.is_empty() {
            None
        } else {
            Some(
                String::from_utf8_lossy(&stderr)
                    .chars()
                    .take(2048)
                    .collect(),
            )
        };
        Ok(WorkerResult {
            id,
            state,
            output: String::from_utf8_lossy(&output).into_owned(),
            output_truncated: truncated || stderr_truncated,
            detail,
        })
    }
}
async fn read_bounded<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
    limit: usize,
) -> (Vec<u8>, bool) {
    let mut all = Vec::new();
    let mut buf = [0; 8192];
    let mut clipped = false;
    loop {
        match reader.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let remaining = limit.saturating_sub(all.len());
                all.extend_from_slice(&buf[..n.min(remaining)]);
                clipped |= n > remaining;
            }
        }
    }
    (all, clipped)
}
async fn terminate_group(pid: i32) {
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    time::sleep(Duration::from_secs(2)).await;
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
}

// Common execution policy belongs to the launcher, not to each caller's task.
fn worker_instructions(mode: WorkerMode) -> String {
    let permissions = match mode {
        WorkerMode::ReadOnly => {
            "This is a read-only task. Inspect and report; do not modify files."
        }
        WorkerMode::Worktree => {
            "Implement requested changes directly in the provided worktree. Preserve unrelated files. Do not merge or change the parent branch."
        }
    };
    let policy = format!(
        "You are a focused implementation worker. {permissions} \
         Follow the user's requested outcome and repository instructions. \
         Inspect only what is needed to understand the task, then make concrete progress on the main deliverable. \
         For implementation tasks, produce a minimal working version before optional polish. \
         Research, asset downloads, font discovery, and additional tools are appropriate only when required by the task; otherwise use existing or local resources. \
         Do not spend the task on planning alone. Run checks relevant to the changes. \
         If blocked, report the specific blocker promptly. \
         Finish with completed work, changed file paths, checks performed, and any incomplete requirements. Never claim unperformed work."
    );
    format!(
        "developer_instructions={}",
        serde_json::to_string(&policy).expect("string serialization")
    )
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn policy_is_valid_toml_string_and_respects_mode() {
        for mode in [WorkerMode::ReadOnly, WorkerMode::Worktree] {
            let setting = worker_instructions(mode);
            let policy: String =
                serde_json::from_str(setting.strip_prefix("developer_instructions=").unwrap())
                    .unwrap();
            assert!(policy.contains("repository instructions"));
            assert_eq!(
                policy.contains("do not modify files"),
                mode == WorkerMode::ReadOnly
            );
            assert_eq!(
                policy.contains("provided worktree"),
                mode == WorkerMode::Worktree
            );
        }
    }
}
