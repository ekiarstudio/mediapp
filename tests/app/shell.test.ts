// Real-app tests of the app shell (spec 002), on Windows. Each start gets
// its own WebView2 data folder and settings folder (windows.ts), so no test
// reads or changes the owner's own choices.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import {
  closeWindows,
  exitWithin,
  isWindows,
  moveWindow,
  releaseExe,
  root,
  targetDir,
  settingsFolder,
  showWindow,
  startWithOwnData,
  titlesUntil,
  waitForTitle,
  waitUntilGone,
  windowPlace,
  workArea,
  workspaceVersion,
  type StartedApp,
} from './windows.ts';

const WINDOWS_ONLY = 'real-app tests run on Windows only';
const TITLE_MS = 60_000;
const EXIT_MS = 15_000;
const noReadyDir = join(targetDir, 'no-ready');
const title = () => `Mediapp ${workspaceVersion()}`;

const folders: string[] = [];
afterEach(() => {
  for (const folder of folders.splice(0))
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
});

function newDataFolder(settings?: string): string {
  const folder = mkdtempSync(join(tmpdir(), 'mediapp-shell-'));
  folders.push(folder);
  if (settings !== undefined) {
    mkdirSync(settingsFolder(folder), { recursive: true });
    writeFileSync(join(settingsFolder(folder), 'settings.json'), settings);
  }
  return folder;
}

function requireExe(exe = releaseExe) {
  if (!existsSync(exe)) throw new Error(`${exe} is missing; run npm run build first (npm test does).`);
}

/** Starts the release app with a data folder and waits for its drawn window. */
function startDrawn(dataFolder: string, env: Record<string, string> = {}): StartedApp {
  const app = startWithOwnData(releaseExe, [], { dataFolder, env });
  const seen = waitForTitle(app.child.pid!, title(), TITLE_MS);
  if (!seen.matched) {
    app.cleanUp();
    throw new Error(`The window did not appear: ${JSON.stringify(seen)}`);
  }
  return app;
}

/** Closes the app as a person does and waits until nothing of it is left. */
async function closeAndWait(app: StartedApp) {
  expect(closeWindows(app.child.pid!)).toBe(1);
  expect(await exitWithin(app, EXIT_MS)).toBe(0);
  await waitUntilGone((process) => process.commandLine.includes(app.dataFolder), EXIT_MS);
  app.cleanUp();
}

test('s002_r17_window_hidden_until_drawn', { timeout: TITLE_MS + 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const app = startWithOwnData(releaseExe, [], { dataFolder: newDataFolder() });
  try {
    const { seen, matched } = titlesUntil(app.child.pid!, title(), TITLE_MS);
    // Before the drawn window, no window of the app was visible at all: no
    // frame in another theme, language or with an empty page.
    expect(matched).toBe(true);
    expect(seen.filter((titles) => titles !== '' && titles !== title())).toEqual([]);
  } finally {
    app.cleanUp();
  }
});

test('s002_r19_damaged_file_still_starts', { timeout: TITLE_MS + 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const app = startDrawn(newDataFolder('{ this is not json'));
  await closeAndWait(app);
  // Closing wrote a whole, readable file again.
  const saved = JSON.parse(readFileSync(join(settingsFolder(app.dataFolder), 'settings.json'), 'utf8'));
  expect(saved.window.width).toBeGreaterThan(0);
});

