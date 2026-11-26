use crate::error::{Error, Result};
use std::{env, path::PathBuf, time::Duration};

pub const DEFAULT_ENDPOINT: &str = "https://evren-llmapi.ssyz.org.tr/v1";
pub const DEFAULT_MODEL: &str = "deepseek-v4.1-flash";
pub const DEFAULT_TIMEOUT_SECS: u64 = 300;
pub const MAX_TIMEOUT_SECS: u64 = 1800;
pub const MAX_TASK_BYTES: usize = 32 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Config {
    pub workspace_root: PathBuf,
    pub evren_endpoint: String,
    pub evren_model: String,
    pub worker_timeout: Duration,
    pub codex_bin: PathBuf,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let timeout = env::var("EVREN_SWARM_TIMEOUT_SECS")
            .ok()
            .map(|s| s.parse())
            .transpose()
            .map_err(|_| Error::Config("EVREN_SWARM_TIMEOUT_SECS must be an integer".into()))?
            .unwrap_or(DEFAULT_TIMEOUT_SECS);
        let config = Self {
            workspace_root: env::current_dir()?.canonicalize()?,
            evren_endpoint: env::var("EVREN_API_BASE_URL")
                .unwrap_or_else(|_| DEFAULT_ENDPOINT.into()),
            evren_model: env::var("EVREN_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into()),
            worker_timeout: Duration::from_secs(timeout),
            codex_bin: env::var_os("CODEX_BIN")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("codex")),
        };
        config.validate()?;
        Ok(config)
    }
    pub fn validate(&self) -> Result<()> {
        if self.workspace_root.as_os_str().is_empty() {
            return Err(Error::Config("workspace root is required".into()));
        }
        if self.worker_timeout.is_zero() || self.worker_timeout.as_secs() > MAX_TIMEOUT_SECS {
            return Err(Error::Config(format!(
                "timeout must be 1..={MAX_TIMEOUT_SECS} seconds"
            )));
        }
        if !(self.evren_endpoint.starts_with("https://")
            || self.evren_endpoint.starts_with("http://localhost"))
        {
            return Err(Error::Config("EVREN API endpoint must use HTTPS".into()));
        }
        Ok(())
    }
}
