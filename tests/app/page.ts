// Helpers for the real-app tests that drive the page: the browser's
// debugging protocol, waits on the page's state, the layout check, and
// starting and closing an app the way a person does. Nothing in the shipped
// app changes: the debugging port is opened by a WebView2 setting given to
// the test's own start only.

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import {
  closeWindows,
  exitWithin,
  startWithOwnData,
  waitForTitle,
  waitUntilGone,
  workspaceVersion,
  type StartedApp,
} from './windows.ts';

export const WINDOWS_ONLY = 'real-app tests run on Windows only';
// On a CI runner the WebView2 may never open the port; there the test skips
// itself, naming why, and the studio machine's run is the evidence.
export const NO_PORT = 'the WebView2 on this CI runner opened no debugging port';
export const TITLE_MS = 60_000;
export const EXIT_MS = 15_000;
// The WebView2 setting that opens the debugging port on a free port.
export const DEBUG_PORT = { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0' };

export const title = () => `Mediapp ${workspaceVersion()}`;

/** Starts an app with a data folder and waits for its drawn window. */
export function startDrawn(exe: string, dataFolder: string, env: Record<string, string> = {}): StartedApp {
  const app = startWithOwnData(exe, [], { dataFolder, env });
  const seen = waitForTitle(app.child.pid!, title(), TITLE_MS);
  if (!seen.matched) {
    app.cleanUp();
    throw new Error(`The window did not appear: ${JSON.stringify(seen)}`);
  }
  return app;
}

/** Closes the app as a person does and waits until nothing of it is left. */
export async function closeAndWait(app: StartedApp) {
  try {
    expect(closeWindows(app.child.pid!)).toBe(1);
    expect(await exitWithin(app, EXIT_MS)).toBe(0);
    await waitUntilGone((process) => process.commandLine.includes(app.dataFolder), EXIT_MS);
  } finally {
    app.cleanUp();
  }
}

export type Page = NonNullable<Awaited<ReturnType<typeof devtools>>>;

/** Runs the checks on the page, then closes the app as a person does. If
 * a check failed, the app is ended instead, so that failure is the one
 * reported and not a close question it left open. */
export async function withPage(app: StartedApp, page: Page, checks: () => Promise<void>) {
  let passed = false;
  try {
    await checks();
    passed = true;
  } finally {
    page.close();
    if (passed) await closeAndWait(app);
    else app.cleanUp();
  }
}

/** The page of the app started with this data folder, over the browser's
 * debugging protocol, through Node's own WebSocket. Null on a CI runner
 * whose WebView2 opened no port. */
export async function devtools(dataFolder: string) {
  const portFile = join(dataFolder, 'EBWebView', 'DevToolsActivePort');
  for (let i = 0; i < 300 && !existsSync(portFile); i++) await new Promise((r) => setTimeout(r, 200));
  if (!existsSync(portFile) && process.env.CI) return null;
  const port = readFileSync(portFile, 'utf8').split('\n')[0].trim();
  const targets = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()) as {
    type: string;
    webSocketDebuggerUrl: string;
  }[];
  const socket = new WebSocket(targets.find((t) => t.type === 'page')!.webSocketDebuggerUrl);
  await new Promise((resolve) => socket.addEventListener('open', resolve, { once: true }));
  let id = 0;
  // Sends one command and resolves with its answer.
  function call(method: string, params: object): Promise<Record<string, unknown>> {
    const ask = ++id;
    const answer = new Promise<Record<string, unknown>>((resolve) => {
      const listen = (event: MessageEvent) => {
        const message = JSON.parse(String(event.data));
        if (message.id === ask) {
          socket.removeEventListener('message', listen);
          resolve(message);
        }
      };
      socket.addEventListener('message', listen);
    });
    socket.send(JSON.stringify({ id: ask, method, params }));
    return answer;
  }
  return {
    /** Evaluates an expression in the page and returns its value; an
     * exception in the page fails the call with its text. */
    async evaluate<T>(expression: string): Promise<T> {
      const message = (await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })) as {
        result: { result: { value: T }; exceptionDetails?: { exception?: { description?: string }; text: string } };
      };
      const thrown = message.result.exceptionDetails;
      if (thrown) throw new Error(`The page threw: ${thrown.exception?.description ?? thrown.text}`);
      return message.result.result.value;
    },
    async send(method: string, params: object): Promise<void> {
      await call(method, params);
    },
    close: () => socket.close(),
  };
}

/** Evaluates an expression in the page, after a frame, until its value
 * passes the check or the time runs out; returns the last value, so the
 * caller's assertion shows what was there when time ran out. */
export async function waitFor<T>(
  page: Page,
  expression: string,
  ok: (value: T) => boolean,
  timeoutMs: number,
  everyMs = 200,
): Promise<T> {
  const started = performance.now();
  for (;;) {
    await page.evaluate('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))');
    const value = await page.evaluate<T>(expression);
    if (ok(value) || performance.now() - started > timeoutMs) return value;
    await new Promise((resolve) => setTimeout(resolve, everyMs));
  }
}

/** The layout is judged once it has settled, not in a frame of a resize
 * or reflow: up to 5 seconds, every 100 ms. */
export function settled<T>(page: Page, expression: string, ok: (value: T) => boolean): Promise<T> {
  return waitFor(page, expression, ok, 5_000, 100);
}

