// Real-app test (Windows): `npm run dev` opens the app's window with the
// version shown, then the test stops every process it started. On other
// systems it skips itself and says so.

import { expect, test } from 'vitest';
import {
  debugExe,
  descendants,
  isWindows,
  killTree,
  listProcesses,
  startWithOwnData,
  waitForTitle,
  waitUntilGone,
  workspaceVersion,
  type ProcessInfo,
} from './windows.ts';

// The plan's limits: up to 10 minutes for the first window (a cold debug
// build), then 15 s for the processes to disappear.
const WINDOW_MS = 10 * 60_000;
const GONE_MS = 15_000;
const debugPath = debugExe.toLowerCase();

// The npm that runs this test, or npm on the search path.
function npmRunDev() {
  const npm = process.env.npm_execpath;
  return npm
    ? { command: process.execPath, args: [npm, 'run', 'dev'], shell: false }
    : { command: 'npm', args: ['run', 'dev'], shell: true };
}

test('s001_r4_dev_command_opens_the_window', { timeout: WINDOW_MS + 120_000 }, async (context) => {
  if (!isWindows) context.skip('real-app tests run on Windows only');
  const { command, args, shell } = npmRunDev();
  const dev = startWithOwnData(command, args, { shell });
  const seen: ProcessInfo[] = [];
  const remember = (processes: ProcessInfo[]) => {
    for (const process of processes) {
      if (!seen.some((known) => known.pid === process.pid && known.created === process.created)) seen.push(process);
    }
  };
  try {
    // Wait for the debug executable that npm run dev started.
    const deadline = Date.now() + WINDOW_MS;
    let app: ProcessInfo | undefined;
    while (!app && Date.now() < deadline) {
      if (dev.child.exitCode !== null) throw new Error(`npm run dev exited with ${dev.child.exitCode}`);
      const tree = descendants(dev.child.pid!, listProcesses());
      remember(tree);
      app = tree.find((process) => process.path.toLowerCase() === debugPath);
      if (!app) await new Promise((resolve) => setTimeout(resolve, 2_000));
    }
    expect(app, 'npm run dev never started target/debug/mediapp.exe').toBeDefined();

    // Its window shows the codename and the workspace version.
    const expected = `Mediapp ${workspaceVersion()}`;
    const window = waitForTitle(app!.pid, expected, Math.max(deadline - Date.now(), 60_000));
    expect(window, JSON.stringify(window)).toMatchObject({ matched: true });
    expect(window.titles).toEqual([expected]);
    remember(descendants(dev.child.pid!, listProcesses()));
  } finally {
    // Stop the whole tree npm run dev started, then check that nothing it
    // started is left: not Vite, not the app, not the WebView2 helpers.
    killTree(dev.child.pid!);
    const left = await waitUntilGone(
      (process) =>
        process.commandLine.includes(dev.dataFolder) ||
        seen.some((known) => known.pid === process.pid && known.created === process.created),
      GONE_MS,
    );
    dev.cleanUp();
    expect(left.map((process) => `${process.name} ${process.pid}`)).toEqual([]);
  }
});
