// Spec 005, T1: the pinned FFmpeg build (R2) and its place in the licence
// inventory and check (R10).
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, parse as parsePath } from 'node:path';
import { parse } from 'smol-toml';
import { afterEach, expect, test } from 'vitest';
import { checkBinaries, readDecisions } from '../../scripts/check-licenses.mjs';
import { checkFiles, copyFfmpeg, ensureFfmpeg, readFfmpegEntry } from '../../scripts/ffmpeg.mjs';
import { binaryEntries, INVENTORY } from '../../scripts/inventory.mjs';

const root = join(import.meta.dirname, '..', '..');
const read = (path: string) => readFileSync(join(root, path), 'utf8');
const sha256 = (data: string | Buffer) => createHash('sha256').update(data).digest('hex');
const HEX = /^[0-9a-f]{64}$/;

const temporary: string[] = [];
afterEach(() => {
  for (const dir of temporary.splice(0)) rmSync(dir, { recursive: true, force: true });
});
function tempDir() {
  const dir = mkdtempSync(join(tmpdir(), 'mediapp-ffmpeg-'));
  temporary.push(dir);
  return dir;
}

test('s005_r2_binaries_entry_and_hashes', () => {
  const entry = readFfmpegEntry(read('third_party/binaries.toml'));
  expect(entry.licence).toBe('GPL-3.0-or-later');
  expect(entry.version).toMatch(/^\d+\.\d+/);
  expect(entry.upstream).toBe('https://ffmpeg.org');
  // The exact source: FFmpeg at one commit, and BtbN's scripts at one commit.
  expect(entry.source).toMatch(/^https:\/\/github\.com\/FFmpeg\/FFmpeg\/archive\/[0-9a-f]{40}\.tar\.gz$/);
  expect(entry.source).toContain(entry.version.split('-g')[1]);
  expect(entry.build_scripts).toMatch(/^https:\/\/github\.com\/BtbN\/FFmpeg-Builds\/tree\/[0-9a-f]{40}$/);
  // A GPL build with x264 and x265 (R1).
  for (const flag of ['--enable-gpl', '--enable-libx264', '--enable-libx265', '--enable-shared']) {
    expect(entry.build_flags.split(' ')).toContain(flag);
  }
  // A dated release, never "latest", of the shared GPL zip, with its hash.
  expect(entry.archive.url).toMatch(
    /^https:\/\/github\.com\/BtbN\/FFmpeg-Builds\/releases\/download\/autobuild-\d{4}-\d{2}-\d{2}-\d{2}-\d{2}\/.+-win64-gpl-shared-[\d.]+\.zip$/,
  );
  expect(entry.archive.url).not.toContain('latest');
  // The zip, its folder and the version name the same build.
  const zip = entry.archive.url.split('/').pop();
  expect(zip.startsWith(`ffmpeg-n${entry.version}-win64-gpl-shared-`)).toBe(true);
  expect(entry.archive.folder).toBe(`${zip.replace(/\.zip$/, '')}/bin`);
  expect(entry.archive.sha256).toMatch(HEX);
  // Every kept file has its own hash; ffplay is not shipped.
  const names = entry.files.map((file: { path: string }) => file.path);
  expect(names).toEqual(expect.arrayContaining(['ffmpeg.exe', 'ffprobe.exe']));
  expect(names.filter((name: string) => name.endsWith('.dll')).length).toBeGreaterThan(0);
  expect(names).not.toContain('ffplay.exe');
  for (const file of entry.files) expect(file.sha256, file.path).toMatch(HEX);
  // The fetched files stay out of the repository.
  expect(read('.gitignore').split(/\r?\n/)).toContain('third_party/ffmpeg/');
  // A copy already fetched on this machine matches the record.
  const bin = join(root, 'third_party', 'ffmpeg', 'bin');
  if (existsSync(bin)) expect(checkFiles(bin, entry.files)).toEqual([]);
  // An entry without hashes is refused with its name.
  expect(() => readFfmpegEntry('[[binary]]\nname = "ffmpeg"\nversion = "1"\nlicence = "GPL-3.0-or-later"\n')).toThrow(
    /ffmpeg/,
  );
});

