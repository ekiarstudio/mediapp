// The test build of the real-app tests of spec 010, and the media they
// drop. The test build is a release build with the `test-steps` feature, so
// it has the test-only command `quick_drop_test_add` that adds files as a
// drop does (S010 T1 (b): a test cannot fill the system's file dialog). It
// is made in its own target folder, as `s002_r17_…` makes its own, with
// FFmpeg copied beside it; the shipped `npm run build` never turns the
// feature on (S003-R30).

import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { root, targetDir } from './windows.ts';

export const testBuildDir = join(targetDir, 'quick-drop-test');
export const testExe = join(testBuildDir, 'release', 'mediapp.exe');
export const testFfmpegDir = join(testBuildDir, 'release', 'ffmpeg');
// The pinned FFmpeg in the repository, fetched by `scripts/ffmpeg.mjs`.
const pinnedBin = join(root, 'third_party', 'ffmpeg', 'bin');
// A cold release build can take several minutes.
export const BUILD_MS = 20 * 60_000;

// Runs a program in the repository and fails with the end of its output.
function run(command: string, args: string[]): Promise<void> {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
    let output = '';
    const keep = (chunk: Buffer) => {
      output = (output + chunk.toString('utf8')).slice(-8_000);
    };
    child.stdout.on('data', keep);
    child.stderr.on('data', keep);
    child.once('error', reject);
    child.once('close', (code) =>
      code === 0 ? resolve() : reject(new Error(`${command} ${args.join(' ')} failed (${code}):\n${output}`)),
    );
  });
}

// True when the folder already holds every pinned file, at its size: then
// nothing is copied, so a copy never replaces a program another test's app
// is running.
function ffmpegCopied(): boolean {
  if (!existsSync(testFfmpegDir)) return false;
  return readdirSync(pinnedBin).every((name) => {
    const copy = join(testFfmpegDir, name);
    return existsSync(copy) && statSync(copy).size === statSync(join(pinnedBin, name)).size;
  });
}

async function build(): Promise<string> {
  // npm test makes it before any test runs (scripts/build-for-tests.mjs);
  // it is used as it is, so it is never rebuilt while another test's app
  // is running. Run alone after a change, run that script first.
  if (existsSync(testExe) && ffmpegCopied() && readFileSync(testExe).includes('quick_drop_test_add')) return testExe;
  if (!existsSync(join(root, 'dist', 'index.html')))
    throw new Error('dist/ is missing; run npm run interface:build first (npm test does).');
  // The interface is embedded, as in a release; Cargo builds again only
  // what changed.
  await run('cargo', [
    'build',
    '--release',
    '--locked',
    '-p',
    'mediapp',
    '--features',
    'test-steps,tauri/custom-protocol',
    '--target-dir',
    testBuildDir,
  ]);
  if (!ffmpegCopied()) await run(process.execPath, [join(root, 'scripts', 'ffmpeg.mjs'), '--copy', testFfmpegDir]);
  // The command really is in this build: the release test's search for
  // its name (s003_r30_…) would find it.
  if (!readFileSync(testExe).includes('quick_drop_test_add'))
    throw new Error(`${testExe} does not hold quick_drop_test_add; the test-steps feature is off.`);
  return testExe;
}

let built: Promise<string> | undefined;

/** Builds the test build once per test file and answers its executable. */
export function testBuild(): Promise<string> {
  built ??= build();
  return built;
}

// ---------------------------------------------------------------------------
// Generated media, made with the pinned FFmpeg.

function ffmpeg(args: string[]) {
  const result = spawnSync(join(pinnedBin, 'ffmpeg.exe'), ['-v', 'error', '-y', ...args], { encoding: 'utf8' });
  if (result.status !== 0) throw new Error(`FFmpeg failed: ${result.error?.message ?? result.stderr}`);
}

/** An MP4 (H.264 and AAC) of a moving test pattern with a tone. */
export function makeVideo(file: string, width: number, height: number, seconds: number): string {
  ffmpeg([
    ...['-f', 'lavfi', '-i', `testsrc2=size=${width}x${height}:rate=30:duration=${seconds}`],
    ...['-f', 'lavfi', '-i', `sine=frequency=440:duration=${seconds}`],
    ...['-map', '0:v', '-map', '1:a', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '30', '-pix_fmt', 'yuv420p'],
    ...['-c:a', 'aac', '-shortest', file],
  ]);
  return file;
}

/** A PNG of the test pattern. */
export function makePicture(file: string): string {
  ffmpeg(['-f', 'lavfi', '-i', 'testsrc2=size=640x360', '-frames:v', '1', file]);
  return file;
}

/** The codec of each stream of a file, read by the pinned ffprobe. */
export function codecs(file: string): string[] {
  const result = spawnSync(
    join(pinnedBin, 'ffprobe.exe'),
    ['-v', 'error', '-show_entries', 'stream=codec_name', '-of', 'csv=p=0', file],
    { encoding: 'utf8' },
  );
  if (result.status !== 0) throw new Error(`ffprobe failed: ${result.stderr}`);
  return result.stdout.split(/\r?\n/).filter(Boolean);
}

/** The length of a file in seconds, read by the pinned ffprobe. */
export function duration(file: string): number {
  const result = spawnSync(
    join(pinnedBin, 'ffprobe.exe'),
    ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file],
    { encoding: 'utf8' },
  );
  if (result.status !== 0) throw new Error(`ffprobe failed: ${result.stderr}`);
  return Number(result.stdout.trim());
}

export function sha256(file: string): string {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
