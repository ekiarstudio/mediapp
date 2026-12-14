// Real-app tests (Windows): they run against the executable that `npm test`
// builds first with `npm run build`. A missing executable on Windows fails
// them; on other systems they skip themselves and say so.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import {
  closeWindows,
  descendants,
  exitWithin,
  isWindows,
  releaseExe,
  root,
  targetDir,
  startWithOwnData,
  waitForTitle,
  waitUntilGone,
  workspaceVersion,
} from './windows.ts';

const WINDOWS_ONLY = 'real-app tests run on Windows only';
// The plan's generous limits: first title, exit, helper processes.
const TITLE_MS = 60_000;
const EXIT_MS = 15_000;
const HELPERS_MS = 15_000;

function requireExe() {
  if (!existsSync(releaseExe)) throw new Error(`${releaseExe} is missing; run npm run build first (npm test does).`);
}

test('s001_r5_release_build_has_no_installer', (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  // --no-bundle: the build makes the executable and no installer.
  expect(existsSync(join(targetDir, 'release', 'bundle'))).toBe(false);
});

test('s001_r3_build_carries_workspace_version', (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const read = spawnSync(
    'powershell.exe',
    [
      '-NoProfile',
      '-NonInteractive',
      '-Command',
      `(Get-Item -LiteralPath '${releaseExe}').VersionInfo | ConvertTo-Json -Compress`,
    ],
    { encoding: 'utf8' },
  );
  const info = JSON.parse(read.stdout);
  const version = workspaceVersion();
  const [major, minor, patch] = version.split(/[.+-]/).map(Number);
  // The text versions carry the workspace version; the numeric file version
  // is its first three numbers (Windows has no place for a pre-release).
  expect(info.FileVersion).toBe(version);
  expect(info.ProductVersion).toBe(version);
  expect([info.FileMajorPart, info.FileMinorPart, info.FileBuildPart]).toEqual([major, minor, patch]);
});

test('s001_r1_real_window_shows_codename_and_version', { timeout: TITLE_MS + 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const app = startWithOwnData(releaseExe, []);
  try {
    const expected = `Mediapp ${workspaceVersion()}`;
    const seen = waitForTitle(app.child.pid!, expected, TITLE_MS);
    // The title changes only after the page rendered the version the core
    // reported (S001-R1), and the app has exactly one visible window.
    expect(seen, JSON.stringify(seen)).toMatchObject({ matched: true, exited: false });
    expect(seen.titles).toEqual([expected]);
  } finally {
    app.cleanUp();
  }
});

test(
  's001_r2_closing_window_leaves_no_process',
  { timeout: TITLE_MS + EXIT_MS + HELPERS_MS + 60_000 },
  async (context) => {
    if (!isWindows) context.skip(WINDOWS_ONLY);
    requireExe();
    const app = startWithOwnData(releaseExe, []);
    try {
      const pid = app.child.pid!;
      expect(waitForTitle(pid, `Mediapp ${workspaceVersion()}`, TITLE_MS).matched).toBe(true);
      // The app's own processes, including the WebView2 helpers it started.
      const started = descendants(pid);
      expect(started.some((process) => process.commandLine.includes(app.dataFolder))).toBe(true);

      expect(closeWindows(pid)).toBe(1);
      expect(await exitWithin(app, EXIT_MS)).toBe(0);

      // Nothing of the app is left: no process using its data folder or
      // running its executable, and none of the processes it started.
      const startedIds = new Set(started.map((process) => `${process.pid}@${process.created}`));
      const left = await waitUntilGone(
        (process) =>
          process.commandLine.includes(app.dataFolder) ||
          process.path.toLowerCase() === releaseExe.toLowerCase() ||
          startedIds.has(`${process.pid}@${process.created}`),
        HELPERS_MS,
      );
      expect(left.map((process) => `${process.name} ${process.pid}`)).toEqual([]);
    } finally {
      app.cleanUp();
    }
  },
);

// The other half, that the app's normal build does not turn the test steps
// on, is the Rust test of the same name in crates/engine/tests/contract.rs.
test('s003_r30_release_knows_no_test_steps', (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  // Every capability id of the steps that exist only for automated checks.
  const source = readFileSync(join(root, 'crates', 'engine', 'src', 'test_steps.rs'), 'utf8');
  const ids = [...new Set([...source.matchAll(/"(test\.[a-z][a-z0-9.-]*)"/g)].map((match) => match[1]))];
  expect(ids).toContain('test.wait');
  expect(ids).toContain('test.child');

  const exe = readFileSync(releaseExe);
  // The search finds the app's own command names, so a missing id is
  // really missing and not stored some other way.
  expect(exe.includes('close_question_shown')).toBe(true);
  expect(ids.filter((id) => exe.includes(id))).toEqual([]);
  // Nor the command that adds files for the real-app tests of spec 010,
  // while Quick Drop's own commands are there. The test build that has it
  // is checked to hold the name (tests/app/test-build.ts).
  expect(exe.includes('quick_drop_pick')).toBe(true);
  expect(exe.includes('quick_drop_test_add')).toBe(false);
});
