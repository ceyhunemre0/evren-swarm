mod events;
mod manager;
mod process;
mod workspace;

pub use events::{EventSummary, parse_jsonl};
pub use manager::WorkerManager;
pub use process::CodexProcess;
pub use workspace::{WorkspaceLease, prepare_workspace};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};
use uuid::Uuid;

pub const MAX_RUNNING: usize = 3;
pub const MAX_QUEUED: usize = 16;
pub const MAX_TERMINAL: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct WorkerId(#[schemars(with = "String")] pub(crate) Uuid);
impl WorkerId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}
impl Default for WorkerId {
    fn default() -> Self {
        Self::new()
    }
}
impl std::fmt::Display for WorkerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkerMode {
    ReadOnly,
    Worktree,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkerState {
    Queued,
    Running,
    Succeeded,
    Failed,
    TimedOut,
    Cancelled,
}
impl WorkerState {
    pub fn terminal(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

#[derive(Clone, Debug)]
pub struct SpawnRequest {
    pub task: String,
    pub workspace: PathBuf,
    pub mode: WorkerMode,
    pub timeout: Option<Duration>,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct WorkerSnapshot {
    pub id: WorkerId,
    pub state: WorkerState,
    pub mode: WorkerMode,
    pub workspace: PathBuf,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct WorkerResult {
    pub id: WorkerId,
    pub state: WorkerState,
    pub output: String,
    pub output_truncated: bool,
    pub detail: Option<String>,
}
