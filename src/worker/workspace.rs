use crate::{
    error::{Error, Result},
    worker::WorkerMode,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub struct WorkspaceLease {
    pub path: PathBuf,
    pub worktree: bool,
}
// Worktrees are retained so worker changes cannot be silently destroyed.

pub fn prepare_workspace(
    root: &Path,
    requested: &Path,
    mode: WorkerMode,
    id: &str,
) -> Result<WorkspaceLease> {
    let root = root.canonicalize()?;
    let requested = requested.canonicalize()?;
    if !requested.starts_with(&root) {
        return Err(Error::Workspace(requested));
    }
    if mode == WorkerMode::ReadOnly {
        return Ok(WorkspaceLease {
            path: requested,
            worktree: false,
        });
    }
    let git = Command::new("git")
        .args(["-C"])
        .arg(&requested)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()?;
    if !git.status.success() {
        return Err(Error::InvalidRequest(
            "worktree mode requires a clean Git repository".into(),
        ));
    }
    let clean = Command::new("git")
        .args(["-C"])
        .arg(&requested)
        .args(["status", "--porcelain"])
        .output()?;
    if !clean.stdout.is_empty() {
        return Err(Error::InvalidRequest(
            "worktree mode requires a clean Git repository".into(),
        ));
    }
    let path = root.join(format!(".evren-worktree-{id}"));
    let status = Command::new("git")
        .args(["-C"])
        .arg(&requested)
        .args(["worktree", "add", "--detach"])
        .arg(&path)
        .output()?;
    if !status.status.success() {
        return Err(Error::Process("could not create detached worktree".into()));
    }
    Ok(WorkspaceLease {
        path,
        worktree: true,
    })
}
