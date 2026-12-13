import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { expect, test } from 'vitest';
import { parseLicence, readDecisions } from '../../scripts/check-licenses.mjs';

const root = join(import.meta.dirname, '..', '..');
const read = (path: string) => readFileSync(join(root, path), 'utf8');

interface Exception {
  name: string;
  licence: string;
  reason: string;
}

test('s001_r17_rust_and_npm_lists_agree', () => {
  const deny = parse(read('deny.toml')) as {
    graph: { targets: string[] };
    licenses: {
      'include-dev': boolean;
      allow: string[];
      'unused-license-exception': string;
      exceptions: { crate: string; allow: string[] }[];
      clarify?: unknown[];
      private: { ignore: boolean };
    };
  };
  const allowed = JSON.parse(read('licenses/allowed.json'));
  const licenses = deny.licenses;

  // Only the settings reviewed here: a new key that could shrink the graph
  // cargo-deny checks (exclude, exclude-dev, features, ignore-sources...)
  // fails until someone reviews it.
  expect(Object.keys(deny).sort()).toEqual(['graph', 'licenses']);
  expect(Object.keys(deny.graph)).toEqual(['targets']);
  expect(Object.keys(licenses).sort()).toEqual([
    'allow',
    'confidence-threshold',
    'exceptions',
    'include-dev',
    'private',
    'unused-allowed-license',
    'unused-license-exception',
  ]);
  expect(Object.keys(licenses.private)).toEqual(['ignore']);
  expect((licenses as unknown as Record<string, number>)['confidence-threshold']).toBeGreaterThanOrEqual(0.93);

  // The three systems, so a crate built only for one of them is checked too.
  const targets = deny.graph.targets;
  expect(targets).toHaveLength(3);
  for (const system of [/-pc-windows-msvc$/, /-apple-darwin$/, /-unknown-linux-gnu$/]) {
    expect(
      targets.filter((target) => system.test(target)),
      String(system),
    ).toHaveLength(1);
  }

  // Every crate, test-only ones included, against the same shipped list as npm.
  expect(licenses['include-dev']).toBe(true);
  expect([...licenses.allow].sort()).toEqual([...allowed.shipped].sort());
  expect(licenses.private.ignore).toBe(true);

  // The same per-package exceptions in both files, and an unused one fails.
  expect(licenses['unused-license-exception']).toBe('deny');
  const inDeny = licenses.exceptions.map((exception) => {
    // Name and licence only, as in allowed.json: a version or source added
    // on one side would make the two files disagree on scope.
    expect(Object.keys(exception).sort(), exception.crate).toEqual(['allow', 'crate']);
    expect(exception.allow, exception.crate).toHaveLength(1);
    return `${exception.crate} ${exception.allow[0]}`;
  });
  const rust: Exception[] = allowed.exceptions.rust;
  expect(inDeny.sort()).toEqual(rust.map((exception) => `${exception.name} ${exception.licence}`).sort());

  // Each Rust exception follows the npm rules: a per-package licence, a
  // reason citing a decided entry, and for AGPL a decision naming the crate.
  const decisions = readDecisions(read('docs/DECISIONS.md'));
  for (const exception of rust) {
    const base = exception.licence.split(' WITH ')[0];
    expect(allowed.perPackageOnly, exception.name).toContain(base);
    expect(allowed.never, exception.name).not.toContain(exception.licence);
    const cited = exception.reason.match(/\bD-\d{3}\b/g) ?? [];
    expect(cited.length, exception.name).toBeGreaterThan(0);
    for (const id of cited) expect(decisions.has(id), `${exception.name} cites ${id}`).toBe(true);
    if (/^AGPL/i.test(exception.licence)) {
      expect(
        cited.some((id) => !['D-007', 'D-028'].includes(id) && decisions.get(id)!.includes(`\`${exception.name}\``)),
      ).toBe(true);
    }
  }

  // Clarifications: none yet on either side; the day one is needed, both
  // files must carry it.
  expect(licenses.clarify ?? []).toEqual([]);
  expect(allowed.clarifications.rust).toEqual([]);

  // cargo-deny checks the three targets with the features in use. Crates
  // for other targets or unused features are in the inventory too, and must
  // also pass the shipped list or a Rust exception, so a licence change there
  // is never missed. "A/B" is the old crates.io form of "A OR B".
  const shipped = new Set<string>(allowed.shipped);
  const passes = (tree: { type: string; value?: string; parts?: unknown[] }, name: string): boolean => {
    if (tree.type === 'id') {
      return (
        shipped.has(tree.value!) ||
        rust.some((exception) => exception.name === name && exception.licence === tree.value)
      );
    }
    const parts = (tree.parts ?? []) as (typeof tree)[];
    return tree.type === 'or' ? parts.some((part) => passes(part, name)) : parts.every((part) => passes(part, name));
  };
  const inventoried: { name: string; version: string; licence: string }[] = JSON.parse(
    read('third_party/inventory.json'),
  ).crates;
  for (const crate of inventoried) {
    const parsed = parseLicence(crate.licence.replace(/\s*\/\s*/g, ' OR '));
    const label = `${crate.name}@${crate.version} "${crate.licence}"`;
    expect(parsed.error, label).toBeUndefined();
    expect(passes(parsed.tree, crate.name), label).toBe(true);
  }

  // Each exception is needed: the crate is in the inventory and its licence
  // names the excepted one.
  const crates: { name: string; licence: string }[] = JSON.parse(read('third_party/inventory.json')).crates;
  for (const exception of rust) {
    const licences = crates
      .filter((crate) => crate.name === exception.name)
      .map((crate) => JSON.stringify(parseLicence(crate.licence).tree ?? null));
    expect(licences.length, exception.name).toBeGreaterThan(0);
    expect(
      licences.some((tree) => tree.includes(`"${exception.licence}"`)),
      exception.name,
    ).toBe(true);
  }
});

// SHA-256 of the GPL-3.0 text as GNU publishes it (gpl-3.0.txt, 674 lines,
// LF line endings), taken from https://ftp.gnu.org/gnu/Licenses/gpl-3.0.txt
// on 2026-12-13.
const GPL_3_0_SHA256 = '3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986';

test('s001_r15_licence_text_and_metadata', () => {
  // The official text at the root, compared with line endings folded to LF,
  // so a checkout with CRLF still matches.
  const text = readFileSync(join(root, 'LICENSE'), 'utf8').replace(/\r\n/g, '\n');
  expect(createHash('sha256').update(text, 'utf8').digest('hex')).toBe(GPL_3_0_SHA256);

  // Every package the project defines states GPL-3.0-or-later: the npm
  // package and every crate in the Cargo workspace, new ones included.
  expect(JSON.parse(read('package.json')).license).toBe('GPL-3.0-or-later');
  const metadata = spawnSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--offline'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  expect(metadata.status, metadata.stderr).toBe(0);
  const packages: { name: string; license: string | null }[] = JSON.parse(metadata.stdout).packages;
  expect(packages.length).toBeGreaterThan(0);
  for (const crate of packages) expect(crate.license, crate.name).toBe('GPL-3.0-or-later');
});
