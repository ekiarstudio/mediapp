// The first step of `npm test`: on Windows the release build (`npm run
// build`), which the real-app tests in tests/app/ then run against; on other
// systems only the interface build, because the real-app tests skip
// themselves there.

import { spawnSync } from 'node:child_process';
import { isMain } from './is-main.mjs';

// The npm script to run on this system.
export function buildScript(platform = process.platform) {
  return platform === 'win32' ? 'build' : 'interface:build';
}

// The command that runs it. Under npm, the same npm is run through Node; run
// directly, npm is found on the search path.
export function buildCommand(platform = process.platform, env = process.env) {
  const args = ['run', buildScript(platform)];
  return env.npm_execpath
    ? { command: process.execPath, args: [env.npm_execpath, ...args], shell: false }
    : { command: 'npm', args, shell: platform === 'win32' };
}

if (isMain(import.meta)) {
  const { command, args, shell } = buildCommand();
  const result = spawnSync(command, args, { stdio: 'inherit', shell });
  if (result.error) console.error(result.error.message);
  process.exit(result.status ?? 1);
}
