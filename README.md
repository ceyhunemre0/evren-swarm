# Evren Swarm

Local MCP server that queues up to three isolated Codex CLI workers using the EVREN model `evren/deepseek-v4.1-flash-tr`. It does not alter the GPT manager's provider.

## Safety boundary

Workers accept only a task, an explicit workspace below `--workspace-root`, a fixed EVREN model, and `read_only` (default) or opt-in detached `worktree` mode. Task input is capped at 32 KiB; captured output at 1 MiB. The scheduler retains 128 terminal results and has FIFO limits of 3 active / 16 waiting workers. Credentials stay in `EVREN_API_KEY`; neither CLI arguments, files, nor logs contain them.

## Setup

```sh
rustup toolchain install stable
cd ~/Desktop/codes/evren-swarm
cargo build --release
export EVREN_API_KEY='…'
./target/release/evren-swarm --workspace-root "$PWD" doctor
./target/release/evren-swarm --workspace-root "$PWD" init       # dry run
./target/release/evren-swarm --workspace-root "$PWD" init --apply
```

Replace the placeholder workspace path written by `init --apply` before starting the server. `serve` uses STDIO and is intended to be launched by an MCP client.

## Verification

`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo build --release`

## Scope

There is no dashboard, database, resume support, auto-routing, auto-merge, Windows support, or global Codex-provider rewrite. A worktree is detached and removed on worker completion; it is never merged automatically.
