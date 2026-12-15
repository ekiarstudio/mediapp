// Real-app tests of Quick Drop (spec 010) and of the close question with a
// real conversion (S003-R25, R26), on Windows. They run the test build
// (test-build.ts), which adds files through its test-only command over the
// browser's debugging protocol; every start gets its own WebView2 data
// folder and settings folder and opens on the test screen (windows.ts), and
// the media are generated in a temporary folder of their own.

import { mkdirSync, mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import {
  CARDS,
  DEBUG_PORT,
  JOBS,
  NO_PORT,
  WINDOWS_ONLY,
  addFiles,
  withPage,
  closeAndWait,
  devtools,
  pickCard,
  startDrawn,
  waitFor,
  type JobSeen,
  type Page,
} from './page.ts';
import { BUILD_MS, codecs, makePicture, makeVideo, sha256, testBuild } from './test-build.ts';
import {
  closeWindows,
  descendants,
  exitWithin,
  isWindows,
  listProcesses,
  settingsFolder,
  type StartedApp,
} from './windows.ts';

// Reading waits for the FFmpeg check (S010-R14), which takes a few seconds.
const CARDS_MS = 60_000;
// A short conversion of the test's small media.
const DONE_MS = 5 * 60_000;
// S003-R26: quit within 3 seconds of the answer.
const QUIT_MS = 3_000;

const folders: string[] = [];
afterEach(() => {
  for (const folder of folders.splice(0))
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
});

function newFolder(prefix: string): string {
  const folder = mkdtempSync(join(tmpdir(), prefix));
  folders.push(folder);
  return folder;
}

/** A data folder whose settings choose English, so the texts are known. */
function englishDataFolder(): string {
  const folder = newFolder('mediapp-quick-drop-');
  mkdirSync(settingsFolder(folder), { recursive: true });
  writeFileSync(join(settingsFolder(folder), 'settings.json'), '{"language":"en"}');
  return folder;
}

const jobs = (page: Page) => page.evaluate<JobSeen[]>(JOBS);
const dialogOpen = `!!document.querySelector('dialog.close-question')?.open`;
const dialogText = `document.querySelector('#close-question-text')?.textContent.trim() ?? ''`;

// Clicks an answer of the close question after the evaluation has
// returned, so a quit cannot cut the protocol's answer off.
function answer(page: Page, text: string) {
  return page.evaluate(`(() => {
    const button = [...document.querySelectorAll('dialog.close-question button')]
      .find((button) => button.textContent.trim() === ${JSON.stringify(text)});
    if (!button) throw new Error('no answer ' + ${JSON.stringify(text)});
    setTimeout(() => button.click(), 0);
  })()`);
}

// The FFmpeg processes the app started, as "pid@created".
function ffmpegOf(app: StartedApp): Set<string> {
  return new Set(
    descendants(app.child.pid!)
      .filter((process) => process.name.toLowerCase() === 'ffmpeg.exe')
      .map((process) => `${process.pid}@${process.created}`),
  );
}

/** Starts the test build in English with the debugging port, adds the
 * video, picks "Convert to WebM" and waits until FFmpeg is converting it,
 * with progress shown. Null when there is no debugging port. */
async function startConverting(exe: string, video: string) {
  const dataFolder = englishDataFolder();
  const app = startDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    return null;
  }
  await addFiles(page, [video]);
  const cards = await waitFor<string[][]>(page, CARDS, (v) => v.some(([name]) => name === 'Convert to WebM'), CARDS_MS);
  expect(cards.map(([name]) => name)).toContain('Convert to WebM');
  await pickCard(page, 'WebM');
  const running = await waitFor<JobSeen[]>(
    page,
    JOBS,
    (v) => v[0]?.state === 'running' && (v[0].progress ?? 0) > 0,
    60_000,
  );
  expect(running).toMatchObject([{ state: 'running' }]);
  expect(running[0].progress).toBeGreaterThan(0);
  const ffmpeg = ffmpegOf(app);
  expect(ffmpeg.size, 'no FFmpeg process of the app is converting').toBeGreaterThan(0);
  return { app, page, ffmpeg };
}

/** Closes the window as a person does and waits for the close question. */
async function closeAndAsk(app: StartedApp, page: Page) {
  expect(closeWindows(app.child.pid!)).toBe(1);
  expect(await waitFor<boolean>(page, dialogOpen, (v) => v, 10_000)).toBe(true);
  // One job, in the singular (S003-R25).
  expect(await page.evaluate<string>(dialogText)).toBe('1 job is still waiting or running. Cancel it and quit?');
}

