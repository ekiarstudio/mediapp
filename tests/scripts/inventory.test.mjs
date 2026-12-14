import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, test } from 'vitest';
import {
  binaryEntries,
  buildInventory,
  generate,
  INVENTORY,
  npmEntries,
  readCargoMetadata,
} from '../../scripts/inventory.mjs';

const root = join(import.meta.dirname, '..', '..');
const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8'));
const key = (entry) => `${entry.name}@${entry.version}`;

// cargo metadata reads every crate's manifest, which takes a few seconds;
// the two tests that need it share this time limit.
describe('inventory', { timeout: 120_000 }, () => {
  test('s001_r16_inventory_lists_every_locked_package', () => {
    const metadata = readCargoMetadata(root);
    const inventory = buildInventory({ metadata, lock, binaries: '' });

    // Every crate but the workspace's own, for every platform.
    const own = new Set(metadata.workspace_members);
    const crates = metadata.packages.filter((crate) => !own.has(crate.id));
    expect(crates.length).toBeGreaterThan(100);
    expect(inventory.crates.map(key).sort()).toEqual(crates.map(key).sort());
    expect(inventory.crates.map(key)).not.toContain(expect.stringMatching(/^mediapp@/));
    // A crate built only for another system is listed too.
    expect(inventory.crates.map((crate) => crate.name)).toEqual(
      expect.arrayContaining(['windows-sys', 'objc2', 'gtk']),
    );

    // Every installed npm package, once per name and version.
    // Built here from the lock file itself, not with the code under test:
    // every installed entry under node_modules that is not a link.
    const packages = new Set(
      Object.entries(lock.packages)
        .filter(([path, entry]) => path.includes('node_modules/') && !entry.link && (entry.version || entry.resolved))
        .map(
          ([path, entry]) =>
            `${entry.name ?? path.slice(path.lastIndexOf('node_modules/') + 'node_modules/'.length)}@${entry.version}`,
        ),
    );
    expect(packages.size).toBeGreaterThan(100);
    expect(new Set(inventory.npm.map(key))).toEqual(packages);
    expect(inventory.npm.length).toBe(packages.size);

    // Each entry has name, version, licence and source; npm entries say how
    // the package is used.
    for (const entry of [...inventory.crates, ...inventory.npm]) {
      for (const field of ['name', 'version', 'licence', 'source'])
        expect(entry[field], `${key(entry)} ${field}`).toBeTruthy();
    }
    const use = Object.fromEntries(inventory.npm.map((entry) => [entry.name, entry.use]));
    expect(use).toMatchObject({
      svelte: 'shipped',
      '@tauri-apps/api': 'shipped',
      vite: 'build-only',
      vitest: 'build-only',
    });
  });

  test('s001_r16_inventory_is_current', () => {
    // Regenerating gives the committed file, whatever line endings the
    // checkout has.
    const committed = readFileSync(join(root, INVENTORY), 'utf8').replace(/\r\n/g, '\n');
    expect(generate(root) === committed, `${INVENTORY} is out of date: run npm run licenses`).toBe(true);
  });
});

test('s001_r16_lists_a_bundled_binary', () => {
  const sample = `
[[binary]]
name = "ffmpeg"
version = "8.0.1"
licence = "LGPL-2.1-or-later"
upstream = "https://ffmpeg.org"
source = "https://ffmpeg.org/releases/ffmpeg-8.0.1.tar.xz"
build_flags = "--disable-gpl"
files = [{ path = "ffmpeg.exe", sha256 = "00" }]
`;
  const metadata = { workspace_members: [], packages: [] };
  const inventory = buildInventory({ metadata, lock: { lockfileVersion: 3, packages: { '': {} } }, binaries: sample });
  expect(inventory.binaries).toEqual([
    {
      name: 'ffmpeg',
      version: '8.0.1',
      licence: 'LGPL-2.1-or-later',
      source: 'https://ffmpeg.org/releases/ffmpeg-8.0.1.tar.xz',
    },
  ]);
  // An entry without a licence is an error that names it.
  expect(() => binaryEntries('[[binary]]\nname = "x"\nversion = "1"\nsource = "s"\n')).toThrow(/x has no licence/);
  // The committed file lists FFmpeg (spec 005); its full check is
  // s005_r10_inventory_lists_ffmpeg.
  expect(binaryEntries(readFileSync(join(root, 'third_party', 'binaries.toml'), 'utf8')).map((b) => b.name)).toEqual([
    'ffmpeg',
  ]);
});

test('s001_r16_npm_entries_merge_copies_and_apply_clarifications', () => {
  const sampleLock = {
    lockfileVersion: 3,
    packages: {
      '': { name: 'app' },
      'node_modules/a': { version: '1.0.0', license: 'MIT', dev: true, resolved: 'https://r/a-1.0.0.tgz' },
      'node_modules/b/node_modules/a': { version: '1.0.0', license: 'MIT', resolved: 'https://r/a-1.0.0.tgz' },
      'node_modules/b': { version: '2.0.0', license: 'see file', resolved: 'https://r/b-2.0.0.tgz' },
    },
  };
  const clarifications = [{ name: 'b', version: '2.0.0', stated: 'see file', licence: 'ISC' }];
  expect(npmEntries(sampleLock, clarifications)).toEqual([
    { name: 'a', version: '1.0.0', licence: 'MIT', source: 'https://r/a-1.0.0.tgz', use: 'shipped' },
    { name: 'b', version: '2.0.0', licence: 'ISC', source: 'https://r/b-2.0.0.tgz', use: 'shipped' },
  ]);
});