test('s002_r23_window_restores_size_and_position', { timeout: 8 * (TITLE_MS + EXIT_MS) }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const dataFolder = newDataFolder();
  const pid = (app: StartedApp) => app.child.pid!;

  // Move and resize, close, start again: same place. The place fits inside
  // the main screen, whatever its size (CI runners have small screens, and
  // the app rightly fits a larger window to the screen, R22).
  const work = workArea();
  const target = {
    left: work.left + 40,
    top: work.top + 30,
    width: Math.min(1100, work.width - 100),
    height: Math.min(760, work.height - 80),
  };
  let app = startDrawn(dataFolder);
  moveWindow(pid(app), target.left, target.top, target.width, target.height);
  const placed = windowPlace(pid(app))!;
  expect(placed).toMatchObject({ ...target, maximized: false });
  await closeAndWait(app);
  app = startDrawn(dataFolder);
  expect(windowPlace(pid(app))).toEqual(placed);

  // Maximise, close, start again: maximised; restoring gives the normal place.
  showWindow(pid(app), 'maximize');
  expect(windowPlace(pid(app))?.maximized).toBe(true);
  await closeAndWait(app);
  app = startDrawn(dataFolder);
  expect(windowPlace(pid(app))?.maximized).toBe(true);
  // Minimised from maximised, then restored: maximised again, as Windows
  // does; the app never takes it out of that state by itself.
  showWindow(pid(app), 'minimize');
  showWindow(pid(app), 'restore');
  expect(windowPlace(pid(app))?.maximized).toBe(true);
  showWindow(pid(app), 'restore');
  expect(windowPlace(pid(app))).toEqual(placed);

  // Minimise, close, start again: the normal place, not minimised.
  showWindow(pid(app), 'minimize');
  expect(windowPlace(pid(app))?.minimized).toBe(true);
  await closeAndWait(app);
  app = startDrawn(dataFolder);
  expect(windowPlace(pid(app))).toEqual(placed);
  await closeAndWait(app);
});

test('s002_r17_window_shown_when_ready_never_comes', { timeout: 10 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  // The switch that stops the ready signal exists in debug builds only. The
  // build embeds the interface, as a release does, so the page loads and
  // would report ready: only the switch keeps the signal away. It has its
  // own target folder, so the development build is not rebuilt each time.
  const build = spawnSync(
    'cargo',
    ['build', '--locked', '-p', 'mediapp', '--features', 'tauri/custom-protocol', '--target-dir', noReadyDir],
    { cwd: root, encoding: 'utf8' },
  );
  expect(build.status, build.stderr).toBe(0);
  const exe = join(noReadyDir, 'debug', 'mediapp.exe');
  requireExe(exe);
  const started = performance.now();
  const app = startWithOwnData(exe, [], { dataFolder: newDataFolder(), env: { MEDIAPP_TEST_NO_READY: '1' } });
  try {
    // The safety net shows the window with the codename alone, after about
    // 10 seconds, never before.
    // The window keeps the title from the configuration, as nothing set it.
    const seen = waitForTitle(app.child.pid!, 'Mediapp', 40_000);
    expect(seen, JSON.stringify(seen)).toMatchObject({ matched: true, exited: false });
    expect(performance.now() - started).toBeGreaterThan(9_000);
  } finally {
    app.cleanUp();
  }
});

// The browser's debugging protocol, through Node's own WebSocket, for the
// checks that need the page's layout. Nothing in the shipped app changes:
// the port is opened by a WebView2 setting given to this start only.
// On a CI runner the WebView2 may never open the port; there the test skips
// itself, naming why, and the studio machine's run is the evidence.
const NO_PORT = 'the WebView2 on this CI runner opened no debugging port';
async function devtools(dataFolder: string) {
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
  return {
    async evaluate<T>(expression: string): Promise<T> {
      const ask = ++id;
      const answer = new Promise<{ result: { result: { value: T } } }>((resolve) => {
        const listen = (event: MessageEvent) => {
          const message = JSON.parse(String(event.data));
          if (message.id === ask) {
            socket.removeEventListener('message', listen);
            resolve(message);
          }
        };
        socket.addEventListener('message', listen);
      });
      socket.send(
        JSON.stringify({
          id: ask,
          method: 'Runtime.evaluate',
          params: { expression, awaitPromise: true, returnByValue: true },
        }),
      );
      return (await answer).result.result.value;
    },
    async send(method: string, params: object): Promise<void> {
      const ask = ++id;
      const answer = new Promise<void>((resolve) => {
        const listen = (event: MessageEvent) => {
          if (JSON.parse(String(event.data)).id === ask) {
            socket.removeEventListener('message', listen);
            resolve();
          }
        };
        socket.addEventListener('message', listen);
      });
      socket.send(JSON.stringify({ id: ask, method, params }));
      await answer;
    },
    close: () => socket.close(),
  };
}

