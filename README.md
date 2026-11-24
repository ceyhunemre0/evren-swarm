# Evren Swarm

Local STDIO MCP server. A Codex manager can delegate tasks to independent Codex CLI workers using EVREN `deepseek-v4.1-flash` at `https://evren-llmapi.ssyz.org.tr/v1`. The manager keeps its own provider. GLM selection and automatic routing are not implemented.

## Safety boundary

Workers accept a task and workspace inside `--workspace-root`. Default mode is `read_only`; explicit `worktree` mode requires a clean Git repository. Detached worktrees are retained after completion for manual review. Tasks are capped at 32 KiB; captured output at 1 MiB. Limits: 3 running, 16 queued, 128 retained terminal results, 300-second default timeout, 1800-second maximum. State is in memory and disappears when the server exits. Keep credentials only in `EVREN_API_KEY`.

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
./target/release/evren-swarm --workspace-root "$PWD" doctor
```

Set `EVREN_API_KEY` in the environment before `doctor` or starting Codex. `doctor` checks the CLI and model list, not generation. On a Mac with an SDK linker mismatch, prefix Cargo commands with `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` if that SDK is installed.

## Add to Codex

The npm launcher is packaged in this repository but not published. It requires Node.js 18+, Rust stable, and Codex CLI. It compiles the Rust binary on first use. To test the local package, run `npm pack`, then:

```sh
npx --yes --package ./evren-swarm-0.1.0.tgz evren-swarm --version
```

After publication, projects can register the MCP server with:

```sh
codex mcp add evren-swarm -- npx --yes --package evren-swarm@0.1.0 evren-swarm --workspace-root "/ABSOLUTE/WORKSPACE/ROOT" serve
```

Until publication, replace `evren-swarm@0.1.0` with the absolute path to the local `.tgz`. On this Mac, set `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` in the launching environment for the first build. Do not pass the API key in the MCP command.

Replace the root placeholder with the absolute directory workers may access:

```sh
codex mcp add evren-swarm -- \
  "$PWD/target/release/evren-swarm" \
  --workspace-root "/ABSOLUTE/WORKSPACE/ROOT" serve
```

Restart Codex and ensure its MCP process inherits `EVREN_API_KEY`. Never put the key in command arguments, `--env`, repository files, or logs. `init` is a dry run by default; `init --apply` writes a placeholder root that requires editing. The explicit command above is recommended for manual setup.

Ask the manager: “Use `evren-swarm` to start three read-only workers in this workspace. Give each a short task, poll `worker_status`, then collect `worker_result`.” Tools: `spawn_worker`, `list_workers`, `worker_status`, `worker_result`, `cancel_worker`.

## Verification

`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo build --release`

## Scope

There is no dashboard, database, resume, automatic model routing, automatic merge, or Windows support. A real MCP test started three EVREN workers; all returned `OK`. Fake Codex tests cover cancellation, queue capacity, and timeout. FIFO, workspace, and shutdown edge cases remain untested.