test('s003_r26_quit_cancels_a_real_conversion', { timeout: BUILD_MS + 5 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  // A 60-second 1080p video: VP9 takes far longer than the test to write it.
  const folder = newFolder('mediapp-quit-');
  const video = makeVideo(join(folder, 'clip.mp4'), 1920, 1080, 60);
  const hash = sha256(video);

  const started = await startConverting(exe, video);
  if (!started) context.skip(NO_PORT);
  const { app, page, ffmpeg } = started!;
  try {
    await closeAndAsk(app, page);
    // The click runs once the protocol has answered, so the 3 seconds are
    // the app's own.
    await answer(page, 'Cancel and quit');
    expect(await exitWithin(app, QUIT_MS)).toBe(0);
    // No FFmpeg process of the app is left, no .part and no output in the
    // folder, and the source is as it was.
    const left = listProcesses().filter((process) => ffmpeg.has(`${process.pid}@${process.created}`));
    expect(left.map((process) => `${process.name} ${process.pid}`)).toEqual([]);
    expect(readdirSync(folder)).toEqual(['clip.mp4']);
    expect(sha256(video)).toBe(hash);
  } finally {
    page.close();
    app.cleanUp();
  }
});

test('s003_r26_keep_working_lets_a_real_conversion_finish', { timeout: BUILD_MS + 10 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  // Short enough to finish within the test, long enough to still be
  // running when the question is answered (about 20 s on the studio
  // machine).
  const folder = newFolder('mediapp-keep-');
  const video = makeVideo(join(folder, 'clip.mp4'), 1280, 720, 8);
  const hash = sha256(video);

  const started = await startConverting(exe, video);
  if (!started) context.skip(NO_PORT);
  const { app, page } = started!;
  // With nothing left to do at the end, the window closes without
  // asking (S003-R27).
  await withPage(app, page, async () => {
    await closeAndAsk(app, page);
    const before = (await jobs(page))[0].progress ?? 0;
    await answer(page, 'Keep working');
    expect(await waitFor<boolean>(page, dialogOpen, (v) => !v, 5_000)).toBe(false);
    // The app is still there and the conversion carries on to its result,
    // next to the source.
    expect(await exitWithin(app, 1_000)).toBe('timeout');
    const after = await waitFor<JobSeen[]>(
      page,
      JOBS,
      (v) => v[0]?.state === 'done' || (v[0]?.progress ?? 0) > before,
      60_000,
    );
    expect(after[0].state === 'done' || (after[0].progress ?? 0) > before).toBe(true);
    const done = await waitFor<JobSeen[]>(page, JOBS, (v) => v[0]?.state !== 'running', DONE_MS);
    expect(done).toMatchObject([{ name: 'clip.mp4', state: 'done' }]);
    const result = done[0].result!.replace(/^Result: /, '');
    expect(result).toMatch(/^clip.*\.webm$/);
    expect(readdirSync(folder).sort()).toEqual(['clip.mp4', result].sort());
    expect(codecs(join(folder, result))).toEqual(['vp9', 'opus']);
    expect(sha256(video)).toBe(hash);
  });
});