// Runs in the page. Problems: content cut by its own box; a control,
// heading or text sticking out of the box that holds it (its card, the
// sidebar, the content area, the window); anything needing sideways
// scrolling; two controls overlapping.
export const LAYOUT_PROBLEMS = `(() => {
  const problems = [];
  const label = (element) => (element.className + ' ' + element.textContent.trim().slice(0, 24)).trim();
  for (const element of document.querySelectorAll('body *')) {
    const style = getComputedStyle(element);
    const clips = /hidden|clip/.test(style.overflowX + style.overflowY) && !element.classList.contains('visually-hidden');
    if (clips && (element.scrollWidth > element.clientWidth + 1 || element.scrollHeight > element.clientHeight + 1)) {
      problems.push('cut: ' + label(element));
    }
    if (/auto|scroll/.test(style.overflowX) && element.scrollWidth > element.clientWidth + 1) {
      problems.push('sideways scrolling: ' + label(element));
    }
  }
  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth + 1) problems.push('page wider than window');
  const window_ = { left: 0, top: 0, right: root.clientWidth, bottom: Infinity };
  const inside = (r, box) => r.left >= box.left - 1 && r.right <= box.right + 1 && r.top >= box.top - 1 && r.bottom <= box.bottom + 1;
  const controls = [...document.querySelectorAll('button, label.option, h1, h2, legend:not(.visually-hidden), .name, .option > span')];
  for (const control of controls) {
    const holder = control.parentElement.closest('.card, .sidebar, .content');
    const box = holder ? holder.getBoundingClientRect() : window_;
    const rects = [control.getBoundingClientRect()];
    // The text itself, which can stick out of a box that does not grow.
    const range = document.createRange();
    range.selectNodeContents(control);
    rects.push(...range.getClientRects());
    for (const r of rects) {
      if (r.width > 0 && (!inside(r, box) || r.right > window_.right + 1)) {
        problems.push('outside ' + (holder ? holder.className.split(' ')[0] : 'window') + ': ' + label(control));
        break;
      }
    }
  }
  const boxes = [...document.querySelectorAll('button, label.option, h1, h2, legend:not(.visually-hidden), .name')];
  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i], b = boxes[j];
      if (a.contains(b) || b.contains(a)) continue;
      const r = a.getBoundingClientRect(), s = b.getBoundingClientRect();
      const overlap = Math.min(r.right, s.right) - Math.max(r.left, s.left) > 1 && Math.min(r.bottom, s.bottom) - Math.max(r.top, s.top) > 1;
      if (overlap) problems.push('overlap: ' + label(a) + ' / ' + label(b));
    }
  }
  return [...new Set(problems)];
})()`;

// ---------------------------------------------------------------------------
// Quick Drop's screen, as the test build shows it (spec 010).

/** Adds files to Quick Drop as a drop does, through the test build's
 * test-only command (S010 T1 (b)); the release has no such command. */
export async function addFiles(page: Page, paths: string[]): Promise<void> {
  await page.evaluate(`window.__TAURI_INTERNALS__.invoke('quick_drop_test_add', { paths: ${JSON.stringify(paths)} })`);
}

/** The cards on screen: each one's name, and its count when it does not
 * apply to every usable file (S010-R16). */
export const CARDS = `[...document.querySelectorAll('.card')].map((card) => [
  card.querySelector('.card-name').textContent.trim(),
  card.querySelector('.card-count')?.textContent.trim() ?? '',
])`;

/** The jobs on screen: the source's name, the job's state and the result
 * line. */
export const JOBS = `[...document.querySelectorAll('.job')].map((job) => ({
  name: job.querySelector('.name').textContent.trim(),
  state: job.dataset.state,
  progress: job.querySelector('progress.bar[value]')?.value ?? null,
  result: job.querySelector('.result')?.textContent.trim() ?? null,
}))`;

export type JobSeen = { name: string; state: string; progress: number | null; result: string | null };

/** Clicks the card whose name ends with the format's name, in any language. */
export async function pickCard(page: Page, format: string): Promise<void> {
  const clicked = await page.evaluate<boolean>(`(() => {
    const card = [...document.querySelectorAll('.card')].find((card) =>
      card.querySelector('.card-name').textContent.trim().endsWith(${JSON.stringify(` ${format}`)}));
    if (!card) return false;
    card.click();
    return true;
  })()`);
  expect(clicked, `no card for ${format}`).toBe(true);
}

/** Cards and a batch on screen together: adds the video and the picture,
 * picks "Convert to WebM" (the video only, so the batch has a long job),
 * then adds both again, so the cards are back beside the batch. */
export async function showCardsAndBatch(page: Page, video: string, picture: string, timeoutMs: number) {
  await addFiles(page, [video, picture]);
  expect((await waitFor<string[][]>(page, CARDS, (v) => v.length === 13, timeoutMs)).length).toBe(13);
  await pickCard(page, 'WebM');
  // The batch is there and the waiting files are emptied (S010-R19). The
  // two notices come apart in time, so both are waited for: otherwise the
  // first drop's cards, still on screen, would pass for the second drop's,
  // which are read again and only then shown (R16).
  const pickedShown = `[document.querySelectorAll('.batch .job').length, document.querySelectorAll('.card').length]`;
  expect(await waitFor<number[]>(page, pickedShown, (v) => v[0] > 0 && v[1] === 0, timeoutMs)).toEqual([1, 0]);
  await addFiles(page, [video, picture]);
  expect((await waitFor<string[][]>(page, CARDS, (v) => v.length === 13, timeoutMs)).length).toBe(13);
}

/** Cancels every job with the batch list's "Cancel all", if one is still
 * waiting or running, and waits until none is, so the app then closes
 * without the close question. */
export async function cancelEverything(page: Page, timeoutMs: number) {
  const active = `document.querySelectorAll('.job[data-state="waiting"], .job[data-state="running"]').length`;
  if ((await page.evaluate<number>(active)) > 0) {
    await page.evaluate(`document.querySelector('.batches-head .button').click()`);
  }
  expect(await waitFor<number>(page, active, (v) => v === 0, timeoutMs)).toBe(0);
}
