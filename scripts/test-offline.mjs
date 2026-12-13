// Runs `npm test` with Cargo told to stay offline (S001-R7). It runs the test
// script itself rather than a copy of it, so the two can never drift apart.

import { spawnSync } from 'node:child_process';
import { isMain } from './is-main.mjs';

// The command that runs `npm test` offline. Under npm, the same npm is run
// through Node; run directly, npm is found on the search path.
export function offlineCommand(env = process.env) {
  const npm = env.npm_execpath;
  const base = npm
    ? { command: process.execPath, args: [npm, 'test'], shell: false }
    : { command: 'npm', args: ['test'], shell: process.platform === 'win32' };
  return { ...base, env: { ...env, CARGO_NET_OFFLINE: 'true' } };
}

if (isMain(import.meta)) {
  const { command, args, env, shell } = offlineCommand();
  const result = spawnSync(command, args, { stdio: 'inherit', env, shell });
  if (result.error) console.error(result.error.message);
  process.exit(result.status ?? 1);
}
