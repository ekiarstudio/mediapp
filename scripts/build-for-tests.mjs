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

// On Windows, then the test build of the real-app tests of spec 010: a
// release build with the test-only steps, in its own target folder, with
// FFmpeg beside it. It is made here, once, before any test runs, so it is
// never rebuilt while another test's app is running (S010 T17).
export function testBuildSteps(platform = process.platform) {
  if (platform !== 'win32') return [];
  return [
    [
      'cargo',
      'build',
      '--release',
      '--locked',
      '-p',
      'mediapp',
      '--features',
      'test-steps,tauri/custom-protocol',
      '--target-dir',
      'target/quick-drop-test',
    ],
    ['node', 'scripts/ffmpeg.mjs', '--copy', 'target/quick-drop-test/release/ffmpeg'],
  ];
}

if (isMain(import.meta)) {
  const { command, args, shell } = buildCommand();
  const steps = [
    [command, args, shell],
    ...testBuildSteps().map(([program, ...rest]) => [program === 'node' ? process.execPath : program, rest, false]),
  ];
  for (const [program, programArgs, inShell] of steps) {
    const result = spawnSync(program, programArgs, { stdio: 'inherit', shell: inShell });
    if (result.error) console.error(result.error.message);
    if (result.status !== 0) process.exit(result.status ?? 1);
  }
}