test('s010_r16_real_app_mp4_and_png_cards_and_results', { timeout: BUILD_MS + 10 * 60_000 }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  const folder = newFolder('mediapp-cards-');
  const video = makeVideo(join(folder, 'clip.mp4'), 320, 240, 2);
  const picture = makePicture(join(folder, 'still.png'));

  const dataFolder = englishDataFolder();
  const app = startDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  await withPage(app, page, async () => {
    // The app opens on Quick Drop (S010-R1).
    expect(await page.evaluate<boolean>(`!!document.querySelector('[data-drop-area]')`)).toBe(true);

    // An MP4 with sound: a card for each of the seven other formats and one
    // for each edit of specs 014 to 016, each for the one file, so none
    // says how many (R16, R17).
    await addFiles(page, [video]);
    const videoCards = await waitFor<string[][]>(page, CARDS, (v) => v.length === 13, CARDS_MS);
    expect(videoCards.slice(0, 7).sort()).toEqual(
      ['GIF', 'JPG', 'MKV', 'MOV', 'PNG', 'WebM', 'WebP'].map((format) => [`Convert to ${format}`, '']),
    );
    expect(videoCards.slice(7).map(([name]) => name)).toEqual([
      'Speed 2x',
      'Speed 0.5x',
      'Mute',
      'Crop to 1:1',
      'Crop to 9:16',
      'Crop to 16:9',
    ]);
    // Picking one starts one batch and empties the waiting files (R19);
    // the result is written next to the source.
    await pickCard(page, 'MOV');
    expect(await waitFor<number>(page, `document.querySelectorAll('.card').length`, (v) => v === 0, 10_000)).toBe(0);
    let seen = await waitFor<JobSeen[]>(page, JOBS, (v) => v[0]?.state === 'done' || v[0]?.state === 'failed', DONE_MS);
    expect(seen).toMatchObject([{ name: 'clip.mp4', state: 'done' }]);
    const movie = seen[0].result!.replace(/^Result: /, '');
    expect(movie).toMatch(/^clip.*\.mov$/);
    expect(codecs(join(folder, movie))).toEqual(['h264', 'aac']);

    // A PNG: JPG and WebP.
    await addFiles(page, [picture]);
    const pictureCards = await waitFor<string[][]>(page, CARDS, (v) => v.length === 2, CARDS_MS);
    expect(pictureCards.sort()).toEqual([
      ['Convert to JPG', ''],
      ['Convert to WebP', ''],
    ]);
    await pickCard(page, 'JPG');
    seen = await waitFor<JobSeen[]>(
      page,
      JOBS,
      (v) => v.some((job) => job.name === 'still.png' && ['done', 'failed'].includes(job.state)),
      DONE_MS,
    );
    const still = seen.find((job) => job.name === 'still.png')!;
    expect(still).toMatchObject({ state: 'done' });
    const photo = still.result!.replace(/^Result: /, '');
    expect(photo).toMatch(/^still.*\.jpg$/);
    expect(codecs(join(folder, photo))).toEqual(['mjpeg']);

    // Nothing else was written: the two sources and the two results, no
    // .part left.
    expect(readdirSync(folder).sort()).toEqual(['clip.mp4', 'still.png', movie, photo].sort());
    for (const name of [movie, photo]) expect(statSync(join(folder, name)).size).toBeGreaterThan(0);
  });
});

test('s017_r2_real_app_edits_a_video_and_joins_images', { timeout: BUILD_MS + 2 * DONE_MS }, async (context) => {
  if (!isWindows) context.skip(WINDOWS_ONLY);
  const exe = await testBuild();
  const folder = newFolder('mediapp-actions-');
  const video = makeVideo(join(folder, 'clip.mp4'), 320, 240, 2);
  const pictures = ['shot10.png', 'shot2.png'].map((name) => makePicture(join(folder, name)));

  const dataFolder = englishDataFolder();
  const app = startDrawn(exe, dataFolder, DEBUG_PORT);
  const page = await devtools(dataFolder);
  if (!page) {
    await closeAndWait(app);
    context.skip(NO_PORT);
    return;
  }
  await withPage(app, page, async () => {
    // One click for each edit of a video.
    let done = 0;
    for (const action of ['speed-2x', 'mute', 'crop-9x16']) {
      await addFiles(page, [video]);
      await waitFor<string[][]>(page, CARDS, (v) => v.length === 13, CARDS_MS);
      await page.evaluate(`document.querySelector('[data-action="${action}"]').click()`);
      done++;
      const jobs = await waitFor<JobSeen[]>(
        page,
        JOBS,
        (v) => v.length === done && v.every((job) => ['done', 'failed'].includes(job.state)),
        DONE_MS,
      );
      expect(jobs.map((job) => job.state)).toEqual(Array(done).fill('done'));
    }
    // Two images: the card asks for the name, with the first image's
    // written, and the button starts (S017-R2).
    await addFiles(page, pictures);
    await waitFor<string[][]>(page, CARDS, (v) => v.length === 5, CARDS_MS);
    await page.evaluate(`document.querySelector('[data-action="join-gif"]').click()`);
    const field = `document.querySelector('#quick-drop-name')?.value ?? null`;
    expect(await waitFor<string | null>(page, field, (v) => v !== null, 10_000)).toBe('shot2');
    await page.evaluate(`document.querySelector('#quick-drop-name').form.requestSubmit()`);
    const jobs = await waitFor<JobSeen[]>(
      page,
      JOBS,
      (v) => v.length === 4 && v.every((job) => ['done', 'failed'].includes(job.state)),
      DONE_MS,
    );
    expect(jobs.filter((job) => job.state !== 'done')).toEqual([]);
    expect(readdirSync(folder).sort()).toEqual(
      [
        'clip.mp4',
        'clip_crop.mp4',
        'clip_muted.mp4',
        'clip_speed_2x.mp4',
        'shot10.png',
        'shot2.gif',
        'shot2.png',
      ].sort(),
    );
    expect(codecs(join(folder, 'clip_muted.mp4'))).toEqual(['h264']);
  });
});