test('s005_r2_hash_mismatch_refused', async () => {
  const content = { 'ffmpeg.exe': 'program', 'avutil-61.dll': 'library' };
  const zip = 'the archive';
  const entry = {
    archive: { url: 'https://example.invalid/ff.zip', sha256: sha256(zip), folder: 'ff/bin' },
    files: Object.entries(content).map(([path, text]) => ({ path, sha256: sha256(text) })),
  };
  // A fake extractor: writes the given files into the folder named.
  const extractWith = (files: Record<string, string>) => (_zip: string, dest: string, folder: string) => {
    mkdirSync(join(dest, folder), { recursive: true });
    for (const [name, text] of Object.entries(files)) writeFileSync(join(dest, folder, name), text);
  };
  const quiet = () => {};

  // A downloaded zip whose hash differs is refused, removed, and nothing is
  // unpacked.
  const dir = tempDir();
  await expect(
    ensureFfmpeg({
      dir,
      entry,
      download: async (_url: string, path: string) => writeFileSync(path, 'tampered'),
      extract: extractWith(content),
      log: quiet,
    }),
  ).rejects.toThrow(/SHA-256.*ff\.zip|ff\.zip.*SHA-256/s);
  expect(existsSync(join(dir, 'ff.zip'))).toBe(false);
  expect(existsSync(join(dir, 'bin'))).toBe(false);

  // A zip that matches but holds a file that differs is refused, naming it.
  const dir2 = tempDir();
  await expect(
    ensureFfmpeg({
      dir: dir2,
      entry,
      download: async (_url: string, path: string) => writeFileSync(path, zip),
      extract: extractWith({ ...content, 'avutil-61.dll': 'changed' }),
      log: quiet,
    }),
  ).rejects.toThrow(/avutil-61\.dll/);
  expect(existsSync(join(dir2, 'bin'))).toBe(false);

  // A good fetch keeps only the listed files, and a second run is offline.
  const dir3 = tempDir();
  let downloads = 0;
  const options = {
    dir: dir3,
    entry,
    download: async (_url: string, path: string) => {
      downloads += 1;
      writeFileSync(path, zip);
    },
    extract: extractWith({ ...content, 'ffplay.exe': 'not kept' }),
    log: quiet,
  };
  await ensureFfmpeg(options);
  await ensureFfmpeg(options);
  expect(downloads).toBe(1);
  expect(checkFiles(join(dir3, 'bin'), entry.files)).toEqual([]);
  expect(existsSync(join(dir3, 'bin', 'ffplay.exe'))).toBe(false);

  // A file changed after the fetch is found and the build is fetched again.
  writeFileSync(join(dir3, 'bin', 'ffmpeg.exe'), 'changed');
  expect(checkFiles(join(dir3, 'bin'), entry.files)).toEqual([
    expect.objectContaining({ path: 'ffmpeg.exe', problem: 'differs' }),
  ]);
  await ensureFfmpeg(options);
  expect(checkFiles(join(dir3, 'bin'), entry.files)).toEqual([]);
});

