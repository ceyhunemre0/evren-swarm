#!/usr/bin/env node
import { spawnSync, spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const packageRoot = dirname(dirname(fileURLToPath(import.meta.url)));
const executable = join(packageRoot, 'target', 'release', process.platform === 'win32' ? 'evren-swarm.exe' : 'evren-swarm');

if (!existsSync(executable)) {
  const build = spawnSync('cargo', ['build', '--release', '--locked', '--manifest-path', join(packageRoot, 'Cargo.toml')], {
    cwd: packageRoot,
    env: process.env,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (build.error) {
    process.stderr.write('evren-swarm: Rust/Cargo is required for the first run.\n');
    process.exit(1);
  }
  if (build.status !== 0) {
    process.stderr.write(build.stderr || 'evren-swarm: build failed.\n');
    process.exit(build.status || 1);
  }
}

const child = spawn(executable, process.argv.slice(2), {
  cwd: process.cwd(),
  env: process.env,
  stdio: 'inherit',
});
child.on('error', () => {
  process.stderr.write('evren-swarm: could not start the binary.\n');
  process.exitCode = 1;
});
child.on('exit', (code, signal) => {
  process.exitCode = code ?? (signal ? 1 : 0);
});