// Evaluates an expression in the page every 100 ms, after a frame, until
// its value passes the check or 5 seconds go by; returns the last value, so
// the caller's assertion shows what was there when time ran out. The layout
// is judged once it has settled, not in a frame of a resize or reflow.
async function settled<T>(
  page: Awaited<ReturnType<typeof devtools>>,
  expression: string,
  ok: (value: T) => boolean,
): Promise<T> {
  const started = performance.now();
  for (;;) {
    await page.evaluate('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))');
    const value = await page.evaluate<T>(expression);
    if (ok(value) || performance.now() - started > 5_000) return value;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

// Runs in the page. Problems: content cut by its own box; a control,
// heading or text sticking out of the box that holds it (its card, the
// sidebar, the content area, the window); anything needing sideways
// scrolling; two controls overlapping.
const LAYOUT_PROBLEMS = `(() => {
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

test('s002_r30_spanish_at_200_percent_fits', { timeout: TITLE_MS + 120_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const dataFolder = newDataFolder('{"language":"es"}');
  const app = startDrawn(dataFolder, { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0' });
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  try {
    // The window at the minimum size, 800 by 560 scaled pixels of content.
    // Windows applies a minimum only to a person's resizing, not to a
    // program's, so the test sets that size itself: the frame is the outer
    // size less the page's size.
    const outer = windowPlace(app.child.pid!)!;
    const [width, height, scale] = await page.evaluate<number[]>('[innerWidth, innerHeight, devicePixelRatio]');
    const frame = [outer.width - Math.round(width * scale), outer.height - Math.round(height * scale)];
    moveWindow(app.child.pid!, 50, 50, Math.round(800 * scale) + frame[0], Math.round(560 * scale) + frame[1]);
    // The page follows the window a little later, more so under load.
    const size = await settled<number[]>(
      page,
      '[innerWidth, innerHeight].map(Math.round)',
      (v) => v[0] === 800 && v[1] === 560,
    );
    expect(size).toEqual([800, 560]);
    // Text at 200%: every size is in rem, so this is what the system's text
    // size does to the page.
    await page.evaluate(`document.documentElement.style.fontSize = '200%'`);
    expect(await page.evaluate<string>('document.documentElement.lang')).toBe('es-ES');
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    // And in English.
    await page.evaluate(`document.querySelector('input[value="en"]').click()`);
    expect(await settled<string>(page, 'document.documentElement.lang', (v) => v === 'en-US')).toBe('en-US');
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
  } finally {
    page.close();
    await closeAndWait(app);
  }
});

test('s002_r32_r33_motion_and_contrast_rules_apply', { timeout: TITLE_MS + 120_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  requireExe();
  const dataFolder = newDataFolder();
  const app = startDrawn(dataFolder, { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0' });
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  const settle = 'new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))';
  const entry = `document.querySelector('.entry[aria-current="page"]')`;
  try {
    // Reduced motion: the shared time is zero and the entry's transition too.
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
    await page.evaluate(settle);
    expect(
      await page.evaluate<string[]>(
        `[getComputedStyle(document.documentElement).getPropertyValue('--motion-fast').trim(), getComputedStyle(${entry}).transitionDuration]`,
      ),
    ).toEqual(['0s', '0s']);
    // Contrast theme: the current entry's border is the system highlight,
    // and the focus mark is still an outline.
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] });
    await page.evaluate(settle);
    const [border, highlight] = await page.evaluate<string[]>(`(() => {
      const probe = document.createElement('span');
      probe.style.color = 'Highlight';
      document.body.append(probe);
      const highlight = getComputedStyle(probe).color;
      probe.remove();
      return [getComputedStyle(${entry}).borderTopColor, highlight];
    })()`);
    expect(border).toBe(highlight);
    // A Tab press, with the page treated as focused, moves the focus as a
    // keyboard user does; the control reached shows the mark.
    await page.send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await page.evaluate(`${entry}.focus()`);
    for (const type of ['rawKeyDown', 'keyUp']) {
      await page.send('Input.dispatchKeyEvent', { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    }
    await page.evaluate(settle);
    const focused = await page.evaluate<[boolean, string, string]>(
      `[document.activeElement.matches(':focus-visible'), getComputedStyle(document.activeElement).outlineStyle, getComputedStyle(document.activeElement).outlineColor]`,
    );
    expect(focused).toEqual([true, 'solid', highlight]);
  } finally {
    page.close();
    await closeAndWait(app);
  }
});
