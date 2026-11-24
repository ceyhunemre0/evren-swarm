use crate::{
    config::Config,
    error::{Error, Result},
    mcp, provider,
};
use clap::{Parser, Subcommand};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Parser)]
#[command(
    name = "evren-swarm",
    version,
    about = "Isolated EVREN Codex worker MCP server"
)]
pub struct Cli {
    #[arg(long, global = true, env = "EVREN_SWARM_WORKSPACE_ROOT")]
    pub workspace_root: PathBuf,
    #[command(subcommand)]
    pub command: Command,
}
#[derive(Subcommand)]
pub enum Command {
    Init {
        #[arg(long)]
        apply: bool,
    },
    Doctor,
    Serve,
}
pub async fn run(cli: Cli) -> Result<()> {
    let config = Config::from_env(cli.workspace_root)?;
    match cli.command {
        Command::Init { apply } => init(apply).await,
        Command::Doctor => doctor(&config).await,
        Command::Serve => mcp::serve(config).await,
    }
}
async fn init(apply: bool) -> Result<()> {
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".codex")))
        .ok_or_else(|| Error::Config("cannot find CODEX_HOME".into()))?;
    let path = home.join("config.toml");
    let bin = std::env::current_exe().map_err(Error::Io)?;
    let block = format!(
        "\n# evren-swarm MCP server\n[mcp_servers.evren-swarm]\ncommand = \"{}\"\nargs = [\"--workspace-root\", \"/ABSOLUTE/WORKSPACE/ROOT\", \"serve\"]\n",
        bin.display()
    );
    if !apply {
        println!(
            "dry run: would add evren-swarm MCP configuration to {}",
            path.display()
        );
        return Ok(());
    }
    tokio::fs::create_dir_all(&home).await?;
    let old = tokio::fs::read_to_string(&path).await.unwrap_or_default();
    if old.contains("[mcp_servers.evren-swarm]") {
        println!("already configured: {}", path.display());
        return Ok(());
    }
    if path.exists() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Config("clock error".into()))?
            .as_secs();
        tokio::fs::copy(&path, path.with_extension(format!("toml.bak-{stamp}"))).await?;
    }
    let temp = path.with_extension("toml.tmp");
    tokio::fs::write(&temp, format!("{old}{block}")).await?;
    tokio::fs::rename(temp, path).await?;
    println!("configured evren-swarm MCP; replace /ABSOLUTE/WORKSPACE/ROOT before use");
    Ok(())
}
async fn doctor(config: &Config) -> Result<()> {
    let codex = tokio::process::Command::new(&config.codex_bin)
        .arg("exec")
        .arg("--help")
        .output()
        .await
        .map_err(|_| Error::Process("Codex CLI is unavailable".into()))?;
    if !codex.status.success() {
        return Err(Error::Process("Codex CLI does not support exec".into()));
    }
    let check = provider::check_api(config).await?;
    if !check.model_available {
        return Err(Error::Provider(
            "configured EVREN model is unavailable".into(),
        ));
    }
    println!("doctor: Codex CLI and EVREN model are available");
    Ok(())
}
