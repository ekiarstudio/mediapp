// Start-up time (S001-N3), for the `startup-time` CI job: starts the release
// build five times with the same WebView2 data, measures the time until the
// window shows the codename and version, and reports the first start apart
// from the median of the other four. It fails only if the app never becomes
// ready within 60 s, never because of the number.
//
// Run: node tests/app/startup-time.ts   (after npm run build, on Windows)
// The summary is printed, and added to the job summary when
// GITHUB_STEP_SUMMARY names a file.

import { appendFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { isMain } from '../../scripts/is-main.mjs';
import { isWindows, measureStartup, releaseExe, workspaceVersion } from './windows.ts';

export const RUNS = 5;
export const LIMIT_MS = 60_000;

// The first start, and the median of the others.
export function summarize(times: number[]) {
  const [first, ...rest] = times;
  const sorted = [...rest].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return { first, median };
}

export function summaryText(times: number[]) {
  const { first, median } = summarize(times);
  const seconds = (ms: number) => `${(ms / 1000).toFixed(2)} s`;
  return [
    '### Start-up time (S001-N3)',
    '',
    'Time from starting `mediapp.exe` until its window shows the codename and version. Reported only; the number never fails the job.',
    '',
    '| Start | Time |',
    '|---|---|',
    `| First | ${seconds(first)} |`,
    `| Median of the next ${times.length - 1} | ${seconds(median)} |`,
    '',
    `Every start: ${times.map(seconds).join(', ')}.`,
    '',
  ].join('\n');
}

async function main() {
  if (!isWindows) {
    console.log('The start-up time is measured on Windows only.');
    return 0;
  }
  const title = `Mediapp ${workspaceVersion()}`;
  const dataFolder = mkdtempSync(join(tmpdir(), 'mediapp-webview-'));
  const times: number[] = [];
  try {
    for (let run = 1; run <= RUNS; run += 1) {
      const elapsed = await measureStartup(releaseExe, title, LIMIT_MS, dataFolder);
      if (elapsed === null) {
        console.error(`::error title=Start-up time::Start ${run}: the window did not show "${title}" within 60 s.`);
        return 1;
      }
      times.push(elapsed);
      console.log(`Start ${run}: ${(elapsed / 1000).toFixed(2)} s`);
    }
  } finally {
    rmSync(dataFolder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  }
  const text = summaryText(times);
  console.log(`\n${text}`);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, text);
  return 0;
}

if (isMain(import.meta)) process.exitCode = await main();
