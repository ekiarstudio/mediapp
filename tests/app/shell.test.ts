// Real-app tests of the app shell (spec 002), on Windows. Each start gets
// its own WebView2 data folder and settings folder (windows.ts), so no test
// reads or changes the owner's own choices.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import {
  CARDS,
  DEBUG_PORT,
  EXIT_MS,
  LAYOUT_PROBLEMS,
  NO_PORT,
  TITLE_MS,
  WINDOWS_ONLY,
  cancelEverything,
  closeAndWait,
  devtools,
  settled,
  showCardsAndBatch,
  startDrawn as startExeDrawn,
  title,
  withPage,
  type Page,
} from './page.ts';
import { BUILD_MS, makePicture, makeVideo, testBuild } from './test-build.ts';
import {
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
  windowPlace,
  testScreen,
  workArea,
  type StartedApp,
} from './windows.ts';

const ON_MAIN_SCREEN = 'it would open a window on the main screen; it runs on CI, where there is one screen';
const noReadyDir = join(targetDir, 'no-ready');
// Reading waits for the FFmpeg check (S010-R14), which takes a few seconds.
const CARDS_MS = 60_000;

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
  return startExeDrawn(releaseExe, dataFolder, env);
}

// Quick Drop with cards and a batch (S010-N5) needs files, and the release
// takes files only from a drop or the system's file dialog, which a test
// cannot fill (S010 T1 (b)). So the two tests below run the test build, the
// release with the test-only command that adds files (test-build.ts); the
// interface it embeds is the release's own. The media: a 20-second 720p
// video, whose WebM job runs through the checks, and a PNG.
function newMedia() {
  const folder = newDataFolder();
  return {
    video: makeVideo(join(folder, 'clip.mp4'), 1280, 720, 20),
    picture: makePicture(join(folder, 'still.png')),
  };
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
  // A damaged file keeps no window place, so the app opens on the main
  // screen; with a test screen in use this runs on CI only.
  if (testScreen) context.skip(ON_MAIN_SCREEN);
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

test('s002_r30_spanish_at_200_percent_fits', { timeout: BUILD_MS + TITLE_MS + 5 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  const { video, picture } = newMedia();
  const dataFolder = newDataFolder('{"language":"es"}');
  const app = startExeDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  await withPage(app, page, async () => {
    // The window at the minimum size, 800 by 560 scaled pixels of content.
    // Windows applies a minimum only to a person's resizing, not to a
    // program's, so the test sets that size itself: the frame is the outer
    // size less the page's size.
    const outer = windowPlace(app.child.pid!)!;
    const [width, height, scale] = await page.evaluate<number[]>('[innerWidth, innerHeight, devicePixelRatio]');
    const frame = [outer.width - Math.round(width * scale), outer.height - Math.round(height * scale)];
    const work = workArea();
    moveWindow(
      app.child.pid!,
      work.left + 50,
      work.top + 50,
      Math.round(800 * scale) + frame[0],
      Math.round(560 * scale) + frame[1],
    );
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
    // The app opens on Quick Drop (S010-R1), so it is checked first, empty.
    expect(await page.evaluate<boolean>(`!!document.querySelector('[data-drop-area]')`)).toBe(true);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    // Then with seven cards, five of which say how many files they apply
    // to, beside a batch with a running job (S010-N5).
    await showCardsAndBatch(page, video, picture, CARDS_MS);
    expect((await page.evaluate<string[][]>(CARDS)).filter(([, count]) => count !== '').length).toBe(11);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    // Then Settings, opened by its entry, in Spanish and in English.
    await page.evaluate(`document.querySelector('[data-entry="settings"]').click()`);
    expect(await settled<boolean>(page, `!!document.querySelector('input[value="en"]')`, (v) => v)).toBe(true);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    await page.evaluate(`document.querySelector('input[value="en"]').click()`);
    expect(await settled<string>(page, 'document.documentElement.lang', (v) => v === 'en-US')).toBe('en-US');
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    // Quick Drop again, in English, with the same cards and batch.
    await page.evaluate(`document.querySelector('[data-entry="quick-drop"]').click()`);
    const shown = `[document.querySelectorAll('.card').length, document.querySelectorAll('.batch').length]`;
    expect(await settled<number[]>(page, shown, (v) => v[0] === 13 && v[1] === 1)).toEqual([13, 1]);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    // Nothing left running, so the window closes without the question.
    await cancelEverything(page, 60_000);
  });
});

// Presses Tab as a keyboard user does, with the page treated as focused.
async function pressTab(page: Page) {
  for (const type of ['rawKeyDown', 'keyUp']) {
    await page.send('Input.dispatchKeyEvent', { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
  }
}

test('s002_r32_r33_motion_and_contrast_rules_apply', { timeout: BUILD_MS + TITLE_MS + 5 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  const { video, picture } = newMedia();
  const dataFolder = newDataFolder();
  const app = startExeDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  const settle = 'new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))';
  const entry = `document.querySelector('.entry[aria-current="page"]')`;
  await withPage(app, page, async () => {
    // Quick Drop, where the app opens, with cards and a batch (S010-N5).
    await showCardsAndBatch(page, video, picture, CARDS_MS);
    // Reduced motion: the shared time is zero and the entry's transition
    // too, and nothing on Quick Drop moves.
    await page.send('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
    });
    await page.evaluate(settle);
    expect(
      await page.evaluate<string[]>(
        `[getComputedStyle(document.documentElement).getPropertyValue('--motion-fast').trim(), getComputedStyle(${entry}).transitionDuration]`,
      ),
    ).toEqual(['0s', '0s']);
    expect(
      await page.evaluate<string[]>(`[...document.querySelectorAll('[data-drop-area], [data-drop-area] *')]
          .filter((element) => {
            const style = getComputedStyle(element);
            return [...style.transitionDuration.split(','), ...style.animationDuration.split(',')]
              .some((time) => parseFloat(time) > 0);
          })
          .map((element) => element.className)`),
    ).toEqual([]);
    // Contrast theme: the current entry's border is the system highlight,
    // the cards keep a border in the button text colour, the batch and its
    // jobs in the text colour, and the focus mark is still an outline.
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] });
    await page.evaluate(settle);
    const colours = await page.evaluate<Record<string, string>>(`(() => {
        const system = (name) => {
          const probe = document.createElement('span');
          probe.style.color = name;
          document.body.append(probe);
          const colour = getComputedStyle(probe).color;
          probe.remove();
          return colour;
        };
        const border = (selector) => {
          const style = getComputedStyle(document.querySelector(selector));
          return style.borderTopStyle + ' ' + style.borderTopColor;
        };
        return {
          Highlight: system('Highlight'),
          ButtonText: system('ButtonText'),
          CanvasText: system('CanvasText'),
          entry: getComputedStyle(${entry}).borderTopColor,
          card: border('.card'),
          batch: border('.batch'),
          job: border('.job'),
        };
      })()`);
    expect(colours.entry).toBe(colours.Highlight);
    expect(colours.card).toBe(`solid ${colours.ButtonText}`);
    expect(colours.batch).toBe(`solid ${colours.CanvasText}`);
    expect(colours.job).toBe(`solid ${colours.CanvasText}`);
    // A Tab press, with the page treated as focused, moves the focus as a
    // keyboard user does; the control reached shows the mark.
    await page.send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await page.evaluate(`${entry}.focus()`);
    await pressTab(page);
    await page.evaluate(settle);
    const mark = `[document.activeElement.matches(':focus-visible'), getComputedStyle(document.activeElement).outlineStyle, getComputedStyle(document.activeElement).outlineColor]`;
    expect(await page.evaluate<[boolean, string, string]>(mark)).toEqual([true, 'solid', colours.Highlight]);
    // Tab on to the first card, which shows the same mark.
    for (
      let presses = 0;
      presses < 60 && !(await page.evaluate<boolean>(`document.activeElement.matches('.card')`));
      presses++
    ) {
      await pressTab(page);
    }
    await page.evaluate(settle);
    expect(await page.evaluate<boolean>(`document.activeElement.matches('.card')`)).toBe(true);
    expect(await page.evaluate<[boolean, string, string]>(mark)).toEqual([true, 'solid', colours.Highlight]);
    // Nothing left running, so the window closes without the question.
    await cancelEverything(page, 60_000);
  });
});
