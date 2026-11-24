use crate::worker::{SpawnRequest, WorkerId, WorkerManager, WorkerMode};
use rmcp::{
    Json, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

#[derive(Clone)]
pub struct EvrenMcp {
    manager: WorkerManager,
    tool_router: ToolRouter<Self>,
}
impl EvrenMcp {
    pub fn new(manager: WorkerManager) -> Self {
        Self {
            manager,
            tool_router: Self::tool_router(),
        }
    }
}
#[derive(Deserialize, JsonSchema)]
pub struct SpawnArgs {
    pub task: String,
    pub workspace: String,
    pub mode: Option<String>,
    pub timeout_seconds: Option<u64>,
}
#[derive(Deserialize, JsonSchema)]
pub struct IdArgs {
    pub worker_id: String,
}
#[derive(Serialize, JsonSchema)]
pub struct ToolReply<T: Serialize> {
    pub ok: bool,
    pub value: T,
}
fn id(s: &str) -> std::result::Result<WorkerId, String> {
    Uuid::parse_str(s)
        .map(WorkerId)
        .map_err(|_| "invalid worker_id".into())
}
use uuid::Uuid;
#[tool_router]
impl EvrenMcp {
    #[tool(
        description = "Queue an isolated EVREN Codex worker. Workspace must be below the configured root."
    )]
    async fn spawn_worker(
        &self,
        Parameters(args): Parameters<SpawnArgs>,
    ) -> Result<Json<ToolReply<String>>, String> {
        let mode = match args.mode.as_deref() {
            None | Some("read_only") => WorkerMode::ReadOnly,
            Some("worktree") => WorkerMode::Worktree,
            Some(_) => return Err("mode must be read_only or worktree".into()),
        };
        let timeout = args.timeout_seconds.map(Duration::from_secs);
        let worker_id = self
            .manager
            .spawn(SpawnRequest {
                task: args.task,
                workspace: PathBuf::from(args.workspace),
                mode,
                timeout,
            })
            .await
            .map_err(|e| e.to_string())?;
        Ok(Json(ToolReply {
            ok: true,
            value: worker_id.to_string(),
        }))
    }
    #[tool(description = "List all queued, running and retained terminal workers.")]
    async fn list_workers(&self) -> Json<ToolReply<Vec<crate::worker::WorkerSnapshot>>> {
        Json(ToolReply {
            ok: true,
            value: self.manager.list().await,
        })
    }
    #[tool(description = "Return the current state of one worker.")]
    async fn worker_status(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<Json<ToolReply<crate::worker::WorkerSnapshot>>, String> {
        let x = self
            .manager
            .status(id(&args.worker_id)?)
            .await
            .map_err(|e| e.to_string())?;
        Ok(Json(ToolReply { ok: true, value: x }))
    }
    #[tool(description = "Return a terminal worker result.")]
    async fn worker_result(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<Json<ToolReply<crate::worker::WorkerResult>>, String> {
        let x = self
            .manager
            .result(id(&args.worker_id)?)
            .await
            .map_err(|e| e.to_string())?;
        Ok(Json(ToolReply { ok: true, value: x }))
    }
    #[tool(description = "Cancel a queued or running worker.")]
    async fn cancel_worker(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<Json<ToolReply<bool>>, String> {
        self.manager
            .cancel(id(&args.worker_id)?)
            .await
            .map_err(|e| e.to_string())?;
        Ok(Json(ToolReply {
            ok: true,
            value: true,
        }))
    }
}
#[tool_handler]
impl ServerHandler for EvrenMcp {}
