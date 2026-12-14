// The pinned FFmpeg build (S005-R1, R2; plan 005, "The build"). Reads the
// ffmpeg entry of third_party/binaries.toml, downloads its zip into
// third_party/ffmpeg/ (git-ignored), checks the zip's SHA-256, unpacks the
// listed files into third_party/ffmpeg/bin/ and checks each file's SHA-256.
// Any mismatch is refused. When bin/ already holds the right files, nothing is
// downloaded, so it runs offline.
//
// Run: node scripts/ffmpeg.mjs              fetch if needed, then check
//      node scripts/ffmpeg.mjs --check      check only, never download
//      node scripts/ffmpeg.mjs --copy DIR   fetch if needed, then copy bin/ to DIR
//
// The pinned build is for Windows only. On macOS and Linux the app and the
// checks use the FFmpeg found on the computer (S005-N2), so this does nothing
// there.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  createWriteStream,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
} from 'node:fs';
import { basename, join, isAbsolute, parse as parsePath, relative, resolve } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { isMain } from './is-main.mjs';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));
export const FFMPEG_DIR = join(ROOT, 'third_party', 'ffmpeg');
const BINARIES = join('third_party', 'binaries.toml');
const HEX = /^[0-9a-f]{64}$/;

// The ffmpeg [[binary]] table of binaries.toml, checked for what this script
// needs.
export function readFfmpegEntry(text) {
  const entry = (parse(text).binary ?? []).find((binary) => binary.name === 'ffmpeg');
  if (!entry) throw new Error(`${BINARIES} has no [[binary]] named ffmpeg.`);
  const problems = [];
  for (const field of ['version', 'licence', 'upstream', 'source', 'build_flags']) {
    if (typeof entry[field] !== 'string' || !entry[field].trim()) problems.push(`no ${field}`);
  }
  const archive = entry.archive ?? {};
  if (typeof archive.url !== 'string' || !archive.url.startsWith('https://')) problems.push('no archive.url');
  if (!HEX.test(archive.sha256 ?? '')) problems.push('no archive.sha256 (64 lowercase hex digits)');
  if (typeof archive.folder !== 'string' || !archive.folder) problems.push('no archive.folder');
  if (!Array.isArray(entry.files) || entry.files.length === 0) problems.push('no files');
  for (const file of entry.files ?? []) {
    if (typeof file.path !== 'string' || file.path !== basename(file.path) || file.path.startsWith('.'))
      problems.push(`a file with a bad path (${file.path})`);
    else if (!HEX.test(file.sha256 ?? '')) problems.push(`no sha256 for ${file.path}`);
  }
  if (problems.length) throw new Error(`${BINARIES}: the ffmpeg entry has ${problems.join(', ')}.`);
  return entry;
}

