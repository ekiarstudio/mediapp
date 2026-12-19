// Real-app test of the tools, the recipes and the tiles (spec 018), on
// Windows: what only the real window can show, such as the sample played and
// moved through the app's own `sample` scheme. It runs the test build, whose
// test-only command takes the place a drop fell on.

import { mkdirSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import {
  DEBUG_PORT,
  JOBS,
  LAYOUT_PROBLEMS,
  NO_PORT,
  WINDOWS_ONLY,
  closeAndWait,
  devtools,
  settled,
  startDrawn,
  waitFor,
  withPage,
  type JobSeen,
  type Page,
} from './page.ts';
import { BUILD_MS, duration, makeVideo, sha256, testBuild } from './test-build.ts';
import { isWindows, removeFolder, settingsFolder } from './windows.ts';

// Reading waits for the FFmpeg check (S010-R14), which takes a few seconds.
const READ_MS = 60_000;
const DONE_MS = 5 * 60_000;

const folders: string[] = [];
afterEach(() => {
  for (const folder of folders.splice(0)) removeFolder(folder);
});

function newFolder(prefix: string): string {
  const folder = mkdtempSync(join(tmpdir(), prefix));
  folders.push(folder);
  return folder;
}

const click = (page: Page, selector: string) =>
  page.evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);

/** A click of the mouse, which the page may play sound after. */
async function pointAndClick(page: Page, element: string) {
  const at = await page.evaluate<{ x: number; y: number }>(`(() => {
    const element = ${element};
    element.scrollIntoView({ block: 'center' });
    const box = element.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  })()`);
  for (const type of ['mousePressed', 'mouseReleased'])
    await page.send('Input.dispatchMouseEvent', { type, ...at, button: 'left', clickCount: 1 });
}

/** Adds files as a drop on a place does (S018-R6, R33). */
const addAt = (page: Page, paths: string[], place: object) =>
  page.evaluate(
    `window.__TAURI_INTERNALS__.invoke('quick_drop_test_add', ${JSON.stringify({ paths, place })}).then(() => null)`,
  );

