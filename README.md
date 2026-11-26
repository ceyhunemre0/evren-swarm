# Evren Swarm

Local STDIO MCP server. A Codex manager can delegate tasks to independent Codex CLI workers using EVREN `deepseek-v4.1-flash` at `https://evren-llmapi.ssyz.org.tr/v1`. The manager keeps its own provider. GLM selection and automatic routing are not implemented.

## Safety boundary

Workers run only in the MCP process's launch directory. The tool caller cannot pass a workspace path. Default mode is `read_only`; explicit `worktree` mode requires a clean Git repository. Detached worktrees are retained after completion for manual review. Tasks are capped at 32 KiB; captured output at 1 MiB. Limits: 3 running, 16 queued, 128 retained terminal results, 300-second default timeout, 1800-second maximum. State is in memory and disappears when the server exits. Keep credentials only in `EVREN_API_KEY`.

## Setup

Enter your EVREN key without displaying it or storing it in shell history:

```sh
read -s EVREN_API_KEY
export EVREN_API_KEY
test -n "$EVREN_API_KEY" && echo 'EVREN_API_KEY is set'
```

Paste the key at the hidden prompt and press Enter. This sets it only for the current terminal session. Start Codex from an environment that contains the variable; a separately launched desktop app may not inherit it. Never place the key in `codex mcp add --env`, command arguments, or project files.

```sh
rustup toolchain install stable
cd ~/Desktop/codes/evren-swarm
cargo build --release
./target/release/evren-swarm doctor
```

Set `EVREN_API_KEY` in the environment before `doctor` or starting Codex. `doctor` checks the CLI and model list, not generation. On a Mac with an SDK linker mismatch, prefix Cargo commands with `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` if that SDK is installed.

## Add to Codex

The npm launcher is packaged in this repository but not published. It requires Node.js 18+, Rust stable, and Codex CLI. It compiles the Rust binary on first use. To test the local package, run `npm pack`, then:

```sh
npx --yes --package ./evren-swarm-0.1.0.tgz evren-swarm --version
```

After publication, projects can register the MCP server with:

```sh
codex mcp add evren-swarm -- npx --yes --package evren-swarm@0.1.0 evren-swarm serve
```

Until publication, replace `evren-swarm@0.1.0` with the absolute path to the local `.tgz`. Codex must launch the MCP process in the active project directory. Clients that launch it elsewhere cannot select a project through the tool. On this Mac, set `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` in the launching environment for the first build. Do not pass the API key in the MCP command.

For the local binary:

```sh
codex mcp add evren-swarm -- \
  "$PWD/target/release/evren-swarm" \
  serve
```

In `~/.codex/config.toml`, add `env_vars = ["EVREN_API_KEY"]` under `[mcp_servers.evren-swarm]`. This forwards the variable by name without storing its value. Restart Codex and ensure its process has the variable. Never put the key in command arguments, `--env`, repository files, or logs. `init` is a dry run by default; `init --apply` registers the local binary with this `env_vars` entry.

Ask the manager: “Use `evren-swarm` to start three read-only workers in this workspace. Give each a short task, poll `worker_status`, then collect `worker_result`.” Tools: `spawn_worker`, `list_workers`, `worker_status`, `worker_result`, `cancel_worker`.

## Verification

`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo build --release`

## Scope

There is no dashboard, database, resume, automatic model routing, automatic merge, or Windows support. A real MCP test started three EVREN workers; all returned `OK`. Fake Codex tests cover cancellation, queue capacity, and timeout. FIFO, workspace, and shutdown edge cases remain untested.

### Worker execution policy

Callers describe the desired outcome; they do not need a special productivity prompt. The launcher supplies shared instructions to inspect relevant files, implement the main deliverable before optional polish, use task-relevant checks, and report blockers and incomplete work. Read-only remains the default; writing requires explicit worktree mode. These instructions guide model behavior and do not guarantee completion. A `turn.failed` event is reported as failure even if the CLI exits successfully.

### Waiting for workers

After `spawn_worker`, call `wait_worker` with `worker_id` and optional `timeout_seconds` (default 30, maximum 1800). It waits for completion and returns the terminal result, including failures and cancellation. `value: null` means only the wait expired; the worker continues. Call again if needed. Keep the wait below your MCP client request timeout. Existing status/result tools remain available. Restart the MCP connection after updating to discover the new tool.