test('s005_r2_copy_deletes_only_what_it_writes', () => {
  const files = ['ffmpeg.exe', 'avutil-61.dll'].map((path) => ({ path, sha256: sha256(path) }));
  const bin = tempDir();
  for (const { path } of files) writeFileSync(join(bin, path), `new ${path}`);
  const names = (dir: string) => readdirSync(dir).sort();

  // A new target is created; an old copy of the same files is replaced.
  const target = join(tempDir(), 'ffmpeg');
  copyFfmpeg(bin, target, files);
  writeFileSync(join(target, 'ffmpeg.exe'), 'old');
  copyFfmpeg(bin, target, files);
  expect(names(target)).toEqual(['avutil-61.dll', 'ffmpeg.exe']);
  expect(readFileSync(join(target, 'ffmpeg.exe'), 'utf8')).toBe('new ffmpeg.exe');

  // A copy of an earlier pinned build, whose libraries have other version
  // numbers, is replaced whole: its files are FFmpeg's own (D-047).
  const earlier = join(tempDir(), 'ffmpeg');
  mkdirSync(earlier);
  for (const old of ['avcodec-62.dll', 'swscale-9.dll', 'ffprobe.exe', 'ffmpeg.exe'])
    writeFileSync(join(earlier, old), 'old');
  copyFfmpeg(bin, earlier, files);
  expect(names(earlier)).toEqual(['avutil-61.dll', 'ffmpeg.exe']);
  // ...but not with anything else beside it.
  const mixed = tempDir();
  writeFileSync(join(mixed, 'avcodec-62.dll'), 'old');
  writeFileSync(join(mixed, 'notes.txt'), 'keep me');
  expect(() => copyFfmpeg(bin, mixed, files)).toThrow(/notes\.txt/);
  expect(names(mixed)).toEqual(['avcodec-62.dll', 'notes.txt']);

  // A folder that holds another file is refused, and nothing in it is touched.
  const mine = tempDir();
  writeFileSync(join(mine, 'mydoc.txt'), 'keep me');
  writeFileSync(join(mine, 'ffmpeg.exe'), 'old');
  expect(() => copyFfmpeg(bin, mine, files)).toThrow(/mydoc\.txt/);
  expect(names(mine)).toEqual(['ffmpeg.exe', 'mydoc.txt']);
  expect(readFileSync(join(mine, 'ffmpeg.exe'), 'utf8')).toBe('old');

  // An empty target, a root, the repository, a folder holding it and a plain
  // file are refused.
  const repository = tempDir();
  mkdirSync(join(repository, 'inner'));
  expect(() => copyFfmpeg(bin, '', files)).toThrow(/empty/);
  expect(() => copyFfmpeg(bin, parsePath(bin).root, files)).toThrow(/root/);
  expect(() => copyFfmpeg(bin, repository, files, { root: repository })).toThrow(/repository/);
  expect(() => copyFfmpeg(bin, repository, files, { root: join(repository, 'inner') })).toThrow(/repository/);
  const plain = join(tempDir(), 'plain');
  writeFileSync(plain, 'x');
  expect(() => copyFfmpeg(bin, plain, files)).toThrow(/not a folder/);
  expect(names(repository)).toEqual(['inner']);
});

test('s005_r10_inventory_lists_ffmpeg', () => {
  const entry = readFfmpegEntry(read('third_party/binaries.toml'));
  const listed = {
    name: 'ffmpeg',
    version: entry.version,
    licence: 'GPL-3.0-or-later',
    source: entry.source,
    build_scripts: entry.build_scripts,
  };
  expect(listed.build_scripts).toMatch(/^https:\/\/github\.com\/BtbN\/FFmpeg-Builds\/tree\/[0-9a-f]{40}$/);
  expect(binaryEntries(read('third_party/binaries.toml'))).toEqual([listed]);
  expect(JSON.parse(read(INVENTORY)).binaries).toEqual([listed]);

  // The licence check passes with it, through a per-package exception that
  // cites its decisions (D-028), and fails without that exception.
  const allowed = JSON.parse(read('licenses/allowed.json'));
  const decisions = readDecisions(read('docs/DECISIONS.md'));
  const binaries = parse(read('third_party/binaries.toml')).binary;
  expect(checkBinaries(binaries, allowed, { decisions })).toEqual([]);
  const without = { ...allowed, exceptions: { ...allowed.exceptions, binaries: [] } };
  expect(checkBinaries(binaries, without, { decisions })).toEqual([
    expect.objectContaining({ package: 'ffmpeg', message: expect.stringMatching(/GPL-3\.0-or-later/) }),
  ]);
  // An exception no binary needs fails too.
  expect(checkBinaries([], allowed, { decisions })).toEqual([
    expect.objectContaining({ package: 'ffmpeg', message: expect.stringMatching(/not used/) }),
  ]);
});