export function sha256File(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

// The listed files of dir that are missing or whose hash differs:
// [{ path, problem: 'missing' | 'differs', expected, actual }].
export function checkFiles(dir, files) {
  const problems = [];
  for (const file of files) {
    const path = join(dir, file.path);
    if (!existsSync(path)) {
      problems.push({ path: file.path, problem: 'missing', expected: file.sha256 });
      continue;
    }
    const actual = sha256File(path);
    if (actual !== file.sha256) problems.push({ path: file.path, problem: 'differs', expected: file.sha256, actual });
  }
  return problems;
}

const label = (entry) => (entry.version ? `FFmpeg ${entry.version}` : 'FFmpeg');
const describe = (problem) =>
  problem.problem === 'missing'
    ? `${problem.path} is missing`
    : `${problem.path} has SHA-256 ${problem.actual}, expected ${problem.expected}`;

// Downloads url to path, following redirects.
async function httpDownload(url, path) {
  const response = await fetch(url, { redirect: 'follow' });
  if (!response.ok || !response.body) throw new Error(`Downloading ${url} failed: HTTP ${response.status}.`);
  await pipeline(Readable.fromWeb(response.body), createWriteStream(path));
}

// Unpacks folder (and what is in it) from the zip into dest, with the tar
// that ships with Windows, which reads zip files.
function tarExtract(zip, dest, folder) {
  const tar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe');
  const result = spawnSync(tar, ['-xf', zip, '-C', dest, folder], { encoding: 'utf8' });
  if (result.error) throw new Error(`${tar} could not start: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`Unpacking ${zip} failed:\n${result.stderr}`);
}

// Makes dir/bin hold exactly the entry's files with the right hashes.
// Returns { fetched } (false when they were already there).
export async function ensureFfmpeg({
  dir = FFMPEG_DIR,
  entry,
  download = httpDownload,
  extract = tarExtract,
  log = console.log,
}) {
  const bin = join(dir, 'bin');
  if (existsSync(bin) && checkFiles(bin, entry.files).length === 0) {
    log(`${label(entry)} is present and every hash matches.`);
    return { fetched: false };
  }
  mkdirSync(dir, { recursive: true });
  const zipName = basename(new URL(entry.archive.url).pathname);
  const zip = join(dir, zipName);
  if (!existsSync(zip) || sha256File(zip) !== entry.archive.sha256) {
    log(`Downloading ${entry.archive.url}...`);
    const part = `${zip}.part`;
    rmSync(part, { force: true });
    try {
      await download(entry.archive.url, part);
    } catch (error) {
      rmSync(part, { force: true });
      throw error;
    }
    const actual = sha256File(part);
    if (actual !== entry.archive.sha256) {
      rmSync(part, { force: true });
      throw new Error(
        `Refused ${zipName}: its SHA-256 is ${actual}, but ${BINARIES} records ${entry.archive.sha256}. The file was deleted.`,
      );
    }
    rmSync(zip, { force: true });
    renameSync(part, zip);
  }

  const unpack = join(dir, 'unpack');
  rmSync(unpack, { recursive: true, force: true });
  mkdirSync(unpack, { recursive: true });
  try {
    extract(zip, unpack, entry.archive.folder);
    const source = join(unpack, ...entry.archive.folder.split('/'));
    const problems = checkFiles(source, entry.files);
    if (problems.length) {
      throw new Error(
        `Refused the FFmpeg build in ${zipName}: ${problems.map(describe).join('; ')}. Nothing was installed.`,
      );
    }
    const staged = join(dir, 'bin.new');
    rmSync(staged, { recursive: true, force: true });
    mkdirSync(staged);
    for (const file of entry.files) copyFileSync(join(source, file.path), join(staged, file.path));
    rmSync(bin, { recursive: true, force: true });
    renameSync(staged, bin);
  } finally {
    rmSync(unpack, { recursive: true, force: true });
  }
  log(`${label(entry)} is in ${bin}; every hash matches.`);
  return { fetched: true };
}

// Whether dir is folder or is inside it.
function isInside(dir, folder) {
  const path = relative(folder, dir);
  return path === '' || (!path.startsWith('..') && !isAbsolute(path));
}

// Copies the checked files of bin to target (the release build's ffmpeg/).
// It deletes only the files it is about to write, never anything else (the
// constitution, Article II): an empty or root target, the repository or a
// folder that holds it, a target that is not a folder, and a folder that holds
// any other file are all refused before anything is touched.
// The files an FFmpeg shared build puts in its bin folder, whatever its
// version: its programs and its libraries with their major version.
const EARLIER_FFMPEG =
  /^(ff(mpeg|probe|play)\.exe|(av(codec|device|filter|format|util)|sw(resample|scale)|postproc)-\d+\.dll)$/;

export function copyFfmpeg(bin, target, files, { root = ROOT } = {}) {
  if (typeof target !== 'string' || target.trim() === '') throw new Error('The copy target is empty.');
  const path = resolve(target);
  if (parsePath(path).root === path)
    throw new Error(`Refused the copy target ${path}: it is a drive or file system root.`);
  if (isInside(resolve(root), path))
    throw new Error(`Refused the copy target ${path}: it is the repository or a folder that holds it.`);
  if (existsSync(path)) {
    if (!statSync(path).isDirectory()) throw new Error(`Refused the copy target ${path}: it is not a folder.`);
    const ours = new Set(files.map((file) => file.path));
    const present = readdirSync(path);
    const others = present.filter((name) => !ours.has(name) && !EARLIER_FFMPEG.test(name));
    if (others.length)
      throw new Error(
        `Refused the copy target ${path}: it holds other files (${others.slice(0, 3).join(', ')}). Nothing was deleted.`,
      );
    // What is left of an earlier pinned build, whose libraries carry other
    // version numbers, is FFmpeg's own and goes (D-047).
    for (const name of present) if (!ours.has(name)) rmSync(join(path, name), { force: true });
  }
  mkdirSync(path, { recursive: true });
  for (const file of files) {
    rmSync(join(path, file.path), { force: true });
    copyFileSync(join(bin, file.path), join(path, file.path));
  }
}

// For the tool check: 'ok', 'missing', 'differs', or null when it cannot be
// told (not Windows, or no readable entry).
export function ffmpegStatus({ root = ROOT, platform = process.platform } = {}) {
  if (platform !== 'win32') return null;
  try {
    const entry = readFfmpegEntry(readFileSync(join(root, BINARIES), 'utf8'));
    const problems = checkFiles(join(root, 'third_party', 'ffmpeg', 'bin'), entry.files);
    if (problems.length === 0) return 'ok';
    return problems.every((problem) => problem.problem === 'missing') ? 'missing' : 'differs';
  } catch {
    return null;
  }
}

function parseArguments(args) {
  if (args.length === 0) return { mode: 'fetch' };
  if (args.length === 1 && args[0] === '--check') return { mode: 'check' };
  if (args.length === 2 && args[0] === '--copy' && args[1].trim() !== '' && !args[1].startsWith('-'))
    return { mode: 'copy', target: resolve(args[1]) };
  return null;
}

if (isMain(import.meta)) {
  const options = parseArguments(process.argv.slice(2));
  if (!options) {
    console.error('Usage: node scripts/ffmpeg.mjs [--check | --copy DIR]');
    process.exit(2);
  }
  if (process.platform !== 'win32') {
    console.log('FFmpeg: no pinned build for this system; the FFmpeg found on the computer is used (S005-N2).');
    process.exit(0);
  }
  try {
    const entry = readFfmpegEntry(readFileSync(join(ROOT, BINARIES), 'utf8'));
    if (options.mode === 'check') {
      const problems = checkFiles(join(FFMPEG_DIR, 'bin'), entry.files);
      if (problems.length) {
        console.error(`FFmpeg check failed: ${problems.map(describe).join('; ')}. Run node scripts/ffmpeg.mjs.`);
        process.exit(1);
      }
      console.log(`FFmpeg ${entry.version} is present and every hash matches.`);
    } else {
      await ensureFfmpeg({ entry });
      if (options.mode === 'copy') {
        copyFfmpeg(join(FFMPEG_DIR, 'bin'), options.target, entry.files);
        console.log(`Copied FFmpeg to ${options.target}.`);
      }
    }
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