const typeIn = (page: Page, id: string, text: string) =>
  page.evaluate(`(() => {
    const field = document.getElementById(${JSON.stringify(id)});
    field.value = ${JSON.stringify(text)};
    field.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);

const doneJobs = (page: Page, count: number) =>
  waitFor<JobSeen[]>(
    page,
    JOBS,
    (v) => v.length === count && v.every((job) => ['done', 'failed'].includes(job.state)),
    DONE_MS,
  );

test('s018_r8_real_app_sample_tools_and_recipes', { timeout: BUILD_MS + 3 * DONE_MS }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  const folder = newFolder('mediapp-tools-');
  const video = makeVideo(join(folder, 'clip.mp4'), 640, 360, 20);
  const hash = sha256(video);

  const dataFolder = newFolder('mediapp-tools-data-');
  mkdirSync(settingsFolder(dataFolder), { recursive: true });
  writeFileSync(join(settingsFolder(dataFolder), 'settings.json'), '{"language":"en"}');
  const app = startDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  await withPage(app, page, async () => {
    // The first start makes four pinned recipes (S018-R35).
    const tiles = `[...document.querySelectorAll('[data-tile]')].map((tile) => tile.dataset.tile)`;
    expect(await waitFor<string[]>(page, tiles, (v) => v.length === 4, 10_000)).toEqual(['1', '2', '3', '4']);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);

    // Each tool opens with its own steps (R2).
    await click(page, '[data-entry="tools"]');
    const steps = `[...document.querySelectorAll('[data-step]')].map((step) => step.dataset.step).join(' ')`;
    for (const [tool, own] of [
      ['convert', 'convert'],
      ['audio', 'speed'],
      ['animate', 'convert'],
      ['trim', 'trim crop'],
    ]) {
      await click(page, `[data-tool="${tool}"]`);
      expect(await waitFor<string>(page, steps, (v) => v === own, 5_000)).toBe(own);
    }

    // The sample loads, moves and plays through the app's own scheme (R8,
    // R9), not as still pictures.
    await addAt(page, [video], { tool: 'trim' });
    const player = `(() => {
      const video = document.querySelector('.picture video');
      return video ? { ready: video.readyState, width: video.videoWidth, length: video.duration,
        at: video.currentTime, seeking: video.seeking, paused: video.paused } : null;
    })()`;
    type Player = {
      ready: number;
      width: number;
      length: number;
      at: number;
      seeking: boolean;
      paused: boolean;
    } | null;
    const loaded = await waitFor<Player>(page, player, (v) => (v?.ready ?? 0) >= 2, READ_MS);
    expect(loaded).toMatchObject({ width: 640 });
    expect(loaded!.length).toBeGreaterThan(19);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    const press = (key: string) =>
      page.evaluate(
        `document.querySelector('[data-time="at"]').dispatchEvent(new KeyboardEvent('keydown', { key: '${key}', shiftKey: true, bubbles: true }))`,
      );
    for (let i = 0; i < 15; i++) await press('ArrowRight');
    const moved = await waitFor<Player>(page, player, (v) => !!v && !v.seeking && v.ready >= 2 && v.at > 14, 10_000);
    expect(moved!.at).toBeCloseTo(15, 1);

    // The part from 1 to 3 seconds plays from its start.
    await typeIn(page, 'trim-start', '1');
    await typeIn(page, 'trim-end', '3');
    await pointAndClick(page, `document.querySelector('.times .button')`);
    const playing = await waitFor<Player>(page, player, (v) => !!v && !v.paused && v.at > 1.3, 10_000, 50);
    expect(playing!.at).toBeGreaterThan(1.3);
    expect(playing!.at).toBeLessThan(3.2);
    expect(await waitFor<Player>(page, player, (v) => !!v?.paused, 10_000)).toMatchObject({ paused: true });

    // Running it (R21, R22).
    const ready = `document.querySelector('[data-focus="run"]').getAttribute('aria-disabled') === null`;
    expect(await waitFor<boolean>(page, ready, (v) => v, 10_000)).toBe(true);
    const named = await page.evaluate<string>(`document.querySelector('[data-result]').textContent`);
    await click(page, '[data-focus="run"]');
    const [first] = await doneJobs(page, 1);
    expect(first).toMatchObject({ name: 'clip.mp4', state: 'done' });
    const result = first.result!.replace(/^Result: /, '');
    expect(named).toContain(result);
    expect(Math.abs(duration(join(folder, result)) - 2)).toBeLessThan(0.1);

    // Saved and pinned, then run by dropping on its tile (R26, R33).
    await click(page, '[data-focus="save-as"]');
    await waitFor<boolean>(page, `!!document.querySelector('form.save')`, (v) => v, 5_000);
    await page.evaluate(`document.querySelector('form.save').requestSubmit()`);
    await waitFor<boolean>(page, `!document.querySelector('form.save')`, (v) => v, 5_000);
    await click(page, '[data-entry="library"]');
    const rows = `document.querySelectorAll('[data-recipe]').length`;
    expect(await waitFor<number>(page, rows, (v) => v === 5, 5_000)).toBe(5);
    expect(await settled<string[]>(page, LAYOUT_PROBLEMS, (v) => v.length === 0)).toEqual([]);
    await click(page, '[data-entry="quick-drop"]');
    expect(await waitFor<string[]>(page, tiles, (v) => v.length === 5, 5_000)).toEqual(['1', '2', '3', '4', '5']);
    await addAt(page, [video], { recipe: '5' });
    const both = await doneJobs(page, 2);
    expect(both.map((job) => job.state)).toEqual(['done', 'done']);
    // The second result has a name of its own, and the source is as it was.
    expect(readdirSync(folder)).toHaveLength(3);
    expect(sha256(video)).toBe(hash);
  });
});
