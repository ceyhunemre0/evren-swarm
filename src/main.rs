use clap::Parser;
use evren_swarm::cli::{self, Cli};
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    if let Err(error) = cli::run(Cli::parse()).await {
        eprintln!("evren-swarm: {error}");
        std::process::exit(1);
    }
}
