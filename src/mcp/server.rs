use super::tools::EvrenMcp;
use crate::{config::Config, error::Result, worker::WorkerManager};
use rmcp::{ServiceExt, transport::stdio};
pub async fn serve(config: Config) -> Result<()> {
    let server = EvrenMcp::new(WorkerManager::new(config))
        .serve(stdio())
        .await
        .map_err(|e| crate::error::Error::Process(format!("MCP transport: {e}")))?;
    server
        .waiting()
        .await
        .map_err(|e| crate::error::Error::Process(format!("MCP server: {e}")))?;
    Ok(())
}
